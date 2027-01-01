//! Talent acquisition (WPM-R1–R3): requisitions, candidates,
//! applications + interviews, and onboarding checklists. Hiring an
//! application creates the Worker in one transaction (WPM-D9).

use super::{row_json, rows_json};
use crate::absent::AbsentIsEmpty as _;
use crate::sql_time::{SqlDate, SqlTimestamp};
use axa::extract::{Json, Path, Query};
use axa::prelude::*;
use jiff::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{ensure_valid, unprocessable};
use crate::auth::MaybeAuthUser;
use crate::db;
use crate::metrics::Metrics;
use crate::models::_entities::{
    applications, candidates, interviews, onboarding_items, requisitions,
};
use crate::models::records;
use crate::rules::{engagement, lifecycle, planning, requisition_history, tokens};
use crate::streaming;
use crate::validation::Problems;

/// The live requisition with this pid, else `404`.
async fn find_requisition(ctx: &AppContext, pid: Uuid) -> Result<requisitions::Model> {
    sqlx::query_as!(
        requisitions::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, organization_ref, department,
                  job_title, headcount, salary_min_minor, salary_max_minor, salary_currency, status, opened_on, filled_on,
                  deleted_at AS "deleted_at: _", programme_ref, basis, expected_duration_months
             FROM requisitions WHERE pid = $1 AND deleted_at IS NULL"#,
        pid,
    )
    .fetch_optional(db::pool(ctx))
    .await?
    .ok_or(Error::NotFound)
}

/// Lock a live requisition's row and read its state and headcount as they are now, else `404`.
async fn lock_requisition(conn: &mut sqlx::PgConnection, id: i32) -> Result<(String, i32)> {
    sqlx::query_as(
        "SELECT status, headcount FROM requisitions WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(conn)
    .await?
    .ok_or(Error::NotFound)
}

/// How many people are hired against a requisition.
async fn hired_count(conn: &mut sqlx::PgConnection, requisition: Uuid) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM applications
            WHERE requisition_pid = $1 AND deleted_at IS NULL AND stage = 'hired'"#,
        requisition,
    )
    .fetch_one(conn)
    .await?)
}

/// The live candidate with this pid, else `404`.
async fn find_candidate(ctx: &AppContext, pid: Uuid) -> Result<candidates::Model> {
    sqlx::query_as!(
        candidates::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, person_ref, display_name, email,
                  source, consent_until, deleted_at AS "deleted_at: _"
             FROM candidates WHERE pid = $1 AND deleted_at IS NULL"#,
        pid,
    )
    .fetch_optional(db::pool(ctx))
    .await?
    .ok_or(Error::NotFound)
}

/// The live application with this pid, else `404`.
async fn find_application(ctx: &AppContext, pid: Uuid) -> Result<applications::Model> {
    sqlx::query_as!(
        applications::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, requisition_pid, candidate_pid,
                  stage, notes, deleted_at AS "deleted_at: _"
             FROM applications WHERE pid = $1 AND deleted_at IS NULL"#,
        pid,
    )
    .fetch_optional(db::pool(ctx))
    .await?
    .ok_or(Error::NotFound)
}

/// `POST /api/requisitions` body.
#[derive(Debug, Deserialize)]
struct RequisitionPayload {
    organization_ref: String,
    department: String,
    job_title: String,
    #[serde(default = "default_headcount")]
    headcount: i32,
    #[serde(default)]
    salary_min_minor: Option<i64>,
    #[serde(default)]
    salary_max_minor: Option<i64>,
    #[serde(default)]
    salary_currency: Option<String>,
    /// The programme the post serves (`thing:` URN).
    #[serde(default)]
    programme_ref: Option<String>,
    /// `permanent` (default), `fixed_term`, `contractor` or `intern` (WPM-R82).
    #[serde(default = "default_basis")]
    basis: String,
    /// How long a basis that ends is expected to run, in calendar months.
    #[serde(default)]
    expected_duration_months: Option<i32>,
}

fn default_basis() -> String {
    "permanent".to_string()
}

/// `POST /api/candidates` body.
#[derive(Debug, Deserialize)]
struct CandidatePayload {
    display_name: String,
    email: String,
    source: String,
    #[serde(default)]
    person_ref: Option<String>,
    #[serde(default)]
    consent_until: Option<Date>,
}

/// `POST /api/requisitions/{pid}/applications` body.
#[derive(Debug, Deserialize)]
struct ApplicationPayload {
    candidate_pid: Uuid,
    #[serde(default)]
    notes: Option<String>,
}

/// `POST /api/applications/{pid}/stage` body. Moving to `hired`
/// requires the worker fields.
#[derive(Debug, Deserialize)]
struct StagePayload {
    to: String,
    /// Required on `hired`: the person URN for the new worker.
    #[serde(default)]
    person_ref: Option<String>,
    /// Required on `hired`: the worker number.
    #[serde(default)]
    worker_number: Option<String>,
    #[serde(default)]
    employment_type: Option<String>,
    #[serde(default)]
    fte_percent: Option<i32>,
    #[serde(default)]
    salary_minor: Option<i64>,
    #[serde(default)]
    salary_currency: Option<String>,
    #[serde(default)]
    hired_on: Option<Date>,
    /// The last day of the engagement (WPM-R79): required for `fixed_term` and
    /// `contractor`, refused for `permanent`.
    #[serde(default)]
    engagement_ends_on: Option<Date>,
}

/// `POST /api/applications/{pid}/interviews` body.
#[derive(Debug, Deserialize)]
struct InterviewPayload {
    scheduled_at: Timestamp,
    interviewer_ref: String,
    #[serde(default)]
    notes: Option<String>,
}

/// `PUT /api/interviews/{pid}` body (outcome).
#[derive(Debug, Deserialize)]
struct OutcomePayload {
    outcome: String,
    #[serde(default)]
    notes: Option<String>,
}

/// `POST /api/workers/{pid}/onboarding` body — add checklist items.
#[derive(Debug, Deserialize)]
struct OnboardingPayload {
    items: Vec<OnboardingItemPayload>,
}

/// One checklist item.
#[derive(Debug, Deserialize)]
struct OnboardingItemPayload {
    name: String,
    #[serde(default = "default_true")]
    mandatory: bool,
}

/// `POST /api/onboarding-items/{pid}/waive` body.
#[derive(Debug, Deserialize)]
struct WaivePayload {
    reason: String,
}

/// A `{pid}` reference response.
#[derive(Debug, Serialize)]
struct PidRef {
    pid: String,
}

const fn default_headcount() -> i32 {
    1
}
const fn default_true() -> bool {
    true
}

/// `POST /api/requisitions` — create in `draft`.
#[debug_handler]
async fn create_requisition(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<RequisitionPayload>,
) -> Result<Response> {
    let mut problems = Problems::new();
    problems.require_ref(
        "organization_ref",
        entity_ref::EntityType::Organization,
        &payload.organization_ref,
    );
    problems.require_text("department", &payload.department);
    problems.require_text("job_title", &payload.job_title);
    if payload.headcount < 1_i32 {
        problems.push("headcount must be at least 1".to_string());
    }
    if let (Some(min), Some(max)) = (payload.salary_min_minor, payload.salary_max_minor)
        && min > max
    {
        problems.push("salary_min_minor exceeds salary_max_minor".to_string());
    }
    problems.currency_opt("salary_currency", payload.salary_currency.as_deref());
    problems.ref_opt(
        "programme_ref",
        entity_ref::EntityType::Thing,
        payload.programme_ref.as_deref(),
    );
    if let Err(message) =
        planning::validate_requisition_basis(&payload.basis, payload.expected_duration_months)
    {
        problems.push(message);
    }
    ensure_valid(&problems.into_vec())?;
    super::ensure_org_writable(&ctx, &caller, &payload.organization_ref).await?;
    let today = crate::dates::today();
    let pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        "INSERT INTO requisitions (pid, organization_ref, department, job_title, headcount, salary_min_minor, salary_max_minor,
                                   salary_currency, status, programme_ref, basis, expected_duration_months)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'draft', $9, $10, $11)",
        pid,
        payload.organization_ref,
        payload.department,
        payload.job_title,
        payload.headcount,
        payload.salary_min_minor,
        payload.salary_max_minor,
        payload.salary_currency,
        payload.programme_ref,
        payload.basis,
        payload.expected_duration_months,
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO requisition_status_moves
             (requisition_pid, organization_ref, from_state, to_state, moved_on, start_known, recorded_by)
         VALUES ($1, $2, NULL, 'draft', $3, TRUE, $4)",
        pid,
        payload.organization_ref,
        SqlDate(today),
        caller.actor(),
    )
    .execute(&mut *tx)
    .await?;
    db::audit(&mut tx, "requisition", pid, "created", caller.actor(), None).await?;
    streaming::emit_in(
        &mut tx,
        "requisition",
        "created",
        &pid.to_string(),
        &payload.job_title,
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(PidRef {
        pid: pid.to_string(),
    })
}

/// `GET /api/requisitions` — active, filterable by `?status=`.
#[derive(Debug, Deserialize)]
struct RequisitionListParams {
    #[serde(default)]
    status: Option<String>,
}

#[debug_handler]
async fn list_requisitions(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Query(params): Query<RequisitionListParams>,
    page: super::Page,
) -> Result<Response> {
    let window = super::window(&page)?;
    let refs = super::list_scope(&ctx, &caller).await?;
    let (limit, offset) = window.bounds();
    let rows = sqlx::query_as!(
        requisitions::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, organization_ref, department,
                  job_title, headcount, salary_min_minor, salary_max_minor, salary_currency, status, opened_on, filled_on,
                  deleted_at AS "deleted_at: _", programme_ref, basis, expected_duration_months
             FROM requisitions
            WHERE deleted_at IS NULL AND ($1::text IS NULL OR status = $1)
              AND ($2::text[] IS NULL OR organization_ref = ANY($2))
            ORDER BY id
            LIMIT $3 OFFSET $4"#,
        params.status,
        refs.as_deref(),
        limit,
        offset,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let shown = rows_json(&rows)?;
    Ok(window.respond(shown))
}

/// `GET /api/requisitions/{pid}`.
#[debug_handler]
async fn get_requisition(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let requisition = find_requisition(&ctx, records::parse_pid(&pid)?).await?;
    super::ensure_org_writable(&ctx, &caller, &requisition.organization_ref).await?;
    format::json(row_json(&requisition)?)
}

/// The setting that adds the optional requisition stages (WPM-R292).
pub(crate) const OPTIONAL_STAGES_SETTING: &str =
    "WORKFORCE_PLANNING_MANAGEMENT_REQUISITION_OPTIONAL_STAGES";

/// Whether optional requisition stages (`proposed`, `funded`, `evaluating`) are turned on (WPM-R292).
/// Off by default for existing deployments per owner decision 2026-11-24.
fn optional_requisition_stages() -> bool {
    crate::settings::met_again(crate::settings::flag(OPTIONAL_STAGES_SETTING)).unwrap_or(false)
}

/// `POST /api/requisitions/{pid}/status` — one pipeline transition.
/// `filled` requires hired applications ≥ headcount (WPM-R1, WPM-R292).
#[derive(Debug, Deserialize)]
struct RequisitionStatusPayload {
    to: String,
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    decide_by: Option<Date>,
    #[serde(default)]
    funding_confirmed_by: Option<String>,
}

#[expect(
    clippy::too_many_lines,
    reason = "the audit is written out once per kind of move"
)]
#[debug_handler]
async fn requisition_status(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<RequisitionStatusPayload>,
) -> Result<Response> {
    let mut problems = Problems::new();
    problems.require_token("to", tokens::REQUISITION_STATUSES, &payload.to);
    ensure_valid(&problems.into_vec())?;
    let requisition = find_requisition(&ctx, records::parse_pid(&pid)?).await?;
    super::ensure_org_writable(&ctx, &caller, &requisition.organization_ref).await?;
    // Applicants are owed the pay range before the interview (Article 5 of the Pay Transparency Directive), so a
    // vacancy states it before it is opened.
    // Over the organization's home jurisdiction's chain (WPM-D153), else the setting, else on.
    let pay_range_required = if payload.to == "open" {
        let scope = super::jurisdictions::Scope::for_organization(
            crate::db::pool(&ctx),
            &requisition.organization_ref,
        )
        .await?;
        super::pay_information::pay_range_required(Some(&scope), crate::dates::today()).value
    } else {
        false
    };
    let title = requisition.job_title.clone();
    let today = crate::dates::today();
    let mut tx = db::pool(&ctx).begin().await?;
    let (from, headcount, salary_min_minor, salary_max_minor): (
        String,
        i32,
        Option<i64>,
        Option<i64>,
    ) = sqlx::query_as(
        "SELECT status, headcount, salary_min_minor, salary_max_minor
               FROM requisitions WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(requisition.id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    let optional_stages = optional_requisition_stages();
    let (has_linked_post, post_has_funding) = if payload.to == "funded" {
        let post_funding: Option<String> = sqlx::query_scalar!(
            "SELECT funding_kind FROM positions WHERE requisition_pid = $1 LIMIT 1",
            requisition.pid,
        )
        .fetch_optional(&mut *tx)
        .await?;
        match post_funding {
            Some(kind) => (true, !kind.trim().is_empty()),
            None => (false, false),
        }
    } else {
        (false, false)
    };
    requisition_history::check_move(
        &requisition_history::MoveCheck {
            from: &from,
            to: &payload.to,
            role: payload.role.as_deref(),
            reason: payload.reason.as_deref(),
            decide_by: payload.decide_by,
            funding_confirmed_by: payload.funding_confirmed_by.as_deref(),
            has_linked_post,
            post_has_funding,
        },
        today,
        optional_stages,
    )
    .map_err(|errs| unprocessable(&errs.join("; ")))?;
    if pay_range_required {
        crate::rules::pay_information::require_range(salary_min_minor, salary_max_minor)
            .map_err(|e| unprocessable(&e))?;
    }
    if payload.to == "filled" {
        let hired = hired_count(&mut tx, requisition.pid).await?;
        if hired < i64::from(headcount) {
            return Err(unprocessable(&format!(
                "cannot fill: {hired} hired of headcount {headcount}"
            )));
        }
    }
    let row = sqlx::query_as!(
        requisitions::Model,
        r#"UPDATE requisitions
              SET status = $2,
                  opened_on = CASE WHEN $4 THEN $3::date ELSE opened_on END,
                  filled_on = CASE WHEN $5 THEN $3::date ELSE filled_on END
            WHERE id = $1
        RETURNING created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, organization_ref, department,
                  job_title, headcount, salary_min_minor, salary_max_minor, salary_currency, status, opened_on, filled_on,
                  deleted_at AS "deleted_at: _", programme_ref, basis, expected_duration_months"#,
        requisition.id,
        payload.to,
        SqlDate(today),
        payload.to == "open",
        payload.to == "filled",
    )
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO requisition_status_moves
             (requisition_pid, organization_ref, from_state, to_state, moved_on, start_known,
              decided_by_role, reason, decide_by, funding_confirmed_by, recorded_by)
         VALUES ($1, $2, $3, $4, $5, TRUE, $6, $7, $8, $9, $10)",
        row.pid,
        row.organization_ref,
        from,
        payload.to,
        SqlDate(today),
        payload.role.as_deref().map(str::trim),
        payload.reason.as_deref(),
        payload.decide_by.map(SqlDate),
        payload.funding_confirmed_by.as_deref().map(str::trim),
        caller.actor(),
    )
    .execute(&mut *tx)
    .await?;
    let snapshot = Some(serde_json::json!({ "from": from, "to": payload.to }));
    // One literal action per kind of move.
    let kind = match payload.to.as_str() {
        "open" => {
            db::audit(
                &mut tx,
                "requisition",
                row.pid,
                "requisition_opened",
                caller.actor(),
                snapshot,
            )
            .await?;
            "requisition_opened"
        }
        "filled" => {
            db::audit(
                &mut tx,
                "requisition",
                row.pid,
                "requisition_filled",
                caller.actor(),
                snapshot,
            )
            .await?;
            "requisition_filled"
        }
        _ => {
            db::audit(
                &mut tx,
                "requisition",
                row.pid,
                "requisition_status_changed",
                caller.actor(),
                snapshot,
            )
            .await?;
            "requisition_status_changed"
        }
    };
    streaming::emit_in(
        &mut tx,
        "requisition",
        kind,
        &row.pid.to_string(),
        &title,
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(row_json(&row)?)
}

/// `POST /api/candidates`.
#[debug_handler]
async fn create_candidate(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<CandidatePayload>,
) -> Result<Response> {
    let mut problems = Problems::new();
    problems.require_text("display_name", &payload.display_name);
    problems.require_text("email", &payload.email);
    if !payload.email.contains('@') {
        problems.push("email must contain @".to_string());
    }
    problems.require_token("source", tokens::CANDIDATE_SOURCES, &payload.source);
    problems.ref_opt(
        "person_ref",
        entity_ref::EntityType::Person,
        payload.person_ref.as_deref(),
    );
    ensure_valid(&problems.into_vec())?;
    let pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        "INSERT INTO candidates (pid, person_ref, display_name, email, source, consent_until) VALUES ($1, $2, $3, $4, $5, $6)",
        pid,
        payload.person_ref,
        payload.display_name,
        payload.email,
        payload.source,
        payload.consent_until.map(SqlDate),
    )
    .execute(&mut *tx)
    .await?;
    db::audit(&mut tx, "candidate", pid, "created", caller.actor(), None).await?;
    streaming::emit_in(
        &mut tx,
        "candidate",
        "created",
        &pid.to_string(),
        "",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(PidRef {
        pid: pid.to_string(),
    })
}

/// `GET /api/candidates` — the pool. Consent-expired candidates are
/// **excluded** (WPM-D8); `?expired=1` lists only the purge queue.
#[derive(Debug, Deserialize)]
struct CandidateListParams {
    #[serde(default)]
    expired: Option<String>,
}

#[debug_handler]
async fn list_candidates(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Query(params): Query<CandidateListParams>,
    page: super::Page,
) -> Result<Response> {
    let window = super::window(&page)?;
    let (limit, offset) = window.bounds();
    let refs = super::list_scope(&ctx, &caller).await?;
    let expired_only = params
        .expired
        .as_deref()
        .is_some_and(|v| v == "1" || v == "true");
    // Filtered before the page is cut, so a page is full while there is more to show (WPM-T785).
    let rows = sqlx::query_as!(
        candidates::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, person_ref, display_name, email,
                  source, consent_until, deleted_at AS "deleted_at: _"
             FROM candidates c
            WHERE deleted_at IS NULL AND (consent_until IS NOT NULL AND consent_until < $1) = $2
              AND ($3::text[] IS NULL OR EXISTS (
                    SELECT 1 FROM applications a
                      JOIN requisitions r ON r.pid = a.requisition_pid AND r.deleted_at IS NULL
                     WHERE a.candidate_pid = c.pid AND a.deleted_at IS NULL AND r.organization_ref = ANY($3)))
            ORDER BY id
            LIMIT $4 OFFSET $5"#,
        SqlDate(crate::dates::today()),
        expired_only,
        refs.as_deref(),
        limit,
        offset,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let shown = rows_json(&rows)?;
    Ok(window.respond(shown))
}

/// `POST /api/requisitions/{pid}/applications` — apply a candidate.
#[debug_handler]
async fn create_application(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<ApplicationPayload>,
) -> Result<Response> {
    let requisition = find_requisition(&ctx, records::parse_pid(&pid)?).await?;
    super::ensure_org_writable(&ctx, &caller, &requisition.organization_ref).await?;
    let candidate = find_candidate(&ctx, payload.candidate_pid).await?;
    let today = crate::dates::today();
    if candidate.consent_until.is_some_and(|until| until < today) {
        return Err(unprocessable("candidate consent has expired"));
    }
    let mut problems = Problems::new();
    problems.cap_opt("notes", payload.notes.as_deref());
    ensure_valid(&problems.into_vec())?;
    let app_pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    // Judged on the requisition as it is under its lock, which also puts two applications at once in order (WPM-R324).
    let (status, _) = lock_requisition(&mut tx, requisition.id).await?;
    if !lifecycle::HIRING.contains(&status.as_str()) {
        return Err(unprocessable(&format!(
            "requisition is {status} and not accepting applications"
        )));
    }
    let applied = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM applications
                           WHERE requisition_pid = $1 AND candidate_pid = $2 AND deleted_at IS NULL
                             AND stage NOT IN ('rejected', 'withdrawn')) AS "applied!""#,
        requisition.pid,
        candidate.pid,
    )
    .fetch_one(&mut *tx)
    .await?;
    if applied {
        return Err(unprocessable(
            "the candidate already has an application for this requisition",
        ));
    }
    sqlx::query!(
        "INSERT INTO applications (pid, requisition_pid, candidate_pid, stage, notes) VALUES ($1, $2, $3, 'received', $4)",
        app_pid,
        requisition.pid,
        candidate.pid,
        payload.notes,
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "application",
        app_pid,
        "created",
        caller.actor(),
        None,
    )
    .await?;
    streaming::emit_in(
        &mut tx,
        "application",
        "created",
        &app_pid.to_string(),
        "",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(PidRef {
        pid: app_pid.to_string(),
    })
}

/// `GET /api/requisitions/{pid}/applications`.
#[debug_handler]
async fn list_applications(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let requisition = find_requisition(&ctx, records::parse_pid(&pid)?).await?;
    super::ensure_org_writable(&ctx, &caller, &requisition.organization_ref).await?;
    let rows = sqlx::query_as!(
        applications::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, requisition_pid, candidate_pid,
                  stage, notes, deleted_at AS "deleted_at: _"
             FROM applications WHERE requisition_pid = $1 AND deleted_at IS NULL ORDER BY id"#,
        requisition.pid,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    format::json(rows_json(&rows)?)
}

/// `POST /api/applications/{pid}/stage` — one stage transition.
/// `hired` creates the Worker (onboarding status) **in the same
/// transaction** (WPM-R2, WPM-D9) and emits `worker_hired`.
#[expect(
    clippy::too_many_lines,
    reason = "one linear stage walk incl. the in-tx hire"
)]
#[debug_handler]
async fn application_stage(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<StagePayload>,
) -> Result<Response> {
    let mut problems = Problems::new();
    problems.require_token("to", tokens::APPLICATION_STAGES, &payload.to);
    ensure_valid(&problems.into_vec())?;
    let application = find_application(&ctx, records::parse_pid(&pid)?).await?;
    let requisition = find_requisition(&ctx, application.requisition_pid).await?;
    super::ensure_org_writable(&ctx, &caller, &requisition.organization_ref).await?;
    let candidate = find_candidate(&ctx, application.candidate_pid).await?;

    let mut tx = db::pool(&ctx).begin().await?;
    let from: String = sqlx::query_scalar(
        "SELECT stage FROM applications WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(application.id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    lifecycle::check("application", lifecycle::APPLICATION, &from, &payload.to)
        .map_err(|e| unprocessable(&e))?;
    if payload.to == "hired" {
        // The requisition is judged under its lock, so two hires at once cannot both take the last place (WPM-R324).
        let (status, headcount) = lock_requisition(&mut tx, requisition.id).await?;
        let hired = hired_count(&mut tx, requisition.pid).await?;
        lifecycle::check_hire(&status, headcount, hired).map_err(|e| unprocessable(&e))?;
    }
    let stage = sqlx::query_scalar!(
        "UPDATE applications SET stage = $2 WHERE id = $1 RETURNING stage",
        application.id,
        payload.to,
    )
    .fetch_one(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "application",
        application.pid,
        "application_staged",
        caller.actor(),
        Some(serde_json::json!({ "from": from, "to": payload.to })),
    )
    .await?;
    streaming::emit_in(
        &mut tx,
        "application",
        "application_staged",
        &application.pid.to_string(),
        "",
        caller.actor(),
        Some(serde_json::json!({ "from": from, "to": payload.to })),
    )
    .await?;

    let mut worker_pid = None;
    if payload.to == "hired" {
        let person_ref = payload
            .person_ref
            .clone()
            .or_else(|| candidate.person_ref.clone())
            .ok_or_else(|| {
                unprocessable("hiring requires person_ref (on the payload or the candidate)")
            })?;
        let worker_number = payload
            .worker_number
            .clone()
            .ok_or_else(|| unprocessable("hiring requires worker_number"))?;
        let mut problems = Problems::new();
        problems.require_ref("person_ref", entity_ref::EntityType::Person, &person_ref);
        problems.require_text("worker_number", &worker_number);
        // The hire carries the requisition's basis, and the end it implies, unless told otherwise.
        let employment_type = payload
            .employment_type
            .clone()
            .unwrap_or_else(|| requisition.basis.clone());
        problems.require_token(
            "employment_type",
            tokens::EMPLOYMENT_TYPES,
            &employment_type,
        );
        let hired_on = payload.hired_on.unwrap_or_else(crate::dates::today);
        let engagement_ends_on = payload.engagement_ends_on.or_else(|| {
            (employment_type == requisition.basis)
                .then_some(requisition.expected_duration_months)
                .flatten()
                .and_then(|months| planning::end_from_duration(hired_on, months))
        });
        if engagement::Basis::parse(&employment_type).is_some()
            && let Err(message) =
                engagement::validate_end_date(&employment_type, hired_on, engagement_ends_on)
        {
            problems.push(message);
        }
        let fte_percent = payload.fte_percent.unwrap_or(100_i32);
        problems.employment_figures(
            Some(fte_percent),
            payload.salary_minor,
            payload.salary_currency.as_deref(),
        );
        ensure_valid(&problems.into_vec())?;
        let hire = Uuid::new_v4();
        sqlx::query!(
            "INSERT INTO workers (pid, person_ref, organization_ref, worker_number, display_name, status, employment_type,
                                  fte_percent, department, job_title, salary_minor, salary_currency, hired_on, engagement_ends_on)
             VALUES ($1, $2, $3, $4, $5, 'onboarding', $6, $7, $8, $9, $10, $11, $12, $13)",
            hire,
            person_ref,
            requisition.organization_ref,
            worker_number,
            candidate.display_name,
            employment_type,
            fte_percent,
            requisition.department,
            requisition.job_title,
            payload.salary_minor,
            payload.salary_currency,
            SqlDate(hired_on),
            engagement_ends_on.map(SqlDate),
        )
        .execute(&mut *tx)
        .await?;
        db::audit(
            &mut tx,
            "worker",
            hire,
            "worker_hired",
            caller.actor(),
            Some(serde_json::json!({
                "application_pid": application.pid, "department": requisition.department,
            })),
        )
        .await?;
        streaming::emit_in(
            &mut tx,
            "worker",
            "worker_hired",
            &hire.to_string(),
            &worker_number,
            caller.actor(),
            Some(crate::rules::bridge::handoff_data(
                &person_ref,
                &requisition.organization_ref,
                hired_on,
            )),
        )
        .await?;
        // The applicant record is this person's from here on, so that erasing them reaches it (WPM-D296).
        sqlx::query("UPDATE candidates SET person_ref = $2 WHERE id = $1")
            .bind(candidate.id)
            .bind(&person_ref)
            .execute(&mut *tx)
            .await?;
        worker_pid = Some(hire);
    }
    tx.commit().await?;
    if worker_pid.is_some() {
        Metrics::global().worker_hired_total.inc();
    }
    format::json(serde_json::json!({
        "pid": application.pid, "stage": stage, "worker_pid": worker_pid,
    }))
}

/// `POST /api/applications/{pid}/interviews`.
#[debug_handler]
async fn create_interview(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<InterviewPayload>,
) -> Result<Response> {
    let application = find_application(&ctx, records::parse_pid(&pid)?).await?;
    let requisition = find_requisition(&ctx, application.requisition_pid).await?;
    super::ensure_org_writable(&ctx, &caller, &requisition.organization_ref).await?;
    let mut problems = Problems::new();
    problems.require_ref(
        "interviewer_ref",
        entity_ref::EntityType::Worker,
        &payload.interviewer_ref,
    );
    problems.cap_opt("notes", payload.notes.as_deref());
    ensure_valid(&problems.into_vec())?;
    let interview = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        "INSERT INTO interviews (pid, application_pid, scheduled_at, interviewer_ref, outcome, notes)
         VALUES ($1, $2, $3, $4, 'pending', $5)",
        interview,
        application.pid,
        SqlTimestamp(payload.scheduled_at),
        payload.interviewer_ref,
        payload.notes,
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "interview",
        interview,
        "created",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(PidRef {
        pid: interview.to_string(),
    })
}

/// `GET /api/applications/{pid}/interviews`.
#[debug_handler]
async fn list_interviews(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let application = find_application(&ctx, records::parse_pid(&pid)?).await?;
    let requisition = find_requisition(&ctx, application.requisition_pid).await?;
    super::ensure_org_writable(&ctx, &caller, &requisition.organization_ref).await?;
    let rows = sqlx::query_as!(
        interviews::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, application_pid,
                  scheduled_at AS "scheduled_at: _", interviewer_ref, outcome, notes, deleted_at AS "deleted_at: _"
             FROM interviews WHERE application_pid = $1 AND deleted_at IS NULL ORDER BY id"#,
        application.pid,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    format::json(rows_json(&rows)?)
}

/// `PUT /api/interviews/{pid}` — record the outcome.
#[debug_handler]
async fn interview_outcome(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<OutcomePayload>,
) -> Result<Response> {
    let mut problems = Problems::new();
    problems.require_token("outcome", tokens::INTERVIEW_OUTCOMES, &payload.outcome);
    problems.cap_opt("notes", payload.notes.as_deref());
    ensure_valid(&problems.into_vec())?;
    let pid = records::parse_pid(&pid)?;
    let (id, application_pid): (i32, Uuid) = sqlx::query_as(
        "SELECT id, application_pid FROM interviews WHERE pid = $1 AND deleted_at IS NULL",
    )
    .bind(pid)
    .fetch_optional(db::pool(&ctx))
    .await?
    .ok_or(Error::NotFound)?;
    let application = find_application(&ctx, application_pid).await?;
    let requisition = find_requisition(&ctx, application.requisition_pid).await?;
    super::ensure_org_writable(&ctx, &caller, &requisition.organization_ref).await?;
    let mut tx = db::pool(&ctx).begin().await?;
    // Notes left out stay as recorded.
    let row = sqlx::query_as!(
        interviews::Model,
        r#"UPDATE interviews SET outcome = $2, notes = COALESCE($3, notes) WHERE id = $1
           RETURNING created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, application_pid,
                     scheduled_at AS "scheduled_at: _", interviewer_ref, outcome, notes, deleted_at AS "deleted_at: _""#,
        id,
        payload.outcome,
        payload.notes,
    )
    .fetch_one(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "interview",
        row.pid,
        "updated",
        caller.actor(),
        Some(serde_json::json!({ "outcome": row.outcome })),
    )
    .await?;
    tx.commit().await?;
    format::json(row_json(&row)?)
}

/// `POST /api/workers/{pid}/onboarding` — add checklist items.
#[debug_handler]
async fn add_onboarding(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<OnboardingPayload>,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    super::ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    let mut problems = Problems::new();
    if payload.items.is_empty() {
        problems.push("items must be non-empty".to_string());
    }
    if payload.items.len() > 64 {
        problems.push("items exceeds 64 entries".to_string());
    }
    for item in &payload.items {
        problems.require_text("items[].name", &item.name);
    }
    ensure_valid(&problems.into_vec())?;
    let mut tx = db::pool(&ctx).begin().await?;
    let mut pids = Vec::with_capacity(payload.items.len());
    for item in &payload.items {
        let pid = Uuid::new_v4();
        sqlx::query!(
            "INSERT INTO onboarding_items (pid, worker_pid, name, mandatory, status) VALUES ($1, $2, $3, $4, 'pending')",
            pid,
            worker.pid,
            item.name,
            item.mandatory,
        )
        .execute(&mut *tx)
        .await?;
        pids.push(pid.to_string());
    }
    db::audit(
        &mut tx,
        "worker",
        worker.pid,
        "onboarding_items_added",
        caller.actor(),
        Some(serde_json::json!({ "count": pids.len() })),
    )
    .await?;
    tx.commit().await?;
    format::json(serde_json::json!({ "pids": pids }))
}

/// Every column of an onboarding item, for loading into its model.
async fn onboarding_of(ctx: &AppContext, worker: Uuid) -> Result<Vec<onboarding_items::Model>> {
    Ok(sqlx::query_as!(
        onboarding_items::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, name, mandatory, status,
                  waived_reason, completed_at AS "completed_at: _", deleted_at AS "deleted_at: _"
             FROM onboarding_items WHERE worker_pid = $1 AND deleted_at IS NULL ORDER BY id"#,
        worker,
    )
    .fetch_all(db::pool(ctx))
    .await?)
}

/// `GET /api/workers/{pid}/onboarding`.
#[debug_handler]
async fn list_onboarding(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    super::ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    format::json(crate::controllers::rows_json(
        &onboarding_of(&ctx, worker.pid).await?,
    )?)
}

/// Shared item-transition body for complete/waive.
async fn finish_item(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    pid: &str,
    status: &str,
    reason: Option<String>,
) -> Result<Response> {
    let (item_id, worker_pid): (i32, Uuid) = sqlx::query_as(
        "SELECT id, worker_pid FROM onboarding_items WHERE pid = $1 AND deleted_at IS NULL",
    )
    .bind(records::parse_pid(pid)?)
    .fetch_optional(db::pool(ctx))
    .await?
    .ok_or(Error::NotFound)?;
    let worker = records::worker_by_pid(ctx, worker_pid).await?;
    super::ensure_worker_in_scope(ctx, caller, &worker).await?;
    let mut tx = db::pool(ctx).begin().await?;
    let current_status: String = sqlx::query_scalar(
        "SELECT status FROM onboarding_items WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(item_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    if current_status != "pending" {
        return Err(unprocessable(&format!("item is already {current_status}")));
    }
    let row = sqlx::query_as!(
        onboarding_items::Model,
        r#"UPDATE onboarding_items SET status = $2, waived_reason = $3, completed_at = $4 WHERE id = $1
           RETURNING created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, name, mandatory,
                     status, waived_reason, completed_at AS "completed_at: _", deleted_at AS "deleted_at: _""#,
        item_id,
        status,
        reason,
        SqlTimestamp(Timestamp::now()),
    )
    .fetch_one(&mut *tx)
    .await?;
    let snapshot = reason.map(|r| serde_json::json!({ "reason": r }));
    // One literal action per way an item is finished.
    if status == "waived" {
        db::audit(
            &mut tx,
            "onboarding_item",
            row.pid,
            "onboarding_item_waived",
            caller.actor(),
            snapshot,
        )
        .await?;
    } else {
        db::audit(
            &mut tx,
            "onboarding_item",
            row.pid,
            "onboarding_item_complete",
            caller.actor(),
            snapshot,
        )
        .await?;
    }
    streaming::emit_in(
        &mut tx,
        "onboarding_item",
        "onboarding_item_completed",
        &row.pid.to_string(),
        &row.name,
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(row_json(&row)?)
}

/// `POST /api/onboarding-items/{pid}/complete`.
#[debug_handler]
async fn complete_item(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    finish_item(&ctx, &caller, &pid, "complete", None).await
}

/// `POST /api/onboarding-items/{pid}/waive` — waive with a recorded
/// reason (WPM-R3).
#[debug_handler]
async fn waive_item(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<WaivePayload>,
) -> Result<Response> {
    if payload.reason.trim().is_empty() {
        return Err(unprocessable("a waive requires a reason"));
    }
    finish_item(&ctx, &caller, &pid, "waived", Some(payload.reason)).await
}

/// `GET /api/requisitions/{pid}/history` — append-only status history and stage durations (WPM-R292, WPM-D234).
#[debug_handler]
async fn get_requisition_history(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let requisition = find_requisition(&ctx, records::parse_pid(&pid)?).await?;
    super::ensure_org_writable(&ctx, &caller, &requisition.organization_ref).await?;
    let rows = sqlx::query!(
        r#"SELECT id, from_state, to_state, moved_on AS "moved_on: SqlDate", start_known,
                  decided_by_role, reason, decide_by AS "decide_by: SqlDate", funding_confirmed_by
             FROM requisition_status_moves
            WHERE requisition_pid = $1
            ORDER BY id"#,
        requisition.pid,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let domain_moves: Vec<requisition_history::Move> = rows
        .iter()
        .map(|r| requisition_history::Move {
            from_state: r.from_state.clone(),
            to_state: r.to_state.clone(),
            moved_on: r.moved_on.get(),
            start_known: r.start_known,
            reason: r.reason.clone(),
            decide_by: r.decide_by.map(SqlDate::get),
        })
        .collect();
    let timing = requisition_history::stage_durations(&domain_moves, crate::dates::today());
    let moves: Vec<serde_json::Value> = rows
        .iter()
        .map(|r| {
            serde_json::json!({
                "from": r.from_state,
                "to": r.to_state,
                "moved_on": r.moved_on.get().to_string(),
                "start_known": r.start_known,
                "role": r.decided_by_role,
                "reason": r.reason,
                "decide_by": r.decide_by.map(|d| d.get().to_string()),
                "funding_confirmed_by": r.funding_confirmed_by,
            })
        })
        .collect();
    format::json(serde_json::json!({
        "requisition_pid": requisition.pid,
        "status": requisition.status,
        "moves": moves,
        "timing": timing,
    }))
}

#[derive(Debug, Deserialize)]
struct PipelineMetricsQuery {
    organization: String,
}

/// `GET /api/requisitions/pipeline-metrics?organization=` — WPM-R292 measures: funded-unfilled by stage,
/// proposed waiting, returns by stage with reasons, and cancelled counts beside them (WPM-D235). No person names.
#[debug_handler]
async fn requisition_pipeline_metrics(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Query(query): Query<PipelineMetricsQuery>,
) -> Result<Response> {
    let org = query.organization.trim();
    if org.is_empty() {
        return Err(unprocessable("organization is required"));
    }
    super::ensure_org_writable(&ctx, &caller, org).await?;
    let req_rows = sqlx::query!(
        "SELECT pid, status, headcount FROM requisitions
          WHERE organization_ref = $1 AND deleted_at IS NULL
          ORDER BY id",
        org,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let move_rows = sqlx::query!(
        r#"SELECT requisition_pid, from_state, to_state, moved_on AS "moved_on: SqlDate",
                  start_known, reason, decide_by AS "decide_by: SqlDate"
             FROM requisition_status_moves
            WHERE organization_ref = $1
            ORDER BY id"#,
        org,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let mut moves_by_req: std::collections::HashMap<Uuid, Vec<requisition_history::Move>> =
        std::collections::HashMap::new();
    for m in move_rows {
        moves_by_req
            .entry(m.requisition_pid)
            .or_default()
            .push(requisition_history::Move {
                from_state: m.from_state,
                to_state: m.to_state,
                moved_on: m.moved_on.get(),
                start_known: m.start_known,
                reason: m.reason,
                decide_by: m.decide_by.map(SqlDate::get),
            });
    }
    let inputs: Vec<requisition_history::PipelineRequisition> = req_rows
        .into_iter()
        .map(|r| requisition_history::PipelineRequisition {
            status: r.status,
            headcount: r.headcount,
            moves: moves_by_req.remove(&r.pid).or_empty(),
        })
        .collect();
    let measures = requisition_history::summarize_pipeline(&inputs, crate::dates::today());
    format::json(measures)
}

/// The acquisition routes.
pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/requisitions", post(create_requisition))
        .add("/requisitions", get(list_requisitions))
        .add(
            "/requisitions/pipeline-metrics",
            get(requisition_pipeline_metrics),
        )
        .add("/requisitions/{pid}", get(get_requisition))
        .add("/requisitions/{pid}/history", get(get_requisition_history))
        .add("/requisitions/{pid}/status", post(requisition_status))
        .add("/requisitions/{pid}/applications", post(create_application))
        .add("/requisitions/{pid}/applications", get(list_applications))
        .add("/candidates", post(create_candidate))
        .add("/candidates", get(list_candidates))
        .add("/applications/{pid}/stage", post(application_stage))
        .add("/applications/{pid}/interviews", post(create_interview))
        .add("/applications/{pid}/interviews", get(list_interviews))
        .add("/interviews/{pid}", put(interview_outcome))
        .add("/workers/{pid}/onboarding", post(add_onboarding))
        .add("/workers/{pid}/onboarding", get(list_onboarding))
        .add("/onboarding-items/{pid}/complete", post(complete_item))
        .add("/onboarding-items/{pid}/waive", post(waive_item))
}
