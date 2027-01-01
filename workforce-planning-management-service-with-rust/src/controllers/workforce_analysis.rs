//! **Combined-dimension workforce analysis** (`POST /api/analysis/workforce`, WPM-R256, WPM-D209, WPM-T568).
//!
//! Allowlisted 1–3 dimension query over headcount, FTE, vacancy, and optional cost, with
//! small-cell + fixed-point complementary suppression in [`crate::rules::workforce_analysis`].
//! Cost is withheld whenever the caller's ABAC obligations mask salaries. Every call is audited
//! with its dimensions, measures, and filter keys — never its cells or filter values.
//!
//! The query is a read (WPM-D287): HR, payroll, service and administrator callers may ask, and a
//! caller the policy lets write. Under the reference policy payroll therefore sees cost and HR
//! does not.

use std::collections::BTreeMap;

use axa::extract::Json;
use axa::prelude::*;
use jiff::civil::Date;
use serde::Deserialize;
use serde_json::json;
use sqlx::Row as _;
use uuid::Uuid;

use super::{ensure_org_in_scope, ensure_valid, forbidden, record_rejection, unprocessable};
use crate::auth::{self, MaybeAuthUser};
use crate::db;
use crate::need_to_know::has_privileged_attrs;
use crate::rules::position::{self, Fte, Holding, Seat};
use crate::rules::workforce_analysis::{
    self as rules, AnalysisQuery, CostBasis, DEFAULT_MIN_GROUP, Dimension, Measure, WorkforceRecord,
};
use crate::sql_time::SqlDate;

/// The currency of the configured pay scale a post's grade names.
fn scale_currency(scale: Option<&str>) -> Option<String> {
    crate::rules::pay_scale::find(scale?.trim()).map(|s| s.currency.to_string())
}

/// Who may ask: HR, payroll, service and administrators, and a caller the policy lets write.
fn may_analyse(caller: &MaybeAuthUser) -> bool {
    !auth::require_auth()
        || caller.claims().is_some_and(has_privileged_attrs)
        || auth::authorize_record(
            caller,
            authentication_verifier::Action::Write,
            &BTreeMap::new(),
        )
        .is_ok()
}

#[derive(Debug, Deserialize)]
struct WorkforceAnalysisPayload {
    organization: String,
    dimensions: Vec<Dimension>,
    measures: Vec<Measure>,
    cost_basis: Option<CostBasis>,
    as_of: Option<Date>,
    min_group: Option<usize>,
    #[serde(default)]
    filters: BTreeMap<Dimension, String>,
}

fn fte_band_label(fte_percent: i32) -> String {
    if fte_percent >= 100_i32 {
        "full_time".to_string()
    } else {
        "part_time".to_string()
    }
}

async fn load_worker_records(
    pool: &sqlx::PgPool,
    org: &str,
    as_of: Date,
    cost_basis: Option<CostBasis>,
    salary_visible: bool,
) -> Result<Vec<WorkforceRecord>> {
    let rows = sqlx::query(
        "SELECT w.department, w.job_title, w.employment_type, w.fte_percent, w.salary_minor,
                w.salary_currency, a.job_role, a.cost_centre, a.grade_scale, a.grade_band, a.grade_pay_point,
                pp.band AS holder_band, pp.step AS holder_step
           FROM workers w
           LEFT JOIN LATERAL (
                SELECT job_role, cost_centre, grade_scale, grade_band, grade_pay_point
                  FROM assignments
                 WHERE worker_pid = w.pid
                   AND is_primary = true
                   AND starts_on <= $2
                   AND (ends_on IS NULL OR ends_on >= $2)
                 ORDER BY starts_on DESC, id DESC
                 LIMIT 1
           ) a ON true
           LEFT JOIN worker_pay_positions pp ON pp.worker_pid = w.pid
          WHERE w.organization_ref = $1
            AND w.deleted_at IS NULL
            AND w.hired_on <= $2
            AND (w.terminated_on IS NULL OR w.terminated_on > $2)
          ORDER BY w.id",
    )
    .bind(org)
    .bind(SqlDate(as_of))
    .fetch_all(pool)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let department: String = row.try_get("department")?;
        let job_title: String = row.try_get("job_title")?;
        let employment_type: String = row.try_get("employment_type")?;
        let fte_percent: i32 = row.try_get("fte_percent")?;
        let salary_minor: Option<i64> = row.try_get("salary_minor")?;
        let salary_currency: Option<String> = row.try_get("salary_currency")?;
        let job_role: Option<String> = row.try_get("job_role")?;
        let cost_centre: Option<String> = row.try_get("cost_centre")?;
        let grade_scale: Option<String> = row.try_get("grade_scale")?;
        let grade_band: Option<String> = row.try_get("grade_band")?;
        let grade_pay_point: Option<i32> = row.try_get("grade_pay_point")?;
        let holder_band: Option<String> = row.try_get("holder_band")?;
        let holder_step: Option<i32> = row.try_get("holder_step")?;

        // A grade is read from one place as a whole: the assignment's, else (for the grade dimensions only) the holder's own.
        let (cost_minor, currency) = match cost_basis.filter(|_| salary_visible) {
            Some(CostBasis::Salary) => (salary_minor, salary_currency),
            // The post's grade, never the holder's: a post with no grade, or no recorded pay point, is not costed.
            Some(CostBasis::PostGrade) => (
                rules::post_grade_annual_minor(
                    grade_scale.as_deref(),
                    grade_band.as_deref(),
                    grade_pay_point,
                    fte_percent,
                ),
                scale_currency(grade_scale.as_deref()),
            ),
            None => (None, None),
        };
        let (band, point) = if grade_band.is_some() {
            (grade_band, grade_pay_point)
        } else {
            (holder_band, holder_step)
        };

        out.push(WorkforceRecord {
            role: job_role,
            job_title: Some(job_title),
            pay_band: band,
            pay_point: point.map(|p| p.to_string()),
            fte_group: Some(fte_band_label(fte_percent)),
            organizational_unit: Some(department),
            cost_centre,
            engagement_basis: Some(employment_type),
            headcount: 1_usize,
            fte_centi: i64::from(fte_percent),
            vacancy_centi: Some(0_i64),
            cost_minor,
            currency,
        });
    }
    Ok(out)
}

/// The posts of the establishment with something not held, counted as the establishment counts them (budget less held,
/// [`position::gap`]). Posts record today's state only.
async fn load_vacant_position_records(
    pool: &sqlx::PgPool,
    org: &str,
    cost_basis: Option<CostBasis>,
    salary_visible: bool,
) -> Result<Vec<WorkforceRecord>> {
    let rows = sqlx::query(
        "SELECT p.cost_centre, p.title, p.state, p.budget_fte_percent, p.grade_scale, p.grade_band, p.grade_pay_point,
                p.holder_worker_pid, w.fte_percent AS holder_fte_percent
           FROM positions p
           LEFT JOIN workers w ON w.pid = p.holder_worker_pid AND w.deleted_at IS NULL
          WHERE p.organization_ref = $1
          ORDER BY p.id",
    )
    .bind(org)
    .fetch_all(pool)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let cost_centre: String = row.try_get("cost_centre")?;
        let title: String = row.try_get("title")?;
        let state: String = row.try_get("state")?;
        let budget_fte_percent: i32 = row.try_get("budget_fte_percent")?;
        let grade_scale: Option<String> = row.try_get("grade_scale")?;
        let grade_band: Option<String> = row.try_get("grade_band")?;
        let grade_pay_point: Option<i32> = row.try_get("grade_pay_point")?;
        let holder: Option<Uuid> = row.try_get("holder_worker_pid")?;
        let holder_fte: Option<i32> = row.try_get("holder_fte_percent")?;
        if !position::in_establishment(&state) {
            continue;
        }
        let seat = Seat {
            cost_centre,
            state,
            budget_fte_percent,
            holding: match (holder, holder_fte) {
                (None, _) => Holding::Vacant,
                (Some(_), None) => Holding::HeldUnknown,
                (Some(_), Some(f)) => Holding::Held(f),
            },
        };
        let vacant = match position::gap(&seat).vacant {
            Fte::Known { percent: 0_i64 } => continue,
            Fte::Known { percent } => Some(percent),
            Fte::Unknown | Fte::Withheld => None,
        };

        // A salary basis costs people, and no one is paid for what is not held.
        let (cost_minor, currency) = match cost_basis.filter(|_| salary_visible) {
            Some(CostBasis::PostGrade) => (
                vacant
                    .and_then(|v| i32::try_from(v).ok())
                    .and_then(|percent| {
                        rules::post_grade_annual_minor(
                            grade_scale.as_deref(),
                            grade_band.as_deref(),
                            grade_pay_point,
                            percent,
                        )
                    }),
                scale_currency(grade_scale.as_deref()),
            ),
            Some(CostBasis::Salary) => (Some(0_i64), None),
            None => (None, None),
        };

        out.push(WorkforceRecord {
            role: None,
            job_title: Some(title),
            pay_band: grade_band,
            pay_point: grade_pay_point.map(|p| p.to_string()),
            fte_group: Some(fte_band_label(budget_fte_percent)),
            organizational_unit: None,
            cost_centre: Some(seat.cost_centre),
            engagement_basis: None,
            headcount: 0_usize,
            fte_centi: 0_i64,
            vacancy_centi: vacant,
            cost_minor,
            currency,
        });
    }
    Ok(out)
}

/// `POST /api/analysis/workforce` — allowlisted 1–3 dimension workforce analysis with
/// small-cell and complementary suppression (WPM-R256, WPM-D209).
#[debug_handler]
async fn analyze_workforce(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<WorkforceAnalysisPayload>,
) -> Result<Response> {
    let org = payload.organization.trim();
    if org.is_empty() {
        return Err(unprocessable("organization is required"));
    }
    ensure_org_in_scope(&ctx, &caller, org).await?;
    if !may_analyse(&caller) {
        return Err(forbidden(
            "workforce analysis is for HR, payroll, service, administrator and planning callers",
        ));
    }

    let min_group = payload.min_group.unwrap_or(DEFAULT_MIN_GROUP);
    if min_group < DEFAULT_MIN_GROUP {
        return Err(unprocessable(&format!(
            "min_group must be at least {DEFAULT_MIN_GROUP}"
        )));
    }

    let as_of = payload.as_of.unwrap_or_else(crate::dates::today);
    // Posts record their state now, not as it was or will be.
    let posts_undated = as_of != crate::dates::today();
    let query = AnalysisQuery {
        dimensions: payload.dimensions,
        measures: payload.measures,
        cost_basis: payload.cost_basis,
        min_group,
        filters: payload.filters,
        posts_undated,
    };
    ensure_valid(&rules::validate_query(&query))?;

    let obligations = auth::authorize_record(
        &caller,
        authentication_verifier::Action::Read,
        &BTreeMap::new(),
    )
    .map_err(record_rejection)?;
    let salary_visible = !obligations.iter().any(|o| o == "mask");

    let pool = db::pool(&ctx);
    let mut records =
        load_worker_records(pool, org, as_of, query.cost_basis, salary_visible).await?;
    if query.measures.contains(&Measure::Vacancy) && !posts_undated {
        records.extend(
            load_vacant_position_records(pool, org, query.cost_basis, salary_visible).await?,
        );
    }

    let table = rules::analyze(&query, &records, salary_visible)
        .map_err(|problems| unprocessable(&problems.join("; ")))?;

    let filter_dimensions: Vec<&'static str> = query.filters.keys().map(|d| d.as_str()).collect();
    let dimension_names: Vec<&'static str> = query.dimensions.iter().map(|d| d.as_str()).collect();

    let mut tx = pool.begin().await?;
    db::audit(
        &mut tx,
        "organization",
        Uuid::nil(),
        "workforce_analysis_read",
        caller.actor(),
        Some(json!({
            "organization": org,
            "as_of": as_of,
            "dimensions": dimension_names,
            "measures": query.measures,
            "cost_basis": query.cost_basis,
            "filter_dimensions": filter_dimensions,
            "min_group": table.min_group,
            "salary_visible": table.salary_visible,
        })),
    )
    .await?;
    tx.commit().await?;

    format::json(json!({
        "organization": org,
        "as_of": as_of,
        "dimensions": table.dimensions,
        "cost_basis": table.cost_basis,
        "salary_visible": table.salary_visible,
        "currency": table.currency,
        "min_group": table.min_group,
        "cells": table.cells,
        "marginals": table.marginals,
        "grand_total": table.grand_total,
    }))
}

/// The routes.
pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/analysis/workforce", post(analyze_workforce))
}
