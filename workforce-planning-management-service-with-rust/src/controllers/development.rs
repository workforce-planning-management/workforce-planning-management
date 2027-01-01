//! Talent development (WPM-R10–R12): review cycles / reviews / goals
//! / feedback, training enrollments over the course registry, and
//! succession plans with the gap report. Review content is
//! high-sensitivity: reads are audited (WPM-D7).

use super::{row_json, rows_json};
use crate::absent::AbsentIsEmpty as _;
use axa::extract::{Json, Path, Query};
use axa::prelude::*;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::allocations::is_hr;
use super::individual_goals::is_reviewer;
use super::{ensure_valid, unprocessable};
use crate::auth::MaybeAuthUser;
use crate::db;
use crate::models::_entities::{
    feedback_entries, goals, review_cycles, reviews, succession_candidates, succession_plans,
    training_enrollments, worker_goals, workers,
};
use crate::models::records;
use crate::rules::career::is_self;
use crate::rules::{lifecycle, tokens};
use crate::sql_time::SqlDate;
use crate::streaming;
use crate::validation::Problems;

/// The live review cycle with this pid, else a 404.
async fn find_review_cycle(ctx: &AppContext, pid: Uuid) -> Result<review_cycles::Model> {
    sqlx::query_as!(
        review_cycles::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, name, period_start, period_end, status,
                  deleted_at AS "deleted_at: _"
             FROM review_cycles WHERE pid = $1 AND deleted_at IS NULL"#,
        pid,
    )
    .fetch_optional(db::pool(ctx))
    .await?
    .ok_or(Error::NotFound)
}

/// The live performance review with this pid, else a 404. A PADR answers only in `padr.rs`.
async fn find_review(ctx: &AppContext, pid: Uuid) -> Result<reviews::Model> {
    sqlx::query_as!(
        reviews::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, cycle_pid, kind, worker_pid,
                  reviewer_ref, status, rating, content, deleted_at AS "deleted_at: _"
             FROM reviews WHERE pid = $1 AND kind = 'performance' AND deleted_at IS NULL"#,
        pid,
    )
    .fetch_optional(db::pool(ctx))
    .await?
    .ok_or(Error::NotFound)
}

/// The review's lock, refused once it is shared: its goals and feedback are then what the person was shown, and stay so (WPM-R10).
async fn lock_unshared(tx: &mut sqlx::PgConnection, id: i32) -> Result<()> {
    let status: String = sqlx::query_scalar(
        "SELECT status FROM reviews WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(tx)
    .await?
    .ok_or(Error::NotFound)?;
    if status == "shared" {
        return Err(unprocessable(
            "the review has been shared, so its goals and feedback no longer change",
        ));
    }
    Ok(())
}

/// Whether the caller may read what a review says before it is shared: its reviewer and HR of the organization (WPM-R10). The
/// person reviewed may not, HR or not, and neither may their other managers. With enforcement off there is no caller to ask.
async fn reads_unshared(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    review: &reviews::Model,
    worker: &workers::Model,
) -> Result<bool> {
    if !crate::auth::require_auth() {
        return Ok(true);
    }
    let Some(claims) = caller.claims() else {
        return Ok(false);
    };
    if is_self(&claims.sub, &worker.person_ref) {
        return Ok(false);
    }
    Ok(is_hr(ctx, claims, &worker.organization_ref).await?
        || is_reviewer(ctx, caller, review).await?)
}

/// A review without what it says: the rating and the text.
fn without_content(mut review: reviews::Model) -> reviews::Model {
    review.content = None;
    review.rating = None;
    review
}

/// The live training enrolment with this pid, else a 404.
async fn find_training_enrollment(
    ctx: &AppContext,
    pid: Uuid,
) -> Result<training_enrollments::Model> {
    sqlx::query_as!(
        training_enrollments::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, course_ref, status,
                  completed_on, certificate_expires_on, deleted_at AS "deleted_at: _"
             FROM training_enrollments WHERE pid = $1 AND deleted_at IS NULL"#,
        pid,
    )
    .fetch_optional(db::pool(ctx))
    .await?
    .ok_or(Error::NotFound)
}

/// The live succession plan with this pid, else a 404.
async fn find_succession_plan(ctx: &AppContext, pid: Uuid) -> Result<succession_plans::Model> {
    sqlx::query_as!(
        succession_plans::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, role_title, department, criticality,
                  incumbent_pid, risk_of_loss, vacancy_expected_on, deleted_at AS "deleted_at: _"
             FROM succession_plans WHERE pid = $1 AND deleted_at IS NULL"#,
        pid,
    )
    .fetch_optional(db::pool(ctx))
    .await?
    .ok_or(Error::NotFound)
}

/// Freeze the goals of a review as it is shared (WPM-D165): each goal in the cycle's period gets a snapshot beside its outcomes,
/// in the transaction that shares it.
async fn freeze_review_goals(
    connection: &mut sqlx::PgConnection,
    review: &reviews::Model,
) -> Result<()> {
    let Some(cycle_pid) = review.cycle_pid else {
        return Ok(());
    };
    let Some(cycle) = sqlx::query!(
        "SELECT period_start, period_end FROM review_cycles WHERE pid = $1 LIMIT 1",
        cycle_pid,
    )
    .fetch_optional(&mut *connection)
    .await?
    else {
        return Ok(());
    };
    let goals = sqlx::query_as!(
        worker_goals::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, organization_ref, title,
                  description, period_start, period_end, status, proposed_by, agreed_on, skill_pid, skill_target_level,
                  plan_item_pid, aligns_to, deleted_at AS "deleted_at: _"
             FROM worker_goals WHERE worker_pid = $1 AND deleted_at IS NULL
            ORDER BY id"#,
        review.worker_pid,
    )
    .fetch_all(&mut *connection)
    .await?;
    for goal in goals.into_iter().filter(|g| {
        crate::rules::individual_goals::overlaps(
            (g.period_start.get(), g.period_end.get()),
            (cycle.period_start.get(), cycle.period_end.get()),
        )
    }) {
        let snapshot = super::padr::goal_snapshot(&mut *connection, &goal).await?;
        sqlx::query!(
            "INSERT INTO review_goal_outcomes (pid, review_pid, goal_pid, worker_pid, snapshot)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (review_pid, goal_pid) DO UPDATE SET snapshot = EXCLUDED.snapshot",
            Uuid::new_v4(),
            review.pid,
            goal.pid,
            goal.worker_pid,
            snapshot,
        )
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}

/// `POST /api/review-cycles` body.
#[derive(Debug, Deserialize)]
struct CyclePayload {
    name: String,
    period_start: Date,
    period_end: Date,
}

/// `POST /api/review-cycles/{pid}/reviews` body.
#[derive(Debug, Deserialize)]
struct ReviewPayload {
    worker_pid: Uuid,
    reviewer_ref: String,
}

/// `PUT /api/reviews/{pid}` body — author edits (draft only).
#[derive(Debug, Deserialize)]
struct ReviewUpdate {
    #[serde(default)]
    rating: Option<i32>,
    #[serde(default)]
    content: Option<String>,
}

/// `POST /api/reviews/{pid}/status` body.
#[derive(Debug, Deserialize)]
struct ReviewStatusPayload {
    to: String,
}

/// `POST /api/reviews/{pid}/goals` body.
#[derive(Debug, Deserialize)]
struct GoalPayload {
    title: String,
    #[serde(default = "default_weight")]
    weight_percent: i32,
}

/// `PUT /api/goals/{pid}` body.
#[derive(Debug, Deserialize)]
struct GoalUpdate {
    status: String,
}

/// `POST /api/reviews/{pid}/feedback` body.
#[derive(Debug, Deserialize)]
struct FeedbackPayload {
    author_ref: String,
    content: String,
}

/// `POST /api/workers/{pid}/training-enrollments` body.
#[derive(Debug, Deserialize)]
struct TrainingPayload {
    course_ref: String,
}

/// `PUT /api/training-enrollments/{pid}` body.
#[derive(Debug, Deserialize)]
struct TrainingUpdate {
    status: String,
    #[serde(default)]
    completed_on: Option<Date>,
    #[serde(default)]
    certificate_expires_on: Option<Date>,
}

/// `POST /api/succession-plans` body.
#[derive(Debug, Deserialize)]
struct SuccessionPayload {
    role_title: String,
    department: String,
    criticality: i32,
    #[serde(default)]
    incumbent_pid: Option<Uuid>,
    /// How likely the incumbent is to leave: `low` | `medium` | `high`.
    /// Together with `criticality` this is what makes a role a single
    /// point of failure (`/api/workforce-intelligence/succession`).
    #[serde(default)]
    risk_of_loss: Option<String>,
    /// When the role is expected to fall vacant, when that is known.
    #[serde(default)]
    vacancy_expected_on: Option<Date>,
}

/// `PUT /api/succession-plans/{pid}` body — restate the planning
/// judgements as they change. Every field is optional.
#[derive(Debug, Deserialize)]
struct SuccessionUpdate {
    #[serde(default)]
    criticality: Option<i32>,
    #[serde(default)]
    risk_of_loss: Option<String>,
    #[serde(default)]
    vacancy_expected_on: Option<Date>,
    #[serde(default)]
    incumbent_pid: Option<Uuid>,
}

/// `PUT /api/succession-candidates/{pid}` body — readiness moves as a
/// successor develops (or regresses).
#[derive(Debug, Deserialize)]
struct SuccessionCandidateUpdate {
    #[serde(default)]
    readiness: Option<String>,
    #[serde(default)]
    rank: Option<i32>,
}

/// `POST /api/succession-plans/{pid}/candidates` body.
#[derive(Debug, Deserialize)]
struct SuccessionCandidatePayload {
    worker_pid: Uuid,
    readiness: String,
    #[serde(default = "default_rank")]
    rank: i32,
}

/// A `{pid}` reference response.
#[derive(Debug, Serialize)]
struct PidRef {
    pid: String,
}

const fn default_weight() -> i32 {
    100
}
const fn default_rank() -> i32 {
    1
}

/// `POST /api/review-cycles`.
#[debug_handler]
async fn create_cycle(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<CyclePayload>,
) -> Result<Response> {
    let mut problems = Problems::new();
    problems.require_text("name", &payload.name);
    if payload.period_end < payload.period_start {
        problems.push("period_end is before period_start".to_string());
    }
    ensure_valid(&problems.into_vec())?;
    let pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        "INSERT INTO review_cycles (pid, name, period_start, period_end, status) VALUES ($1, $2, $3, $4, 'open')",
        pid,
        payload.name,
        SqlDate(payload.period_start),
        SqlDate(payload.period_end),
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "review_cycle",
        pid,
        "created",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(PidRef {
        pid: pid.to_string(),
    })
}

/// `GET /api/review-cycles`.
#[debug_handler]
async fn list_cycles(State(ctx): State<AppContext>) -> Result<Response> {
    let rows = sqlx::query_as!(
        review_cycles::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, name, period_start, period_end, status,
                  deleted_at AS "deleted_at: _"
             FROM review_cycles WHERE deleted_at IS NULL
            ORDER BY id LIMIT 200"#,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    format::json(rows_json(&rows)?)
}

/// `POST /api/review-cycles/{pid}/reviews` — open a draft review.
#[debug_handler]
async fn create_review(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<ReviewPayload>,
) -> Result<Response> {
    let cycle = find_review_cycle(&ctx, records::parse_pid(&pid)?).await?;
    if cycle.status != "open" {
        return Err(unprocessable("review cycle is closed"));
    }
    let worker = super::worker_to_write(&ctx, &caller, payload.worker_pid).await?;
    let mut problems = Problems::new();
    problems.require_ref(
        "reviewer_ref",
        entity_ref::EntityType::Worker,
        &payload.reviewer_ref,
    );
    ensure_valid(&problems.into_vec())?;
    let review_pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        "INSERT INTO reviews (pid, cycle_pid, kind, worker_pid, reviewer_ref, status)
         VALUES ($1, $2, 'performance', $3, $4, 'draft')",
        review_pid,
        cycle.pid,
        worker.pid,
        payload.reviewer_ref,
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "review",
        review_pid,
        "created",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(PidRef {
        pid: review_pid.to_string(),
    })
}

/// `GET /api/workers/{pid}/reviews` — a worker's reviews.
/// Draft/submitted/calibrated content is redacted; `shared` reviews
/// carry content, and the content read is audited (WPM-R10).
#[debug_handler]
async fn list_reviews(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    super::ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    let rows = sqlx::query_as!(
        reviews::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, cycle_pid, kind, worker_pid,
                  reviewer_ref, status, rating, content, deleted_at AS "deleted_at: _"
             FROM reviews WHERE worker_pid = $1 AND kind = 'performance' AND deleted_at IS NULL
            ORDER BY id"#,
        worker.pid,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let mut any_shared = false;
    let rows: Vec<reviews::Model> = rows
        .into_iter()
        .map(|review| {
            if review.status == "shared" {
                any_shared = true;
                review
            } else {
                without_content(review)
            }
        })
        .collect();
    if any_shared {
        db::audit(
            &mut *db::pool(&ctx).acquire().await?,
            "worker",
            worker.pid,
            "review_content_read",
            caller.actor(),
            None,
        )
        .await?;
    }
    // Which review each one is (WPM-T824): without its cycle, two of the same status cannot be told apart.
    let pids: Vec<Uuid> = rows.iter().filter_map(|r| r.cycle_pid).collect();
    let cycles: std::collections::HashMap<Uuid, (String, SqlDate, SqlDate)> = sqlx::query!(
        "SELECT pid, name, period_start, period_end FROM review_cycles WHERE pid = ANY($1)",
        &pids,
    )
    .fetch_all(db::pool(&ctx))
    .await?
    .into_iter()
    .map(|c| (c.pid, (c.name, c.period_start, c.period_end)))
    .collect();
    let mut out = rows_json(&rows)?;
    for (row, review) in out.iter_mut().zip(&rows) {
        let cycle = review.cycle_pid.and_then(|pid| cycles.get(&pid));
        if let Some(fields) = row.as_object_mut() {
            fields.insert(
                "cycle_name".to_string(),
                serde_json::json!(cycle.map(|c| &c.0)),
            );
            fields.insert(
                "period_start".to_string(),
                serde_json::json!(cycle.map(|c| c.1)),
            );
            fields.insert(
                "period_end".to_string(),
                serde_json::json!(cycle.map(|c| c.2)),
            );
        }
    }
    format::json(out)
}

/// `PUT /api/reviews/{pid}` — author edits, drafts only.
#[debug_handler]
async fn update_review(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<ReviewUpdate>,
) -> Result<Response> {
    let review = find_review(&ctx, records::parse_pid(&pid)?).await?;
    let worker = records::worker_by_pid(&ctx, review.worker_pid).await?;
    super::ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    if review.status != "draft" {
        return Err(unprocessable(&format!(
            "review is {} — only drafts are editable",
            review.status
        )));
    }
    let mut problems = Problems::new();
    if let Some(rating) = payload.rating
        && !(1_i32..=5_i32).contains(&rating)
    {
        problems.push(format!("rating {rating} out of range 1-5"));
    }
    problems.cap_opt("content", payload.content.as_deref());
    ensure_valid(&problems.into_vec())?;
    let may_read = reads_unshared(&ctx, &caller, &review, &worker).await?;
    let mut tx = db::pool(&ctx).begin().await?;
    let locked_status: String = sqlx::query_scalar(
        "SELECT status FROM reviews WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(review.id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    if locked_status != "draft" {
        return Err(unprocessable(&format!(
            "review is {locked_status} — only drafts are editable",
        )));
    }
    let row = sqlx::query_as!(
        reviews::Model,
        r#"UPDATE reviews SET rating = COALESCE($2, rating), content = COALESCE($3, content)
            WHERE id = $1
        RETURNING created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, cycle_pid, kind, worker_pid,
                  reviewer_ref, status, rating, content, deleted_at AS "deleted_at: _""#,
        review.id,
        payload.rating,
        payload.content,
    )
    .fetch_one(&mut *tx)
    .await?;
    db::audit(&mut tx, "review", row.pid, "updated", caller.actor(), None).await?;
    tx.commit().await?;
    // The answer to a write says no more than a read by the same caller would.
    let row = if may_read { row } else { without_content(row) };
    format::json(row_json(&row)?)
}

/// `POST /api/reviews/{pid}/status` — one review transition
/// (`draft → submitted → calibrated → shared`).
#[debug_handler]
async fn review_status(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<ReviewStatusPayload>,
) -> Result<Response> {
    let mut problems = Problems::new();
    problems.require_token("to", tokens::REVIEW_STATUSES, &payload.to);
    ensure_valid(&problems.into_vec())?;
    let review = find_review(&ctx, records::parse_pid(&pid)?).await?;
    let worker = records::worker_by_pid(&ctx, review.worker_pid).await?;
    super::ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    let may_read = reads_unshared(&ctx, &caller, &review, &worker).await?;
    let mut tx = db::pool(&ctx).begin().await?;
    let from: String = sqlx::query_scalar(
        "SELECT status FROM reviews WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(review.id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    lifecycle::check("review", lifecycle::REVIEW, &from, &payload.to)
        .map_err(|e| unprocessable(&e))?;
    let row = sqlx::query_as!(
        reviews::Model,
        r#"UPDATE reviews SET status = $2
            WHERE id = $1
        RETURNING created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, cycle_pid, kind, worker_pid,
                  reviewer_ref, status, rating, content, deleted_at AS "deleted_at: _""#,
        review.id,
        payload.to,
    )
    .fetch_one(&mut *tx)
    .await?;
    if row.status == "shared" {
        freeze_review_goals(&mut tx, &row).await?;
    }
    let snapshot = Some(serde_json::json!({ "from": from, "to": payload.to }));
    // One literal action per kind, so the audit guard can read each (WPM-D107).
    match payload.to.as_str() {
        "submitted" => {
            db::audit(
                &mut tx,
                "review",
                row.pid,
                "review_submitted",
                caller.actor(),
                snapshot,
            )
            .await?;
        }
        "shared" => {
            db::audit(
                &mut tx,
                "review",
                row.pid,
                "review_shared",
                caller.actor(),
                snapshot,
            )
            .await?;
        }
        _ => {
            db::audit(
                &mut tx,
                "review",
                row.pid,
                "review_status_changed",
                caller.actor(),
                snapshot,
            )
            .await?;
        }
    }
    let kind = match payload.to.as_str() {
        "submitted" => "review_submitted",
        "shared" => "review_shared",
        _ => "review_status_changed",
    };
    streaming::emit_in(
        &mut tx,
        "review",
        kind,
        &row.pid.to_string(),
        "",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    let row = if may_read || row.status == "shared" {
        row
    } else {
        without_content(row)
    };
    format::json(row_json(&row)?)
}

/// `POST /api/reviews/{pid}/goals`.
#[debug_handler]
async fn create_goal(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<GoalPayload>,
) -> Result<Response> {
    let review = find_review(&ctx, records::parse_pid(&pid)?).await?;
    let worker = records::worker_by_pid(&ctx, review.worker_pid).await?;
    super::ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    let mut problems = Problems::new();
    problems.require_text("title", &payload.title);
    if !(1_i32..=100_i32).contains(&payload.weight_percent) {
        problems.push(format!(
            "weight_percent {} out of range 1-100",
            payload.weight_percent
        ));
    }
    ensure_valid(&problems.into_vec())?;
    let goal_pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    lock_unshared(&mut tx, review.id).await?;
    sqlx::query!(
        "INSERT INTO goals (pid, review_pid, title, weight_percent, status) VALUES ($1, $2, $3, $4, 'open')",
        goal_pid,
        review.pid,
        payload.title,
        payload.weight_percent,
    )
    .execute(&mut *tx)
    .await?;
    db::audit(&mut tx, "goal", goal_pid, "created", caller.actor(), None).await?;
    tx.commit().await?;
    format::json(PidRef {
        pid: goal_pid.to_string(),
    })
}

/// `PUT /api/goals/{pid}` — set the status.
#[debug_handler]
async fn update_goal(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<GoalUpdate>,
) -> Result<Response> {
    let mut problems = Problems::new();
    problems.require_token("status", tokens::GOAL_STATUSES, &payload.status);
    ensure_valid(&problems.into_vec())?;
    let pid = records::parse_pid(&pid)?;
    let review_pid: Uuid =
        sqlx::query_scalar("SELECT review_pid FROM goals WHERE pid = $1 AND deleted_at IS NULL")
            .bind(pid)
            .fetch_optional(db::pool(&ctx))
            .await?
            .ok_or(Error::NotFound)?;
    let review = find_review(&ctx, review_pid).await?;
    let worker = records::worker_by_pid(&ctx, review.worker_pid).await?;
    super::ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    let mut tx = db::pool(&ctx).begin().await?;
    lock_unshared(&mut tx, review.id).await?;
    let row = sqlx::query_as!(
        goals::Model,
        r#"UPDATE goals SET status = $2
            WHERE pid = $1 AND deleted_at IS NULL
        RETURNING created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, review_pid, title, weight_percent,
                  status, deleted_at AS "deleted_at: _""#,
        pid,
        payload.status,
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    db::audit(&mut tx, "goal", row.pid, "updated", caller.actor(), None).await?;
    tx.commit().await?;
    format::json(row_json(&row)?)
}

/// `GET /api/reviews/{pid}` — the review with its goals and feedback. Until it is shared, only its reviewer and HR read what it
/// says (WPM-R10); anyone else the guard admits is told it exists, its status, and that the rest is withheld.
#[debug_handler]
async fn review_detail(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let review = find_review(&ctx, records::parse_pid(&pid)?).await?;
    let worker = records::worker_by_pid(&ctx, review.worker_pid).await?;
    super::ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    if review.status != "shared" && !reads_unshared(&ctx, &caller, &review, &worker).await? {
        return format::json(serde_json::json!({
            "review": crate::controllers::row_json(&without_content(review))?, "goals": [], "feedback": [], "withheld": true,
        }));
    }
    let goal_rows = sqlx::query_as!(
        goals::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, review_pid, title, weight_percent,
                  status, deleted_at AS "deleted_at: _"
             FROM goals WHERE review_pid = $1 AND deleted_at IS NULL
            ORDER BY id"#,
        review.pid,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let feedback = sqlx::query_as!(
        feedback_entries::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, review_pid, author_ref, content,
                  deleted_at AS "deleted_at: _"
             FROM feedback_entries WHERE review_pid = $1 AND deleted_at IS NULL
            ORDER BY id"#,
        review.pid,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    // Reading a review with content is a sensitive read (WPM-D7).
    if review.content.is_some()
        || review.rating.is_some()
        || !goal_rows.is_empty()
        || !feedback.is_empty()
    {
        db::audit(
            &mut *db::pool(&ctx).acquire().await?,
            "review",
            review.pid,
            "review_content_read",
            caller.actor(),
            None,
        )
        .await?;
    }
    format::json(serde_json::json!({
        "review": crate::controllers::row_json(&review)?, "goals": crate::controllers::rows_json(&goal_rows)?,
        "feedback": crate::controllers::rows_json(&feedback)?, "withheld": false,
    }))
}

/// `POST /api/reviews/{pid}/feedback`.
#[debug_handler]
async fn create_feedback(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<FeedbackPayload>,
) -> Result<Response> {
    let review = find_review(&ctx, records::parse_pid(&pid)?).await?;
    super::worker_to_write(&ctx, &caller, review.worker_pid).await?;
    let mut problems = Problems::new();
    problems.require_ref(
        "author_ref",
        entity_ref::EntityType::Worker,
        &payload.author_ref,
    );
    problems.require_text("content", &payload.content);
    ensure_valid(&problems.into_vec())?;
    let entry_pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    lock_unshared(&mut tx, review.id).await?;
    sqlx::query!(
        "INSERT INTO feedback_entries (pid, review_pid, author_ref, content) VALUES ($1, $2, $3, $4)",
        entry_pid,
        review.pid,
        payload.author_ref,
        payload.content,
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "feedback_entry",
        entry_pid,
        "created",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(PidRef {
        pid: entry_pid.to_string(),
    })
}

/// `POST /api/workers/{pid}/training-enrollments` — enrol against a
/// `course:` / `courseinstance:` URN (WPM-D10).
#[debug_handler]
async fn create_training(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<TrainingPayload>,
) -> Result<Response> {
    let worker = super::worker_to_write(&ctx, &caller, records::parse_pid(&pid)?).await?;
    // Accept either course-family entity type.
    let parsed: std::result::Result<entity_ref::EntityRef, _> = payload.course_ref.parse();
    match parsed {
        Ok(r)
            if r.entity_type == entity_ref::EntityType::Course
                || r.entity_type == entity_ref::EntityType::CourseInstance => {}
        _ => {
            return Err(unprocessable(
                "course_ref must be a course: or courseinstance: URN",
            ));
        }
    }
    let enrollment_pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        "INSERT INTO training_enrollments (pid, worker_pid, course_ref, status) VALUES ($1, $2, $3, 'enrolled')",
        enrollment_pid,
        worker.pid,
        payload.course_ref,
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "training_enrollment",
        enrollment_pid,
        "created",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(PidRef {
        pid: enrollment_pid.to_string(),
    })
}

/// `GET /api/workers/{pid}/training-enrollments`.
#[debug_handler]
async fn list_training(State(ctx): State<AppContext>, Path(pid): Path<String>) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    let rows = sqlx::query_as!(
        training_enrollments::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, course_ref, status,
                  completed_on, certificate_expires_on, deleted_at AS "deleted_at: _"
             FROM training_enrollments WHERE worker_pid = $1 AND deleted_at IS NULL
            ORDER BY id"#,
        worker.pid,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    // each row as it is, plus the link to its course in the learning system (WPM-R138)
    let rows: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|row| {
            let lms_url = super::lms::course_url(&row.course_ref);
            let mut json = row_json(&row)?;
            if let Some(object) = json.as_object_mut() {
                object.insert("lms_url".to_string(), serde_json::json!(lms_url));
            }
            Ok(json)
        })
        .collect::<Result<_>>()?;
    format::json(rows)
}

/// `PUT /api/training-enrollments/{pid}` — progress the enrolment.
#[debug_handler]
async fn update_training(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<TrainingUpdate>,
) -> Result<Response> {
    let mut problems = Problems::new();
    problems.require_token("status", tokens::TRAINING_STATUSES, &payload.status);
    ensure_valid(&problems.into_vec())?;
    let enrollment = find_training_enrollment(&ctx, records::parse_pid(&pid)?).await?;
    super::worker_to_write(&ctx, &caller, enrollment.worker_pid).await?;
    let mut tx = db::pool(&ctx).begin().await?;
    let row = sqlx::query_as!(
        training_enrollments::Model,
        r#"UPDATE training_enrollments
              SET status = $2, completed_on = COALESCE($3, completed_on),
                  certificate_expires_on = COALESCE($4, certificate_expires_on)
            WHERE id = $1
        RETURNING created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, course_ref, status,
                  completed_on, certificate_expires_on, deleted_at AS "deleted_at: _""#,
        enrollment.id,
        payload.status,
        payload.completed_on.map(SqlDate),
        payload.certificate_expires_on.map(SqlDate),
    )
    .fetch_one(&mut *tx)
    .await?;
    let kind = if payload.status == "completed" {
        db::audit(
            &mut tx,
            "training_enrollment",
            row.pid,
            "training_completed",
            caller.actor(),
            None,
        )
        .await?;
        "training_completed"
    } else {
        db::audit(
            &mut tx,
            "training_enrollment",
            row.pid,
            "updated",
            caller.actor(),
            None,
        )
        .await?;
        "updated"
    };
    streaming::emit_in(
        &mut tx,
        "training_enrollment",
        kind,
        &row.pid.to_string(),
        &row.course_ref,
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(row_json(&row)?)
}

/// `GET /api/training/expiring?within_days=` — certificates expiring
/// soon (WPM-R11).
#[derive(Debug, Deserialize)]
struct ExpiringParams {
    #[serde(default = "default_within")]
    within_days: i64,
}

const fn default_within() -> i64 {
    90
}

/// The most days ahead a certificate-expiry window may look.
const MAX_EXPIRING_DAYS: i64 = 3650;

/// `within_days` when it is 0 to [`MAX_EXPIRING_DAYS`], else a 422: an out-of-range window is refused, never clamped (RCA-INT-6).
fn expiring_window(within_days: i64) -> Result<i64> {
    if (0..=MAX_EXPIRING_DAYS).contains(&within_days) {
        Ok(within_days)
    } else {
        Err(unprocessable(&format!(
            "within_days must be between 0 and {MAX_EXPIRING_DAYS}"
        )))
    }
}

#[debug_handler]
async fn expiring_training(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Query(params): Query<ExpiringParams>,
    page: super::Page,
) -> Result<Response> {
    let today = crate::dates::today();
    let within_days = expiring_window(params.within_days)?;
    let horizon = crate::controllers::tally::date_plus_days(today, within_days)?;
    let window = super::window(&page)?;
    let (limit, offset) = window.bounds();
    let refs = super::list_scope(&ctx, &caller).await?;
    // Filtered before the page is cut (WPM-T785).
    let rows = sqlx::query_as!(
        training_enrollments::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, course_ref, status,
                  completed_on, certificate_expires_on, deleted_at AS "deleted_at: _"
             FROM training_enrollments e
            WHERE deleted_at IS NULL AND certificate_expires_on IS NOT NULL AND certificate_expires_on <= $1
              AND ($2::text[] IS NULL OR EXISTS (
                    SELECT 1 FROM workers w
                     WHERE w.pid = e.worker_pid AND w.deleted_at IS NULL AND w.organization_ref = ANY($2)))
            ORDER BY certificate_expires_on, id LIMIT $3 OFFSET $4"#,
        SqlDate(horizon),
        refs.as_deref(),
        limit,
        offset,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let (rows, more) = window.split(rows);
    let rows = rows_json(&rows)?;
    Ok(super::with_next(
        format::json(serde_json::json!({ "as_of": today, "horizon": horizon, "expiring": rows }))?,
        &window,
        more,
    ))
}

/// `POST /api/succession-plans`.
#[debug_handler]
async fn create_succession(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<SuccessionPayload>,
) -> Result<Response> {
    let mut problems = Problems::new();
    problems.require_text("role_title", &payload.role_title);
    problems.require_text("department", &payload.department);
    if !(1_i32..=5_i32).contains(&payload.criticality) {
        problems.push(format!(
            "criticality {} out of range 1-5",
            payload.criticality
        ));
    }
    problems.token_opt(
        "risk_of_loss",
        crate::rules::talent::RISK_OF_LOSS,
        payload.risk_of_loss.as_deref(),
    );
    ensure_valid(&problems.into_vec())?;
    if let Some(incumbent) = payload.incumbent_pid {
        super::worker_to_write(&ctx, &caller, incumbent).await?;
    }
    let plan_pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        "INSERT INTO succession_plans (pid, role_title, department, criticality, incumbent_pid, risk_of_loss,
                                       vacancy_expected_on)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        plan_pid,
        payload.role_title,
        payload.department,
        payload.criticality,
        payload.incumbent_pid,
        payload.risk_of_loss,
        payload.vacancy_expected_on.map(SqlDate),
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "succession_plan",
        plan_pid,
        "created",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(PidRef {
        pid: plan_pid.to_string(),
    })
}

/// `GET /api/succession-plans` — plans + candidates; the read is
/// audited (high-sensitivity, WPM-R12).
#[debug_handler]
async fn list_succession(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    page: super::Page,
) -> Result<Response> {
    let window = super::window(&page)?;
    let (limit, offset) = window.bounds();
    let refs = super::list_scope(&ctx, &caller).await?;
    // Filtered before the page is cut (WPM-T785). A plan belongs to its incumbent's organization.
    let plans = sqlx::query_as!(
        succession_plans::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, role_title, department, criticality,
                  incumbent_pid, risk_of_loss, vacancy_expected_on, deleted_at AS "deleted_at: _"
             FROM succession_plans p
            WHERE deleted_at IS NULL
              AND ($1::text[] IS NULL OR EXISTS (
                    SELECT 1 FROM workers w
                     WHERE w.pid = p.incumbent_pid AND w.deleted_at IS NULL AND w.organization_ref = ANY($1)))
            ORDER BY id LIMIT $2 OFFSET $3"#,
        refs.as_deref(),
        limit,
        offset,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let (plans, more) = window.split(plans);
    let plan_pids: Vec<Uuid> = plans.iter().map(|p| p.pid).collect();
    let mut bench: std::collections::HashMap<Uuid, Vec<succession_candidates::Model>> =
        std::collections::HashMap::new();
    for candidate in sqlx::query_as!(
        succession_candidates::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, plan_pid, worker_pid, readiness, rank,
                  deleted_at AS "deleted_at: _"
             FROM succession_candidates c
            WHERE plan_pid = ANY($1) AND deleted_at IS NULL
              AND ($2::text[] IS NULL OR EXISTS (
                    SELECT 1 FROM workers w
                     WHERE w.pid = c.worker_pid AND w.deleted_at IS NULL AND w.organization_ref = ANY($2)))
            ORDER BY rank, id"#,
        &plan_pids,
        refs.as_deref(),
    )
    .fetch_all(db::pool(&ctx))
    .await?
    {
        bench.entry(candidate.plan_pid).or_default().push(candidate);
    }
    let mut out = Vec::with_capacity(plans.len());
    for plan in plans {
        let candidates = bench.remove(&plan.pid).or_empty();
        out.push(
            serde_json::json!({ "plan": row_json(&plan)?, "candidates": rows_json(&candidates)? }),
        );
    }
    if let Some(actor) = caller.actor() {
        db::audit(
            &mut *db::pool(&ctx).acquire().await?,
            "succession_plan",
            Uuid::nil(),
            "succession_read",
            Some(actor),
            None,
        )
        .await?;
    }
    Ok(super::with_next(format::json(out)?, &window, more))
}

/// A succession plan is about its incumbent, so changing who could follow them needs the incumbent's organization in the
/// caller's scope (WPM-R302). The incumbent may already have left: a removed record still names its organization.
async fn ensure_incumbent_in_scope(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    incumbent: Option<Uuid>,
) -> Result<()> {
    let Some(incumbent) = incumbent else {
        return Ok(());
    };
    let held: Option<(String, String)> =
        sqlx::query_as("SELECT person_ref, organization_ref FROM workers WHERE pid = $1")
            .bind(incumbent)
            .fetch_optional(db::pool(ctx))
            .await?;
    match held {
        Some((person_ref, organization_ref))
            if crate::auth::acting_for_other(caller, &person_ref) =>
        {
            super::ensure_org_writable(ctx, caller, &organization_ref).await
        }
        _ => Ok(()),
    }
}

/// `POST /api/succession-plans/{pid}/candidates`.
#[debug_handler]
async fn add_succession_candidate(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<SuccessionCandidatePayload>,
) -> Result<Response> {
    let plan = find_succession_plan(&ctx, records::parse_pid(&pid)?).await?;
    ensure_incumbent_in_scope(&ctx, &caller, plan.incumbent_pid).await?;
    let worker = super::worker_to_write(&ctx, &caller, payload.worker_pid).await?;
    let mut problems = Problems::new();
    problems.require_token("readiness", tokens::READINESS, &payload.readiness);
    if payload.rank < 1_i32 {
        problems.push("rank must be at least 1".to_string());
    }
    ensure_valid(&problems.into_vec())?;
    let candidate_pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        "INSERT INTO succession_candidates (pid, plan_pid, worker_pid, readiness, rank) VALUES ($1, $2, $3, $4, $5)",
        candidate_pid,
        plan.pid,
        worker.pid,
        payload.readiness,
        payload.rank,
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "succession_candidate",
        candidate_pid,
        "created",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(PidRef {
        pid: candidate_pid.to_string(),
    })
}

/// Query for the succession gaps.
#[derive(Debug, serde::Deserialize)]
struct GapsQuery {
    /// Count one organization URN only (must be within the caller's scope).
    organization: Option<String>,
}

/// `GET /api/succession-plans/gaps?organization=` — critical roles (criticality ≥ 4)
/// with no `ready_now` candidate (WPM-R12).
#[debug_handler]
async fn succession_gaps(
    axa::extract::Query(query): axa::extract::Query<GapsQuery>,
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
) -> Result<Response> {
    let asked = query.organization.as_deref();
    let scoped_workers: Option<std::collections::HashSet<Uuid>> =
        if let Some(orgs) = super::list_scope_of(&ctx, &caller, asked).await? {
            let pids: Vec<Uuid> = sqlx::query_scalar(
                "SELECT pid FROM workers WHERE deleted_at IS NULL AND organization_ref = ANY($1)",
            )
            .bind(&orgs)
            .fetch_all(db::pool(&ctx))
            .await?;
            Some(pids.into_iter().collect())
        } else {
            None
        };
    let gaps = sqlx::query_as!(
        succession_plans::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, role_title, department, criticality,
                  incumbent_pid, risk_of_loss, vacancy_expected_on, deleted_at AS "deleted_at: _"
             FROM succession_plans p
            WHERE deleted_at IS NULL AND criticality >= 4
              AND NOT EXISTS (SELECT 1 FROM succession_candidates c
                               WHERE c.plan_pid = p.pid AND c.deleted_at IS NULL AND c.readiness = 'ready_now')
            ORDER BY id"#,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let gaps: Vec<_> = gaps
        .into_iter()
        .filter(|p| {
            scoped_workers
                .as_ref()
                .is_none_or(|allowed| p.incumbent_pid.is_some_and(|inc| allowed.contains(&inc)))
        })
        .collect();
    format::json(serde_json::json!({ "gaps": crate::controllers::rows_json(&gaps)? }))
}

/// `PUT /api/succession-plans/{pid}` — restate a plan's criticality,
/// risk of loss, expected vacancy date, or incumbent as the picture
/// changes. Succession judgements go stale faster than anything else in
/// WPM, so they must be updatable without deleting the plan and its
/// bench.
#[debug_handler]
async fn update_succession(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<SuccessionUpdate>,
) -> Result<Response> {
    let plan = find_succession_plan(&ctx, records::parse_pid(&pid)?).await?;
    if let Some(incumbent) = plan.incumbent_pid {
        let worker = records::worker_by_pid(&ctx, incumbent).await?;
        super::ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    }
    let mut problems = Problems::new();
    if let Some(criticality) = payload.criticality
        && !(1_i32..=5_i32).contains(&criticality)
    {
        problems.push(format!("criticality {criticality} out of range 1-5"));
    }
    problems.token_opt(
        "risk_of_loss",
        crate::rules::talent::RISK_OF_LOSS,
        payload.risk_of_loss.as_deref(),
    );
    ensure_valid(&problems.into_vec())?;
    if let Some(incumbent) = payload.incumbent_pid {
        let worker = records::worker_by_pid(&ctx, incumbent).await?;
        super::ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    }

    let plan_pid = plan.pid;
    let before = serde_json::json!({
        "criticality": plan.criticality,
        "risk_of_loss": plan.risk_of_loss,
        "vacancy_expected_on": plan.vacancy_expected_on,
        "incumbent_pid": plan.incumbent_pid,
    });
    let mut tx = db::pool(&ctx).begin().await?;
    let updated = sqlx::query_as!(
        succession_plans::Model,
        r#"UPDATE succession_plans
              SET criticality = COALESCE($2, criticality), risk_of_loss = COALESCE($3, risk_of_loss),
                  vacancy_expected_on = COALESCE($4, vacancy_expected_on), incumbent_pid = COALESCE($5, incumbent_pid)
            WHERE id = $1
        RETURNING created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, role_title, department, criticality,
                  incumbent_pid, risk_of_loss, vacancy_expected_on, deleted_at AS "deleted_at: _""#,
        plan.id,
        payload.criticality,
        payload.risk_of_loss,
        payload.vacancy_expected_on.map(SqlDate),
        payload.incumbent_pid,
    )
    .fetch_one(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "succession_plan",
        plan_pid,
        "updated",
        caller.actor(),
        Some(serde_json::json!({ "before": before })),
    )
    .await?;
    tx.commit().await?;
    format::json(row_json(&updated)?)
}

/// `PUT /api/succession-candidates/{pid}` — move a successor's
/// readiness or rank. Readiness may go **down** as well as up: a bench
/// that can only improve on paper would overstate the organisation's
/// cover.
#[debug_handler]
async fn update_succession_candidate(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<SuccessionCandidateUpdate>,
) -> Result<Response> {
    let mut problems = Problems::new();
    problems.token_opt("readiness", tokens::READINESS, payload.readiness.as_deref());
    if payload.rank.is_some_and(|r| r < 1_i32) {
        problems.push("rank must be 1 or greater");
    }
    ensure_valid(&problems.into_vec())?;

    let (row_id, candidate_pid, worker_pid, from, plan_pid): (i32, Uuid, Uuid, String, Uuid) =
        sqlx::query_as(
            "SELECT id, pid, worker_pid, readiness, plan_pid
           FROM succession_candidates WHERE pid = $1 AND deleted_at IS NULL",
        )
        .bind(records::parse_pid(&pid)?)
        .fetch_optional(db::pool(&ctx))
        .await?
        .ok_or(Error::NotFound)?;
    let plan = find_succession_plan(&ctx, plan_pid).await?;
    ensure_incumbent_in_scope(&ctx, &caller, plan.incumbent_pid).await?;
    super::worker_to_write(&ctx, &caller, worker_pid).await?;
    let mut tx = db::pool(&ctx).begin().await?;
    let updated = sqlx::query_as!(
        succession_candidates::Model,
        r#"UPDATE succession_candidates
              SET readiness = COALESCE($2, readiness), rank = COALESCE($3, rank)
            WHERE id = $1
        RETURNING created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, plan_pid, worker_pid, readiness, rank,
                  deleted_at AS "deleted_at: _""#,
        row_id,
        payload.readiness,
        payload.rank,
    )
    .fetch_one(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "succession_candidate",
        candidate_pid,
        "updated",
        caller.actor(),
        Some(serde_json::json!({ "readiness_from": from, "readiness_to": payload.readiness })),
    )
    .await?;
    tx.commit().await?;
    format::json(row_json(&updated)?)
}

/// The development routes.
pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/review-cycles", post(create_cycle))
        .add("/review-cycles", get(list_cycles))
        .add("/review-cycles/{pid}/reviews", post(create_review))
        .add("/workers/{pid}/reviews", get(list_reviews))
        .add("/reviews/{pid}", put(update_review))
        .add("/reviews/{pid}", get(review_detail))
        .add("/reviews/{pid}/status", post(review_status))
        .add("/reviews/{pid}/goals", post(create_goal))
        .add("/goals/{pid}", put(update_goal))
        .add("/reviews/{pid}/feedback", post(create_feedback))
        .add("/workers/{pid}/training-enrollments", post(create_training))
        .add("/workers/{pid}/training-enrollments", get(list_training))
        .add("/training-enrollments/{pid}", put(update_training))
        .add("/training/expiring", get(expiring_training))
        .add("/succession-plans", post(create_succession))
        .add("/succession-plans", get(list_succession))
        .add("/succession-plans/gaps", get(succession_gaps))
        .add("/succession-plans/{pid}", put(update_succession))
        .add(
            "/succession-plans/{pid}/candidates",
            post(add_succession_candidate),
        )
        .add(
            "/succession-candidates/{pid}",
            put(update_succession_candidate),
        )
}

#[cfg(test)]
mod expiring_window_tests {
    use super::expiring_window;

    #[test]
    fn the_window_is_zero_to_ten_years_and_refused_outside() {
        assert_eq!(expiring_window(0).ok(), Some(0));
        assert_eq!(expiring_window(3650).ok(), Some(3650));
        assert!(expiring_window(-1).is_err());
        assert!(expiring_window(3651).is_err());
    }
}
