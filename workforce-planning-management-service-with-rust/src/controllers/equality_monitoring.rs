//! **Equality and diversity monitoring** (WPM-R125, WPM-D74): voluntary, self-declared protected
//! characteristics, held to monitor the equality of a workforce. Pure rules in
//! [`crate::rules::equality_monitoring`].
//!
//! This is the one deliberate exception to "WPM holds no demographics", and it is bounded:
//!
//! - **Off** until a deployer records the lawful basis they rely on
//!   (`WORKFORCE_PLANNING_MANAGEMENT_EQUALITY_MONITORING_BASIS`) and defines the categories (`WORKFORCE_PLANNING_MANAGEMENT_EQUALITY_CATEGORIES`).
//!   WPM ships no classification. Until then every route answers that monitoring is off.
//! - **The worker only** reads or changes their own declarations (`/api/me/equality-monitoring`).
//!   No manager, no HR, no payroll and no administrator can read an individual's.
//! - The **only output** is an aggregate with small groups withheld
//!   (`/api/equality-monitoring/summary`, privileged callers), and a completeness figure that names no
//!   value. No audit entry carries a value.
//! - **Never an input to any score, ranking or decision about a person**: a test fails if any other
//!   code names the table.

use axa::prelude::*;
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;

use super::unprocessable;
use crate::auth::MaybeAuthUser;
use crate::db::{self, pool};
use crate::models::_entities::workers;
use crate::models::memberships;
use crate::rules::equality_monitoring::{self as rules, Config, Gate};
use crate::sql_time::SqlDate;

/// The gate, read from the environment each time so a change of setting needs no restart of a
/// test, and a misconfiguration is reported rather than silently ignored.
///
/// # Errors
///
/// A basis recorded with unusable categories or floor.
pub fn gate_from_env() -> std::result::Result<Gate, String> {
    let read = |name: &str| crate::compat::env_var(name);
    rules::gate(
        read("WORKFORCE_PLANNING_MANAGEMENT_EQUALITY_MONITORING_BASIS").as_deref(),
        read("WORKFORCE_PLANNING_MANAGEMENT_EQUALITY_CATEGORIES").as_deref(),
        read("WORKFORCE_PLANNING_MANAGEMENT_EQUALITY_FLOOR").as_deref(),
    )
}

/// The gate for a request: the settings if monitoring is on, else `404`, because the feature does
/// not exist on a deployment that has not recorded a basis.
pub(crate) fn on() -> Result<(String, Config, usize)> {
    match gate_from_env() {
        Ok(Gate::On {
            basis,
            config,
            floor,
        }) => Ok((basis, config, floor)),
        Ok(Gate::Off) => Err(Error::NotFound),
        Err(message) => Err(super::internal(&message)),
    }
}

async fn own_declarations(
    ctx: &AppContext,
    worker: &workers::Model,
) -> Result<BTreeMap<String, String>> {
    let rows = sqlx::query!(
        "SELECT category, value FROM equality_declarations WHERE worker_pid = $1",
        worker.pid,
    )
    .fetch_all(pool(ctx))
    .await?;
    Ok(rows.into_iter().map(|d| (d.category, d.value)).collect())
}

/// What the worker sees. When monitoring is off they are told so and nothing else.
pub(crate) async fn view_for(ctx: &AppContext, worker: &workers::Model) -> Result<Response> {
    match gate_from_env() {
        Ok(Gate::Off) => format::json(json!({ "enabled": false })),
        Ok(Gate::On {
            basis,
            config,
            floor,
        }) => format::json(json!({
            "enabled": true,
            "lawful_basis": basis,
            "categories": config.offered(),
            "declarations": own_declarations(ctx, worker).await?,
            "small_group_floor": floor,
            "notice": "This is voluntary. Only you can see your answers. They are used only to count, by group, \
                       and a group smaller than the floor is never shown. They are never used to make a \
                       decision about you. You can change an answer or take them all back at any time.",
        })),
        Err(message) => Err(super::internal(&message)),
    }
}

/// `PUT /api/me/equality-monitoring` body.
#[derive(Debug, Deserialize)]
pub(crate) struct DeclarePayload {
    /// Category to value. Only the categories given are changed.
    declarations: BTreeMap<String, String>,
}

/// Record or change the worker's own declarations. Shared with `/api/me/equality-monitoring`.
pub(crate) async fn declare_for(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    worker: &workers::Model,
    payload: DeclarePayload,
) -> Result<Response> {
    let (_, config, _) = on()?;
    if payload.declarations.is_empty() {
        return Err(unprocessable("give at least one category to declare"));
    }
    for (category, value) in &payload.declarations {
        config
            .validate(category, value)
            .map_err(|e| unprocessable(&e))?;
    }
    let mut tx = pool(ctx).begin().await?;
    for (category, value) in &payload.declarations {
        sqlx::query!(
            "INSERT INTO equality_declarations (worker_pid, category, value) VALUES ($1, $2, $3)
             ON CONFLICT (worker_pid, category) DO UPDATE SET value = EXCLUDED.value",
            worker.pid,
            category,
            value,
        )
        .execute(&mut *tx)
        .await?;
    }
    // The audit entry says that declarations changed, never which categories or what values.
    db::audit(
        &mut tx,
        "worker",
        worker.pid,
        "equality_monitoring_declared",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    view_for(ctx, worker).await
}

/// Withdraw one category, or all of them (`category` of `None`). Shared with `/api/me`.
pub(crate) async fn withdraw_for(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    worker: &workers::Model,
    category: Option<&str>,
) -> Result<Response> {
    on()?;
    let mut tx = pool(ctx).begin().await?;
    let removed = sqlx::query!(
        "DELETE FROM equality_declarations
         WHERE worker_pid = $1 AND ($2::text IS NULL OR category = $2)",
        worker.pid,
        category,
    )
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if removed == 0 {
        return Err(Error::NotFound);
    }
    db::audit(
        &mut tx,
        "worker",
        worker.pid,
        "equality_monitoring_withdrawn",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    view_for(ctx, worker).await
}

/// Query for the summary.
#[derive(Debug, Deserialize)]
struct SummaryQuery {
    category: String,
}

/// `GET /api/equality-monitoring/summary?category=` — one category across the organizations the
/// caller belongs to: completeness (no value named), the organization's counts with small cells
/// withheld (and as many more as it takes for them not to follow from the number who answered),
/// and a department breakdown only when every department and every cell reaches the floor. Privileged callers only. The read is audited.
#[debug_handler]
async fn summary(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Query(query): axa::extract::Query<SummaryQuery>,
) -> Result<Response> {
    use crate::absent::AbsentIsEmpty as _;
    let (_, config, floor) = on()?;
    if !config.has_category(&query.category) {
        return Err(unprocessable(
            "that category is not monitored on this deployment",
        ));
    }
    let scope = memberships::scope_organization_refs(&ctx, caller.claims()).await?;
    let today = crate::dates::today();
    let staff: Vec<_> = sqlx::query!(
        "SELECT pid, organization_ref, department, hired_on, terminated_on
         FROM workers WHERE deleted_at IS NULL ORDER BY id",
    )
    .fetch_all(pool(&ctx))
    .await?
    .into_iter()
    .filter(|w| {
        crate::rules::metrics::is_employed_on(
            today,
            w.hired_on.get(),
            w.terminated_on.map(SqlDate::get),
        )
    })
    .filter(|w| {
        scope
            .as_ref()
            .is_none_or(|refs| refs.iter().any(|r| r == &w.organization_ref))
    })
    .collect();
    let mut headcount: BTreeMap<String, usize> = BTreeMap::new();
    let mut department_of: BTreeMap<uuid::Uuid, String> = BTreeMap::new();
    for w in &staff {
        crate::controllers::tally::bump(headcount.entry(w.department.clone()).or_insert(0));
        department_of.insert(w.pid, w.department.clone());
    }
    let answers = sqlx::query!(
        "SELECT worker_pid, value FROM equality_declarations WHERE category = $1",
        query.category,
    )
    .fetch_all(pool(&ctx))
    .await?;
    let rows: Vec<(String, String)> = answers
        .into_iter()
        .filter_map(|a| Some((department_of.get(&a.worker_pid)?.clone(), a.value)))
        .collect();
    let offered = config.offered().remove(&query.category).or_empty();
    let result = rules::summarise(&rows, &headcount, &offered, floor)
        .ok_or_else(|| crate::controllers::internal("the headcounts could not be added up"))?;
    db::audit(
        &mut *pool(&ctx).acquire().await?,
        "equality_monitoring",
        uuid::Uuid::nil(),
        "equality_monitoring_summary_read",
        caller.actor(),
        None,
    )
    .await?;
    format::json(json!({
        "category": query.category,
        "small_group_floor": floor,
        "headcount": result.headcount,
        "responded": result.responded,
        "completeness_percent": result.completeness_percent,
        "organization": result.organization,
        "by_department": result.by_department,
        "derivation": "Counts of people who answered, by value. A count under the floor is withheld, and so are \
                       as many more as it takes for it not to follow from the number who answered; nothing shows \
                       until the answers reach the floor, and the breakdown by department shows only when every \
                       department and every value in it reaches it, so a withheld figure cannot be worked out from \
                       the others. Completeness is the share of people employed who answered, and names no value.",
    }))
}

#[derive(Debug, Deserialize)]
struct AdverseImpactPayload {
    score_id: String,
    organization_ref: String,
    min_group: Option<usize>,
    declared_groups: Option<Vec<String>>,
    observations: Vec<crate::rules::adverse_impact::Observation>,
}

/// `POST /api/equality-impact/adverse-impact` — stateless adverse-impact check over a deployer-supplied
/// grouping for a registered score (WPM-R100, WPM-T168). HR / privileged only; stores **nothing**;
/// audited with the score id, organization, and total observation count — never with group labels or rates.
#[debug_handler]
async fn adverse_impact(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Json(payload): axa::extract::Json<AdverseImpactPayload>,
) -> Result<Response> {
    use crate::absent::AbsentIsEmpty as _;
    super::ensure_valid(&super::pay_transparency::organization_problems(
        &payload.organization_ref,
    ))?;
    super::ensure_org_in_scope(&ctx, &caller, &payload.organization_ref).await?;
    if !super::policies::privileged(&ctx, &caller, &payload.organization_ref).await? {
        return Err(super::forbidden("adverse-impact checks are HR-only"));
    }
    let Some(registered) = crate::rules::scoring::REGISTER
        .iter()
        .find(|e| e.id == payload.score_id.trim())
    else {
        return Err(unprocessable(
            "score_id must name a registered score (see scoring register)",
        ));
    };
    let min_group = payload
        .min_group
        .unwrap_or(crate::rules::adverse_impact::DEFAULT_MIN_GROUP);
    let declared = payload.declared_groups.or_empty();
    let report = crate::rules::adverse_impact::evaluate_adverse_impact(
        &payload.observations,
        &declared,
        min_group,
    )
    .map_err(|problems| unprocessable(&problems.join("; ")))?;

    let mut tx = pool(&ctx).begin().await?;
    // Audited without the grouping, group labels, or outcomes (WPM-R100).
    db::audit(
        &mut tx,
        "adverse_impact",
        uuid::Uuid::nil(),
        "adverse_impact_checked",
        caller.actor(),
        Some(json!({
            "score_id": registered.id,
            "organization": payload.organization_ref,
            "observation_count": report.total_observations,
        })),
    )
    .await?;
    tx.commit().await?;

    format::json(json!({
        "score_id": registered.id,
        "score_name": registered.name,
        "stored": false,
        "report": report,
    }))
}

/// The routes. The worker's own are in [`super::me`].
pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/equality-monitoring/summary", get(summary))
        .add("/equality-impact/adverse-impact", post(adverse_impact))
}
