//! **Workforce cost to and from financial planning** (`WPM-R264`, `WPM-T571`).
//!
//! - `POST /api/financial-planning/budget-envelopes/import` — import dated, sourced
//!   monthly budget envelopes per cost centre and currency. Refuses any unknown or
//!   closed cost centre, and a figure dated before the one in force, line by line (`422`
//!   with `line_errors`), never partially importing or guessing. The audit row holds the
//!   count and each figure that was replaced.
//! - `GET /api/financial-planning/budget-envelopes` — list recorded budget envelopes
//!   for an organization (optional `cost_centre`, `from`, `to` filters).
//! - `GET /api/financial-planning/cost-export` — export the current salary run rate by cost
//!   centre, staff group and month, and each cost centre's budget against it, as JSON or CSV.
//!   No scenario version's cost is forecast, so none is accepted, and there is no financial
//!   code (`WPM-R164`) until a coding structure is configured. Restricted to callers who may read unmasked salaries (`403`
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
use crate::rules::coding::CostCentre;
use crate::rules::cost::valid_currency;
use crate::rules::financial_planning::{
    self as fp_rules, BudgetEnvelopeLine, BudgetFigure, BudgetLineError, CostExclusions,
    CostExportCellInput, MAX_EXPORT_MONTHS, MIN_EXPORT_GROUP,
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
    /// Employer on-cost in basis points to add to salary; left out, the figures are salary alone.
    #[serde(default)]
    on_cost_bp: Option<i32>,
    #[serde(default)]
    format: Option<String>,
}

/// The line-by-line refusal of a budget import: nothing was stored.
fn refused_import(line_errors: &[BudgetLineError]) -> Result<Response> {
    let body = serde_json::to_string(&json!({
        "error": "budget envelope import refused",
        "line_errors": line_errors,
    }))?;
    axum::response::Response::builder()
        .status(axum::http::StatusCode::UNPROCESSABLE_ENTITY)
        .header("content-type", "application/json")
        .body(axum::body::Body::from(body))
        .map_err(|e| internal(&e.to_string()))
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
        Err(line_errors) => return refused_import(&line_errors),
    };

    let batch_pid = Uuid::new_v4();
    let actor = caller.actor().map(ToString::to_string);
    let mut tx = pool(&ctx).begin().await?;
    let mut line_errors = Vec::new();
    let mut replaced = Vec::new();
    for (line_no, line) in (1_usize..).zip(valid_lines.iter()) {
        let in_force = sqlx::query(
            "SELECT amount_minor, source, effective_on FROM budget_envelopes
              WHERE organization_ref = $1 AND cost_centre = $2 AND month = $3 AND currency = $4
                FOR UPDATE",
        )
        .bind(&payload.organization_ref)
        .bind(&line.cost_centre)
        .bind(SqlDate(line.month))
        .bind(&line.currency)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(row) = in_force {
            let dated: SqlDate = row.try_get("effective_on")?;
            let dated = dated.get();
            if dated > line.effective_on {
                line_errors.push(BudgetLineError {
                    line: line_no,
                    cost_centre: line.cost_centre.clone(),
                    reason: format!("a figure effective {dated}, which is newer, is in force"),
                });
                continue;
            }
            replaced.push(json!({
                "cost_centre": line.cost_centre,
                "month": line.month,
                "currency": line.currency,
                "amount_minor": row.try_get::<i64, _>("amount_minor")?,
                "source": row.try_get::<String, _>("source")?,
                "effective_on": dated,
            }));
        }
        let stored = sqlx::query(
            "INSERT INTO budget_envelopes
                (pid, organization_ref, cost_centre, month, amount_minor, currency, source, effective_on, recorded_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
             ON CONFLICT (organization_ref, cost_centre, month, currency)
             DO UPDATE SET
                amount_minor = EXCLUDED.amount_minor,
                source = EXCLUDED.source,
                effective_on = EXCLUDED.effective_on,
                recorded_by = EXCLUDED.recorded_by,
                updated_at = CURRENT_TIMESTAMP
             WHERE budget_envelopes.effective_on <= EXCLUDED.effective_on",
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
        if stored.rows_affected() != 1 {
            return Err(crate::controllers::conflict(
                "a newer budget figure arrived meanwhile; read the envelopes again",
            ));
        }
    }
    if !line_errors.is_empty() {
        return refused_import(&line_errors);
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
            "replaced": replaced,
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

/// Employed people by cost centre and staff group, with those costed in `currency` and those left out.
async fn salary_groups(
    ctx: &AppContext,
    org: &str,
    currency: &str,
    today: Date,
) -> Result<Vec<sqlx::postgres::PgRow>> {
    Ok(sqlx::query(
        "SELECT COALESCE(NULLIF(BTRIM(a.cost_centre), ''), 'uncoded') AS cost_centre,
                NULLIF(BTRIM(a.staff_group), '') AS staff_group,
                COUNT(*) FILTER (WHERE w.salary_minor IS NOT NULL AND w.salary_currency = $3) AS headcount,
                COUNT(*) FILTER (WHERE w.salary_minor IS NULL) AS no_salary,
                COUNT(*) FILTER (WHERE w.salary_minor IS NOT NULL
                                   AND w.salary_currency IS DISTINCT FROM $3) AS other_currency,
                COALESCE(SUM(w.salary_minor) FILTER (WHERE w.salary_currency = $3), 0)::bigint
                    AS annual_salary_minor
           FROM workers w
           LEFT JOIN assignments a
             ON a.worker_pid = w.pid
            AND a.is_primary = TRUE
            AND a.starts_on <= $2
            AND (a.ends_on IS NULL OR a.ends_on >= $2)
          WHERE w.deleted_at IS NULL
            AND w.organization_ref = $1
            AND w.hired_on <= $2
            AND (w.terminated_on IS NULL OR w.terminated_on > $2)
          GROUP BY 1, 2
          ORDER BY 1 ASC, 2 ASC NULLS FIRST",
    )
    .bind(org)
    .bind(SqlDate(today))
    .bind(currency)
    .fetch_all(pool(ctx))
    .await?)
}

/// `GET /api/financial-planning/cost-export?organization=&from=&months=&currency=&on_cost_bp=&format=json|csv`
///
/// Exports the current salary run rate by cost centre, staff group and month, and each budgeted
/// cost centre's budget and variance once a month. It is today's workforce repeated for each month,
/// not a forecast, so a `scenario_version_pid` is refused. Restricted to callers who may read
/// unmasked salaries (`403` otherwise), masked below [`MIN_EXPORT_GROUP`], and audited on every
/// export (`WPM-R264`).
#[expect(
    clippy::too_many_lines,
    reason = "Authorizes salary access, groups salaries by cost centre and staff group, sets budgets against them, audits, and emits JSON or CSV"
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

    if query
        .scenario_version_pid
        .as_deref()
        .is_some_and(|v| !v.trim().is_empty())
    {
        return Err(unprocessable(
            "a scenario version's cost is not forecast; leave out scenario_version_pid for the current run rate",
        ));
    }
    let on_cost_bp = query.on_cost_bp;
    if on_cost_bp.is_some_and(|bp| !(0_i32..=10_000_i32).contains(&bp)) {
        return Err(unprocessable("on_cost_bp must be between 0 and 10000"));
    }

    let today = crate::dates::today();
    let start_month = query
        .from
        .unwrap_or_else(|| Date::new(today.year(), today.month(), 1_i8).unwrap_or(today));
    if start_month.day() != 1_i8 {
        return Err(unprocessable(
            "from must be the first day of a calendar month",
        ));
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

    let agg_rows = salary_groups(&ctx, &query.organization, &currency, today).await?;

    // Build month sequence `start_month .. start_month + months`.
    let mut month_dates = Vec::with_capacity(usize::try_from(months).unwrap_or(0_usize));
    for offset in 0_u32..months {
        let m = shift_month(start_month, offset)
            .ok_or_else(|| internal("month sequence overflowed"))?;
        month_dates.push(m);
    }
    let last_month = month_dates.last().copied().unwrap_or(start_month);

    // Every budget envelope of the window in this currency, whether or not anyone is against it.
    let env_rows = sqlx::query(
        "SELECT cost_centre, month, amount_minor
           FROM budget_envelopes
          WHERE organization_ref = $1
            AND currency = $2
            AND month >= $3
            AND month <= $4
          ORDER BY cost_centre ASC, month ASC",
    )
    .bind(&query.organization)
    .bind(&currency)
    .bind(SqlDate(start_month))
    .bind(SqlDate(last_month))
    .fetch_all(pool(&ctx))
    .await?;
    let mut figures = Vec::with_capacity(env_rows.len());
    for er in env_rows {
        let month: SqlDate = er.try_get("month")?;
        figures.push(BudgetFigure {
            cost_centre: er.try_get("cost_centre")?,
            month: month.get(),
            currency: currency.clone(),
            amount_minor: er.try_get("amount_minor")?,
        });
    }

    let on_cost_factor = i64::from(10_000_i32)
        .checked_add(i64::from(on_cost_bp.unwrap_or(0_i32)))
        .ok_or_else(|| internal("on_cost_bp overflowed"))?;

    let mut cells = Vec::new();
    let mut exclusions = CostExclusions::default();
    for row in agg_rows {
        let cost_centre: String = row.try_get("cost_centre")?;
        let staff_group: Option<String> = row.try_get("staff_group")?;
        let count = |column: &str| -> Result<usize> {
            usize::try_from(row.try_get::<i64, _>(column)?)
                .map_err(|_| internal("headcount conversion overflow"))
        };
        let headcount = count("headcount")?;
        let no_salary = count("no_salary")?;
        let other_currency = count("other_currency")?;
        let excluded = no_salary
            .checked_add(other_currency)
            .ok_or_else(|| internal("excluded count overflowed"))?;
        crate::controllers::tally::add(&mut exclusions.no_salary, no_salary)?;
        crate::controllers::tally::add(&mut exclusions.other_currency, other_currency)?;
        let annual_salary: i64 = row.try_get("annual_salary_minor")?;
        let annual_cost_minor = annual_salary
            .checked_mul(on_cost_factor)
            .and_then(|v| v.checked_add(5_000_i64))
            .and_then(|v| v.checked_div(10_000_i64))
            .ok_or_else(|| internal("annual cost calculation overflowed"))?;

        for &month in &month_dates {
            cells.push(CostExportCellInput {
                cost_centre: cost_centre.clone(),
                staff_group: staff_group.clone(),
                // No coding structure is configured anywhere (WPM-R164), so there is no code.
                financial_code: None,
                month,
                currency: currency.clone(),
                headcount,
                excluded,
                annual_cost_minor,
            });
        }
    }

    let export_rows = fp_rules::build_cost_export_rows(&cells, MIN_EXPORT_GROUP)
        .ok_or_else(|| internal("cost export calculation overflowed"))?;
    let budgets = fp_rules::build_cost_export_budgets(
        &figures,
        &cells,
        MIN_EXPORT_GROUP,
        on_cost_bp.is_some(),
    )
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
            "budget_rows": budgets.len(),
            "on_cost_bp": on_cost_bp,
            "excluded_no_salary": exclusions.no_salary,
            "excluded_other_currency": exclusions.other_currency,
        })),
    )
    .await?;
    tx.commit().await?;

    if export_fmt == "csv" {
        let body = fp_rules::render_cost_export_csv(&export_rows, &budgets, exclusions, on_cost_bp);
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
        "basis": "current_salary_run_rate",
        "on_cost_bp": on_cost_bp,
        "excluded_no_salary": exclusions.no_salary,
        "excluded_other_currency": exclusions.other_currency,
        "rows": export_rows,
        "budgets": budgets,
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
