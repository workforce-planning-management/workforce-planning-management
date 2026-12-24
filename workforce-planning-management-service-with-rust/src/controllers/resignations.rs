//! **Resignations** (WPM-R127, WPM-D77): a worker logs an intent to resign; a person accepts it.
//! Pure rules in [`crate::rules::resignation`].
//!
//! The worker's side (`/api/me/resignation`) is in [`super::me`]; this module holds the shared
//! logic and the side of whoever decides. Accepting records the agreed last day and opens the
//! leaver process in the same transaction. It never ends anyone's employment: a person does that.
//!
//! **The reason is the worker's own.** Their manager and HR are told *that* a resignation was
//! logged and when, never why; the reason appears to the worker and in aggregates that withhold
//! small groups.

use super::ensure_org_in_scope;
use crate::sql_time::{SqlDate, SqlTimestamp};
use axa::extract::{Json, Path};
use axa::prelude::*;
use jiff::{Timestamp, civil::Date};
use serde::Deserialize;
use serde_json::json;

use super::movements::{MovementPayload, open_in};
use super::{record_rejection, unprocessable};
use crate::auth::{self, MaybeAuthUser};
use crate::db;
use crate::models::_entities::{resignations, workers};
use crate::models::{memberships, records};
use crate::rules::pulse::K_ANONYMITY;
use crate::rules::resignation::{self as rules, Action, Status};

use super::jurisdictions::Scope;
use super::statutory_defaults::{self as statutory, InForce};

/// The notice period in calendar days: the worker's profile (`resignation.notice_calendar_days`),
/// else `WORKFORCE_PLANNING_MANAGEMENT_RESIGNATION_NOTICE_CALENDAR_DAYS`, else 28. An invalid setting stops the start, never
/// silently shortened or replaced.
#[must_use]
pub fn notice_days(scope: Option<&Scope>, as_of: Date) -> InForce<i64> {
    let name = "WORKFORCE_PLANNING_MANAGEMENT_RESIGNATION_NOTICE_CALENDAR_DAYS";
    statutory::integer(
        scope,
        name,
        as_of,
        crate::settings::met_again(notice_setting()),
        rules::DEFAULT_NOTICE_CALENDAR_DAYS,
    )
}

/// The deployer's notice period, if set.
///
/// # Errors
///
/// A setting that is supplied but is not a whole number of days from 0 to 366 (RCA-IN-2, RCA-IN-4).
pub fn notice_setting() -> Result<Option<i64>, String> {
    crate::settings::whole(
        "WORKFORCE_PLANNING_MANAGEMENT_RESIGNATION_NOTICE_CALENDAR_DAYS",
        "a whole number of days from 0 to 366",
        |n: &i64| rules::validate_notice(*n).is_ok(),
    )
}

/// [`notice_days`] for `worker`, over their own chain.
pub(crate) async fn notice_for(ctx: &AppContext, worker: &workers::Model) -> Result<InForce<i64>> {
    let scope = Scope::for_worker(crate::db::pool(ctx), worker).await?;
    Ok(notice_days(Some(&scope), crate::dates::today()))
}

/// The worker's latest resignation of any status.
pub(crate) async fn latest(
    ctx: &AppContext,
    worker_pid: uuid::Uuid,
) -> Result<Option<resignations::Model>> {
    Ok(sqlx::query_as!(
        resignations::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, logged_on,
                  proposed_last_day, reason, status, agreed_last_day, movement_pid, decided_by, decided_at AS "decided_at: _"
             FROM resignations WHERE worker_pid = $1 ORDER BY id DESC LIMIT 1"#,
        worker_pid,
    )
    .fetch_optional(db::pool(ctx))
    .await?)
}

/// The resignation's status and leaver record as they are under its lock: a decision is made on these, never on what was read
/// before (WPM-D244).
async fn locked(tx: &mut sqlx::PgConnection, id: i32) -> Result<(Status, Option<uuid::Uuid>)> {
    let row = sqlx::query!(
        "SELECT status, movement_pid FROM resignations WHERE id = $1 FOR UPDATE",
        id,
    )
    .fetch_optional(tx)
    .await?
    .ok_or(Error::NotFound)?;
    let status = Status::parse(&row.status)
        .ok_or_else(|| super::internal("a resignation has an unknown status"))?;
    Ok((status, row.movement_pid))
}

/// What the worker themself sees, with their reason and the notice that applies to them.
pub(crate) fn own_json(row: &resignations::Model, notice: &InForce<i64>) -> serde_json::Value {
    json!({
        "pid": row.pid,
        "status": row.status,
        "logged_on": row.logged_on,
        "proposed_last_day": row.proposed_last_day,
        "agreed_last_day": row.agreed_last_day,
        "reason": row.reason,
        "notice_calendar_days": notice.value,
        // Where the notice came from: the worker's profile, the setting or the default (WPM-D153).
        "notice_basis": notice.came_from,
    })
}

/// What a manager or HR sees: that it was logged, when, and the dates. **Never the reason.**
fn shared_json(row: &resignations::Model) -> serde_json::Value {
    json!({
        "pid": row.pid,
        "status": row.status,
        "logged_on": row.logged_on,
        "proposed_last_day": row.proposed_last_day,
        "agreed_last_day": row.agreed_last_day,
    })
}

/// `POST /api/me/resignation` body.
#[derive(Debug, Deserialize)]
pub(crate) struct LogPayload {
    proposed_last_day: Date,
    /// Optional, from a closed list; never free text.
    #[serde(default)]
    reason: Option<String>,
}

/// Log a resignation for this worker. Shared with `/api/me/resignation`.
pub(crate) async fn log_for(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    worker: &workers::Model,
    payload: LogPayload,
) -> Result<Response> {
    if matches!(worker.status.as_str(), "terminated" | "retired") {
        return Err(unprocessable("your employment has already ended"));
    }
    rules::validate_reason(payload.reason.as_deref()).map_err(|e| unprocessable(&e))?;
    let today = crate::dates::today();
    let notice = notice_for(ctx, worker).await?;
    rules::validate_proposal(today, payload.proposed_last_day, notice.value)
        .map_err(|e| unprocessable(&e))?;
    let pid = uuid::Uuid::new_v4();
    let mut tx = db::pool(ctx).begin().await?;
    sqlx::query!(
        "INSERT INTO resignations (pid, worker_pid, logged_on, proposed_last_day, reason, status) VALUES ($1, $2, $3, $4, $5, $6)",
        pid,
        worker.pid,
        SqlDate(today),
        SqlDate(payload.proposed_last_day),
        payload.reason,
        Status::Logged.as_str(),
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        if e.as_database_error().and_then(|d| d.constraint()) == Some("resignations_one_open") {
            unprocessable("you have already logged a resignation that is waiting to be accepted")
        } else {
            e.into()
        }
    })?;
    // The manager is told that it was logged. No reason, no date of leaving beyond what they need
    // to plan: just the fact.
    if let Some(manager) = worker.manager_pid {
        db::notify(
            &mut tx,
            manager,
            "resignation_logged",
            &format!("{} has logged a resignation.", worker.display_name),
            json!({ "worker_pid": worker.pid, "resignation_pid": pid }),
        )
        .await?;
    }
    db::audit(
        &mut tx,
        "worker",
        worker.pid,
        "resignation_logged",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(json!({
        "pid": pid,
        "earliest_last_day": rules::earliest_last_day(today, notice.value),
        "notice_calendar_days": notice.value,
        "notice_basis": notice.came_from,
    }))
}

/// Withdraw the worker's open resignation. Shared with `/api/me/resignation/withdraw`.
pub(crate) async fn withdraw_for(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    worker: &workers::Model,
) -> Result<Response> {
    let row = latest(ctx, worker.pid).await?.ok_or(Error::NotFound)?;
    let mut tx = db::pool(ctx).begin().await?;
    let (from, _) = locked(&mut tx, row.id).await?;
    let to = rules::next(from, Action::Withdraw).map_err(|e| unprocessable(&e))?;
    let saved = sqlx::query_as!(
        resignations::Model,
        r#"UPDATE resignations SET status = $2 WHERE id = $1
           RETURNING created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, logged_on,
                     proposed_last_day, reason, status, agreed_last_day, movement_pid, decided_by, decided_at AS "decided_at: _""#,
        row.id,
        to.as_str(),
    )
    .fetch_one(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "worker",
        worker.pid,
        "resignation_withdrawn",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(own_json(&saved, &notice_for(ctx, worker).await?))
}

async fn resignation_and_worker(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    pid: &str,
) -> Result<(resignations::Model, workers::Model)> {
    let row = sqlx::query_as!(
        resignations::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, logged_on,
                  proposed_last_day, reason, status, agreed_last_day, movement_pid, decided_by, decided_at AS "decided_at: _"
             FROM resignations WHERE pid = $1"#,
        records::parse_pid(pid)?,
    )
    .fetch_optional(db::pool(ctx))
    .await?
    .ok_or(Error::NotFound)?;
    let worker = records::worker_by_pid(ctx, row.worker_pid).await?;
    ensure_org_in_scope(ctx, caller, &worker.organization_ref).await?;
    auth::authorize_record(
        caller,
        authentication_verifier::Action::Write,
        &auth::worker_resource_attrs(&worker),
    )
    .map_err(record_rejection)?;
    Ok((row, worker))
}

/// `POST /api/resignations/{pid}/accept` body.
#[derive(Debug, Deserialize)]
struct AcceptPayload {
    /// The last day agreed; default the day the worker proposed.
    #[serde(default)]
    agreed_last_day: Option<Date>,
}

/// `POST /api/resignations/{pid}/accept` — a person accepts it: the agreed last day is recorded,
/// the leaver process is opened and the worker is told, in one transaction. Employment is not
/// ended by this.
#[debug_handler]
async fn accept(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<AcceptPayload>,
) -> Result<Response> {
    let (row, worker) = resignation_and_worker(&ctx, &caller, &pid).await?;
    let agreed = payload
        .agreed_last_day
        .unwrap_or(row.proposed_last_day.get());
    let mut tx = db::pool(&ctx).begin().await?;
    let (from, _) = locked(&mut tx, row.id).await?;
    let to = rules::next(from, Action::Accept).map_err(|e| unprocessable(&e))?;
    rules::validate_agreed(row.logged_on.get(), agreed).map_err(|e| unprocessable(&e))?;
    let movement = open_in(
        &mut tx,
        &caller,
        &worker,
        MovementPayload {
            kind: "leaver".to_string(),
            effective_on: Some(agreed),
            reason: Some("resignation".to_string()),
            notes: None,
        },
    )
    .await?;
    let saved = sqlx::query_as!(
        resignations::Model,
        r#"UPDATE resignations SET status = $2, agreed_last_day = $3, movement_pid = $4, decided_by = $5, decided_at = $6
            WHERE id = $1
           RETURNING created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, logged_on,
                     proposed_last_day, reason, status, agreed_last_day, movement_pid, decided_by, decided_at AS "decided_at: _""#,
        row.id,
        to.as_str(),
        SqlDate(agreed),
        movement.pid,
        caller.actor(),
        SqlTimestamp(Timestamp::now()),
    )
    .fetch_one(&mut *tx)
    .await?;
    db::notify(
        &mut tx,
        worker.pid,
        "resignation_decided",
        "Your resignation was accepted.",
        json!({ "resignation_pid": saved.pid }),
    )
    .await?;
    db::audit(
        &mut tx,
        "worker",
        worker.pid,
        "resignation_accepted",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(json!({ "resignation": shared_json(&saved), "movement_pid": movement.pid }))
}

/// `POST /api/resignations/{pid}/rescind` — a person records that an accepted resignation was set
/// aside by agreement; the leaver record, if still open, is cancelled in the same transaction.
#[debug_handler]
async fn rescind(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let (row, worker) = resignation_and_worker(&ctx, &caller, &pid).await?;
    let mut tx = db::pool(&ctx).begin().await?;
    let (from, movement) = locked(&mut tx, row.id).await?;
    let to = rules::next(from, Action::Rescind).map_err(|e| unprocessable(&e))?;
    // The leaver record, if still open, is cancelled; a closed one is left as it is.
    if let Some(movement_pid) = movement {
        sqlx::query!(
            "UPDATE movements SET status = 'cancelled' WHERE pid = $1 AND status = 'open'",
            movement_pid
        )
        .execute(&mut *tx)
        .await?;
    }
    let saved = sqlx::query_as!(
        resignations::Model,
        r#"UPDATE resignations SET status = $2, decided_by = $3, decided_at = $4 WHERE id = $1
           RETURNING created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, logged_on,
                     proposed_last_day, reason, status, agreed_last_day, movement_pid, decided_by, decided_at AS "decided_at: _""#,
        row.id,
        to.as_str(),
        caller.actor(),
        SqlTimestamp(Timestamp::now()),
    )
    .fetch_one(&mut *tx)
    .await?;
    db::notify(
        &mut tx,
        worker.pid,
        "resignation_decided",
        "Your resignation was set aside.",
        json!({ "resignation_pid": saved.pid }),
    )
    .await?;
    db::audit(
        &mut tx,
        "worker",
        worker.pid,
        "resignation_rescinded",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(shared_json(&saved))
}

/// Query for the list.
#[derive(Debug, Deserialize)]
struct ListQuery {
    /// Default `logged`.
    status: Option<String>,
}

/// `GET /api/resignations?status=` — resignations in the caller's organizations, soonest proposed
/// last day first. Privileged callers only. **No reason.**
#[debug_handler]
async fn list(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Query(query): axa::extract::Query<ListQuery>,
    page: super::Page,
) -> Result<Response> {
    let window = super::window(&page)?;
    let status = query.status.unwrap_or_else(|| "logged".to_string());
    if Status::parse(&status).is_none() {
        return Err(unprocessable(
            "status must be logged, withdrawn, accepted or rescinded",
        ));
    }
    let scope = memberships::scope_organization_refs(&ctx, caller.claims()).await?;
    let (limit, offset) = window.bounds();
    // One page with its workers, in the caller's organizations; a removed worker's is left out. Every condition is SQL, so the
    // page is exact.
    let out: Vec<serde_json::Value> = sqlx::query!(
        "SELECT r.pid, r.status, r.logged_on, r.proposed_last_day, r.agreed_last_day,
                w.pid AS worker_pid, w.worker_number, w.department
           FROM resignations r JOIN workers w ON w.pid = r.worker_pid AND w.deleted_at IS NULL
          WHERE r.status = $1 AND ($2::text[] IS NULL OR w.organization_ref = ANY($2))
          ORDER BY r.proposed_last_day, r.id
          LIMIT $3 OFFSET $4",
        status,
        scope.as_deref(),
        limit,
        offset,
    )
    .fetch_all(db::pool(&ctx))
    .await?
    .into_iter()
    .map(|r| {
        json!({
            "pid": r.pid,
            "status": r.status,
            "logged_on": r.logged_on,
            "proposed_last_day": r.proposed_last_day,
            "agreed_last_day": r.agreed_last_day,
            "worker_pid": r.worker_pid,
            "worker_number": r.worker_number,
            "department": r.department,
        })
    })
    .collect();
    Ok(window.respond(out))
}

/// `GET /api/resignations/summary` — resignations by department and, where every cell is large
/// enough, by reason. Groups below the floor are withheld. Privileged callers only.
#[debug_handler]
async fn summary(State(ctx): State<AppContext>, caller: MaybeAuthUser) -> Result<Response> {
    let scope = memberships::scope_organization_refs(&ctx, caller.claims()).await?;
    let counted: Vec<(String, Option<String>)> = sqlx::query!(
        "SELECT w.department, r.reason
           FROM resignations r JOIN workers w ON w.pid = r.worker_pid
          WHERE r.status IN ('logged', 'accepted') AND ($1::text[] IS NULL OR w.organization_ref = ANY($1))",
        scope.as_deref(),
    )
    .fetch_all(db::pool(&ctx))
    .await?
    .into_iter()
    .map(|r| (r.department, r.reason))
    .collect();
    let departments: Vec<serde_json::Value> = rules::summarise(&counted, K_ANONYMITY)
        .into_iter()
        .map(|d| json!({ "department": d.department, "count": d.count, "reasons": d.reasons }))
        .collect();
    format::json(json!({
        "floor": K_ANONYMITY,
        "counted": "logged and accepted resignations",
        "derivation": "A department's count shows only when it reaches the floor, and its split by reason only when every reason also reaches it, so no withheld figure can be worked out from the others.",
        "departments": departments,
    }))
}

/// `GET /api/workers/{pid}/resignation` — for the worker's line managers and HR: whether one is
/// open and the dates. **Never the reason.**
#[debug_handler]
async fn worker_resignation(
    State(ctx): State<AppContext>,
    Path(pid): Path<String>,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    let row = latest(&ctx, worker.pid).await?;
    format::json(json!({ "resignation": row.as_ref().map(shared_json) }))
}

/// The resignation routes.
pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/resignations", get(list))
        .add("/resignations/summary", get(summary))
        .add("/resignations/{pid}/accept", post(accept))
        .add("/resignations/{pid}/rescind", post(rescind))
        .add("/workers/{pid}/resignation", get(worker_resignation))
}
