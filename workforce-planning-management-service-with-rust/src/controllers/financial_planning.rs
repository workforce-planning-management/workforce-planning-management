//! **Workforce cost to and from financial planning** (`WPM-R264`, `WPM-T571`).
//!
//! - `POST /api/financial-planning/budget-envelopes/import` — import dated, sourced
//!   monthly budget envelopes per cost centre and currency. Refuses any unknown or
//!   closed cost centre line by line (`422` with `line_errors`), never partially
//!   importing or guessing. Audited with counts only.
//! - `GET /api/financial-planning/budget-envelopes` — list recorded budget envelopes
//!   for an organization (optional `cost_centre`, `from`, `to` filters).
//! - `GET /api/financial-planning/cost-export` — export monthly/annual workforce cost
//!   by cost centre, financial code (`WPM-R164`), month, and optional published scenario
//!   version as JSON or CSV. Restricted to callers who may read unmasked salaries (`403`
//!   otherwise), masked under the small-group floor (`MIN_EXPORT_GROUP = 10`), and
//!   audited on every export (metadata and counts only, never salary figures).
//!
//! No ledger posting: WPM states figures and a finance system owns the books (`WPM-R164`).

use std::collections::BTreeMap;

use axa::extract::Json;
use axa::prelude::*;
use jiff::civil::Date;
use serde::Deserialize;
use serde_json::json;
use sqlx::Row as _;
use uuid::Uuid;

use super::pay_transparency::organization_problems;
use super::{
    ensure_org_in_scope, ensure_org_writable, ensure_valid, ensure_within_ceiling, forbidden,
    internal, record_rejection, unprocessable,
};
use crate::auth::{self, MaybeAuthUser};
use crate::db::{self, pool};
use crate::rules::capacity::shift_month;
use crate::rules::coding::{self, CostCentre, Segment, Source, Values};
use crate::rules::cost::valid_currency;
use crate::rules::financial_planning::{
    self as fp_rules, BudgetEnvelopeLine, CostExportCellInput, MAX_EXPORT_MONTHS, MIN_EXPORT_GROUP,
};
use crate::sql_time::SqlDate;

#[derive(Debug, Deserialize)]
struct ImportBudgetPayload {
    organization_ref: String,
    lines: Vec<BudgetEnvelopeLine>,
}

#[derive(Debug, Deserialize)]
struct BudgetQuery {
    organization: String,
    #[serde(default)]
    cost_centre: Option<String>,
    #[serde(default)]
    from: Option<Date>,
    #[serde(default)]
    to: Option<Date>,
}

#[derive(Debug, Deserialize)]
struct CostExportQuery {
    organization: String,
    #[serde(default)]
    from: Option<Date>,
    #[serde(default)]
    months: Option<u32>,
    #[serde(default)]
    scenario_version_pid: Option<String>,
    #[serde(default)]
    currency: Option<String>,
    #[serde(default)]
    format: Option<String>,
}

async fn load_cost_centre_register(ctx: &AppContext, org: &str) -> Result<Vec<CostCentre>> {
    let rows = sqlx::query(
        "SELECT code, parent_code, valid_from, valid_to
           FROM cost_centres
          WHERE organization_ref = $1
          ORDER BY code",
    )
    .bind(org)
    .fetch_all(pool(ctx))
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let code: String = row.try_get("code")?;
        let parent: Option<String> = row.try_get("parent_code")?;
        let valid_from: SqlDate = row.try_get("valid_from")?;
        let valid_to: Option<SqlDate> = row.try_get("valid_to")?;
        out.push(CostCentre {
            code,
            parent,
            valid_from: valid_from.get(),
            valid_to: valid_to.map(SqlDate::get),
        });
    }
    Ok(out)
}

/// `POST /api/financial-planning/budget-envelopes/import` — import monthly budget envelopes
/// per cost centre, refusing unknown or closed cost centres line by line (`WPM-R264`).
#[debug_handler]
async fn import_budget_envelopes(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<ImportBudgetPayload>,
) -> Result<Response> {
    ensure_valid(&organization_problems(&payload.organization_ref))?;
    ensure_org_in_scope(&ctx, &caller, &payload.organization_ref).await?;
    ensure_org_writable(&ctx, &caller, &payload.organization_ref).await?;

    let register = load_cost_centre_register(&ctx, &payload.organization_ref).await?;
    let valid_lines = match fp_rules::validate_budget_import(&payload.lines, &register) {
        Ok(lines) => lines,
        Err(line_errors) => {
            let body = serde_json::to_string(&json!({
                "error": "budget envelope import refused",
                "line_errors": line_errors,
            }))?;
            return axum::response::Response::builder()
                .status(axum::http::StatusCode::UNPROCESSABLE_ENTITY)
                .header("content-type", "application/json")
                .body(axum::body::Body::from(body))
                .map_err(|e| internal(&e.to_string()));
        }
    };

    let batch_pid = Uuid::new_v4();
    let actor = caller.actor().map(ToString::to_string);
    let mut tx = pool(&ctx).begin().await?;
    for line in &valid_lines {
        sqlx::query(
            "INSERT INTO budget_envelopes
                (pid, organization_ref, cost_centre, month, amount_minor, currency, source, effective_on, recorded_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
             ON CONFLICT (organization_ref, cost_centre, month, currency)
             DO UPDATE SET
                amount_minor = EXCLUDED.amount_minor,
                source = EXCLUDED.source,
                effective_on = EXCLUDED.effective_on,
                recorded_by = EXCLUDED.recorded_by,
                updated_at = CURRENT_TIMESTAMP",
        )
        .bind(Uuid::new_v4())
        .bind(&payload.organization_ref)
        .bind(&line.cost_centre)
        .bind(SqlDate(line.month))
        .bind(line.amount_minor)
        .bind(&line.currency)
        .bind(&line.source)
        .bind(SqlDate(line.effective_on))
        .bind(&actor)
        .execute(&mut *tx)
        .await?;
    }

    db::audit(
        &mut tx,
        "budget_envelope_import",
        batch_pid,
        "imported",
        caller.actor(),
        Some(json!({
            "organization_ref": payload.organization_ref,
            "line_count": valid_lines.len(),
        })),
    )
    .await?;
    tx.commit().await?;

    format::json(json!({
        "batch_pid": batch_pid.to_string(),
        "organization_ref": payload.organization_ref,
        "imported": valid_lines.len(),
    }))
}

/// `GET /api/financial-planning/budget-envelopes?organization=&cost_centre=&from=&to=` — list
/// recorded monthly budget envelopes for an organization (`WPM-R264`).
#[debug_handler]
async fn list_budget_envelopes(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Query(query): axa::extract::Query<BudgetQuery>,
) -> Result<Response> {
    ensure_valid(&organization_problems(&query.organization))?;
    ensure_org_in_scope(&ctx, &caller, &query.organization).await?;

    let rows = sqlx::query(
        "SELECT pid, organization_ref, cost_centre, month, amount_minor, currency, source, effective_on
           FROM budget_envelopes
          WHERE organization_ref = $1
            AND ($2::text IS NULL OR cost_centre = $2)
            AND ($3::date IS NULL OR month >= $3)
            AND ($4::date IS NULL OR month <= $4)
          ORDER BY month ASC, cost_centre ASC, currency ASC",
    )
    .bind(&query.organization)
    .bind(query.cost_centre.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(query.from.map(SqlDate))
    .bind(query.to.map(SqlDate))
    .fetch_all(pool(&ctx))
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let pid: Uuid = row.try_get("pid")?;
        let org: String = row.try_get("organization_ref")?;
        let cost_centre: String = row.try_get("cost_centre")?;
        let month: SqlDate = row.try_get("month")?;
        let amount_minor: i64 = row.try_get("amount_minor")?;
        let currency: String = row.try_get("currency")?;
        let source: String = row.try_get("source")?;
        let effective_on: SqlDate = row.try_get("effective_on")?;
        out.push(json!({
            "pid": pid.to_string(),
            "organization_ref": org,
            "cost_centre": cost_centre,
            "month": month.get(),
            "amount_minor": amount_minor,
            "currency": currency,
            "source": source,
            "effective_on": effective_on.get(),
        }));
    }

    format::json(json!({
        "organization_ref": query.organization,
        "envelopes": out,
    }))
}

struct ScenarioContext {
    version_pid: Uuid,
    plan_pid: Uuid,
    version_number: u32,
    on_cost_bp: i32,
}

async fn resolve_scenario_context(
    ctx: &AppContext,
    org: &str,
    version_pid_str: &str,
) -> Result<ScenarioContext> {
    let version_pid = Uuid::parse_str(version_pid_str)
        .map_err(|_| unprocessable("scenario_version_pid must be a valid UUID"))?;
    let maybe_row = sqlx::query(
        "SELECT v.pid, v.plan_pid, v.organization_ref, v.version_number, v.state, p.on_cost_bp
           FROM plan_versions v
           JOIN workforce_plans p ON p.pid = v.plan_pid
          WHERE v.pid = $1 AND p.deleted_at IS NULL",
    )
    .bind(version_pid)
    .fetch_optional(pool(ctx))
    .await?;

    let row = maybe_row.ok_or(axa::Error::NotFound)?;
    let row_org: String = row.try_get("organization_ref")?;
    if row_org != org {
        return Err(axa::Error::NotFound);
    }
    let state: String = row.try_get("state")?;
    if state != "published" {
        return Err(unprocessable(
            "cost export requires a published scenario version",
        ));
    }
    let plan_pid: Uuid = row.try_get("plan_pid")?;
    let ver_i32: i32 = row.try_get("version_number")?;
    let version_number =
        u32::try_from(ver_i32).map_err(|_| internal("invalid version_number"))?;
    let on_cost_bp: Option<i32> = row.try_get("on_cost_bp")?;
    Ok(ScenarioContext {
        version_pid,
        plan_pid,
        version_number,
        on_cost_bp: on_cost_bp.unwrap_or(0_i32),
    })
}

/// Assemble a financial code (`WPM-R164`) from a cost centre and optional staff group
/// using `rules::coding::assemble`. Returns `None` if uncoded — never padded or defaulted.
fn assemble_financial_code(cost_centre: Option<&str>, staff_group: Option<&str>) -> Option<String> {
    let cc = cost_centre.map(str::trim).filter(|s| !s.is_empty())?;
    let mut segments = vec![Segment {
        name: "cost_centre".to_string(),
        length: cc.chars().count(),
        source: Source::CostCentre,
    }];
    let mut values = Values {
        cost_centre: Some(cc.to_string()),
        subjective: None,
        vocabulary: BTreeMap::new(),
    };
    if let Some(sg) = staff_group.map(str::trim).filter(|s| !s.is_empty()) {
        segments.push(Segment {
            name: "sep".to_string(),
            length: 1_usize,
            source: Source::Fixed("-".to_string()),
        });
        segments.push(Segment {
            name: "staff_group".to_string(),
            length: sg.chars().count(),
            source: Source::Vocabulary("staff_group".to_string()),
        });
        values
            .vocabulary
            .insert("staff_group".to_string(), Some(sg.to_string()));
    }
    coding::assemble(&segments, &values).code
}

/// `GET /api/financial-planning/cost-export?organization=&from=&months=&scenario_version_pid=&currency=&format=json|csv`
///
/// Exports monthly and annual workforce cost by cost centre, financial code (`WPM-R164`),
/// month, and optional published scenario version. Restricted to callers who may read
/// unmasked salaries (`403` otherwise), masked below [`MIN_EXPORT_GROUP`], and audited on
/// every export (`WPM-R264`).
#[expect(
    clippy::too_many_lines,
    reason = "Authorizes salary access, groups active salaries by cost centre and financial code, joins budget envelopes, audits, and emits JSON or CSV"
)]
#[debug_handler]
async fn cost_export(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Query(query): axa::extract::Query<CostExportQuery>,
) -> Result<Response> {
    ensure_valid(&organization_problems(&query.organization))?;
    ensure_org_in_scope(&ctx, &caller, &query.organization).await?;

    // Strict salary-read gate (WPM-R264): masked callers receive 403, never estimates.
    let obligations = auth::authorize_record(
        &caller,
        authentication_verifier::Action::Read,
        &BTreeMap::new(),
    )
    .map_err(record_rejection)?;
    if obligations.iter().any(|o| o == "mask") {
        return Err(forbidden(
            "workforce cost export is restricted to callers who may read salaries",
        ));
    }

    let today = crate::dates::today();
    let start_month = query
        .from
        .unwrap_or_else(|| Date::new(today.year(), today.month(), 1_i8).unwrap_or(today));
    if start_month.day() != 1_i8 {
        return Err(unprocessable("from must be the first day of a calendar month"));
    }
    let months = query.months.unwrap_or(3_u32);
    if !(1_u32..=MAX_EXPORT_MONTHS).contains(&months) {
        return Err(unprocessable(&format!(
            "months must be between 1 and {MAX_EXPORT_MONTHS}"
        )));
    }
    let currency = query
        .currency
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map_or_else(|| "GBP".to_string(), str::to_uppercase);
    if !valid_currency(&currency) {
        return Err(unprocessable("currency must be an ISO-4217 code, e.g. GBP"));
    }
    let export_fmt = query
        .format
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("json")
        .to_lowercase();
    if export_fmt != "json" && export_fmt != "csv" {
        return Err(unprocessable("format must be json or csv"));
    }

    let scenario = match query
        .scenario_version_pid
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(vpid) => Some(resolve_scenario_context(&ctx, &query.organization, vpid).await?),
        None => None,
    };
    let on_cost_bp = scenario.as_ref().map_or(0_i32, |s| s.on_cost_bp);

    let worker_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM workers
          WHERE deleted_at IS NULL AND organization_ref = $1
            AND hired_on <= $2 AND (terminated_on IS NULL OR terminated_on > $2)",
    )
    .bind(&query.organization)
    .bind(SqlDate(today))
    .fetch_one(pool(&ctx))
    .await?;
    ensure_within_ceiling(worker_count.unsigned_abs())?;

    // Aggregate employed workers' salaries by current primary assignment cost_centre + staff_group.
    let agg_rows = sqlx::query(
        "SELECT COALESCE(NULLIF(BTRIM(a.cost_centre), ''), 'uncoded') AS cost_centre,
                NULLIF(BTRIM(a.staff_group), '') AS staff_group,
                COUNT(*)::bigint AS headcount,
                COALESCE(SUM(w.salary_minor), 0)::bigint AS annual_salary_minor
           FROM workers w
           LEFT JOIN assignments a
             ON a.worker_pid = w.pid
            AND a.is_primary = TRUE
            AND a.starts_on <= $2
            AND (a.ends_on IS NULL OR a.ends_on >= $2)
          WHERE w.deleted_at IS NULL
            AND w.organization_ref = $1
            AND w.salary_currency = $3
            AND w.salary_minor IS NOT NULL
            AND w.hired_on <= $2
            AND (w.terminated_on IS NULL OR w.terminated_on > $2)
          GROUP BY 1, 2
          ORDER BY 1 ASC, 2 ASC NULLS FIRST",
    )
    .bind(&query.organization)
    .bind(SqlDate(today))
    .bind(&currency)
    .fetch_all(pool(&ctx))
    .await?;

    // Build month sequence `start_month .. start_month + months`.
    let mut month_dates = Vec::with_capacity(usize::try_from(months).unwrap_or(0_usize));
    for offset in 0_u32..months {
        let m = shift_month(start_month, offset)
            .ok_or_else(|| internal("month sequence overflowed"))?;
        month_dates.push(m);
    }
    let last_month = month_dates.last().copied().unwrap_or(start_month);

    // Load matching budget envelopes for `(cost_centre, month)` in this currency.
    let env_rows = sqlx::query(
        "SELECT cost_centre, month, amount_minor
           FROM budget_envelopes
          WHERE organization_ref = $1
            AND currency = $2
            AND month >= $3
            AND month <= $4",
    )
    .bind(&query.organization)
    .bind(&currency)
    .bind(SqlDate(start_month))
    .bind(SqlDate(last_month))
    .fetch_all(pool(&ctx))
    .await?;
    let mut envelopes: BTreeMap<(String, Date), i64> = BTreeMap::new();
    for er in env_rows {
        let cc: String = er.try_get("cost_centre")?;
        let m: SqlDate = er.try_get("month")?;
        let amt: i64 = er.try_get("amount_minor")?;
        envelopes.insert((cc, m.get()), amt);
    }

    let on_cost_factor = i64::from(10_000_i32)
        .checked_add(i64::from(on_cost_bp))
        .ok_or_else(|| internal("on_cost_bp overflowed"))?;

    let mut cells = Vec::new();
    for row in agg_rows {
        let cost_centre: String = row.try_get("cost_centre")?;
        let staff_group: Option<String> = row.try_get("staff_group")?;
        let headcount_i64: i64 = row.try_get("headcount")?;
        let headcount = usize::try_from(headcount_i64)
            .map_err(|_| internal("headcount conversion overflow"))?;
        let annual_salary: i64 = row.try_get("annual_salary_minor")?;
        let annual_with_on_cost = annual_salary
            .checked_mul(on_cost_factor)
            .and_then(|v| v.checked_add(5_000_i64))
            .and_then(|v| v.checked_div(10_000_i64))
            .ok_or_else(|| internal("annual cost calculation overflowed"))?;

        let raw_cc = (cost_centre != "uncoded").then_some(cost_centre.as_str());
        let financial_code = assemble_financial_code(raw_cc, staff_group.as_deref());

        for &m in &month_dates {
            cells.push(CostExportCellInput {
                cost_centre: cost_centre.clone(),
                financial_code: financial_code.clone(),
                month: m,
                scenario_version: scenario.as_ref().map(|s| s.version_number),
                currency: currency.clone(),
                headcount,
                annual_cost_minor: annual_with_on_cost,
                budget_envelope_minor: envelopes.get(&(cost_centre.clone(), m)).copied(),
            });
        }
    }

    let export_rows = fp_rules::build_cost_export_rows(&cells, MIN_EXPORT_GROUP)
        .ok_or_else(|| internal("cost export calculation overflowed"))?;
    let withheld_rows = export_rows.iter().filter(|r| r.withheld).count();

    // Every export is audited in a transaction (metadata and counts only — never salary figures).
    let export_pid = Uuid::new_v4();
    let mut tx = pool(&ctx).begin().await?;
    db::audit(
        &mut tx,
        "financial_cost_export",
        export_pid,
        "exported",
        caller.actor(),
        Some(json!({
            "organization_ref": query.organization,
            "format": export_fmt,
            "currency": currency,
            "from": start_month,
            "months": months,
            "row_count": export_rows.len(),
            "withheld_rows": withheld_rows,
            "scenario_version_pid": scenario.as_ref().map(|s| s.version_pid.to_string()),
        })),
    )
    .await?;
    tx.commit().await?;

    if export_fmt == "csv" {
        let body = fp_rules::render_cost_export_csv(&export_rows);
        return axum::response::Response::builder()
            .header("content-type", "text/csv; charset=utf-8")
            .header(
                "content-disposition",
                "attachment; filename=\"workforce-cost-export.csv\"",
            )
            .body(axum::body::Body::from(body))
            .map_err(|e| internal(&e.to_string()));
    }

    format::json(json!({
        "export_pid": export_pid.to_string(),
        "organization_ref": query.organization,
        "currency": currency,
        "from": start_month,
        "months": months,
        "min_group": MIN_EXPORT_GROUP,
        "scenario": scenario.map(|s| json!({
            "version_pid": s.version_pid.to_string(),
            "plan_pid": s.plan_pid.to_string(),
            "version_number": s.version_number,
            "on_cost_bp": s.on_cost_bp,
        })),
        "rows": export_rows,
    }))
}

/// The financial-planning exchange routes (`WPM-R264`).
pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add(
            "/financial-planning/budget-envelopes/import",
            post(import_budget_envelopes),
        )
        .add(
            "/financial-planning/budget-envelopes",
            get(list_budget_envelopes),
        )
        .add("/financial-planning/cost-export", get(cost_export))
}
