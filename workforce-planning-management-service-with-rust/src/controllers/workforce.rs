//! Workforce management (WPM-R4–R6): time & attendance, leave, and
//! shift scheduling. Approval races serialize on the request row
//! (`FOR UPDATE`, WPM-D9); balances change in the decision's
//! transaction.

use super::row_json;
use crate::absent::AbsentIsEmpty as _;
use crate::sql_time::{SqlDate, SqlTimestamp};
use axa::extract::{Json, Path, Query};
use axa::prelude::*;
use jiff::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Page, ensure_valid, ensure_worker_in_scope, forbidden, unprocessable};
use crate::auth::MaybeAuthUser;
use crate::db;
use crate::metrics::Metrics;
use crate::models::_entities::{
    leave_entitlements, leave_requests, shift_assignments, shifts, time_entries,
};
use crate::models::records;
use crate::rules::{leave, lifecycle, tokens, workforce, working_time};
use crate::streaming;
use crate::validation::Problems;

/// `POST /api/workers/{pid}/time-entries` body.
#[derive(Debug, Deserialize)]
struct TimeEntryPayload {
    worked_on: Date,
    minutes: i32,
    #[serde(default = "default_kind")]
    kind: String,
    #[serde(default)]
    notes: Option<String>,
    /// The IANA time zone `worked_on` is a date in (WPM-R315); absent is unknown, and "today" is then UTC's.
    #[serde(default)]
    time_zone: Option<String>,
}

/// `POST /api/workers/{pid}/leave-entitlements` body.
#[derive(Debug, Deserialize)]
struct EntitlementPayload {
    kind: String,
    year: i32,
    entitled_days: i32,
}

/// `POST /api/workers/{pid}/leave-requests` body.
#[derive(Debug, Deserialize)]
pub(crate) struct LeaveRequestPayload {
    kind: String,
    start_on: Date,
    end_on: Date,
    #[serde(default)]
    reason: Option<String>,
}

/// `POST /api/shifts` body.
#[derive(Debug, Deserialize)]
struct ShiftPayload {
    department: String,
    starts_at: Timestamp,
    ends_at: Timestamp,
    #[serde(default = "default_headcount")]
    required_headcount: i32,
}

/// `POST /api/shifts/{pid}/assignments` body.
#[derive(Debug, Deserialize)]
struct AssignmentPayload {
    worker_pid: Uuid,
}

/// A `{pid}` reference response.
#[derive(Debug, Serialize)]
struct PidRef {
    pid: String,
}

fn default_kind() -> String {
    "regular".to_string()
}
const fn default_headcount() -> i32 {
    1
}

/// `POST /api/workers/{pid}/time-entries` — record time; the day
/// total is capped at 24 h (WPM-R4).
#[debug_handler]
async fn create_time_entry(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<TimeEntryPayload>,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    let mut problems = Problems::new();
    problems.require_token("kind", tokens::TIME_KINDS, &payload.kind);
    problems.cap_opt("notes", payload.notes.as_deref());
    ensure_valid(&problems.into_vec())?;
    let zone = payload
        .time_zone
        .as_deref()
        .map(crate::dates::named_zone)
        .transpose()
        .map_err(|e| unprocessable(&e))?;
    let (time_zone, clock) = zone.map_or((None, crate::dates::TimeZone::UTC), |(name, zone)| {
        (Some(name), zone)
    });
    workforce::check_worked_on(
        payload.worked_on,
        crate::dates::date_in(jiff::Timestamp::now(), &clock),
        time_zone.as_deref().unwrap_or("UTC"),
    )
    .map_err(|e| unprocessable(&e))?;
    let pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    // Serialize per worker so concurrent time entries cannot bypass the 24-hour daily cap (WPM-R4).
    let _: i32 = sqlx::query_scalar(
        "SELECT id FROM workers WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(worker.id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    let existing: Vec<i32> = sqlx::query_scalar!(
        "SELECT minutes FROM time_entries WHERE worker_pid = $1 AND worked_on = $2 AND deleted_at IS NULL",
        worker.pid,
        SqlDate(payload.worked_on),
    )
    .fetch_all(&mut *tx)
    .await?;
    let existing_minutes = existing
        .iter()
        .try_fold(0_i32, |total, minutes| total.checked_add(*minutes))
        .ok_or_else(|| unprocessable("the day's recorded minutes are too many to total"))?;
    workforce::check_day_minutes(existing_minutes, payload.minutes)
        .map_err(|e| unprocessable(&e))?;
    sqlx::query!(
        "INSERT INTO time_entries (pid, worker_pid, worked_on, minutes, kind, status, notes, time_zone)
         VALUES ($1, $2, $3, $4, $5, 'recorded', $6, $7)",
        pid,
        worker.pid,
        SqlDate(payload.worked_on),
        payload.minutes,
        payload.kind,
        payload.notes,
        time_zone,
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "time_entry",
        pid,
        "time_recorded",
        caller.actor(),
        None,
    )
    .await?;
    streaming::emit_in(
        &mut tx,
        "time_entry",
        "time_recorded",
        &pid.to_string(),
        &worker.worker_number,
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(PidRef {
        pid: pid.to_string(),
    })
}

/// `GET /api/workers/{pid}/time-entries?from=&to=` — entries plus
/// the derived per-day overtime (WPM-R4).
#[derive(Debug, Deserialize)]
struct TimeListParams {
    #[serde(default)]
    from: Option<Date>,
    #[serde(default)]
    to: Option<Date>,
}

#[debug_handler]
async fn list_time_entries(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Query(params): Query<TimeListParams>,
    page: Page,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    super::ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    let window = super::resolve(&page, TIME_LIST_DEFAULT_LIMIT)?;
    let (limit, offset) = window.bounds();
    let rows = sqlx::query_as!(
        time_entries::Model,
        r#"SELECT created_at, updated_at, id, pid, worker_pid, worked_on, minutes,
                  kind, status, notes, deleted_at, time_zone
             FROM time_entries
            WHERE worker_pid = $1 AND deleted_at IS NULL AND ($2::date IS NULL OR worked_on >= $2)
              AND ($3::date IS NULL OR worked_on <= $3)
            ORDER BY worked_on, id
            LIMIT $4 OFFSET $5"#,
        worker.pid,
        params.from.map(SqlDate),
        params.to.map(SqlDate),
        limit,
        offset,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let (rows, more) = window.split(rows);
    // Per-day overtime against the deployment's day (WPM-T383), for the dates on this page. Each date's minutes are
    // totalled by the database over every live entry of that date, not over the rows this page kept, so a date the page
    // boundary splits shows the same figure on both pages as when it is asked for alone (WPM-T709).
    let full_day = super::payroll::contracted_day().map_err(|message| Error::string(&message))?;
    let mut overtime: Vec<serde_json::Value> = Vec::new();
    if let (Some(first), Some(last)) = (rows.first(), rows.last()) {
        let days = sqlx::query!(
            r#"SELECT worked_on,
                      COALESCE(SUM(minutes) FILTER (WHERE kind <> 'overtime'), 0) AS "regular!",
                      COALESCE(SUM(minutes) FILTER (WHERE kind = 'overtime'), 0) AS "explicit!"
                 FROM time_entries
                WHERE worker_pid = $1 AND deleted_at IS NULL AND worked_on BETWEEN $2 AND $3
                GROUP BY worked_on
                ORDER BY worked_on"#,
            worker.pid,
            first.worked_on,
            last.worked_on,
        )
        .fetch_all(db::pool(&ctx))
        .await?;
        for day in days {
            overtime.push(serde_json::json!({
                "worked_on": day.worked_on,
                "overtime_minutes": workforce::overtime_minutes(
                    day_minutes(day.regular)?,
                    day_minutes(day.explicit)?,
                    worker.fte_percent,
                    full_day,
                ),
            }));
        }
    }
    Ok(super::with_next(
        format::json(
            serde_json::json!({ "entries": super::rows_json(&rows)?, "overtime": overtime }),
        )?,
        &window,
        more,
    ))
}

/// Time entries per page, by default: the most one request reads ([`super::MAX_LIMIT`]).
const TIME_LIST_DEFAULT_LIMIT: u64 = super::MAX_LIMIT;

/// One day's total of recorded minutes as the rule takes it. A total that does not fit is refused, never capped.
fn day_minutes(total: i64) -> Result<i32> {
    i32::try_from(total)
        .map_err(|_| unprocessable("the minutes recorded for one day exceed the supported range"))
}

/// `POST /api/time-entries/{pid}/approve` — manager approval; only
/// approved time feeds payroll (WPM-R4).
#[debug_handler]
async fn approve_time_entry(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let entry = sqlx::query!(
        "SELECT id, status FROM time_entries WHERE pid = $1 AND deleted_at IS NULL",
        records::parse_pid(&pid)?,
    )
    .fetch_optional(db::pool(&ctx))
    .await?
    .ok_or(Error::NotFound)?;
    let worker_pid: Uuid = sqlx::query_scalar("SELECT worker_pid FROM time_entries WHERE id = $1")
        .bind(entry.id)
        .fetch_one(db::pool(&ctx))
        .await?;
    let worker = records::worker_by_pid(&ctx, worker_pid).await?;
    super::ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    if caller
        .claims()
        .is_some_and(|c| crate::rules::career::is_self(&c.sub, &worker.person_ref))
    {
        return Err(forbidden("a worker may not approve their own time entry"));
    }
    if entry.status == "approved" {
        return Err(unprocessable("time entry is already approved"));
    }
    let mut tx = db::pool(&ctx).begin().await?;
    // Read again under the row's lock: another approval may have landed since the read above (WPM-D244).
    let locked: String = sqlx::query_scalar(
        "SELECT status FROM time_entries WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(entry.id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    if locked == "approved" {
        return Err(unprocessable("time entry is already approved"));
    }
    let row = sqlx::query_as!(
        time_entries::Model,
        r#"UPDATE time_entries SET status = 'approved' WHERE id = $1
        RETURNING created_at, updated_at, id, pid, worker_pid, worked_on, minutes,
                  kind, status, notes, deleted_at, time_zone"#,
        entry.id,
    )
    .fetch_one(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "time_entry",
        row.pid,
        "time_approved",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(row_json(&row)?)
}

/// `POST /api/workers/{pid}/leave-entitlements` — grant.
#[debug_handler]
async fn create_entitlement(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<EntitlementPayload>,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    let mut problems = Problems::new();
    problems.require_token("kind", tokens::LEAVE_KINDS, &payload.kind);
    if !(2_000_i32..=2_100_i32).contains(&payload.year) {
        problems.push(format!("year {} out of range", payload.year));
    }
    if payload.entitled_days < 0_i32 || payload.entitled_days > 366_i32 {
        problems.push(format!(
            "entitled_days {} out of range 0-366",
            payload.entitled_days
        ));
    }
    ensure_valid(&problems.into_vec())?;
    let existing = sqlx::query_scalar!(
        r#"SELECT 1 AS "one!" FROM leave_entitlements
            WHERE worker_pid = $1 AND kind = $2 AND year = $3 AND deleted_at IS NULL LIMIT 1"#,
        worker.pid,
        payload.kind,
        payload.year,
    )
    .fetch_optional(db::pool(&ctx))
    .await?;
    if existing.is_some() {
        return Err(unprocessable(
            "entitlement already exists for this kind and year",
        ));
    }
    let pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    lock_leave_balance(&mut tx, worker.pid).await?;
    // Leave approved before the grant is already used (WPM-R5).
    sqlx::query(
        "INSERT INTO leave_entitlements (pid, worker_pid, kind, year, entitled_days, used_days)
         SELECT $1, $2, $3, $4, $5, COALESCE(SUM(days), 0)::int FROM leave_requests
          WHERE worker_pid = $2 AND kind = $3 AND status = 'approved' AND deleted_at IS NULL
            AND EXTRACT(YEAR FROM start_on)::int = $4",
    )
    .bind(pid)
    .bind(worker.pid)
    .bind(&payload.kind)
    .bind(payload.year)
    .bind(payload.entitled_days)
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "leave_entitlement",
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

/// One worker's grants and leave decisions take turns, so neither misses what the other is writing (WPM-R5).
async fn lock_leave_balance(tx: &mut sqlx::PgConnection, worker_pid: Uuid) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('leave_balance'), hashtext($1::text))")
        .bind(worker_pid)
        .execute(tx)
        .await?;
    Ok(())
}

/// `GET /api/workers/{pid}/leave-entitlements` — balances.
#[debug_handler]
async fn list_entitlements(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    let rows = sqlx::query_as!(
        leave_entitlements::Model,
        r#"SELECT created_at, updated_at, id, pid, worker_pid, kind, year,
                  entitled_days, used_days, deleted_at
             FROM leave_entitlements WHERE worker_pid = $1 AND deleted_at IS NULL ORDER BY id"#,
        worker.pid,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    audit_leave_read(&ctx, &caller, &worker, "balances", rows.len()).await?;
    format::json(super::rows_json(&rows)?)
}

/// Another person's leave was read: who read whose, which view and how many rows, never the kind or the dates. Leave
/// is a high-tier record (it says who is on sickness or parental leave), so the trail can answer "who learned this"
/// (`spec/auth.md`). A person reading their own leave writes nothing, and nor does an empty answer.
async fn audit_leave_read(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    worker: &crate::models::_entities::workers::Model,
    view: &str,
    count: usize,
) -> Result<()> {
    if count == 0 || !crate::auth::acting_for_other(caller, &worker.person_ref) {
        return Ok(());
    }
    db::audit(
        &mut *db::pool(ctx).acquire().await?,
        "worker",
        worker.pid,
        "leave_read",
        caller.actor(),
        Some(serde_json::json!({ "view": view, "count": count })),
    )
    .await?;
    Ok(())
}

/// `POST /api/workers/{pid}/leave-requests` — request leave. The
/// balance is **checked** here (annual over-balance ⇒ 422; sick may
/// flag negative) and **decremented on approval** (WPM-R5).
#[debug_handler]
async fn create_leave_request(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<LeaveRequestPayload>,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    create_leave_for(&ctx, &caller, &worker, payload).await
}

/// Request leave for this worker: validated, balance-checked, audited. Shared by the HR route
/// and `/api/me/leave-requests`.
pub(crate) async fn create_leave_for(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    worker: &crate::models::_entities::workers::Model,
    payload: LeaveRequestPayload,
) -> Result<Response> {
    let mut problems = Problems::new();
    problems.require_token("kind", tokens::LEAVE_KINDS, &payload.kind);
    problems.cap_opt("reason", payload.reason.as_deref());
    ensure_valid(&problems.into_vec())?;
    leave::validate_reason(&payload.kind, payload.reason.as_deref())
        .map_err(|e| unprocessable(&e))?;
    let days = leave::day_span(payload.start_on, payload.end_on).map_err(|e| unprocessable(&e))?;
    let mut tx = db::pool(ctx).begin().await?;
    // The balance and the other requests are read under the lock every grant and decision takes, so two requests at once
    // cannot both miss each other (WPM-R325).
    lock_leave_balance(&mut tx, worker.pid).await?;
    ensure_no_leave_overlap(
        &mut tx,
        worker.pid,
        payload.start_on,
        payload.end_on,
        &["requested", "approved"],
        None,
    )
    .await?;
    let check = balance_check(&mut tx, worker, &payload.kind, payload.start_on, days).await?;
    let negative = match check {
        leave::BalanceCheck::Ok { .. } => false,
        leave::BalanceCheck::NegativeFlagged { .. } => true,
        leave::BalanceCheck::OverBalance {
            remaining,
            requested,
        } => {
            return Err(unprocessable(&format!(
                "requested {requested} calendar days exceeds remaining balance {remaining} calendar days"
            )));
        }
    };
    let pid = Uuid::new_v4();
    sqlx::query!(
        "INSERT INTO leave_requests (pid, worker_pid, kind, start_on, end_on, days, status, negative_balance, reason)
         VALUES ($1, $2, $3, $4, $5, $6, 'requested', $7, $8)",
        pid,
        worker.pid,
        payload.kind,
        SqlDate(payload.start_on),
        SqlDate(payload.end_on),
        days,
        negative,
        payload.reason,
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "leave_request",
        pid,
        "leave_requested",
        caller.actor(),
        None,
    )
    .await?;
    streaming::emit_in(
        &mut tx,
        "leave_request",
        "leave_requested",
        &pid.to_string(),
        &worker.worker_number,
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(serde_json::json!({ "pid": pid, "days": days, "negative_balance": negative }))
}

/// Refuse leave that shares a day with this worker's other leave in one of `statuses`, so that no day is charged twice
/// (WPM-R325). Hold [`lock_leave_balance`] first. The refusal gives the dates and never the kind (WPM-D29).
async fn ensure_no_leave_overlap(
    tx: &mut sqlx::PgConnection,
    worker_pid: Uuid,
    start_on: Date,
    end_on: Date,
    statuses: &[&str],
    except: Option<i32>,
) -> Result<()> {
    let other: Option<(Uuid, String, SqlDate, SqlDate)> = sqlx::query_as(
        "SELECT pid, status, start_on, end_on FROM leave_requests
          WHERE worker_pid = $1 AND deleted_at IS NULL AND status = ANY($2)
            AND start_on <= $4 AND end_on >= $3 AND ($5::int IS NULL OR id <> $5)
          ORDER BY start_on, id LIMIT 1",
    )
    .bind(worker_pid)
    .bind(statuses)
    .bind(SqlDate(start_on))
    .bind(SqlDate(end_on))
    .bind(except)
    .fetch_optional(tx)
    .await?;
    match other {
        None => Ok(()),
        Some((pid, status, from, to)) => Err(unprocessable(&format!(
            "this overlaps leave already {status} from {from} to {to} ({pid})"
        ))),
    }
}

/// The balance verdict for `kind` in the request's starting year.
async fn balance_check(
    tx: &mut sqlx::PgConnection,
    worker: &crate::models::_entities::workers::Model,
    kind: &str,
    start_on: Date,
    days: i32,
) -> Result<leave::BalanceCheck> {
    let year = i32::from(start_on.year());
    let entitlement = sqlx::query!(
        "SELECT entitled_days, used_days FROM leave_entitlements
          WHERE worker_pid = $1 AND kind = $2 AND year = $3 AND deleted_at IS NULL LIMIT 1",
        worker.pid,
        kind,
        year,
    )
    .fetch_optional(tx)
    .await?;
    let (entitled, used) = entitlement.map_or((0_i32, 0_i32), |e| (e.entitled_days, e.used_days));
    leave::check_balance(kind, entitled, used, days).map_err(|e| unprocessable(&e))
}

/// `GET /api/workers/{pid}/leave-requests`.
#[debug_handler]
async fn list_leave_requests(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    let rows = sqlx::query_as!(
        leave_requests::Model,
        r#"SELECT created_at, updated_at, id, pid, worker_pid, kind, start_on, end_on,
                  days, status, negative_balance, reason, decided_by, decided_at,
                  deleted_at
             FROM leave_requests WHERE worker_pid = $1 AND deleted_at IS NULL ORDER BY id"#,
        worker.pid,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    audit_leave_read(&ctx, &caller, &worker, "requests", rows.len()).await?;
    format::json(super::rows_json(&rows)?)
}

/// `GET /api/leave-requests` query.
#[derive(Debug, Deserialize)]
struct LeaveListParams {
    /// `requested` (the default: what waits for a decision), `approved`, `rejected` or `cancelled`.
    #[serde(default)]
    status: Option<String>,
}

/// One leave request in the approver's list: the request and the name of who asked, so the page makes one call, not one
/// per worker (WPM-R306).
#[derive(Serialize, sqlx::FromRow)]
struct LeaveListRow {
    pid: Uuid,
    worker_pid: Uuid,
    kind: String,
    start_on: SqlDate,
    end_on: SqlDate,
    days: i32,
    status: String,
    negative_balance: bool,
    reason: Option<String>,
    decided_by: Option<String>,
    decided_at: Option<SqlTimestamp>,
    worker_display_name: String,
}

/// `GET /api/leave-requests?status=requested` — leave requests across the workers the caller may see, oldest first, one
/// page at a time. For the approver's list, which used to fetch every worker and then each worker's requests (WPM-R306).
/// Privileged callers only (the route's audience); a caller whose scope is organizations sees only those.
#[debug_handler]
async fn list_pending_leave(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Query(params): Query<LeaveListParams>,
    page: Page,
) -> Result<Response> {
    let status = params.status.as_deref().unwrap_or("requested");
    if !["requested", "approved", "rejected", "cancelled"].contains(&status) {
        return Err(unprocessable(
            "status must be requested, approved, rejected or cancelled",
        ));
    }
    let window = super::resolve(&page, LEAVE_LIST_DEFAULT_LIMIT)?;
    let scope = crate::models::memberships::scope_organization_refs(&ctx, caller.claims()).await?;
    let scope = if super::is_org_unscoped(&caller) {
        None
    } else {
        scope
    };
    let (limit, offset) = window.bounds();
    let rows: Vec<LeaveListRow> = sqlx::query_as::<_, LeaveListRow>(
        "SELECT l.pid, l.worker_pid, l.kind, l.start_on, l.end_on, l.days,
                l.status, l.negative_balance, l.reason, l.decided_by, l.decided_at,
                w.display_name AS worker_display_name
           FROM leave_requests l
           JOIN workers w ON w.pid = l.worker_pid AND w.deleted_at IS NULL
          WHERE l.deleted_at IS NULL AND l.status = $1
            AND ($2::text[] IS NULL OR w.organization_ref = ANY($2))
          ORDER BY l.id
          LIMIT $3 OFFSET $4",
    )
    .bind(status)
    .bind(scope.as_deref())
    .bind(limit)
    .bind(offset)
    .fetch_all(db::pool(&ctx))
    .await?;
    let (rows, more) = window.split(rows);
    // The approver's list names many people, so the entry names none: who read it, which status and how many.
    if crate::auth::require_auth() && !rows.is_empty() {
        db::audit(
            &mut *db::pool(&ctx).acquire().await?,
            "leave_request",
            Uuid::new_v4(),
            "leave_list_read",
            caller.actor(),
            Some(serde_json::json!({ "status": status, "count": rows.len() })),
        )
        .await?;
    }
    Ok(super::with_next(
        axum::Json(rows).into_response(),
        &window,
        more,
    ))
}

/// Leave requests per page, by default.
const LEAVE_LIST_DEFAULT_LIMIT: u64 = 100;

/// One leave decision (`approved` / `rejected` / `cancelled`),
/// serialized on the locked request row; approval decrements the
/// balance in the same transaction (WPM-R5, WPM-D9).
#[expect(
    clippy::too_many_lines,
    reason = "the audit is written per decision, each with its literal action"
)]
pub(crate) async fn decide_leave(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    pid: &str,
    to: &str,
) -> Result<Response> {
    let pid = records::parse_pid(pid)?;
    // Whose request it is never changes, so the worker and the caller's scope are settled before the transaction opens. A
    // transaction holds its connection and its locks, so it never waits for a second connection.
    let owner: Uuid = sqlx::query_scalar(
        "SELECT worker_pid FROM leave_requests WHERE pid = $1 AND deleted_at IS NULL LIMIT 1",
    )
    .bind(pid)
    .fetch_optional(db::pool(ctx))
    .await?
    .ok_or(Error::NotFound)?;
    let worker = records::worker_by_pid(ctx, owner).await?;
    super::ensure_worker_in_scope(ctx, caller, &worker).await?;
    let mut tx = db::pool(ctx).begin().await?;
    // Lock the request row: two racing approvers serialize here; the
    // loser sees the already-decided status and gets the 422.
    let request = sqlx::query!(
        "SELECT id, status, kind, start_on, end_on, days, worker_pid FROM leave_requests
          WHERE pid = $1 AND deleted_at IS NULL LIMIT 1 FOR UPDATE",
        pid,
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    if to == "approved"
        && caller
            .claims()
            .is_some_and(|c| crate::rules::career::is_self(&c.sub, &worker.person_ref))
    {
        return Err(forbidden(
            "a worker may not approve their own leave request",
        ));
    }
    lifecycle::check("leave request", lifecycle::LEAVE, &request.status, to)
        .map_err(|e| unprocessable(&e))?;
    let was = request.status.clone();
    let year = i32::from(request.start_on.year());
    let days = request.days;
    // Balance mutation: approve uses days; cancelling an approved
    // request restores them.
    let delta = leave_delta(to, &was, days)?;
    lock_leave_balance(&mut tx, request.worker_pid).await?;
    let entitlement = sqlx::query!(
        "SELECT id, entitled_days, used_days FROM leave_entitlements
          WHERE worker_pid = $1 AND kind = $2 AND year = $3 AND deleted_at IS NULL LIMIT 1 FOR UPDATE",
        request.worker_pid,
        request.kind,
        year,
    )
    .fetch_optional(&mut *tx)
    .await?;
    // An approval is judged on the balance as it is now, under the lock (WPM-R5): two requests cannot both be approved and
    // overdraw annual leave, and the flag says whether this approval took the balance below nothing.
    let mut negative = None;
    if to == "approved" {
        // Requests made before the check existed can still overlap: the second of them is refused here.
        ensure_no_leave_overlap(
            &mut tx,
            request.worker_pid,
            request.start_on.get(),
            request.end_on.get(),
            &["approved"],
            Some(request.id),
        )
        .await?;
        let (entitled, used) = entitlement
            .as_ref()
            .map_or((0_i32, 0_i32), |e| (e.entitled_days, e.used_days));
        match leave::check_balance(&request.kind, entitled, used, delta)
            .map_err(|e| unprocessable(&e))?
        {
            leave::BalanceCheck::Ok { .. } => negative = Some(false),
            leave::BalanceCheck::NegativeFlagged { .. } => negative = Some(true),
            // With no entitlement recorded there is no balance to refuse on; the request was checked when it was made.
            leave::BalanceCheck::OverBalance { .. } if entitlement.is_none() => {}
            leave::BalanceCheck::OverBalance {
                remaining,
                requested,
            } => {
                return Err(unprocessable(&format!(
                    "requested {requested} calendar days exceeds remaining balance {remaining} calendar days"
                )));
            }
        }
    }
    let row = sqlx::query_as!(
        leave_requests::Model,
        r#"UPDATE leave_requests SET status = $2, decided_by = $3, decided_at = now(),
                  negative_balance = COALESCE($4, negative_balance) WHERE id = $1
        RETURNING created_at, updated_at, id, pid, worker_pid, kind, start_on, end_on,
                  days, status, negative_balance, reason, decided_by, decided_at,
                  deleted_at"#,
        request.id,
        to,
        caller.actor(),
        negative,
    )
    .fetch_one(&mut *tx)
    .await?;
    if delta != 0_i32
        && let Some(entitlement) = entitlement
    {
        sqlx::query!(
            "UPDATE leave_entitlements SET used_days = used_days + $2 WHERE id = $1",
            entitlement.id,
            delta,
        )
        .execute(&mut *tx)
        .await?;
    }
    let snapshot = Some(serde_json::json!({ "from": was, "days": days }));
    // One literal action per decision, so the audit guard can read each.
    match to {
        "approved" => {
            db::audit(
                &mut tx,
                "leave_request",
                row.pid,
                "leave_approved",
                caller.actor(),
                snapshot,
            )
            .await?;
        }
        "rejected" => {
            db::audit(
                &mut tx,
                "leave_request",
                row.pid,
                "leave_rejected",
                caller.actor(),
                snapshot,
            )
            .await?;
        }
        "cancelled" => {
            db::audit(
                &mut tx,
                "leave_request",
                row.pid,
                "leave_cancelled",
                caller.actor(),
                snapshot,
            )
            .await?;
        }
        _ => {
            return Err(super::internal(
                "a leave decision is approved, rejected or cancelled",
            ));
        }
    }
    let event = format!("leave_{to}");
    streaming::emit_in(
        &mut tx,
        "leave_request",
        &event,
        &row.pid.to_string(),
        "",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    if to == "approved" || to == "rejected" {
        Metrics::global().leave_decided_total.inc();
    }
    format::json(row_json(&row)?)
}

/// `POST /api/leave-requests/{pid}/approve`.
#[debug_handler]
async fn approve_leave(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    decide_leave(&ctx, &caller, &pid, "approved").await
}

/// `POST /api/leave-requests/{pid}/reject`.
#[debug_handler]
async fn reject_leave(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    decide_leave(&ctx, &caller, &pid, "rejected").await
}

/// `POST /api/leave-requests/{pid}/cancel`.
#[debug_handler]
async fn cancel_leave(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    decide_leave(&ctx, &caller, &pid, "cancelled").await
}

/// `POST /api/shifts` — plan a shift.
#[debug_handler]
async fn create_shift(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<ShiftPayload>,
) -> Result<Response> {
    let mut problems = Problems::new();
    problems.require_text("department", &payload.department);
    if payload.ends_at <= payload.starts_at {
        problems.push("ends_at must be after starts_at".to_string());
    }
    if payload.required_headcount < 1_i32 {
        problems.push("required_headcount must be at least 1".to_string());
    }
    ensure_valid(&problems.into_vec())?;
    let pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        "INSERT INTO shifts (pid, department, starts_at, ends_at, required_headcount) VALUES ($1, $2, $3, $4, $5)",
        pid,
        payload.department,
        SqlTimestamp(payload.starts_at),
        SqlTimestamp(payload.ends_at),
        payload.required_headcount,
    )
    .execute(&mut *tx)
    .await?;
    db::audit(&mut tx, "shift", pid, "created", caller.actor(), None).await?;
    tx.commit().await?;
    format::json(PidRef {
        pid: pid.to_string(),
    })
}

/// `GET /api/shifts?department=&date=&from=&to=` — the rota (WPM-R6), a page at a time (WPM-T710).
///
/// `date` is the shifts that start on that day. `from` and `to` are a window of days: every shift any part of which
/// falls in it, so a shift that began before `from` and is still under way is there. All three are UTC dates, until a
/// duty site has a time zone (WPM-T712).
#[derive(Debug, Deserialize)]
struct RotaParams {
    #[serde(default)]
    department: Option<String>,
    #[serde(default)]
    date: Option<Date>,
    #[serde(default)]
    from: Option<Date>,
    #[serde(default)]
    to: Option<Date>,
}

/// The assigned people a rota may not name to this caller (WPM-R302): another organization's, unless it is the caller.
async fn assignees_outside_scope<'a>(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    assignments: impl Iterator<Item = &'a shift_assignments::Model>,
) -> Result<std::collections::HashSet<Uuid>> {
    let Some(scope) = super::list_scope(ctx, caller).await? else {
        return Ok(std::collections::HashSet::new());
    };
    let assigned: Vec<Uuid> = assignments.map(|a| a.worker_pid).collect();
    let others: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT pid, person_ref FROM workers WHERE pid = ANY($1) AND NOT organization_ref = ANY($2)",
    )
    .bind(&assigned)
    .bind(&scope)
    .fetch_all(db::pool(ctx))
    .await?;
    Ok(others
        .into_iter()
        .filter(|(_, person_ref)| crate::auth::acting_for_other(caller, person_ref))
        .map(|(pid, _)| pid)
        .collect())
}

#[debug_handler]
#[expect(
    clippy::too_many_lines,
    reason = "one filtered page of shifts, with the seats the reader may see named"
)]
async fn list_shifts(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Query(params): Query<RotaParams>,
    page: Page,
) -> Result<Response> {
    if let (Some(from), Some(to)) = (params.from, params.to)
        && to < from
    {
        return Err(unprocessable("to must not be before from"));
    }
    let window = super::window(&page)?;
    let (limit, offset) = window.bounds();
    // Every filter is in the statement, before the page is cut, so earlier shifts never hide the days asked for; the
    // order ends in the row's id, so two shifts that start together keep their places from page to page.
    let rows: Vec<shifts::Model> = sqlx::query_as::<_, shifts::Model>(
        "SELECT created_at, updated_at, id, pid, department,
                starts_at, ends_at, required_headcount, deleted_at
           FROM shifts
          WHERE deleted_at IS NULL
            AND ($1::text IS NULL OR department = $1)
            AND ($2::date IS NULL OR (starts_at AT TIME ZONE 'UTC')::date = $2)
            AND ($3::date IS NULL OR ends_at > ($3::date)::timestamp AT TIME ZONE 'UTC')
            AND ($4::date IS NULL OR starts_at < ($4::date + 1)::timestamp AT TIME ZONE 'UTC')
          ORDER BY starts_at, id
          LIMIT $5 OFFSET $6",
    )
    .bind(&params.department)
    .bind(params.date.map(SqlDate))
    .bind(params.from.map(SqlDate))
    .bind(params.to.map(SqlDate))
    .bind(limit)
    .bind(offset)
    .fetch_all(db::pool(&ctx))
    .await?;
    let (rows, more) = window.split(rows);
    // Attach assignments per shift, read in one statement.
    let shift_pids: Vec<Uuid> = rows.iter().map(|s| s.pid).collect();
    let mut by_shift: std::collections::HashMap<Uuid, Vec<shift_assignments::Model>> =
        std::collections::HashMap::new();
    for assignment in sqlx::query_as!(
        shift_assignments::Model,
        r#"SELECT created_at, updated_at, id, pid, shift_pid, worker_pid,
                  deleted_at
             FROM shift_assignments WHERE shift_pid = ANY($1) AND deleted_at IS NULL ORDER BY id"#,
        &shift_pids,
    )
    .fetch_all(db::pool(&ctx))
    .await?
    {
        by_shift
            .entry(assignment.shift_pid)
            .or_default()
            .push(assignment);
    }
    // A shift belongs to no organization; the people on it do. The cover counts every seat, and the list names the
    // assignees of the caller's scope and the caller themself (WPM-R302).
    let unnamed = assignees_outside_scope(&ctx, &caller, by_shift.values().flatten()).await?;
    // Approved leave of the people assigned, read once: leave approved after the assignment does not remove it, so the
    // seat would still read as filled. Each assignment says whether its person is available, and each shift how many
    // seats are still to fill (WPM-T711). Only "not available" is said, never the kind of leave or its dates (WPM-D29).
    let assigned_workers: Vec<Uuid> = by_shift
        .values()
        .flatten()
        .map(|assignment| assignment.worker_pid)
        .collect();
    let mut leave_by_worker: std::collections::HashMap<Uuid, Vec<(Date, Date)>> =
        std::collections::HashMap::new();
    if !assigned_workers.is_empty() {
        for request in sqlx::query!(
            "SELECT worker_pid, start_on, end_on FROM leave_requests
              WHERE worker_pid = ANY($1) AND status = 'approved' AND deleted_at IS NULL",
            &assigned_workers,
        )
        .fetch_all(db::pool(&ctx))
        .await?
        {
            leave_by_worker
                .entry(request.worker_pid)
                .or_default()
                .push((request.start_on.get(), request.end_on.get()));
        }
    }
    let mut out = Vec::with_capacity(rows.len());
    for shift in rows {
        let assignments = by_shift.remove(&shift.pid).or_empty();
        let mut available = Vec::with_capacity(assignments.len());
        let mut seats = Vec::with_capacity(assignments.len());
        for assignment in &assignments {
            let on_leave = leave_by_worker
                .get(&assignment.worker_pid)
                .is_some_and(|ranges| {
                    ranges.iter().any(|(start, end)| {
                        workforce::leave_covers_shift(
                            shift.starts_at.get(),
                            shift.ends_at.get(),
                            *start,
                            *end,
                        )
                    })
                });
            available.push(!on_leave);
            if unnamed.contains(&assignment.worker_pid) {
                continue;
            }
            let mut seat = super::row_json(assignment)?;
            if let Some(fields) = seat.as_object_mut() {
                fields.insert("available".to_string(), serde_json::Value::Bool(!on_leave));
            }
            seats.push(seat);
        }
        let cover = workforce::cover(shift.required_headcount, &available);
        out.push(serde_json::json!({ "shift": super::row_json(&shift)?, "assignments": seats, "cover": cover }));
    }
    Ok(super::with_next(format::json(out)?, &window, more))
}

/// Refuse a shift the worker cannot take: a double booking, approved leave on its days (WPM-R6), or a day after they left (WPM-R323). Assigning a shift and
/// handing one over both ask here (WPM-R325). Locks the worker's row, so two assignments at once take turns.
pub(super) async fn ensure_can_take_shift(
    tx: &mut sqlx::PgConnection,
    worker_pid: Uuid,
    starts_at: Timestamp,
    ends_at: Timestamp,
) -> Result<()> {
    // Serialize shift assignments per worker so concurrent calls cannot double-book (WPM-R6).
    let _: i32 = sqlx::query_scalar(
        "SELECT id FROM workers WHERE pid = $1 AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(worker_pid)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    // After the lock above, so that no two assignments each hold the row shared and wait for the other.
    super::ending::ensure_not_left(tx, worker_pid, Some(crate::dates::date_of(starts_at))).await?;
    // Double-booking: any live assignment to an overlapping live shift.
    let theirs = sqlx::query!(
        r#"SELECT s.pid, s.starts_at,
                  s.ends_at
             FROM shift_assignments a JOIN shifts s ON s.pid = a.shift_pid AND s.deleted_at IS NULL
            WHERE a.worker_pid = $1 AND a.deleted_at IS NULL
            ORDER BY a.id"#,
        worker_pid,
    )
    .fetch_all(&mut *tx)
    .await?;
    for other in &theirs {
        if workforce::windows_overlap(
            starts_at,
            ends_at,
            other.starts_at.get(),
            other.ends_at.get(),
        ) {
            return Err(unprocessable(&format!(
                "double booking: worker already assigned to an overlapping shift ({})",
                other.pid
            )));
        }
    }
    // Leave conflict: any approved leave overlapping the shift's dates.
    let approved_leave = sqlx::query!(
        "SELECT kind, start_on, end_on FROM leave_requests
          WHERE worker_pid = $1 AND status = 'approved' AND deleted_at IS NULL ORDER BY id",
        worker_pid,
    )
    .fetch_all(&mut *tx)
    .await?;
    for request in &approved_leave {
        // The same rule the rota reads a covered seat by: a duty that ends at midnight and leave from the next day
        // are back to back (WPM-T711).
        if workforce::leave_covers_shift(
            starts_at,
            ends_at,
            request.start_on.get(),
            request.end_on.get(),
        ) {
            // Never expose the leave kind (e.g. `sick`) or its dates to schedulers (WPM-D29, WPM-D73).
            return Err(unprocessable("worker is unavailable during this shift"));
        }
    }
    Ok(())
}

/// `POST /api/shifts/{pid}/assignments` — assign a worker. Refuses
/// a double booking (overlapping assigned shift) and an assignment
/// overlapping approved leave (WPM-R6).
#[debug_handler]
async fn assign_shift(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<AssignmentPayload>,
) -> Result<Response> {
    let shift = sqlx::query!(
        r#"SELECT pid, starts_at,
                  ends_at
             FROM shifts WHERE pid = $1 AND deleted_at IS NULL"#,
        records::parse_pid(&pid)?,
    )
    .fetch_optional(db::pool(&ctx))
    .await?
    .ok_or(Error::NotFound)?;
    let worker = records::worker_by_pid(&ctx, payload.worker_pid).await?;
    ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    let mut tx = db::pool(&ctx).begin().await?;
    ensure_can_take_shift(
        &mut tx,
        worker.pid,
        shift.starts_at.get(),
        shift.ends_at.get(),
    )
    .await?;
    let new_pid = Uuid::new_v4();
    sqlx::query!(
        "INSERT INTO shift_assignments (pid, shift_pid, worker_pid) VALUES ($1, $2, $3)",
        new_pid,
        shift.pid,
        worker.pid,
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "shift_assignment",
        new_pid,
        "shift_assigned",
        caller.actor(),
        None,
    )
    .await?;
    streaming::emit_in(
        &mut tx,
        "shift_assignment",
        "shift_assigned",
        &new_pid.to_string(),
        &worker.worker_number,
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(PidRef {
        pid: new_pid.to_string(),
    })
}

/// `DELETE /api/shift-assignments/{pid}` — unassign (soft delete).
#[debug_handler]
async fn unassign_shift(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let pid = records::parse_pid(&pid)?;
    let (id, worker_pid): (i32, Uuid) = sqlx::query_as(
        "SELECT id, worker_pid FROM shift_assignments WHERE pid = $1 AND deleted_at IS NULL",
    )
    .bind(pid)
    .fetch_optional(db::pool(&ctx))
    .await?
    .ok_or(Error::NotFound)?;
    super::worker_to_write(&ctx, &caller, worker_pid).await?;
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        "UPDATE shift_assignments SET deleted_at = now() WHERE id = $1",
        id
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "shift_assignment",
        pid,
        "deleted",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::empty_json()
}

/// `GET /api/workforce/working-time?department=&as_of=` query.
#[derive(Debug, Deserialize)]
struct WorkingTimeQuery {
    department: Option<String>,
    as_of: Option<Date>,
}

/// The change to a leave balance when a request moves to `to` from `was`: approving uses `days`, cancelling an approved
/// request restores them, anything else changes nothing.
fn leave_delta(to: &str, was: &str, days: i32) -> Result<i32> {
    if to == "approved" {
        Ok(days)
    } else if to == "cancelled" && was == "approved" {
        days.checked_neg()
            .ok_or_else(|| unprocessable("the leave days exceed the supported range"))
    } else {
        Ok(0)
    }
}

/// `date` moved by `days` whole days (negative goes back), or an error outside the calendar.
fn shift_days(date: Date, days: i64) -> Result<Date> {
    jiff::Span::new()
        .try_days(days)
        .and_then(|span| date.checked_add(span))
        .map_err(|_| unprocessable("the date is outside the supported calendar"))
}

/// The start of a window of `weeks` weeks ending on `as_of`, or an error when it does not fit the calendar.
fn weeks_back(as_of: Date, weeks: i64) -> Result<Date> {
    let days = weeks
        .checked_mul(-7)
        .ok_or_else(|| unprocessable("the reference period is too long"))?;
    shift_days(as_of, days)
}

/// How far the rest-gap check looks around `as_of` (days, each way) —
/// recent turnarounds and the *planned* rota alike.
const REST_WINDOW_DAYS: i64 = 28;

/// One shift's `(starts, ends)` in UTC, for the rest-gap check.
type ShiftInterval = (Timestamp, Timestamp);

/// One worker's three resolved working-time limits.
struct WorkerLimits {
    weeks: crate::rules::jurisdiction::Resolution,
    ceiling: crate::rules::jurisdiction::Resolution,
    rest: crate::rules::jurisdiction::Resolution,
}

impl WorkerLimits {
    /// The window and ceiling, when both are configured.
    fn average(&self) -> Option<(i64, i64)> {
        Some((self.weeks.integer()?, self.ceiling.integer()?))
    }
}

/// `GET /api/workforce/working-time` — the advisory working-time
/// guardrails (WPM-R27): per worker, the average of **recorded** minutes
/// (all non-deleted entries — a safety signal does not wait for approval)
/// over the trailing reference window, with WPM-D16 terms and the ceiling
/// flag, plus rest-gap breaches across recent and planned shift assignments.
/// Each worker's three limits come from their organization's jurisdiction
/// profile over the chain of their `work_jurisdiction` (WPM-D144, WPM-T380);
/// a limit with no row is **not configured**, counted, never a pass.
/// Flags only — nothing is refused (WPM-D19). Visibility equals the rota's:
/// flagged workers are named.
#[debug_handler]
#[expect(
    clippy::too_many_lines,
    reason = "limits → minutes → shifts → rest breaches → flagged, linearly"
)]
async fn working_time(
    axa::extract::Query(query): axa::extract::Query<WorkingTimeQuery>,
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
) -> Result<Response> {
    use crate::rules::jurisdiction::Resolution;
    let as_of = query.as_of.unwrap_or_else(crate::dates::today);
    let department = query.department.as_deref();
    let scoped = super::list_scope(&ctx, &caller).await?;
    // Every worker in scope, with where their work is done: the limits are per worker.
    let places: Vec<(Uuid, String, Option<String>)> = sqlx::query!(
        "SELECT pid, organization_ref, work_jurisdiction FROM workers
          WHERE deleted_at IS NULL AND ($1::text IS NULL OR department = $1) ORDER BY id",
        department,
    )
    .fetch_all(db::pool(&ctx))
    .await?
    .into_iter()
    .filter(|w| {
        scoped
            .as_ref()
            .is_none_or(|orgs| orgs.iter().any(|o| o == &w.organization_ref))
    })
    .map(|w| (w.pid, w.organization_ref, w.work_jurisdiction))
    .collect();
    let workers_checked = places.len();
    let organizations: Vec<String> = places
        .iter()
        .map(|(_, org, _)| org.clone())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    let profiles =
        super::jurisdictions::profiles_for(crate::db::pool(&ctx), &organizations).await?;
    let empty = super::jurisdictions::Profile::default();
    let limits: std::collections::BTreeMap<Uuid, WorkerLimits> = places
        .iter()
        .map(|(pid, org, place)| {
            let profile = profiles.get(org).unwrap_or(&empty);
            let get = |key| profile.resolve(key, place.as_deref(), as_of);
            (
                *pid,
                WorkerLimits {
                    weeks: get(working_time::REFERENCE_WEEKS_KEY),
                    ceiling: get(working_time::MAX_AVERAGE_WEEKLY_MINUTES_KEY),
                    rest: get(working_time::MIN_DAILY_REST_MINUTES_KEY),
                },
            )
        })
        .collect();
    // Workers grouped by their (window, ceiling): one database pass per distinct pair.
    let mut groups: std::collections::BTreeMap<(i64, i64), Vec<Uuid>> =
        std::collections::BTreeMap::new();
    for (pid, limit) in &limits {
        if let Some(pair) = limit.average() {
            groups.entry(pair).or_default().push(*pid);
        }
    }
    // Recorded minutes per worker over their window, summed by the database: only the workers over
    // their ceiling come back (the same comparison as `working_time::over_average`). The weekly
    // rollup (`time_entry_weeks`, kept by triggers) first names the workers whose weeks touching the
    // window add up to more than the ceiling, a superset of the answer, looking only at workers with
    // a week at the heavy floor; only their entries are then summed over the exact window.
    let mut minutes_of: std::collections::BTreeMap<Uuid, i64> = std::collections::BTreeMap::new();
    for (&(weeks, ceiling), pids) in &groups {
        let window_start = weeks_back(as_of, weeks)?;
        // A ceiling over a window too long for an i64 is more minutes than anyone can have recorded: nobody in the group is over it.
        let Some(total_ceiling) = ceiling.checked_mul(weeks) else {
            continue;
        };
        let heavy = working_time::heavy_week_minutes(ceiling, weeks).unwrap_or(0);
        // One bind for the whole list (`ANY`), so the statement's parameter limit does not apply.
        let rows = sqlx::query!(
            r#"WITH heavy AS (
                   SELECT DISTINCT worker_pid FROM time_entry_weeks
                    WHERE week_start >= date_trunc('week', $1::date + 1)::date AND week_start <= $2::date
                      AND minutes >= $4::bigint AND worker_pid = ANY($5::uuid[])),
                    maybe AS (
                   SELECT w.worker_pid FROM time_entry_weeks w
                    WHERE w.worker_pid IN (SELECT worker_pid FROM heavy)
                      AND w.week_start >= date_trunc('week', $1::date + 1)::date AND w.week_start <= $2::date
                    GROUP BY w.worker_pid HAVING SUM(w.minutes) > $3::bigint)
               SELECT t.worker_pid, SUM(t.minutes)::bigint AS "total!"
                 FROM time_entries t
                WHERE t.worker_pid IN (SELECT worker_pid FROM maybe)
                  AND t.deleted_at IS NULL AND t.worked_on > $1::date AND t.worked_on <= $2::date
                GROUP BY t.worker_pid HAVING SUM(t.minutes) > $3::bigint"#,
            SqlDate(window_start),
            SqlDate(as_of),
            total_ceiling,
            heavy,
            pids.as_slice(),
        )
        .fetch_all(db::pool(&ctx))
        .await?;
        for row in rows {
            minutes_of.insert(row.worker_pid, row.total);
        }
    }
    // Shift intervals per worker around `as_of` (recent + planned): only the shifts in the window.
    let rest_start = shift_days(as_of, -REST_WINDOW_DAYS)?;
    let rest_end = shift_days(as_of, REST_WINDOW_DAYS)?;
    let rest_end_exclusive = shift_days(rest_end, 1)?;
    let utc_midnight = |date: Date| crate::sql_time::SqlTimestamp(crate::dates::start_of_day(date));
    let shift_rows = sqlx::query!(
        r#"SELECT pid, starts_at,
                  ends_at
             FROM shifts WHERE deleted_at IS NULL AND starts_at >= $1 AND starts_at < $2"#,
        utc_midnight(rest_start),
        utc_midnight(rest_end_exclusive),
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let window_shifts: std::collections::BTreeMap<Uuid, ShiftInterval> = shift_rows
        .iter()
        .map(|shift| (shift.pid, (shift.starts_at.get(), shift.ends_at.get())))
        .collect();
    let window_pids: Vec<Uuid> = window_shifts.keys().copied().collect();
    let mut assigned: Vec<(Uuid, ShiftInterval)> = Vec::new();
    for assignment in sqlx::query!(
        "SELECT shift_pid, worker_pid FROM shift_assignments WHERE deleted_at IS NULL AND shift_pid = ANY($1) ORDER BY id",
        &window_pids,
    )
    .fetch_all(db::pool(&ctx))
    .await?
    {
        if let Some(interval) = window_shifts.get(&assignment.shift_pid) {
            assigned.push((assignment.worker_pid, *interval));
        }
    }
    let breaches_of = working_time::breaches_by_worker(&assigned, |pid| {
        limits.get(&pid).and_then(|limit| limit.rest.integer())
    });
    // A worker flagged only for rest still shows their total over their own window (if configured).
    for pid in breaches_of.keys() {
        if minutes_of.contains_key(pid) {
            continue;
        }
        let Some((weeks, _)) = limits.get(pid).and_then(WorkerLimits::average) else {
            continue;
        };
        let total = sqlx::query_scalar!(
            "SELECT SUM(minutes)::bigint FROM time_entries
              WHERE deleted_at IS NULL AND worker_pid = $1 AND worked_on > $2 AND worked_on <= $3",
            *pid,
            SqlDate(weeks_back(as_of, weeks)?),
            SqlDate(as_of),
        )
        .fetch_one(db::pool(&ctx))
        .await?;
        minutes_of.insert(*pid, total.unwrap_or(0));
    }
    let mut candidates: Vec<Uuid> = minutes_of
        .keys()
        .chain(breaches_of.keys())
        .copied()
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    candidates.sort_unstable();
    let limit_json = |resolution: &Resolution| serde_json::to_value(resolution).unwrap_or_default();
    let mut flagged = Vec::new();
    {
        let people = sqlx::query!(
            "SELECT pid, display_name, department, work_jurisdiction FROM workers
              WHERE deleted_at IS NULL AND ($1::text IS NULL OR department = $1) AND pid = ANY($2)
              ORDER BY id",
            department,
            &candidates,
        )
        .fetch_all(db::pool(&ctx))
        .await?;
        for worker in &people {
            let Some(limit) = limits.get(&worker.pid) else {
                continue;
            };
            let total_minutes = minutes_of.get(&worker.pid).copied().unwrap_or(0);
            let average = limit.average();
            let over = average.is_some_and(|(weeks, ceiling)| {
                working_time::over_average(total_minutes, weeks, ceiling)
            });
            let breaches = breaches_of.get(&worker.pid).map_or(&[][..], Vec::as_slice);
            if !working_time::is_flagged(over, breaches.len()) {
                continue;
            }
            flagged.push(serde_json::json!({
                "worker_pid": worker.pid,
                "display_name": worker.display_name,
                "department": worker.department,
                "work_jurisdiction": worker.work_jurisdiction,
                "average_weekly": average.map(|(weeks, _)| serde_json::json!({
                    "numerator_minutes": total_minutes,
                    "denominator_weeks": weeks,
                    "value_minutes_per_week": working_time::weekly_average(total_minutes, weeks),
                })),
                "over_average": over,
                "limits": {
                    "reference_weeks": limit_json(&limit.weeks),
                    "max_average_weekly_minutes": limit_json(&limit.ceiling),
                    "min_daily_rest_minutes": limit_json(&limit.rest),
                },
                "rest_breaches": breaches.iter().map(|breach| serde_json::json!({
                    "prev_end": breach.prev_end,
                    "next_start": breach.next_start,
                    "gap_minutes": breach.gap_minutes,
                })).collect::<Vec<_>>(),
            }));
        }
    }
    // Counts only: who has no limit is not a flag and names no one.
    let count =
        |test: &dyn Fn(&WorkerLimits) -> bool| limits.values().filter(|limit| test(limit)).count();
    let not_configured = serde_json::json!({
        "average": count(&|limit| limit.average().is_none()),
        "rest": count(&|limit| limit.rest.integer().is_none()),
        "no_work_jurisdiction": places.iter().filter(|(_, _, place)| place.is_none()).count(),
    });
    format::json(serde_json::json!({
        "as_of": as_of,
        "rest_window_days": REST_WINDOW_DAYS,
        "workers_checked": workers_checked,
        "flagged": flagged,
        "not_configured": not_configured,
        "derivation": "advisory only, nothing is refused (WPM-D19); each worker's limits come from their organization's \
                       jurisdiction profile for where the work is done (WPM-D144), and a limit with no profile row is \
                       not configured, never a pass; average = all recorded (not merely approved) minutes over the \
                       trailing reference window; rest breaches = consecutive shift assignments (recent and planned, \
                       ±28 days) closer than the rest floor",
    }))
}

/// The workforce routes.
pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/workers/{pid}/time-entries", post(create_time_entry))
        .add("/workers/{pid}/time-entries", get(list_time_entries))
        .add("/time-entries/{pid}/approve", post(approve_time_entry))
        .add(
            "/workers/{pid}/leave-entitlements",
            post(create_entitlement),
        )
        .add("/workers/{pid}/leave-entitlements", get(list_entitlements))
        .add("/workers/{pid}/leave-requests", post(create_leave_request))
        .add("/workers/{pid}/leave-requests", get(list_leave_requests))
        .add("/leave-requests", get(list_pending_leave))
        .add("/leave-requests/{pid}/approve", post(approve_leave))
        .add("/leave-requests/{pid}/reject", post(reject_leave))
        .add("/leave-requests/{pid}/cancel", post(cancel_leave))
        .add("/shifts", post(create_shift))
        .add("/shifts", get(list_shifts))
        .add("/workforce/working-time", get(working_time))
        .add("/shifts/{pid}/assignments", post(assign_shift))
        .add("/shift-assignments/{pid}", delete(unassign_shift))
}

#[cfg(test)]
mod arithmetic_tests {
    use super::*;

    #[test]
    fn a_days_total_fits_or_is_refused() {
        assert_eq!(day_minutes(90).ok(), Some(90));
        assert_eq!(day_minutes(i64::from(i32::MAX)).ok(), Some(i32::MAX));
        assert!(day_minutes(i64::from(i32::MAX) + 1).is_err());
    }

    #[test]
    fn leave_delta_signs_and_refuses_min() {
        assert_eq!(leave_delta("approved", "pending", 3).ok(), Some(3));
        assert_eq!(leave_delta("cancelled", "approved", 3).ok(), Some(-3));
        assert_eq!(leave_delta("cancelled", "pending", 3).ok(), Some(0));
        assert!(leave_delta("cancelled", "approved", i32::MIN).is_err());
    }

    #[test]
    fn date_shifts_refuse_the_calendar_edge() {
        let d = crate::dates::ymd(2026, 3, 1).expect("date");
        assert_eq!(shift_days(d, -1).ok(), crate::dates::ymd(2026, 2, 28));
        assert!(shift_days(Date::MAX, 1).is_err());
        assert_eq!(weeks_back(d, 1).ok(), crate::dates::ymd(2026, 2, 22));
        assert!(weeks_back(d, i64::MAX).is_err());
        assert!(weeks_back(d, i64::MAX / 7).is_err());
    }
}
