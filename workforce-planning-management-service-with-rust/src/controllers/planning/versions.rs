//! **Scenario lineage, levers, immutable numbered versions, side-by-side comparison, and adoption**
//! (`WPM-R261`, `WPM-D212`, `WPM-T566`).
//!
//! Aggregate and hypothetical only: never names or touches a worker record (`WPM-D26`).
//! Drafts change freely; published versions are immutable snapshots (`WPM-D212`) preserving
//! who published them, when, their levers, and their forecast snapshot.

use std::collections::{BTreeMap, BTreeSet};

use axa::extract::{Json, Path};
use jiff::{Timestamp, civil::Date};
use serde::Deserialize;
use serde_json::json;
use sqlx::Row as _;

use super::cost::{benchmark_medians, unit_cost_of};
use super::{
    AppContext, MaybeAuthUser, Response, Result, State, Uuid, auth, cost_rules, debug_handler,
    departments_of, ensure_editable, ensure_org_in_scope, ensure_valid, forecast_value, format,
    plan_demand_lines, plan_lines, record_rejection, records, role_titles, salaries_by_department,
    scoped_plan, unprocessable, workforce_plans,
};
use crate::absent::AbsentIsEmpty as _;
use crate::controllers::ensure_org_writable;
use crate::rules::forecast_accuracy::{
    ActualSnapshot, DEFAULT_MIN_MONTHS, ForecastPoint, evaluate_accuracy,
};
use crate::rules::metrics::time_to_fill_days;
use crate::rules::scenario_levers::{
    self as lever_rules, BudgetLever, FilledPost, LeverSet, ScenarioDemandLine, ScenarioForecast,
    ScenarioVersion, UnitSupply, VersionState, observed_lag,
};
use crate::sql_time::{SqlDate, SqlTimestamp};

/// `POST /api/workforce-plans/{pid}/copy` body.
#[derive(Debug, Deserialize)]
pub(super) struct CopyScenarioPayload {
    name: String,
    #[serde(default)]
    rationale: Option<String>,
}

/// Internal row loaded from `plan_versions`.
struct VersionRow {
    pid: Uuid,
    plan_pid: Uuid,
    organization_ref: String,
    parent_plan_pid: Option<Uuid>,
    parent_version_number: Option<u32>,
    version_number: u32,
    state: VersionState,
    levers: LeverSet,
    forecast_snapshot: Option<serde_json::Value>,
    published_by: Option<String>,
    published_on: Option<Date>,
    published_at: Option<Timestamp>,
}

fn parse_u32_positive(value: i32, field: &str) -> Result<u32> {
    u32::try_from(value)
        .ok()
        .filter(|&n| n >= 1_u32)
        .ok_or_else(|| super::super::internal(&format!("{field} must be >= 1")))
}

fn row_from_pg(row: &sqlx::postgres::PgRow) -> Result<VersionRow> {
    let state_str: String = row.try_get("state")?;
    let state = match state_str.as_str() {
        "draft" => VersionState::Draft,
        "published" => VersionState::Published,
        _ => return Err(super::super::internal("unknown plan_version state")),
    };
    let levers_val: serde_json::Value = row.try_get("levers")?;
    let pid: Uuid = row.try_get("pid")?;
    // Levers that cannot be read are an error: an empty set would be a different scenario.
    let levers: LeverSet = serde_json::from_value(levers_val).map_err(|_| {
        super::super::internal(&format!(
            "the stored levers of plan version {pid} cannot be read"
        ))
    })?;
    let parent_vn: Option<i32> = row.try_get("parent_version_number")?;
    let parent_version_number = parent_vn
        .map(|v| parse_u32_positive(v, "parent_version_number"))
        .transpose()?;
    let version_number = parse_u32_positive(row.try_get("version_number")?, "version_number")?;
    let published_on: Option<SqlDate> = row.try_get("published_on")?;
    let published_at: Option<SqlTimestamp> = row.try_get("published_at")?;
    Ok(VersionRow {
        pid,
        plan_pid: row.try_get("plan_pid")?,
        organization_ref: row.try_get("organization_ref")?,
        parent_plan_pid: row.try_get("parent_plan_pid")?,
        parent_version_number,
        version_number,
        state,
        levers,
        forecast_snapshot: row.try_get("forecast_snapshot")?,
        published_by: row.try_get("published_by")?,
        published_on: published_on.map(SqlDate::get),
        published_at: published_at.map(SqlTimestamp::get),
    })
}

impl VersionRow {
    fn as_rule(&self) -> ScenarioVersion {
        ScenarioVersion {
            plan_pid: self.plan_pid,
            parent_plan_pid: self.parent_plan_pid,
            parent_version_number: self.parent_version_number,
            version_number: self.version_number,
            state: self.state,
            published_by: self.published_by.clone(),
            published_on: self.published_on,
        }
    }

    /// The version as a reader is sent it; `salaries` says whether they read salaries.
    fn to_json(&self, salaries: bool) -> serde_json::Value {
        json!({
            "pid": self.pid.to_string(),
            "plan_pid": self.plan_pid.to_string(),
            "organization_ref": self.organization_ref,
            "parent_plan_pid": self.parent_plan_pid.map(|u| u.to_string()),
            "parent_version_number": self.parent_version_number,
            "version_number": self.version_number,
            "state": self.state,
            "levers": self.levers,
            "forecast_snapshot": self.forecast_snapshot.as_ref().map(|s| shown(s, salaries)),
            "published_by": self.published_by,
            "published_on": self.published_on,
            "published_at": self.published_at.map(crate::dates::rfc3339_seconds),
        })
    }
}

async fn versions_of_plan(ctx: &AppContext, plan_pid: Uuid) -> Result<Vec<VersionRow>> {
    versions_in(crate::db::pool(ctx), plan_pid).await
}

async fn versions_in(db: impl sqlx::PgExecutor<'_>, plan_pid: Uuid) -> Result<Vec<VersionRow>> {
    let rows = sqlx::query(
        "SELECT pid, plan_pid, organization_ref, parent_plan_pid, parent_version_number,
                version_number, state, levers, forecast_snapshot, published_by, published_on, published_at
           FROM plan_versions
          WHERE plan_pid = $1
          ORDER BY version_number ASC",
    )
    .bind(plan_pid)
    .fetch_all(db)
    .await?;
    rows.iter().map(row_from_pg).collect()
}

fn changed_since() -> super::super::Error {
    crate::controllers::conflict("this plan has changed since; read it again")
}

/// Lock the plan's row for the rest of the transaction, so that saving levers and publishing happen
/// one at a time for a plan; `409` if its status is no longer the one read.
async fn lock_plan(tx: &mut sqlx::PgConnection, plan: &workforce_plans::Model) -> Result<()> {
    let status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM workforce_plans WHERE pid = $1 AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(plan.pid)
    .fetch_optional(tx)
    .await?;
    if status.as_deref() != Some(plan.status.as_str()) {
        return Err(changed_since());
    }
    Ok(())
}

/// Refuse a budget change stated in another currency than the plan's budget: amounts never mix.
fn check_currency(plan: &workforce_plans::Model, levers: &LeverSet) -> Result<()> {
    if let Some(BudgetLever::ChangeAmount { currency, .. }) = &levers.budget
        && let Some(own) = plan.budget_currency.as_deref()
        && own.trim() != currency
    {
        return Err(unprocessable(
            "a budget change must be in the plan's budget currency",
        ));
    }
    Ok(())
}

fn first_of_month(d: Date) -> Date {
    crate::rules::capacity::month_start(d)
}

/// What the lever rules are told about each demand line beyond the line itself.
struct LineFacts {
    titles: BTreeMap<Uuid, String>,
    /// The first objective each line serves.
    first_obj: BTreeMap<Uuid, Uuid>,
    /// The organization's skill pools that list each role profile.
    pools: BTreeMap<Uuid, Vec<Uuid>>,
    /// The requisitions filled lately, for the observed time to fill.
    filled: Vec<FilledPost>,
    /// What one hire a year costs in each department and date, with the plan's on-cost; empty when the plan has no budget.
    costs: BTreeMap<(String, Date), Option<i64>>,
}

/// How far back a filled requisition still says how long filling takes.
const FILL_HISTORY_MONTHS: i64 = 24;

/// Gather [`LineFacts`] for a plan.
async fn line_facts(
    ctx: &AppContext,
    plan: &workforce_plans::Model,
    lines: &[plan_demand_lines::Model],
) -> Result<LineFacts> {
    let db = crate::db::pool(ctx);
    let today = crate::dates::today();
    let titles = role_titles(ctx).await?;
    let line_pids: Vec<Uuid> = lines.iter().map(|l| l.pid).collect();

    // First linked objective per demand line (used for priority ordering).
    let mut first_obj: BTreeMap<Uuid, Uuid> = BTreeMap::new();
    if !line_pids.is_empty() {
        let obj_rows = sqlx::query(
            "SELECT line_pid, objective_pid FROM demand_line_objectives
              WHERE line_pid = ANY($1) ORDER BY id ASC",
        )
        .bind(&line_pids)
        .fetch_all(db)
        .await?;
        for row in obj_rows {
            let lpid: Uuid = row.try_get("line_pid")?;
            let opid: Uuid = row.try_get("objective_pid")?;
            first_obj.entry(lpid).or_insert(opid);
        }
    }

    let mut pools: BTreeMap<Uuid, Vec<Uuid>> = BTreeMap::new();
    let member_rows = sqlx::query(
        "SELECT m.role_profile_pid, m.pool_pid FROM skill_pool_members m
           JOIN skill_pools p ON p.pid = m.pool_pid AND p.deleted_at IS NULL
          WHERE p.organization_ref = $1 AND m.deleted_at IS NULL AND m.role_profile_pid IS NOT NULL",
    )
    .bind(&plan.organization_ref)
    .fetch_all(db)
    .await?;
    for row in member_rows {
        pools
            .entry(row.try_get("role_profile_pid")?)
            .or_default()
            .push(row.try_get("pool_pid")?);
    }

    let since = today
        .checked_sub(jiff::Span::new().months(FILL_HISTORY_MONTHS))
        .map_err(|_| super::super::internal("the fill history has no start"))?;
    let fill_rows = sqlx::query(
        "SELECT department, job_title, opened_on, filled_on FROM requisitions
          WHERE organization_ref = $1 AND deleted_at IS NULL AND filled_on >= $2",
    )
    .bind(&plan.organization_ref)
    .bind(SqlDate(since))
    .fetch_all(db)
    .await?;
    let mut filled = Vec::with_capacity(fill_rows.len());
    for row in fill_rows {
        let opened: Option<SqlDate> = row.try_get("opened_on")?;
        let closed: Option<SqlDate> = row.try_get("filled_on")?;
        if let Some(days) = time_to_fill_days(opened.map(SqlDate::get), closed.map(SqlDate::get)) {
            filled.push(FilledPost {
                unit: row.try_get("department")?,
                role: row.try_get("job_title")?,
                days,
            });
        }
    }

    Ok(LineFacts {
        costs: unit_costs(ctx, plan, lines, &titles).await?,
        titles,
        first_obj,
        pools,
        filled,
    })
}

/// What one hire a year costs in each department and date, costed as the cost view costs it (WPM-D307). Only a budget needs
/// it, so a plan with none has none worked out.
async fn unit_costs(
    ctx: &AppContext,
    plan: &workforce_plans::Model,
    lines: &[plan_demand_lines::Model],
    titles: &BTreeMap<Uuid, String>,
) -> Result<BTreeMap<(String, Date), Option<i64>>> {
    let Some(currency) = plan
        .budget_currency
        .as_deref()
        .filter(|_| plan.budget_minor.is_some())
    else {
        return Ok(BTreeMap::new());
    };
    let currency = currency.trim();
    let salaries = salaries_by_department(
        ctx,
        &plan.organization_ref,
        &departments_of(lines),
        currency,
        crate::dates::today(),
    )
    .await?;
    let medians = benchmark_medians(ctx, currency).await?;
    let on_cost_bp = plan.on_cost_bp.unwrap_or(0_i32);
    let mut groups: BTreeMap<(String, Date), Vec<&plan_demand_lines::Model>> = BTreeMap::new();
    for line in lines {
        groups
            .entry((line.department.clone(), line.target_on.get()))
            .or_default()
            .push(line);
    }
    Ok(groups
        .into_iter()
        .map(|((department, target_on), group)| {
            let average: &[i64] = salaries.get(&department).map_or(&[], Vec::as_slice);
            let unit = unit_cost_of(&group, titles, &medians, average)
                .and_then(|(minor, _)| cost_rules::with_on_cost(minor, on_cost_bp));
            ((department, target_on), unit)
        })
        .collect())
}

/// The plan's demand lines as the lever rules see them, each with its department's projected supply.
fn scenario_lines(
    base_forecast: &serde_json::Value,
    lines: &[plan_demand_lines::Model],
    facts: &LineFacts,
) -> Result<Vec<ScenarioDemandLine>> {
    // Projected supply per (department, target_on) from base_forecast["departments"]: headcount and
    // FTE in hundredths, each `None` where the forecast cannot say (WPM-D27).
    let mut supply_by_group: BTreeMap<(String, String), (Option<i64>, Option<i64>)> =
        BTreeMap::new();
    if let Some(depts) = base_forecast.get("departments").and_then(|v| v.as_array()) {
        for dept in depts {
            let text = |key: &str| {
                dept.get(key)
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string()
            };
            let number = |key: &str| dept.get(key).and_then(serde_json::Value::as_i64);
            supply_by_group.insert(
                (text("department"), text("target_on")),
                (
                    number("projected_supply").and_then(|n| n.checked_mul(100_i64)),
                    number("projected_supply_fte_centi"),
                ),
            );
        }
    }
    // As the forecast does, a department and date are measured in FTE only where every line states one.
    let mut in_fte: BTreeMap<(&str, Date), bool> = BTreeMap::new();
    for l in lines {
        *in_fte
            .entry((l.department.as_str(), l.target_on.get()))
            .or_insert(true) &= l.target_fte_percent.is_some();
    }

    lines
        .iter()
        .map(|l| {
            let role = l
                .role_profile_pid
                .and_then(|rp| facts.titles.get(&rp).cloned())
                .unwrap_or_else(|| "unspecified".to_string());
            let target_on = l.target_on.get();
            let fte = l
                .target_fte_percent
                .filter(|_| in_fte.get(&(l.department.as_str(), target_on)) == Some(&true));
            let target_demand_centi = fte.map_or_else(
                || i64::from(l.target_headcount).checked_mul(100_i64),
                |f| Some(i64::from(f)),
            );
            let baseline_supply_centi = supply_by_group
                .get(&(l.department.clone(), target_on.to_string()))
                .and_then(|(headcount, fte_centi)| {
                    if fte.is_some() {
                        *fte_centi
                    } else {
                        *headcount
                    }
                });
            Ok(ScenarioDemandLine {
                line_pid: l.pid,
                unit: l.department.clone(),
                observed_lag: observed_lag(&facts.filled, &l.department, &role),
                role,
                pool_pids: l
                    .role_profile_pid
                    .and_then(|rp| facts.pools.get(&rp).cloned())
                    .or_empty(),
                objective_pid: facts.first_obj.get(&l.pid).copied(),
                target_month: first_of_month(target_on),
                supply_on: target_on,
                baseline_supply_centi,
                target_demand_centi: target_demand_centi
                    .ok_or_else(|| super::super::internal("demand overflowed"))?,
                unit_cost_minor: facts
                    .costs
                    .get(&(l.department.clone(), target_on))
                    .copied()
                    .flatten(),
                cost_withheld: false,
                in_fte: fte.is_some(),
            })
        })
        .collect()
}

/// Build the lever-adjusted scenario forecast + department forecast snapshot for `plan`.
async fn build_version_snapshot(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    plan: &workforce_plans::Model,
    levers: &LeverSet,
) -> Result<serde_json::Value> {
    check_currency(plan, levers)?;
    let base_forecast = forecast_value(ctx, caller, &plan.pid.to_string()).await?;
    let lines = plan_lines(ctx, plan.pid).await?;
    let facts = line_facts(ctx, plan, &lines).await?;
    let costed = scenario_lines(&base_forecast, &lines, &facts)?;
    // The same lines for a reader who may not read salaries: no unit cost, and said to be withheld.
    let open: Vec<ScenarioDemandLine> = costed
        .iter()
        .map(|line| ScenarioDemandLine {
            unit_cost_minor: None,
            cost_withheld: line.unit_cost_minor.is_some(),
            ..line.clone()
        })
        .collect();

    let approval_month = first_of_month(plan.horizon_start.get());
    let forecast = |lines: &[ScenarioDemandLine]| {
        lever_rules::apply_levers(approval_month, plan.budget_minor, levers, lines)
            .ok_or_else(|| super::super::internal("scenario lever forecast overflowed"))
    };

    let mut total_target_headcount = 0_i64;
    for l in &lines {
        total_target_headcount = total_target_headcount
            .checked_add(i64::from(l.target_headcount))
            .ok_or_else(|| super::super::internal("target headcount total overflowed"))?;
    }

    let mut snapshot = outcome(&forecast(&open)?);
    snapshot.insert("captured_on".to_string(), json!(crate::dates::today()));
    snapshot.insert("total_demand_lines".to_string(), json!(lines.len()));
    snapshot.insert(
        "total_target_headcount".to_string(),
        json!(total_target_headcount),
    );
    snapshot.insert(
        "departments".to_string(),
        base_forecast
            .get("departments")
            .cloned()
            .unwrap_or_else(|| json!([])),
    );
    if costed.iter().any(|line| line.unit_cost_minor.is_some()) {
        snapshot.insert("costed".to_string(), json!(outcome(&forecast(&costed)?)));
    }
    Ok(serde_json::Value::Object(snapshot))
}

/// What a lever forecast says, as a version's snapshot keeps it.
fn outcome(forecast: &ScenarioForecast) -> serde_json::Map<String, serde_json::Value> {
    // A count with an unknown line in it is unknown, not the count of the others.
    let unmet_line_count = forecast
        .unknown_lines
        .is_empty()
        .then_some(forecast.unmet_lines.len());
    let mut out = serde_json::Map::new();
    for (key, value) in [
        ("unmet_line_count", json!(unmet_line_count)),
        ("unknown_line_count", json!(forecast.unknown_lines.len())),
        ("total_unmet_centi", json!(forecast.total_unmet_centi)),
        ("levers_applied", json!(forecast.levers_applied)),
        ("levers_not_applied", json!(forecast.levers_not_applied)),
        ("lever_forecast", json!(forecast)),
    ] {
        out.insert(key.to_string(), value);
    }
    out
}

/// Whether this caller reads salaries: the figures a budget gives rest on them (WPM-D307).
fn reads_salaries(caller: &MaybeAuthUser) -> Result<bool> {
    let obligations = auth::authorize_record(
        caller,
        authentication_verifier::Action::Read,
        &BTreeMap::new(),
    )
    .map_err(record_rejection)?;
    Ok(!obligations.iter().any(|o| o == "mask"))
}

/// A stored snapshot as this reader may see it: what was worked out with unit costs stands in the place of what was worked
/// out without them for a reader of salaries, and is not sent to anyone else.
fn shown(snapshot: &serde_json::Value, salaries: bool) -> serde_json::Value {
    let mut out = snapshot.clone();
    if let Some(map) = out.as_object_mut()
        && let Some(serde_json::Value::Object(costed)) = map.remove("costed")
        && salaries
    {
        map.extend(costed);
    }
    out
}

/// `POST /api/workforce-plans/{pid}/copy` — copy a plan into a new `draft` scenario recording
/// its parent plan and parent version (`WPM-R261`).
#[expect(
    clippy::too_many_lines,
    reason = "Clones plan, objectives, demand lines, links, and initial version in one atomic transaction"
)]
#[debug_handler]
pub(super) async fn copy_scenario(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<CopyScenarioPayload>,
) -> Result<Response> {
    let base = scoped_plan(&ctx, &caller, &pid).await?;
    ensure_org_writable(&ctx, &caller, &base.organization_ref).await?;

    let name = payload.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 120_usize {
        return Err(unprocessable("name must be 1 to 120 characters"));
    }

    let parent_versions = versions_of_plan(&ctx, base.pid).await?;
    let parent_latest = parent_versions.last().map_or(
        ScenarioVersion {
            plan_pid: base.pid,
            parent_plan_pid: None,
            parent_version_number: None,
            version_number: 1_u32,
            state: VersionState::Draft,
            published_by: None,
            published_on: None,
        },
        VersionRow::as_rule,
    );
    let parent_levers = parent_versions
        .last()
        .map_or_else(LeverSet::default, |v| v.levers.clone());

    let new_plan_pid = Uuid::new_v4();
    let child_version =
        lever_rules::copy_from_parent(&parent_latest, new_plan_pid).map_err(unprocessable)?;
    let version_pid = Uuid::new_v4();
    let rationale = payload
        .rationale
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| base.rationale.clone());

    let old_lines = plan_lines(&ctx, base.pid).await?;
    let mut tx = crate::db::pool(&ctx).begin().await?;
    sqlx::query(
        "INSERT INTO workforce_plans
            (pid, name, organization_ref, horizon_start, horizon_end, rationale, attrition_bp,
             budget_minor, budget_currency, on_cost_bp, status)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'draft')",
    )
    .bind(new_plan_pid)
    .bind(&name)
    .bind(&base.organization_ref)
    .bind(base.horizon_start)
    .bind(base.horizon_end)
    .bind(&rationale)
    .bind(base.attrition_bp)
    .bind(base.budget_minor)
    .bind(&base.budget_currency)
    .bind(base.on_cost_bp)
    .execute(&mut *tx)
    .await?;

    // Copy objectives and record old -> new mapping so demand-line links stay intact.
    let old_objs = sqlx::query(
        "SELECT pid, title, owner FROM plan_objectives WHERE plan_pid = $1 ORDER BY id",
    )
    .bind(base.pid)
    .fetch_all(&mut *tx)
    .await?;
    let mut obj_map: BTreeMap<Uuid, Uuid> = BTreeMap::new();
    for row in old_objs {
        let old_pid: Uuid = row.try_get("pid")?;
        let new_pid = Uuid::new_v4();
        let title: String = row.try_get("title")?;
        let owner: Option<String> = row.try_get("owner")?;
        sqlx::query(
            "INSERT INTO plan_objectives (pid, plan_pid, title, owner) VALUES ($1, $2, $3, $4)",
        )
        .bind(new_pid)
        .bind(new_plan_pid)
        .bind(title)
        .bind(owner)
        .execute(&mut *tx)
        .await?;
        obj_map.insert(old_pid, new_pid);
    }

    // Copy demand lines and their objective links.
    let mut line_map: BTreeMap<Uuid, Uuid> = BTreeMap::new();
    for line in &old_lines {
        let new_line_pid = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO plan_demand_lines
                (pid, plan_pid, department, role_profile_pid, target_on, target_headcount,
                 note, programme_ref, target_fte_percent, basis, expected_ends_on)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(new_line_pid)
        .bind(new_plan_pid)
        .bind(&line.department)
        .bind(line.role_profile_pid)
        .bind(line.target_on)
        .bind(line.target_headcount)
        .bind(&line.note)
        .bind(&line.programme_ref)
        .bind(line.target_fte_percent)
        .bind(&line.basis)
        .bind(line.expected_ends_on)
        .execute(&mut *tx)
        .await?;
        line_map.insert(line.pid, new_line_pid);
    }
    let old_line_pids: Vec<Uuid> = old_lines.iter().map(|l| l.pid).collect();
    if !old_line_pids.is_empty() {
        let obj_links = sqlx::query(
            "SELECT line_pid, objective_pid FROM demand_line_objectives WHERE line_pid = ANY($1) ORDER BY id",
        )
        .bind(&old_line_pids)
        .fetch_all(&mut *tx)
        .await?;
        for link in obj_links {
            let old_l: Uuid = link.try_get("line_pid")?;
            let old_o: Uuid = link.try_get("objective_pid")?;
            if let (Some(&new_l), Some(&new_o)) = (line_map.get(&old_l), obj_map.get(&old_o)) {
                sqlx::query(
                    "INSERT INTO demand_line_objectives (pid, line_pid, objective_pid) VALUES ($1, $2, $3)",
                )
                .bind(Uuid::new_v4())
                .bind(new_l)
                .bind(new_o)
                .execute(&mut *tx)
                .await?;
            }
        }
    }

    // The target organization goes with the scenario (WPM-R261).
    sqlx::query(
        "INSERT INTO plan_org_nodes (pid, plan_pid, node_key, parent_key, department, title, headcount)
         SELECT gen_random_uuid(), $2, node_key, parent_key, department, title, headcount
           FROM plan_org_nodes WHERE plan_pid = $1 ORDER BY id",
    )
    .bind(base.pid)
    .bind(new_plan_pid)
    .execute(&mut *tx)
    .await?;

    // Create initial draft version recording parent lineage.
    let parent_ver_i32 = child_version
        .parent_version_number
        .map(i32::try_from)
        .transpose()
        .map_err(|_| super::super::internal("parent_version_number overflow"))?;
    let version_num_i32 = i32::try_from(child_version.version_number)
        .map_err(|_| super::super::internal("version_number overflow"))?;
    sqlx::query(
        "INSERT INTO plan_versions
            (pid, plan_pid, organization_ref, parent_plan_pid, parent_version_number,
             version_number, state, levers)
         VALUES ($1, $2, $3, $4, $5, $6, 'draft', $7)",
    )
    .bind(version_pid)
    .bind(new_plan_pid)
    .bind(&base.organization_ref)
    .bind(child_version.parent_plan_pid)
    .bind(parent_ver_i32)
    .bind(version_num_i32)
    .bind(serde_json::to_value(&parent_levers)?)
    .execute(&mut *tx)
    .await?;

    crate::db::audit(
        &mut tx,
        "workforce_plan",
        new_plan_pid,
        "scenario_copied",
        caller.actor(),
        Some(json!({
            "parent_plan_pid": base.pid.to_string(),
            "parent_version_number": child_version.parent_version_number,
        })),
    )
    .await?;
    tx.commit().await?;

    format::json(json!({
        "pid": new_plan_pid.to_string(),
        "name": name,
        "parent_plan_pid": base.pid.to_string(),
        "parent_version_number": child_version.parent_version_number,
        "version_pid": version_pid.to_string(),
        "version_number": child_version.version_number,
        "state": "draft",
    }))
}

/// `GET /api/workforce-plans/{pid}/versions` — list all versions of a plan in version order.
#[debug_handler]
pub(super) async fn list_versions(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let plan = scoped_plan(&ctx, &caller, &pid).await?;
    let versions = versions_of_plan(&ctx, plan.pid).await?;
    let salaries = reads_salaries(&caller)?;
    format::json(
        versions
            .iter()
            .map(|v| v.to_json(salaries))
            .collect::<Vec<_>>(),
    )
}

/// `PUT /api/workforce-plans/{pid}/levers` — save levers on the plan's current draft version
/// (opens a new draft version `N + 1` if all prior versions are published; never edits a published version).
#[debug_handler]
pub(super) async fn set_levers(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(levers): Json<LeverSet>,
) -> Result<Response> {
    let plan = scoped_plan(&ctx, &caller, &pid).await?;
    ensure_editable(&plan)?;
    ensure_org_writable(&ctx, &caller, &plan.organization_ref).await?;

    let problems = lever_rules::validate_levers(&levers);
    ensure_valid(&problems)?;
    check_currency(&plan, &levers)?;

    let mut tx = crate::db::pool(&ctx).begin().await?;
    lock_plan(&mut tx, &plan).await?;
    let existing = versions_in(&mut *tx, plan.pid).await?;
    let (version_pid, version_number) = if let Some(draft) = existing
        .iter()
        .rev()
        .find(|v| v.state == VersionState::Draft)
    {
        lever_rules::check_editable(&draft.as_rule()).map_err(unprocessable)?;
        let saved = sqlx::query(
            "UPDATE plan_versions SET levers = $2, updated_at = CURRENT_TIMESTAMP
              WHERE pid = $1 AND state = 'draft'",
        )
        .bind(draft.pid)
        .bind(serde_json::to_value(&levers)?)
        .execute(&mut *tx)
        .await?;
        if saved.rows_affected() != 1 {
            return Err(changed_since());
        }
        (draft.pid, draft.version_number)
    } else {
        let next_num = existing
            .last()
            .map_or(1_u32, |v| v.version_number)
            .checked_add(u32::from(!existing.is_empty()))
            .ok_or_else(|| super::super::internal("version_number overflow"))?;
        let next_i32 = i32::try_from(next_num)
            .map_err(|_| super::super::internal("version_number overflow"))?;
        let parent_plan = existing.first().and_then(|v| v.parent_plan_pid);
        let parent_ver = existing
            .first()
            .and_then(|v| v.parent_version_number)
            .map(i32::try_from)
            .transpose()
            .map_err(|_| super::super::internal("parent_version_number overflow"))?;
        let new_pid = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO plan_versions
                (pid, plan_pid, organization_ref, parent_plan_pid, parent_version_number,
                 version_number, state, levers)
             VALUES ($1, $2, $3, $4, $5, $6, 'draft', $7)",
        )
        .bind(new_pid)
        .bind(plan.pid)
        .bind(&plan.organization_ref)
        .bind(parent_plan)
        .bind(parent_ver)
        .bind(next_i32)
        .bind(serde_json::to_value(&levers)?)
        .execute(&mut *tx)
        .await?;
        (new_pid, next_num)
    };

    crate::db::audit(
        &mut tx,
        "plan_version",
        version_pid,
        "levers_set",
        caller.actor(),
        Some(json!({ "version_number": version_number })),
    )
    .await?;
    tx.commit().await?;

    let preview = build_version_snapshot(&ctx, &caller, &plan, &levers).await?;
    format::json(json!({
        "pid": version_pid.to_string(),
        "plan_pid": plan.pid.to_string(),
        "version_number": version_number,
        "state": "draft",
        "levers": levers,
        "forecast_preview": shown(&preview, reads_salaries(&caller)?),
    }))
}

/// `POST /api/workforce-plans/{pid}/versions/publish` — publish the current draft as an
/// immutable numbered version recording who, when, levers, and its forecast snapshot (`WPM-D212`).
#[expect(
    clippy::too_many_lines,
    reason = "Publishes draft or creates and publishes v1 with forecast snapshot and audit in one transaction"
)]
#[debug_handler]
pub(super) async fn publish_version(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let plan = scoped_plan(&ctx, &caller, &pid).await?;
    ensure_editable(&plan)?;
    ensure_org_writable(&ctx, &caller, &plan.organization_ref).await?;

    let actor = caller.actor().unwrap_or("system").to_string();
    let today = crate::dates::today();
    let now = Timestamp::now();
    let existing = versions_of_plan(&ctx, plan.pid).await?;

    let (draft_pid, draft_rule, levers, is_new) = if let Some(draft) = existing
        .iter()
        .rev()
        .find(|v| v.state == VersionState::Draft)
    {
        (draft.pid, draft.as_rule(), draft.levers.clone(), false)
    } else {
        let next_num = existing
            .last()
            .map_or(1_u32, |v| v.version_number)
            .checked_add(u32::from(!existing.is_empty()))
            .ok_or_else(|| super::super::internal("version_number overflow"))?;
        let carried_levers = existing
            .last()
            .map_or_else(LeverSet::default, |v| v.levers.clone());
        let rule = ScenarioVersion {
            plan_pid: plan.pid,
            parent_plan_pid: existing.first().and_then(|v| v.parent_plan_pid),
            parent_version_number: existing.first().and_then(|v| v.parent_version_number),
            version_number: next_num,
            state: VersionState::Draft,
            published_by: None,
            published_on: None,
        };
        (Uuid::new_v4(), rule, carried_levers, true)
    };

    let published = match lever_rules::publish_version(&draft_rule, &levers, &actor, today) {
        Ok(v) => v,
        Err(problems) => {
            ensure_valid(&problems)?;
            return Err(unprocessable("cannot publish version"));
        }
    };
    let snapshot = build_version_snapshot(&ctx, &caller, &plan, &levers).await?;

    let mut tx = crate::db::pool(&ctx).begin().await?;
    lock_plan(&mut tx, &plan).await?;
    // The snapshot was worked out from what was read above: publish only if that still stands.
    let read = |versions: &[VersionRow]| {
        versions
            .iter()
            .map(|v| (v.pid, v.state, v.levers.clone()))
            .collect::<Vec<_>>()
    };
    if read(&versions_in(&mut *tx, plan.pid).await?) != read(&existing) {
        return Err(changed_since());
    }
    if is_new {
        let version_i32 = i32::try_from(published.version_number)
            .map_err(|_| super::super::internal("version_number overflow"))?;
        let parent_ver_i32 = published
            .parent_version_number
            .map(i32::try_from)
            .transpose()
            .map_err(|_| super::super::internal("parent_version_number overflow"))?;
        sqlx::query(
            "INSERT INTO plan_versions
                (pid, plan_pid, organization_ref, parent_plan_pid, parent_version_number,
                 version_number, state, levers, forecast_snapshot, published_by, published_on, published_at)
             VALUES ($1, $2, $3, $4, $5, $6, 'published', $7, $8, $9, $10, $11)",
        )
        .bind(draft_pid)
        .bind(plan.pid)
        .bind(&plan.organization_ref)
        .bind(published.parent_plan_pid)
        .bind(parent_ver_i32)
        .bind(version_i32)
        .bind(serde_json::to_value(&levers)?)
        .bind(&snapshot)
        .bind(&published.published_by)
        .bind(published.published_on.map(SqlDate))
        .bind(SqlTimestamp(now))
        .execute(&mut *tx)
        .await?;
    } else {
        let updated = sqlx::query(
            "UPDATE plan_versions
                SET state = 'published',
                    forecast_snapshot = $2,
                    published_by = $3,
                    published_on = $4,
                    published_at = $5,
                    updated_at = CURRENT_TIMESTAMP
              WHERE pid = $1 AND state = 'draft'",
        )
        .bind(draft_pid)
        .bind(&snapshot)
        .bind(&published.published_by)
        .bind(published.published_on.map(SqlDate))
        .bind(SqlTimestamp(now))
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() != 1 {
            return Err(changed_since());
        }
    }

    crate::db::audit(
        &mut tx,
        "plan_version",
        draft_pid,
        "published",
        caller.actor(),
        Some(json!({
            "plan_pid": plan.pid.to_string(),
            "version_number": published.version_number,
        })),
    )
    .await?;
    tx.commit().await?;

    format::json(json!({
        "pid": draft_pid.to_string(),
        "plan_pid": plan.pid.to_string(),
        "parent_plan_pid": published.parent_plan_pid.map(|u| u.to_string()),
        "parent_version_number": published.parent_version_number,
        "version_number": published.version_number,
        "state": "published",
        "levers": levers,
        "forecast_snapshot": shown(&snapshot, reads_salaries(&caller)?),
        "published_by": published.published_by,
        "published_on": published.published_on,
        "published_at": crate::dates::rfc3339_seconds(now),
    }))
}

/// Query for `GET /api/workforce-plans/versions/compare`.
#[derive(Debug, Deserialize)]
pub(super) struct CompareQuery {
    versions: Option<String>,
}

/// `GET /api/workforce-plans/versions/compare?versions=pid1,pid2[,pid3,pid4]` —
/// compare 2 to 4 published versions side by side (`WPM-R261`, `WPM-D212`).
#[expect(
    clippy::too_many_lines,
    reason = "Validates 2..=4 published versions in scope and computes baseline deltas"
)]
#[debug_handler]
pub(super) async fn compare_versions(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Query(query): axa::extract::Query<CompareQuery>,
) -> Result<Response> {
    let raw = query.versions.ok_or_else(|| {
        unprocessable("versions query parameter is required (2 to 4 comma-separated UUIDs)")
    })?;
    let mut pids = Vec::new();
    let mut seen = BTreeSet::new();
    for part in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let parsed = records::parse_pid(part)?;
        if seen.insert(parsed) {
            pids.push(parsed);
        }
    }
    if !(2_usize..=4_usize).contains(&pids.len()) {
        return Err(unprocessable(
            "comparison requires between 2 and 4 distinct published version pids",
        ));
    }

    let rows = sqlx::query(
        "SELECT v.pid, v.plan_pid, v.organization_ref, v.parent_plan_pid, v.parent_version_number,
                v.version_number, v.state, v.levers, v.forecast_snapshot, v.published_by,
                v.published_on, v.published_at, p.name AS plan_name
           FROM plan_versions v
           JOIN workforce_plans p ON p.pid = v.plan_pid AND p.deleted_at IS NULL
          WHERE v.pid = ANY($1)",
    )
    .bind(&pids)
    .fetch_all(crate::db::pool(&ctx))
    .await?;

    let mut by_pid: BTreeMap<Uuid, (VersionRow, String)> = BTreeMap::new();
    for row in &rows {
        let v = row_from_pg(row)?;
        let plan_name: String = row.try_get("plan_name")?;
        ensure_org_in_scope(&ctx, &caller, &v.organization_ref).await?;
        if v.state != VersionState::Published {
            return Err(unprocessable(
                "only published scenario versions can be compared; publish drafts first",
            ));
        }
        by_pid.insert(v.pid, (v, plan_name));
    }
    if by_pid.len() != pids.len() {
        return Err(super::Error::NotFound);
    }

    // Preserve caller's requested order and compute deltas against the first version (baseline).
    let mut ordered = Vec::with_capacity(pids.len());
    for pid in &pids {
        if let Some(item) = by_pid.remove(pid) {
            ordered.push(item);
        }
    }
    let salaries = reads_salaries(&caller)?;
    for (version, _) in &mut ordered {
        version.forecast_snapshot = version
            .forecast_snapshot
            .take()
            .map(|s| shown(&s, salaries));
    }
    // A figure a version does not have is unknown (null), and so is any difference from it.
    let figure = |v: &VersionRow, key: &str| {
        v.forecast_snapshot
            .as_ref()
            .and_then(|s| s.get(key))
            .and_then(serde_json::Value::as_i64)
    };
    let list = |v: &VersionRow, key: &str| {
        v.forecast_snapshot
            .as_ref()
            .and_then(|s| s.get(key))
            .cloned()
            .unwrap_or_else(|| json!([]))
    };
    let baseline_hc = ordered
        .first()
        .and_then(|(v, _)| figure(v, "total_target_headcount"));
    let baseline_unmet = ordered
        .first()
        .and_then(|(v, _)| figure(v, "total_unmet_centi"));

    let compared: Vec<serde_json::Value> = ordered
        .iter()
        .map(|(v, plan_name)| {
            let hc = figure(v, "total_target_headcount");
            let unmet = figure(v, "total_unmet_centi");
            let hc_delta = hc.zip(baseline_hc).and_then(|(a, b)| a.checked_sub(b));
            let unmet_delta = unmet
                .zip(baseline_unmet)
                .and_then(|(a, b)| a.checked_sub(b));
            json!({
                "pid": v.pid.to_string(),
                "plan_pid": v.plan_pid.to_string(),
                "plan_name": plan_name,
                "version_number": v.version_number,
                "parent_plan_pid": v.parent_plan_pid.map(|u| u.to_string()),
                "parent_version_number": v.parent_version_number,
                "published_by": v.published_by,
                "published_on": v.published_on,
                "levers": v.levers,
                "levers_applied": list(v, "levers_applied"),
                "levers_not_applied": list(v, "levers_not_applied"),
                "total_target_headcount": hc,
                "headcount_delta_vs_first": hc_delta,
                "total_unmet_centi": unmet,
                "unmet_centi_delta_vs_first": unmet_delta,
                "forecast_snapshot": v.forecast_snapshot,
            })
        })
        .collect();

    format::json(json!({
        "count": compared.len(),
        "versions": compared,
    }))
}

/// `POST /api/workforce-plans/{pid}/adopt` — adopt a `draft` scenario as the organization's
/// active plan, archiving any previously active plan (keeping its versions intact; `WPM-R261`).
#[debug_handler]
pub(super) async fn adopt_scenario(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let plan = scoped_plan(&ctx, &caller, &pid).await?;
    ensure_org_writable(&ctx, &caller, &plan.organization_ref).await?;
    if plan.status != "draft" {
        return Err(unprocessable(
            "only a draft scenario plan can be adopted as the active plan",
        ));
    }

    let mut tx = crate::db::pool(&ctx).begin().await?;
    let org_plans = sqlx::query(
        "SELECT id, pid, status FROM workforce_plans
          WHERE organization_ref = $1 AND deleted_at IS NULL
          ORDER BY id FOR UPDATE",
    )
    .bind(&plan.organization_ref)
    .fetch_all(&mut *tx)
    .await?;

    // Read again under the lock: the plan may have been archived or activated since.
    let mut still_draft = false;
    for row in &org_plans {
        if row.try_get::<Uuid, _>("pid")? == plan.pid {
            still_draft = row.try_get::<String, _>("status")? == "draft";
        }
    }
    if !still_draft {
        return Err(changed_since());
    }

    let mut archived_pids: Vec<Uuid> = Vec::new();
    for row in org_plans {
        let plan_row_id: i32 = row.try_get("id")?;
        let existing_pid: Uuid = row.try_get("pid")?;
        let status: String = row.try_get("status")?;
        if status == "active" && existing_pid != plan.pid {
            sqlx::query("UPDATE workforce_plans SET status = 'archived' WHERE id = $1")
                .bind(plan_row_id)
                .execute(&mut *tx)
                .await?;
            crate::db::audit(
                &mut tx,
                "workforce_plan",
                existing_pid,
                "archived_on_adopt",
                caller.actor(),
                Some(json!({ "replaced_by_plan_pid": plan.pid.to_string() })),
            )
            .await?;
            archived_pids.push(existing_pid);
        }
    }

    sqlx::query("UPDATE workforce_plans SET status = 'active' WHERE id = $1")
        .bind(plan.id)
        .execute(&mut *tx)
        .await?;
    crate::db::audit(
        &mut tx,
        "workforce_plan",
        plan.pid,
        "adopted",
        caller.actor(),
        Some(json!({
            "archived_plan_pids": archived_pids.iter().map(ToString::to_string).collect::<Vec<_>>(),
        })),
    )
    .await?;
    tx.commit().await?;

    format::json(json!({
        "pid": plan.pid.to_string(),
        "status": "active",
        "archived_plan_pids": archived_pids.iter().map(ToString::to_string).collect::<Vec<_>>(),
    }))
}

fn extract_forecast_points(snapshot: Option<&serde_json::Value>) -> Vec<ForecastPoint> {
    let Some(depts) = snapshot
        .and_then(|s| s.get("departments"))
        .and_then(serde_json::Value::as_array)
    else {
        return Vec::new();
    };
    let mut points = Vec::new();
    for dept in depts {
        let Some(unit) = dept.get("department").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let Some(target_on) = dept
            .get("target_on")
            .and_then(serde_json::Value::as_str)
            .and_then(|s| s.parse::<Date>().ok())
        else {
            continue;
        };
        let Some(forecast_headcount) = dept
            .get("projected_supply")
            .and_then(serde_json::Value::as_i64)
        else {
            continue;
        };
        let forecast_fte_centi = dept
            .get("projected_supply_fte_centi")
            .and_then(serde_json::Value::as_i64);
        points.push(ForecastPoint {
            unit: unit.to_string(),
            target_on,
            forecast_headcount: Some(forecast_headcount),
            forecast_fte_centi,
        });
    }
    points
}

/// `GET /api/workforce-plans/versions/{pid}/accuracy` — compare a published scenario
/// version's preserved forecast against later `headcount_snapshots` per unit (`WPM-R265`,
/// `WPM-D27`), returning per-unit MAE and months compared or `insufficient_history`.
#[debug_handler]
pub(super) async fn version_accuracy(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let version_pid = Uuid::parse_str(&pid).map_err(|_| axa::Error::NotFound)?;
    let maybe_row = sqlx::query(
        "SELECT v.pid, v.plan_pid, v.organization_ref, v.parent_plan_pid,
                v.parent_version_number, v.version_number, v.state, v.levers,
                v.forecast_snapshot, v.published_by, v.published_on, v.published_at,
                p.name AS plan_name
           FROM plan_versions v
           JOIN workforce_plans p ON p.pid = v.plan_pid
          WHERE v.pid = $1 AND p.deleted_at IS NULL",
    )
    .bind(version_pid)
    .fetch_optional(crate::db::pool(&ctx))
    .await?;

    let row = maybe_row.ok_or(axa::Error::NotFound)?;
    let plan_name: String = row.try_get("plan_name")?;
    let version = row_from_pg(&row)?;
    ensure_org_in_scope(&ctx, &caller, &version.organization_ref).await?;

    if version.state != VersionState::Published {
        return Err(unprocessable(
            "only published scenario versions have a preserved forecast for accuracy comparison",
        ));
    }

    let forecasts = extract_forecast_points(version.forecast_snapshot.as_ref());
    let snap_rows = sqlx::query(
        "SELECT department, as_of, headcount, fte_percent_total
           FROM headcount_snapshots
          WHERE organization_ref = $1
          ORDER BY as_of ASC",
    )
    .bind(&version.organization_ref)
    .fetch_all(crate::db::pool(&ctx))
    .await?;

    let mut actuals = Vec::with_capacity(snap_rows.len());
    for sr in snap_rows {
        let unit: String = sr.try_get("department")?;
        let as_of: SqlDate = sr.try_get("as_of")?;
        let headcount: i32 = sr.try_get("headcount")?;
        let fte_centi: i64 = sr.try_get("fte_percent_total")?;
        actuals.push(ActualSnapshot {
            unit,
            as_of: as_of.get(),
            actual_headcount: i64::from(headcount),
            actual_fte_centi: fte_centi,
        });
    }

    let published_on = version
        .published_on
        .ok_or_else(|| super::super::internal("a published version has no date"))?;
    let score = |forecasts: &[ForecastPoint]| {
        evaluate_accuracy(forecasts, &actuals, DEFAULT_MIN_MONTHS, published_on)
            .ok_or_else(|| super::super::internal("forecast accuracy calculation overflowed"))
    };
    let report = score(&forecasts)?;
    // A version published before the supply after levers was kept has nothing to score there.
    let salaries = reads_salaries(&caller)?;
    let after_levers = version
        .forecast_snapshot
        .as_ref()
        .map(|s| shown(s, salaries))
        .and_then(|s| s.pointer("/lever_forecast/unit_supply").cloned());
    let with_levers = match after_levers {
        Some(kept) => {
            let supply: Vec<UnitSupply> = serde_json::from_value(kept)
                .map_err(|_| super::super::internal("a version's unit supply cannot be read"))?;
            let report = score(&lever_points(&supply)?)?;
            json!({
                "measures": "supply_after_levers",
                "measured_units": report.measured_units,
                "insufficient_history_units": report.insufficient_history_units,
                "units": report.units,
            })
        }
        None => serde_json::Value::Null,
    };

    format::json(json!({
        "version_pid": version.pid.to_string(),
        "plan_pid": version.plan_pid.to_string(),
        "plan_name": plan_name,
        "version_number": version.version_number,
        "published_on": version.published_on,
        // The preserved supply before any lever: two versions of one day score alike.
        "measures": "baseline_without_levers",
        "min_months_required": report.min_months_required,
        "measured_units": report.measured_units,
        "insufficient_history_units": report.insufficient_history_units,
        "units": report.units,
        "with_levers": with_levers,
    }))
}

/// The supply a version's levers leave, as forecast points: in the measure the unit and date were worked out in, and the
/// other unknown. Headcount is in hundredths there, rounded to whole people.
fn lever_points(supply: &[UnitSupply]) -> Result<Vec<ForecastPoint>> {
    supply
        .iter()
        .map(|row| {
            let heads = row
                .after_levers_centi
                .checked_add(50_i64)
                .and_then(|n| n.checked_div(100_i64))
                .ok_or_else(|| super::super::internal("forecast headcount overflowed"))?;
            Ok(ForecastPoint {
                unit: row.unit.clone(),
                target_on: row.supply_on,
                forecast_headcount: (!row.in_fte).then_some(heads),
                forecast_fte_centi: row.in_fte.then_some(row.after_levers_centi),
            })
        })
        .collect()
}
