//! Pay transparency (WPM-R144, WPM-D99): the categories of workers an employer reports pay gaps by, and the report
//! itself. Spec: `spec/pay-transparency.md`.
//!
//! - **Categories** are the employer's own grouping of roles (job titles) that do the same work or work of equal
//!   value, with the basis stated. They hold no personal data.
//! - **The report** is an aggregate: the seven indicators of Article 9(1) with small cells withheld, and the
//!   workers left out counted. It names no one and carries no head count. It reads salaries, so it needs the same
//!   unmasked read as the plan cost view, and it reads the sex a worker chose to declare under equality monitoring
//!   (off until a deployer records a lawful basis), so it does not exist where that is off.
//! - **Pay components beyond salary are not held**, so the variable-pay indicators are `unknown` until a source exists.

use crate::absent::AbsentIsEmpty as _;
use crate::sql_time::{SqlDate, SqlTimestamp};
use jiff::{Timestamp, civil::Date};
use std::collections::BTreeMap;

use axa::extract::{Json, Path};
use axa::prelude::*;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use super::{
    ensure_org_in_scope, ensure_valid, equality_monitoring, forbidden, record_rejection, row_json,
    unprocessable,
};
use crate::auth::{self, MaybeAuthUser};
use crate::db;
use crate::models::_entities::pay_categories;
use crate::rules::cost as cost_rules;
use crate::rules::csv as csv_rules;
use crate::rules::metrics::is_employed_on;
use crate::rules::pay_category as category_rules;
use crate::rules::pay_gap::{
    self, Declared, Excluded, Figure, Gap, Report, Variable, VariableBasis, WorkerPay,
};
use crate::validation::Problems;

/// The equality category that holds a worker's sex; the deployer may name another.
pub(crate) const DEFAULT_SEX_CATEGORY: &str = "sex";

/// What the pay figures are made of, said in every report.
const PAY_BASIS: &str = "Annual full-time-equivalent basic salary as recorded on the worker record, in one currency. \
     Standard hours are taken as equal across workers, so this is comparable with hourly pay. Part-time pay is not scaled down.";
/// What is not held.
const VARIABLE_NOTE: &str = "WPM holds no bonus, allowance or payment in kind for a worker, so every variable component is \
     unknown, and the indicators that need one are unknown rather than zero.";

#[derive(Debug, Deserialize)]
pub(crate) struct CategoryPayload {
    organization_ref: String,
    name: String,
    basis: String,
    job_titles: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ListQuery {
    organization: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ReportQuery {
    pub(crate) organization: String,
    /// The day the workforce is taken on; default today.
    pub(crate) as_of: Option<Date>,
    /// ISO-4217 currency; default the most common among workers with a salary.
    pub(crate) currency: Option<String>,
    /// `all_known` (default) or `recipients_only`: who a gap in variable pay is taken over.
    pub(crate) variable: Option<String>,
}

pub(crate) fn organization_problems(value: &str) -> Vec<String> {
    let mut problems = Problems::new();
    problems.require_ref(
        "organization_ref",
        entity_ref::EntityType::Organization,
        value,
    );
    problems.into_vec()
}

async fn live_categories(
    ctx: &AppContext,
    organization: &str,
) -> Result<Vec<pay_categories::Model>> {
    Ok(sqlx::query_as!(
        pay_categories::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, organization_ref, name, basis,
                  job_titles, set_by, deleted_at AS "deleted_at: _"
             FROM pay_categories WHERE organization_ref = $1 AND deleted_at IS NULL ORDER BY name"#,
        organization,
    )
    .fetch_all(db::pool(ctx))
    .await?)
}

fn titles_of(row: &pay_categories::Model) -> Vec<String> {
    serde_json::from_value(row.job_titles.clone()).unwrap_or_default()
}

/// The checks both writes share: valid fields, and no job title another category already holds.
async fn checked(
    ctx: &AppContext,
    payload: &CategoryPayload,
    except: Option<Uuid>,
) -> Result<Vec<String>> {
    ensure_valid(&organization_problems(&payload.organization_ref))?;
    let titles = category_rules::validate(&payload.name, &payload.basis, &payload.job_titles)
        .map_err(|e| unprocessable(&e))?;
    let others: Vec<pay_categories::Model> = live_categories(ctx, &payload.organization_ref)
        .await?
        .into_iter()
        .filter(|c| Some(c.pid) != except)
        .collect();
    if others
        .iter()
        .any(|c| c.name.trim().to_lowercase() == payload.name.trim().to_lowercase())
    {
        return Err(unprocessable(
            "another category in this organization has that name",
        ));
    }
    let held: Vec<(String, Vec<String>)> = others
        .iter()
        .map(|c| (c.name.clone(), titles_of(c)))
        .collect();
    if let Some((title, category)) = category_rules::clash(&held, &titles) {
        return Err(unprocessable(&format!(
            "the job title \"{title}\" is already in the category \"{category}\"; a title is in one category"
        )));
    }
    Ok(titles)
}

/// `GET /api/pay-categories?organization=` — the categories of workers, with their stated basis.
#[debug_handler]
pub(crate) async fn list_categories(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Query(query): axa::extract::Query<ListQuery>,
) -> Result<Response> {
    ensure_valid(&organization_problems(&query.organization))?;
    ensure_org_in_scope(&ctx, &caller, &query.organization).await?;
    let rows = live_categories(&ctx, &query.organization).await?;
    format::json(
        rows.iter()
            .map(row_json)
            .collect::<Result<Vec<serde_json::Value>>>()?,
    )
}

/// `POST /api/pay-categories` — set up a category.
#[debug_handler]
pub(crate) async fn create_category(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<CategoryPayload>,
) -> Result<Response> {
    ensure_org_in_scope(&ctx, &caller, &payload.organization_ref).await?;
    let titles = checked(&ctx, &payload, None).await?;
    let pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        "INSERT INTO pay_categories (pid, organization_ref, name, basis, job_titles, set_by) VALUES ($1, $2, $3, $4, $5, $6)",
        pid,
        payload.organization_ref,
        payload.name.trim(),
        payload.basis.trim(),
        json!(titles),
        caller.actor(),
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "pay_category",
        pid,
        "pay_category_set",
        caller.actor(),
        Some(json!({ "titles": titles.len() })),
    )
    .await?;
    tx.commit().await?;
    format::json(json!({ "pid": pid }))
}

async fn find_category(ctx: &AppContext, pid: &str) -> Result<pay_categories::Model> {
    let pid = Uuid::parse_str(pid).map_err(|_| Error::NotFound)?;
    sqlx::query_as!(
        pay_categories::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, organization_ref, name, basis,
                  job_titles, set_by, deleted_at AS "deleted_at: _"
             FROM pay_categories WHERE pid = $1 AND deleted_at IS NULL"#,
        pid,
    )
    .fetch_optional(db::pool(ctx))
    .await?
    .ok_or(Error::NotFound)
}

/// `PUT /api/pay-categories/{pid}` — replace a category's name, basis and job titles. The organization stays.
#[debug_handler]
pub(crate) async fn change_category(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<CategoryPayload>,
) -> Result<Response> {
    let row = find_category(&ctx, &pid).await?;
    ensure_org_in_scope(&ctx, &caller, &row.organization_ref).await?;
    if payload.organization_ref != row.organization_ref {
        return Err(unprocessable(
            "a category cannot move to another organization",
        ));
    }
    let titles = checked(&ctx, &payload, Some(row.pid)).await?;
    let row_pid = row.pid;
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        "UPDATE pay_categories SET name = $2, basis = $3, job_titles = $4, set_by = $5 WHERE id = $1",
        row.id,
        payload.name.trim(),
        payload.basis.trim(),
        json!(titles),
        caller.actor(),
    )
    .execute(&mut *tx)
    .await?;
    // What was recorded for the category's joint assessments is kept under its name, so it goes along with a new one (WPM-T823). A
    // report date that already has a record under the new name keeps that one.
    sqlx::query!(
        "UPDATE pay_assessment_records r SET category = $3
          WHERE organization_ref = $1 AND lower(category) = lower($2)
            AND (lower($2) = lower($3)
                 OR NOT EXISTS (SELECT 1 FROM pay_assessment_records o
                                 WHERE o.organization_ref = $1 AND o.reported_on = r.reported_on
                                   AND lower(o.category) = lower($3)))",
        row.organization_ref,
        row.name,
        payload.name.trim(),
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "pay_category",
        row_pid,
        "pay_category_changed",
        caller.actor(),
        Some(json!({ "titles": titles.len() })),
    )
    .await?;
    tx.commit().await?;
    format::json(json!({ "pid": row_pid }))
}

/// `DELETE /api/pay-categories/{pid}` — take a category away. Reports read afterwards count its workers as
/// uncategorised.
#[debug_handler]
pub(crate) async fn remove_category(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let row = find_category(&ctx, &pid).await?;
    ensure_org_in_scope(&ctx, &caller, &row.organization_ref).await?;
    let row_pid = row.pid;
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        "UPDATE pay_categories SET deleted_at = $2 WHERE id = $1",
        row.id,
        SqlTimestamp(Timestamp::now())
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "pay_category",
        row_pid,
        "pay_category_removed",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::empty_json()
}

/// What the report and its CSV share.
pub(crate) struct Built {
    pub(crate) organization: String,
    pub(crate) as_of: Date,
    pub(crate) currency: Option<String>,
    pub(crate) variable: VariableBasis,
    pub(crate) report: Report,
    pub(crate) headcount: usize,
    pub(crate) category_count: usize,
}

fn declared(value: Option<&String>) -> Option<Declared> {
    value.map(|v| match v.as_str() {
        "female" => Declared::Female,
        "male" => Declared::Male,
        _ => Declared::Other,
    })
}

pub(crate) async fn build(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    query: &ReportQuery,
) -> Result<Built> {
    ensure_valid(&organization_problems(&query.organization))?;
    ensure_org_in_scope(ctx, caller, &query.organization).await?;
    // The same rule as the plan cost view: a figure made of salaries is for a caller who may read salaries.
    let obligations = auth::authorize_record(
        caller,
        authentication_verifier::Action::Read,
        &BTreeMap::new(),
    )
    .map_err(record_rejection)?;
    if obligations.iter().any(|o| o == "mask") {
        return Err(forbidden(
            "a pay gap report is made of salaries and needs payroll read access",
        ));
    }
    let variable = match query.variable.as_deref() {
        None | Some("all_known") => VariableBasis::AllKnown,
        Some("recipients_only") => VariableBasis::RecipientsOnly,
        Some(_) => {
            return Err(unprocessable(
                "variable must be all_known or recipients_only",
            ));
        }
    };
    // Sex is what a worker chose to declare, and only where the deployer has recorded a basis for asking.
    let (_, config, floor) = equality_monitoring::on().map_err(|_| {
        unprocessable("equality monitoring is off on this deployment, so no sex is recorded and there is nothing to compare")
    })?;
    let sex_category = sex_category();
    if !config.has_category(&sex_category) {
        return Err(unprocessable(
            "the sex category is not monitored on this deployment (WORKFORCE_PLANNING_MANAGEMENT_PAY_GAP_SEX_CATEGORY names it)",
        ));
    }
    let as_of = query.as_of.unwrap_or_else(crate::dates::today);
    let (staff, answers) =
        staff_and_answers(ctx, &query.organization, as_of, &sex_category).await?;
    let categories = live_categories(ctx, &query.organization).await?;
    let held: Vec<(String, Vec<String>)> = categories
        .iter()
        .map(|c| (c.name.clone(), titles_of(c)))
        .collect();
    let by_title = category_rules::index(&held);

    let currency = match &query.currency {
        Some(code) if cost_rules::valid_currency(code) => Some(code.clone()),
        Some(_) => return Err(unprocessable("currency must be an ISO-4217 code, e.g. GBP")),
        None => most_common_currency(&staff),
    };
    let pay: Vec<WorkerPay> = staff
        .iter()
        .map(|w| WorkerPay {
            key: w.pid.to_string(),
            sex: declared(answers.get(&w.pid)),
            category: by_title
                .get(&category_rules::title_key(&w.job_title))
                .cloned(),
            // Pay in another currency is not comparable: it counts as no pay recorded.
            basic_minor: w
                .salary_minor
                .filter(|_| currency.is_some() && w.salary_currency == currency),
            variable: Variable::Unknown,
        })
        .collect();
    let mut report = pay_gap::report(&pay, floor, variable).map_err(|e| unprocessable(&e))?;
    // A category the employer set up that no eligible worker is in is still listed, as having nobody, not left out.
    for c in &categories {
        if !report.categories.iter().any(|g| g.category == c.name) {
            report.categories.push(pay_gap::CategoryGap {
                category: c.name.clone(),
                basic: Figure::Unknown(pay_gap::Reason::NoWorkers),
                variable: Figure::Unknown(pay_gap::Reason::NoWorkers),
            });
        }
    }
    report
        .categories
        .sort_by(|a, b| a.category.cmp(&b.category));
    Ok(Built {
        organization: query.organization.clone(),
        as_of,
        currency,
        variable,
        report,
        headcount: staff.len(),
        category_count: categories.len(),
    })
}

/// The workers of `organization` employed on `as_of`, in id order, and each worker's declared answer in `sex_category`.
async fn staff_and_answers(
    ctx: &AppContext,
    organization: &str,
    as_of: Date,
    sex_category: &str,
) -> Result<(Vec<Paid>, BTreeMap<Uuid, String>)> {
    let staff: Vec<Paid> = sqlx::query_as!(
        Paid,
        "SELECT pid, job_title, salary_minor, salary_currency, hired_on, terminated_on FROM workers
          WHERE organization_ref = $1 AND deleted_at IS NULL ORDER BY id",
        organization,
    )
    .fetch_all(db::pool(ctx))
    .await?
    .into_iter()
    .filter(|w| is_employed_on(as_of, w.hired_on, w.terminated_on.map(SqlDate::get)))
    .collect();
    let answers: BTreeMap<Uuid, String> = sqlx::query!(
        "SELECT worker_pid, value FROM equality_declarations WHERE category = $1",
        sex_category,
    )
    .fetch_all(db::pool(ctx))
    .await?
    .into_iter()
    .map(|a| (a.worker_pid, a.value))
    .collect();
    Ok((staff, answers))
}

/// What the report reads of a worker.
struct Paid {
    pid: Uuid,
    job_title: String,
    salary_minor: Option<i64>,
    salary_currency: Option<String>,
    hired_on: Date,
    terminated_on: Option<SqlDate>,
}

fn most_common_currency(staff: &[Paid]) -> Option<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for w in staff {
        if w.salary_minor.is_some()
            && let Some(code) = &w.salary_currency
        {
            crate::controllers::tally::bump(counts.entry(code.as_str()).or_insert(0));
        }
    }
    counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(a.0)))
        .map(|(code, _)| code.to_string())
}

/// The audit row for a read of the report (`exported` for the CSV). It names the day and how many categories, no figure.
async fn audit_read(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    built: &Built,
    exported: bool,
) -> Result<()> {
    let snapshot = Some(json!({ "as_of": built.as_of, "categories": built.category_count }));
    // Each action written out, so the audit guard reads it.
    let mut connection = db::pool(ctx).acquire().await?;
    if exported {
        db::audit(
            &mut connection,
            "pay_gap_report",
            Uuid::nil(),
            "pay_gap_report_exported",
            caller.actor(),
            snapshot,
        )
        .await?;
    } else {
        db::audit(
            &mut connection,
            "pay_gap_report",
            Uuid::nil(),
            "pay_gap_report_read",
            caller.actor(),
            snapshot,
        )
        .await?;
    }
    Ok(())
}

/// The equality category read as female or male: `WORKFORCE_PLANNING_MANAGEMENT_PAY_GAP_SEX_CATEGORY` (trimmed), else `sex`. It names a category
/// the deployment monitors (`WORKFORCE_PLANNING_MANAGEMENT_EQUALITY_CATEGORIES`), not a value of a regime (WPM-T402).
pub(crate) fn sex_category() -> String {
    crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_PAY_GAP_SEX_CATEGORY").map_or_else(
        || DEFAULT_SEX_CATEGORY.to_string(),
        |v| v.trim().to_string(),
    )
}

/// The deployer's reporting tiers, if set.
///
/// # Errors
///
/// A setting that is supplied but does not parse (RCA-IN-2, RCA-IN-4).
pub fn tiers_setting() -> Result<Option<Vec<pay_gap::Obligation>>, String> {
    let name = "WORKFORCE_PLANNING_MANAGEMENT_PAY_GAP_TIERS";
    crate::compat::env_var(name)
        .filter(|v| !v.trim().is_empty())
        .map(|text| pay_gap::parse_tiers(&text).map_err(|why| format!("{name}: {why}")))
        .transpose()
}

/// The reporting tiers: the organization's profile over its home jurisdiction's chain
/// (`pay_transparency.reporting_tiers`), else `WORKFORCE_PLANNING_MANAGEMENT_PAY_GAP_TIERS` (`from_workers:every_years:first_report_on`,
/// comma-separated, or `none`), else the Directive's own (Article 9). A value that does not parse stops the start, never
/// half-applied (WPM-T384, RCA-IN-4).
pub(crate) fn reporting_tiers(
    scope: Option<&super::jurisdictions::Scope>,
    as_of: Date,
) -> super::statutory_defaults::InForce<Vec<pay_gap::Obligation>> {
    let configured = crate::settings::met_again(tiers_setting());
    super::statutory_defaults::pick(
        scope,
        "WORKFORCE_PLANNING_MANAGEMENT_PAY_GAP_TIERS",
        as_of,
        |value| {
            value
                .as_names()
                .and_then(|names| pay_gap::parse_tiers(&names.join(",")).ok())
        },
        configured,
        pay_gap::directive_tiers(),
    )
}

/// `GET /api/pay-transparency/gap-report?organization=&as_of=&currency=&variable=` — the seven indicators.
/// Aggregates with small cells withheld; no worker is named and no head count is given. The read is audited.
#[debug_handler]
pub(crate) async fn gap_report(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Query(query): axa::extract::Query<ReportQuery>,
) -> Result<Response> {
    let built = build(&ctx, &caller, &query).await?;
    audit_read(&ctx, &caller, &built, false).await?;
    let scope =
        super::jurisdictions::Scope::for_organization(crate::db::pool(&ctx), &built.organization)
            .await?;
    let tiers = reporting_tiers(Some(&scope), built.as_of);
    let tier = pay_gap::tier_for(built.headcount, &tiers.value);
    format::json(json!({
        "organization": built.organization,
        "as_of": built.as_of,
        "currency": built.currency,
        "basis": {
            "pay": PAY_BASIS,
            "variable": VARIABLE_NOTE,
            "variable_gap_taken_over": match built.variable {
                VariableBasis::AllKnown => "all_known",
                VariableBasis::RecipientsOnly => "recipients_only",
            },
        },
        "reporting": tier.map(|t| json!({
            "every_years": t.every_years,
            "first_report_on": t.first_report_on,
            "next_report_on": pay_gap::next_due(t, built.as_of),
        })),
        // Whose tiers these are: the deployer's, or the Directive's by default (WPM-T384).
        "reporting_basis": super::statutory_defaults::basis("WORKFORCE_PLANNING_MANAGEMENT_PAY_GAP_TIERS", &tiers.came_from),
        "report": built.report,
        "derivation": "Counts and means come from the pay on the worker record and the sex each worker chose to declare. \
                       A figure shows only when both sexes reach the floor in it; a side with nobody is unknown; no figure \
                       is a head count. Workers left out are counted by reason, and a count under the floor is not exact.",
    }))
}

fn gap_row(indicator: &str, scope: &str, figure: &Figure<Gap>) -> String {
    let (status, reason, female, male, gap) = match figure {
        Figure::Shown(g) => (
            "shown",
            String::new(),
            g.female_minor.to_string(),
            g.male_minor.to_string(),
            g.gap_bp.to_string(),
        ),
        Figure::Withheld => (
            "withheld",
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        ),
        Figure::Unknown(reason) => (
            "unknown",
            reason_text(*reason),
            String::new(),
            String::new(),
            String::new(),
        ),
    };
    csv_rules::row(&[
        csv_rules::field(indicator),
        csv_rules::field(scope),
        status.into(),
        reason,
        female,
        male,
        gap,
        String::new(),
        "minor_units_per_year".into(),
    ])
}

fn reason_text(reason: pay_gap::Reason) -> String {
    serde_json::to_value(reason)
        .ok()
        .and_then(|v| v.as_str().map(ToString::to_string))
        .or_empty()
}

fn composition_row(
    indicator: &str,
    status: &str,
    reason: String,
    female: String,
    male: String,
) -> String {
    csv_rules::row(&[
        csv_rules::field(indicator),
        "organization".into(),
        status.into(),
        reason,
        female,
        male,
        String::new(),
        String::new(),
        "basis_points_of_group".into(),
    ])
}

fn exclusion_row(reason: &str, count: Excluded) -> String {
    let (status, value) = match count {
        Excluded::Exactly(n) => ("shown", n.to_string()),
        Excluded::UnderFloor => ("under_floor", String::new()),
    };
    csv_rules::row(&[
        csv_rules::field(&format!("excluded: {reason}")),
        "organization".into(),
        status.into(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        value,
        "workers".into(),
    ])
}

/// Rows (e) and (f): the share receiving a variable component, and the four quartile compositions.
fn composition_rows(r: &Report) -> String {
    let mut out = String::new();
    let name = "(e) share receiving a variable component";
    out.push_str(&match &r.receiving_variable {
        Figure::Shown(s) => composition_row(
            name,
            "shown",
            String::new(),
            s.female_bp.to_string(),
            s.male_bp.to_string(),
        ),
        Figure::Withheld => composition_row(
            name,
            "withheld",
            String::new(),
            String::new(),
            String::new(),
        ),
        Figure::Unknown(reason) => composition_row(
            name,
            "unknown",
            reason_text(*reason),
            String::new(),
            String::new(),
        ),
    });
    for (number, band) in (1_i32..).zip(r.quartiles.iter()) {
        let name = format!("(f) quartile {number} composition");
        out.push_str(&match band {
            Figure::Shown(c) => composition_row(
                &name,
                "shown",
                String::new(),
                c.female_bp.to_string(),
                c.male_bp.to_string(),
            ),
            Figure::Withheld => composition_row(
                &name,
                "withheld",
                String::new(),
                String::new(),
                String::new(),
            ),
            Figure::Unknown(reason) => composition_row(
                &name,
                "unknown",
                reason_text(*reason),
                String::new(),
                String::new(),
            ),
        });
    }
    out
}

/// The report as CSV, one row per figure with the two figures the gap comes from (the workings).
fn to_csv(built: &Built) -> String {
    let r = &built.report;
    let mut out = csv_rules::row(
        &[
            "indicator",
            "scope",
            "status",
            "reason",
            "female",
            "male",
            "gap_bp",
            "value",
            "unit",
        ]
        .map(String::from),
    );
    out.push_str(&gap_row(
        "(a) mean gender pay gap",
        "organization",
        &r.mean_gap,
    ));
    out.push_str(&gap_row(
        "(b) mean gap in variable components",
        "organization",
        &r.mean_variable_gap,
    ));
    out.push_str(&gap_row(
        "(c) median gender pay gap",
        "organization",
        &r.median_gap,
    ));
    out.push_str(&gap_row(
        "(d) median gap in variable components",
        "organization",
        &r.median_variable_gap,
    ));
    out.push_str(&composition_rows(r));
    for c in &r.categories {
        out.push_str(&gap_row("(g) gap in basic pay", &c.category, &c.basic));
        out.push_str(&gap_row(
            "(g) gap in variable components",
            &c.category,
            &c.variable,
        ));
    }
    let e = &r.exclusions;
    for (reason, count) in [
        ("no sex declared", e.no_sex_declared),
        ("sex not female or male", e.sex_not_female_or_male),
        ("no pay recorded in this currency", e.no_pay_recorded),
        ("variable component not recorded", e.variable_unknown),
        ("in no category", e.uncategorised),
    ] {
        out.push_str(&exclusion_row(reason, count));
    }
    out
}

/// `GET /api/pay-transparency/gap-report/csv?…` — the same report as CSV, with the workings. Audited.
#[debug_handler]
pub(crate) async fn gap_report_csv(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Query(query): axa::extract::Query<ReportQuery>,
) -> Result<Response> {
    let built = build(&ctx, &caller, &query).await?;
    audit_read(&ctx, &caller, &built, true).await?;
    axum::response::Response::builder()
        .header("content-type", "text/csv; charset=utf-8")
        .header(
            "content-disposition",
            "attachment; filename=\"pay-gap-report.csv\"",
        )
        .body(axum::body::Body::from(to_csv(&built)))
        .map_err(|e| super::internal(&e.to_string()))
}

/// The routes.
pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/pay-categories", get(list_categories))
        .add("/pay-categories", post(create_category))
        .add("/pay-categories/{pid}", put(change_category))
        .add("/pay-categories/{pid}", delete(remove_category))
        .add("/pay-transparency/gap-report", get(gap_report))
        .add("/pay-transparency/gap-report/csv", get(gap_report_csv))
}

#[cfg(test)]
mod tests {
    use super::composition_rows;
    use crate::rules::pay_gap::{self, Declared, Variable, VariableBasis, WorkerPay};

    /// `n` women and `n` men, every one with basic and variable pay recorded.
    fn staff(n: usize) -> Vec<WorkerPay> {
        (0..2 * n)
            .map(|i| WorkerPay {
                key: format!("w{i:03}"),
                sex: Some(if i % 2 == 0 {
                    Declared::Female
                } else {
                    Declared::Male
                }),
                category: None,
                basic_minor: Some(3_000_000 + i64::try_from(i).unwrap() * 10_000),
                variable: Variable::Known(if i % 3 == 0 { 50_000 } else { 0 }),
            })
            .collect()
    }

    #[test]
    fn the_compositions_are_shown_when_the_groups_are_big_enough_and_withheld_when_not() {
        // The service holds no variable pay yet, so through the API these rows are always "unknown"; here the report is
        // built with variable pay recorded, as it will be once a source for it exists.
        let shown =
            composition_rows(&pay_gap::report(&staff(40), 5, VariableBasis::AllKnown).unwrap());
        assert!(
            shown.contains("(e) share receiving a variable component,organization,shown,"),
            "{shown}"
        );
        assert!(
            shown.contains("(f) quartile 1 composition,organization,shown,"),
            "{shown}"
        );
        let withheld =
            composition_rows(&pay_gap::report(&staff(4), 5, VariableBasis::AllKnown).unwrap());
        assert!(
            withheld.contains("(e) share receiving a variable component,organization,withheld,"),
            "{withheld}"
        );
        assert!(
            withheld.contains("(f) quartile 1 composition,organization,withheld,"),
            "{withheld}"
        );
    }
}
