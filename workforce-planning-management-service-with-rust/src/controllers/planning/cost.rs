//! Cost + affordability (part of [`super`]).

// A section of one controller: it shares the parent module's imports.
use super::{
    AppContext, BTreeMap, Deserialize, MaybeAuthUser, Response, Result, State, auth, cost_rules,
    debug_handler, departments_of, format, people_by_department, plan_demand_lines, plan_lines,
    record_rejection, resolve_attrition, role_titles, rules, salaries_by_department, scoped_plan,
    unprocessable,
};
use axa::extract::Path;
use jiff::civil::Date;
use uuid::Uuid;

/// Query for the cost view.
#[derive(Debug, Default, Deserialize)]
pub(super) struct CostQuery {
    /// ISO-4217 currency to cost in; default the plan's budget currency,
    /// else GBP. Totals never mix currencies.
    currency: Option<String>,
}

/// `GET /api/workforce-plans/{pid}/cost?currency=` — what closing the
/// headcount gaps by **hiring** would cost per year, and whether it fits the
/// plan's budget.
///
/// Salary-derived, so it is shown only to a caller with unmasked read access;
/// otherwise the hires needed are given and the money is withheld
/// (`salary_visible: false`). Unit costs come from a role's salary benchmark
/// when every line has one, else from a department average published only
/// for a cohort of at least [`cost_rules::MIN_COHORT`]. Each department is
/// costed at its latest target date. Annual run-rate of salary plus the
/// plan's stated on-cost — not recruitment or onboarding.
#[debug_handler]
pub(super) async fn cost(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    axa::extract::Query(query): axa::extract::Query<CostQuery>,
) -> Result<Response> {
    format::json(cost_value(&ctx, &caller, &pid, query).await?)
}

#[expect(
    clippy::too_many_lines,
    reason = "groups → hires → unit cost → totals, linearly"
)]
pub(super) async fn cost_value(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    pid: &str,
    query: CostQuery,
) -> Result<serde_json::Value> {
    let plan = scoped_plan(ctx, caller, pid).await?;
    let obligations = auth::authorize_record(
        caller,
        authentication_verifier::Action::Read,
        &BTreeMap::new(),
    )
    .map_err(record_rejection)?;
    let salary_visible = !obligations.iter().any(|o| o == "mask");
    let currency = query
        .currency
        .or_else(|| plan.budget_currency.clone())
        .unwrap_or_else(|| "GBP".to_string());
    if !cost_rules::valid_currency(&currency) {
        return Err(unprocessable("currency must be an ISO-4217 code, e.g. GBP"));
    }
    let on_cost_bp = plan.on_cost_bp.unwrap_or(0_i32);
    let today = crate::dates::today();
    let (attrition, source) = resolve_attrition(ctx, &plan).await?;
    let lines = plan_lines(ctx, plan.pid).await?;
    let departments_named = departments_of(&lines);
    let people_in =
        people_by_department(ctx, &plan.organization_ref, &departments_named, today).await?;
    let salaries_in = if salary_visible {
        salaries_by_department(
            ctx,
            &plan.organization_ref,
            &departments_named,
            &currency,
            today,
        )
        .await?
    } else {
        BTreeMap::new()
    };
    let titles = role_titles(ctx).await?;
    let medians = benchmark_medians(ctx, &currency).await?;

    let mut groups: BTreeMap<(String, Date), Vec<&plan_demand_lines::Model>> = BTreeMap::new();
    for line in &lines {
        groups
            .entry((line.department.clone(), line.target_on.get()))
            .or_default()
            .push(line);
    }
    // department → (target date, annual cost) at the latest costed date.
    let mut latest: BTreeMap<String, (Date, i64)> = BTreeMap::new();
    let mut uncosted = 0usize;
    let rows: Vec<serde_json::Value> = groups
        .iter()
        .map(|((department, target_on), group)| {
            let people: &[rules::WeightedPerson] =
                people_in.get(department).map_or(&[], Vec::as_slice);
            // A demand that does not fit an `i64` is unknown, so is the gap and the hires and the cost (RCA-AGG-1).
            let demand: Option<i64> = group.iter().try_fold(0_i64, |sum, l| {
                sum.checked_add(i64::from(l.target_headcount))
            });
            // The forecast's own projection, contract end dates included, so that the two never disagree about the gap (WPM-T821).
            let supply =
                rules::project_by_basis_groups(people, today, *target_on, attrition, source)
                    .total_headcount;
            let gap = demand
                .zip(supply)
                .and_then(|(demand, supply)| rules::headcount_gap(demand, supply));
            let hires = gap.map(cost_rules::hires_to_close);
            let salaries: &[i64] = salaries_in.get(department).map_or(&[], Vec::as_slice);
            let unit = unit_cost_of(group, &titles, &medians, salaries);
            let (annual, reason) =
                cost_rules::group_annual(hires, unit, salary_visible, on_cost_bp);
            match annual {
                Some(amount) => {
                    let entry = latest
                        .entry(department.clone())
                        .or_insert((*target_on, amount));
                    if *target_on >= entry.0 {
                        *entry = (*target_on, amount);
                    }
                }
                None => crate::controllers::tally::bump(&mut uncosted),
            }
            serde_json::json!({
                "department": department,
                "target_on": target_on,
                "hires_needed": hires,
                "unit_cost_minor": if salary_visible { unit.map(|u| u.0) } else { None },
                "unit_cost_source": if salary_visible { unit.map(|u| u.1.as_str()) } else { None },
                "annual_cost_minor": annual,
                "reason": reason,
            })
        })
        .collect();

    let total: i64 = latest
        .values()
        .try_fold(0_i64, |sum, (_, amount)| sum.checked_add(*amount))
        .ok_or_else(|| {
            crate::controllers::internal("the plan's total cost could not be computed")
        })?;
    let budget = cost_rules::budget_in(
        plan.budget_minor,
        plan.budget_currency.as_deref(),
        &currency,
    );
    let affordability = if salary_visible {
        budget.and_then(|b| {
            let (remaining, within) = cost_rules::against_budget(total, b, uncosted == 0)?;
            Some(serde_json::json!({ "budget_minor": b, "remaining_minor": remaining, "within_budget": within }))
        })
    } else {
        None
    };
    Ok(serde_json::json!({
        "derivation": "annual run-rate of salary for the hires needed to close each headcount gap \
                       (gap from the forecast: demand − projected supply, no hires assumed), plus \
                       the plan's stated on-cost. Unit cost: a salary benchmark median when every \
                       demand line has one, else a department average published only for a cohort \
                       of at least 5 salaried workers. Each department is costed at its latest \
                       target date. Excludes recruitment and onboarding. Salary-derived: withheld \
                       from callers without unmasked read access. Totals never mix currencies. \
                       When a group could not be costed the total is a part of the cost: it can show \
                       that the budget is exceeded, never that the plan is within it (null).",
        "plan": { "pid": plan.pid, "name": plan.name, "status": plan.status },
        "currency": currency,
        "salary_visible": salary_visible,
        "assumptions": {
            "attrition_bp": attrition,
            "attrition_source": source,
            "on_cost_bp": on_cost_bp,
            "min_cohort": cost_rules::MIN_COHORT,
        },
        "groups": rows,
        "total_annual_cost_minor": if salary_visible { Some(total) } else { None },
        "uncosted_groups": uncosted,
        "affordability": affordability,
    }))
}

/// Salary benchmark medians in `currency`, by job title in lower case.
pub(super) async fn benchmark_medians(
    ctx: &AppContext,
    currency: &str,
) -> Result<BTreeMap<String, i64>> {
    Ok(sqlx::query!(
        "SELECT job_title, median_minor FROM benchmarks WHERE deleted_at IS NULL AND currency = $1 ORDER BY id",
        currency,
    )
    .fetch_all(crate::db::pool(ctx))
    .await?
    .into_iter()
    .map(|b| (b.job_title.trim().to_lowercase(), b.median_minor))
    .collect())
}

/// What one hire a year costs, before on-cost, for one department and date: the roles' benchmark median when every line has
/// one, else the department's average over at least [`cost_rules::MIN_COHORT`] salaries.
pub(super) fn unit_cost_of(
    group: &[&plan_demand_lines::Model],
    titles: &BTreeMap<Uuid, String>,
    medians: &BTreeMap<String, i64>,
    salaries: &[i64],
) -> Option<(i64, cost_rules::CostSource)> {
    let benchmark_parts: Vec<(i64, usize)> = group
        .iter()
        .filter_map(|l| {
            let title = l.role_profile_pid.and_then(|r| titles.get(&r))?;
            let median = medians.get(&title.trim().to_lowercase())?;
            Some((*median, usize::try_from(l.target_headcount).unwrap_or(0)))
        })
        .collect();
    let benchmark = (benchmark_parts.len() == group.len())
        .then(|| cost_rules::weighted_unit_cost(&benchmark_parts))
        .flatten();
    cost_rules::pick_unit_cost(benchmark, cost_rules::cohort_average_minor(salaries))
}
