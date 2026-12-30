//! **Combined-dimension workforce analysis** (`POST /api/analysis/workforce`, WPM-R256, WPM-D209, WPM-T568).
//!
//! Allowlisted 1–3 dimension query over headcount, FTE, vacancy, and optional cost, with
//! small-cell + fixed-point complementary suppression in [`crate::rules::workforce_analysis`].
//! Cost is withheld whenever the caller's ABAC obligations mask salaries. Every call is audited
//! with its dimensions, measures, and filter keys — never its cells or filter values.

use std::collections::BTreeMap;

use axa::extract::Json;
use axa::prelude::*;
use jiff::civil::Date;
use serde::Deserialize;
use serde_json::json;
use sqlx::Row as _;
use uuid::Uuid;

use super::{ensure_org_in_scope, ensure_valid, record_rejection, unprocessable};
use crate::auth::{self, MaybeAuthUser};
use crate::db;
use crate::rules::workforce_analysis::{
    self as rules, AnalysisQuery, CostBasis, DEFAULT_MIN_GROUP, Dimension, Measure, WorkforceRecord,
};
use crate::sql_time::SqlDate;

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
                a.job_role, a.cost_centre, a.grade_scale, a.grade_band, a.grade_pay_point,
                pp.scale_id AS holder_scale, pp.band AS holder_band, pp.step AS holder_step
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
            AND (w.terminated_on IS NULL OR w.terminated_on >= $2)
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
        let job_role: Option<String> = row.try_get("job_role")?;
        let cost_centre: Option<String> = row.try_get("cost_centre")?;
        let grade_scale: Option<String> = row.try_get("grade_scale")?;
        let grade_band: Option<String> = row.try_get("grade_band")?;
        let grade_pay_point: Option<i32> = row.try_get("grade_pay_point")?;
        let holder_scale: Option<String> = row.try_get("holder_scale")?;
        let holder_band: Option<String> = row.try_get("holder_band")?;
        let holder_step: Option<i32> = row.try_get("holder_step")?;

        let scale = grade_scale.as_deref().or(holder_scale.as_deref());
        let band = grade_band.clone().or(holder_band);
        let point = grade_pay_point.or(holder_step);

        let cost_minor = if salary_visible {
            match cost_basis {
                Some(CostBasis::Salary) => salary_minor,
                Some(CostBasis::PostGrade) => {
                    rules::post_grade_annual_minor(scale, band.as_deref(), point, fte_percent)
                }
                None => None,
            }
        } else {
            None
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
            vacancy_centi: 0_i64,
            cost_minor,
        });
    }
    Ok(out)
}

async fn load_vacant_position_records(
    pool: &sqlx::PgPool,
    org: &str,
    cost_basis: Option<CostBasis>,
    salary_visible: bool,
) -> Result<Vec<WorkforceRecord>> {
    let rows = sqlx::query(
        "SELECT cost_centre, title, budget_fte_percent, grade_scale, grade_band, grade_pay_point
           FROM positions
          WHERE organization_ref = $1
            AND holder_worker_pid IS NULL
            AND state IN ('approved', 'open', 'frozen')
          ORDER BY id",
    )
    .bind(org)
    .fetch_all(pool)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let cost_centre: String = row.try_get("cost_centre")?;
        let title: String = row.try_get("title")?;
        let budget_fte_percent: i32 = row.try_get("budget_fte_percent")?;
        let grade_scale: Option<String> = row.try_get("grade_scale")?;
        let grade_band: Option<String> = row.try_get("grade_band")?;
        let grade_pay_point: Option<i32> = row.try_get("grade_pay_point")?;

        let cost_minor = if salary_visible && cost_basis == Some(CostBasis::PostGrade) {
            rules::post_grade_annual_minor(
                grade_scale.as_deref(),
                grade_band.as_deref(),
                grade_pay_point,
                budget_fte_percent,
            )
        } else {
            None
        };

        out.push(WorkforceRecord {
            role: None,
            job_title: Some(title),
            pay_band: grade_band,
            pay_point: grade_pay_point.map(|p| p.to_string()),
            fte_group: Some(fte_band_label(budget_fte_percent)),
            organizational_unit: None,
            cost_centre: Some(cost_centre),
            engagement_basis: None,
            headcount: 0_usize,
            fte_centi: 0_i64,
            vacancy_centi: i64::from(budget_fte_percent),
            cost_minor,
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

    let min_group = payload.min_group.unwrap_or(DEFAULT_MIN_GROUP);
    if min_group < DEFAULT_MIN_GROUP {
        return Err(unprocessable(&format!(
            "min_group must be at least {DEFAULT_MIN_GROUP}"
        )));
    }

    let query = AnalysisQuery {
        dimensions: payload.dimensions,
        measures: payload.measures,
        cost_basis: payload.cost_basis,
        min_group,
    };
    ensure_valid(&rules::validate_query(&query))?;

    let obligations = auth::authorize_record(
        &caller,
        authentication_verifier::Action::Read,
        &BTreeMap::new(),
    )
    .map_err(record_rejection)?;
    let salary_visible = !obligations.iter().any(|o| o == "mask");

    let as_of = payload.as_of.unwrap_or_else(crate::dates::today);
    let pool = db::pool(&ctx);
    let mut records =
        load_worker_records(pool, org, as_of, query.cost_basis, salary_visible).await?;
    if query.measures.contains(&Measure::Vacancy) {
        records.extend(
            load_vacant_position_records(pool, org, query.cost_basis, salary_visible).await?,
        );
    }

    let filtered: Vec<WorkforceRecord> = if payload.filters.is_empty() {
        records
    } else {
        records
            .into_iter()
            .filter(|rec| rec.matches_filters(&payload.filters))
            .collect()
    };

    let table = rules::analyze(&query, &filtered, salary_visible)
        .map_err(|problems| unprocessable(&problems.join("; ")))?;

    let filter_dimensions: Vec<&'static str> =
        payload.filters.keys().map(|d| d.as_str()).collect();
    let dimension_names: Vec<&'static str> =
        query.dimensions.iter().map(|d| d.as_str()).collect();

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
