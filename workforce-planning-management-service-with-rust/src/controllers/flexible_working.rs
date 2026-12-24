//! **Flexible working requests** (WPM-R126, WPM-D77): a worker asks for a different working
//! arrangement; a person decides. Pure rules in [`crate::rules::flexible_working`].
//!
//! The worker's side (`/api/me/flexible-working`) is in [`super::me`]; this module holds the shared
//! logic and the side of whoever decides. The software computes the **decide-by date**, flags a
//! request that is overdue, limits how many a worker may make, and keeps the record. It never
//! decides, and an approved change of hours is a *proposal* for HR to apply to the contract.
//!
//! Who decides: the worker's line manager (anywhere up the chain) or a privileged caller, and
//! **never the worker themself**. An appeal is decided by someone other than who refused. A decision
//! is a write, so under the reference policy only HR can make one; a deployer who wants managers to
//! decide grants them write access in their policy.

use super::ensure_org_in_scope;
use super::forbidden;
use axa::extract::{Json, Path};
use axa::prelude::*;
use jiff::civil::Date;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use super::unprocessable;
use crate::auth::{self, MaybeAuthUser};
use crate::db;
use crate::models::_entities::{flexible_working_requests as requests, workers};
use crate::models::{memberships, records};
use crate::need_to_know::facts_for;
use crate::rules::access::Relation;
use crate::rules::flexible_working::{self as rules, Action, Status};
use crate::sql_time::SqlDate;
use crate::validation::Problems;

use super::jurisdictions::Scope;
use super::statutory_defaults::{self as statutory, InForce};

// ─── Configuration (the profile's, else the deployer's, else starting-point defaults) ─────

fn setting(name: &str) -> Option<String> {
    crate::compat::env_var(name).filter(|v| !v.trim().is_empty())
}

/// The deployer's whole-number setting `name`, if set and `min..=max`; one that does not check is refused (RCA-IN-2).
fn number(name: &str, min: u32, max: u32) -> Result<Option<u32>, String> {
    crate::settings::whole(
        name,
        &format!("a whole number from {min} to {max}"),
        |n: &u32| (min..=max).contains(n),
    )
}

/// The deployer's settings, each checked once at start (RCA-IN-4).
///
/// # Errors
///
/// The first one that is supplied but invalid, naming it.
pub fn check_settings() -> Result<(), String> {
    number(
        "WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_DECISION_MONTHS",
        1,
        12,
    )?;
    number(
        "WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_REQUESTS_PER_YEAR",
        0,
        100,
    )?;
    number(
        "WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_APPEAL_CALENDAR_DAYS",
        0,
        366,
    )?;
    reasons_setting()?;
    Ok(())
}

fn reasons_setting() -> Result<Option<Vec<String>>, String> {
    let name = "WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_REFUSAL_REASONS";
    setting(name)
        .map(|text| rules::parse_reasons(&text).map_err(|error| format!("{name}: {error}")))
        .transpose()
}

/// Calendar months a decision may take: the worker's profile
/// (`flexible_working.decision_months`), else `WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_DECISION_MONTHS` (at most 12, at least
/// 1), else 2.
#[must_use]
pub fn decision_months(scope: Option<&Scope>, as_of: Date) -> InForce<u32> {
    let name = "WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_DECISION_MONTHS";
    statutory::integer(
        scope,
        name,
        as_of,
        crate::settings::met_again(number(name, 1, 12)),
        rules::DEFAULT_DECISION_MONTHS,
    )
}

/// Requests a worker may make in 12 calendar months: the profile's
/// (`flexible_working.requests_per_year`), else `WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_REQUESTS_PER_YEAR`, else 2; `0` for no
/// limit.
#[must_use]
pub fn requests_per_year(scope: Option<&Scope>, as_of: Date) -> InForce<u32> {
    let name = "WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_REQUESTS_PER_YEAR";
    statutory::integer(
        scope,
        name,
        as_of,
        crate::settings::met_again(number(name, 0, 100)),
        rules::DEFAULT_REQUESTS_PER_YEAR,
    )
}

/// Calendar days to appeal a refusal: the profile's (`flexible_working.appeal_calendar_days`), else
/// `WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_APPEAL_CALENDAR_DAYS`, else 14.
#[must_use]
pub fn appeal_calendar_days(scope: Option<&Scope>, as_of: Date) -> InForce<u32> {
    let name = "WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_APPEAL_CALENDAR_DAYS";
    statutory::integer(
        scope,
        name,
        as_of,
        crate::settings::met_again(number(name, 0, 366)),
        rules::DEFAULT_APPEAL_CALENDAR_DAYS,
    )
}

/// The allowed refusal reasons: the profile's (`flexible_working.refusal_reasons`), else
/// `WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_REFUSAL_REASONS` (comma-separated lowercase tokens), else the defaults.
#[must_use]
pub fn refusal_reasons(scope: Option<&Scope>, as_of: Date) -> InForce<Vec<String>> {
    let name = "WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_REFUSAL_REASONS";
    let configured = crate::settings::met_again(reasons_setting());
    statutory::pick(
        scope,
        name,
        as_of,
        |value| {
            value
                .as_names()
                .and_then(|names| rules::parse_reasons(&names.join(",")).ok())
        },
        configured,
        rules::DEFAULT_REFUSAL_REASONS
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
    )
}

/// The calendar days `worker` has to appeal, from their own chain.
async fn appeal_days_for(ctx: &AppContext, worker: &workers::Model, as_of: Date) -> Result<u32> {
    let scope = Scope::for_worker(crate::db::pool(ctx), worker).await?;
    Ok(appeal_calendar_days(Some(&scope), as_of).value)
}

// ─── Views ──────────────────────────────────────────────────────────────────

fn status_of(row: &requests::Model) -> Result<Status> {
    Status::parse(&row.status).ok_or_else(|| super::internal("a request has an unknown status"))
}

fn view(row: &requests::Model, today: Date, appeal_days: u32) -> serde_json::Value {
    let status = Status::parse(&row.status);
    let overdue = status.is_some_and(|s| rules::is_overdue(s, row.decide_by.get(), today));
    json!({
        "pid": row.pid,
        "kind": row.kind,
        "requested_on": row.requested_on,
        "proposed_start": row.proposed_start,
        "proposed_fte_percent": row.proposed_fte_percent,
        "effect_on_team": row.effect_on_team,
        "how_to_manage": row.how_to_manage,
        "status": row.status,
        "decide_by": row.decide_by,
        "overdue": overdue,
        "decided_on": row.decided_on,
        "decision_reason": row.decision_reason,
        "decision_note": row.decision_note,
        "counter_note": row.counter_note,
        "counter_fte_percent": row.counter_fte_percent,
        "trial_until": row.trial_until,
        "appealed_on": row.appealed_on,
        "appeal_note": row.appeal_note,
        "can_appeal": status == Some(Status::Refused)
            && row.decided_on.is_some_and(|on| rules::can_appeal(on.get(), today, appeal_days)),
        // The software never changes a contract: an agreed change of hours is for HR to apply.
        "hr_to_apply_fte_percent": if status.is_some_and(Status::is_agreed) {
            if status == Some(Status::Accepted) { row.counter_fte_percent.or(row.proposed_fte_percent) } else { row.proposed_fte_percent }
        } else {
            None
        },
    })
}

// ─── The worker's side (called from /api/me) ─────────────────────────────────

/// `POST /api/me/flexible-working` body.
#[derive(Debug, Deserialize)]
pub(crate) struct RequestPayload {
    kind: String,
    proposed_start: Date,
    #[serde(default)]
    proposed_fte_percent: Option<i32>,
    /// The worker's own view of the effect on the team. Their words; not for health detail.
    #[serde(default)]
    effect_on_team: Option<String>,
    /// How they think it might be managed.
    #[serde(default)]
    how_to_manage: Option<String>,
}

fn clean(value: Option<&String>) -> Option<String> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Make a request. Shared with `/api/me/flexible-working`.
pub(crate) async fn create_for(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    worker: &workers::Model,
    payload: RequestPayload,
) -> Result<Response> {
    let today = crate::dates::today();
    let mut problems = Problems::new();
    if let Some(t) = &payload.effect_on_team {
        problems.cap_text("effect_on_team", t);
    }
    if let Some(t) = &payload.how_to_manage {
        problems.cap_text("how_to_manage", t);
    }
    super::ensure_valid(&problems.into_vec())?;
    rules::validate_request(
        &payload.kind,
        payload.proposed_start,
        payload.proposed_fte_percent,
        today,
    )
    .map_err(|e| unprocessable(&e))?;
    let scope = Scope::for_worker(crate::db::pool(ctx), worker).await?;
    let per_year = requests_per_year(Some(&scope), today);
    let limit = per_year.value;
    let months = decision_months(Some(&scope), today);
    let decide_by = rules::decide_by(today, months.value)
        .ok_or_else(|| unprocessable("the decision date runs past the supported calendar"))?;
    let pid = Uuid::new_v4();
    let mut tx = db::pool(ctx).begin().await?;
    // The year's requests are counted under the worker's lock, so two at once cannot both be the last allowed (WPM-D244).
    sqlx::query("SELECT 1 FROM workers WHERE pid = $1 FOR UPDATE")
        .bind(worker.pid)
        .execute(&mut *tx)
        .await?;
    let previous: Vec<(Date, Status)> = sqlx::query!(
        "SELECT requested_on, status FROM flexible_working_requests WHERE worker_pid = $1",
        worker.pid,
    )
    .fetch_all(&mut *tx)
    .await?
    .iter()
    .filter_map(|r| Some((r.requested_on.get(), Status::parse(&r.status)?)))
    .collect();
    if !rules::within_limit(&previous, today, limit) {
        return Err(unprocessable(&format!(
            "you have already made {limit} requests in the last 12 calendar months"
        )));
    }
    sqlx::query!(
        "INSERT INTO flexible_working_requests (pid, worker_pid, kind, requested_on, proposed_start, proposed_fte_percent,
                                                effect_on_team, how_to_manage, status, decide_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        pid,
        worker.pid,
        payload.kind,
        SqlDate(today),
        SqlDate(payload.proposed_start),
        payload.proposed_fte_percent,
        clean(payload.effect_on_team.as_ref()),
        clean(payload.how_to_manage.as_ref()),
        Status::Requested.as_str(),
        SqlDate(decide_by),
    )
    .execute(&mut *tx)
    .await?;
    if let Some(manager) = worker.manager_pid {
        db::notify(
            &mut tx,
            manager,
            "flexible_working_requested",
            &format!(
                "{} asked for a flexible working arrangement.",
                worker.display_name
            ),
            json!({ "worker_pid": worker.pid, "request_pid": pid, "decide_by": decide_by }),
        )
        .await?;
    }
    db::audit(
        &mut tx,
        "worker",
        worker.pid,
        "flexible_working_requested",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(json!({
        "pid": pid,
        "decide_by": decide_by,
        // Where the period and the limit came from: the worker's profile, the setting or the default (WPM-D153).
        "basis": { "decision_months": months.came_from, "requests_per_year": per_year.came_from },
    }))
}

/// The worker's own requests, newest first. Shared with `/api/me/flexible-working`.
pub(crate) async fn list_for(ctx: &AppContext, worker: &workers::Model) -> Result<Response> {
    let today = crate::dates::today();
    let rows = sqlx::query_as!(
        requests::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, kind, requested_on,
                  proposed_start, proposed_fte_percent, effect_on_team, how_to_manage, status, decide_by, decided_on,
                  decided_by, decision_reason, decision_note, counter_note, counter_fte_percent, trial_until, appealed_on,
                  appeal_note, appeal_decided_by
             FROM flexible_working_requests WHERE worker_pid = $1 ORDER BY id DESC"#,
        worker.pid,
    )
    .fetch_all(db::pool(ctx))
    .await?;
    let appeal_days = appeal_days_for(ctx, worker, today).await?;
    format::json(
        rows.iter()
            .map(|r| view(r, today, appeal_days))
            .collect::<Vec<_>>(),
    )
}

async fn own_request(
    ctx: &AppContext,
    worker: &workers::Model,
    pid: &str,
) -> Result<requests::Model> {
    request_by_pid(ctx, records::parse_pid(pid)?, Some(worker.pid))
        .await?
        .ok_or(Error::NotFound)
}

/// A request by its pid, and, when `worker_pid` is given, only if it is that worker's.
async fn request_by_pid(
    ctx: &AppContext,
    pid: Uuid,
    worker_pid: Option<Uuid>,
) -> Result<Option<requests::Model>> {
    Ok(sqlx::query_as!(
        requests::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, kind, requested_on,
                  proposed_start, proposed_fte_percent, effect_on_team, how_to_manage, status, decide_by, decided_on,
                  decided_by, decision_reason, decision_note, counter_note, counter_fte_percent, trial_until, appealed_on,
                  appeal_note, appeal_decided_by
             FROM flexible_working_requests WHERE pid = $1 AND ($2::uuid IS NULL OR worker_pid = $2)"#,
        pid,
        worker_pid,
    )
    .fetch_optional(db::pool(ctx))
    .await?)
}

/// The audit of one move, by its event: one literal action per arm.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per kind, so each action is a literal the audit guard can read"
)]
async fn audit_move(
    tx: &mut sqlx::PgConnection,
    worker_pid: Uuid,
    event: Event,
    actor: Option<&str>,
) -> Result<()> {
    let connection = tx;
    match event {
        Event::Withdrawn => {
            db::audit(
                connection,
                "worker",
                worker_pid,
                "flexible_working_withdrawn",
                actor,
                None,
            )
            .await
        }
        Event::Accepted => {
            db::audit(
                connection,
                "worker",
                worker_pid,
                "flexible_working_accepted",
                actor,
                None,
            )
            .await
        }
        Event::Declined => {
            db::audit(
                connection,
                "worker",
                worker_pid,
                "flexible_working_declined",
                actor,
                None,
            )
            .await
        }
        Event::Appealed => {
            db::audit(
                connection,
                "worker",
                worker_pid,
                "flexible_working_appealed",
                actor,
                None,
            )
            .await
        }
        Event::Approved => {
            db::audit(
                connection,
                "worker",
                worker_pid,
                "flexible_working_approved",
                actor,
                None,
            )
            .await
        }
        Event::Refused => {
            db::audit(
                connection,
                "worker",
                worker_pid,
                "flexible_working_refused",
                actor,
                None,
            )
            .await
        }
        Event::CounterProposed => {
            db::audit(
                connection,
                "worker",
                worker_pid,
                "flexible_working_counter_proposed",
                actor,
                None,
            )
            .await
        }
        Event::AppealUpheld => {
            db::audit(
                connection,
                "worker",
                worker_pid,
                "flexible_working_appeal_upheld",
                actor,
                None,
            )
            .await
        }
        Event::AppealDismissed => {
            db::audit(
                connection,
                "worker",
                worker_pid,
                "flexible_working_appeal_dismissed",
                actor,
                None,
            )
            .await
        }
    }?;
    Ok(())
}

/// What a move records in the audit trail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    Withdrawn,
    Accepted,
    Declined,
    Appealed,
    Approved,
    Refused,
    CounterProposed,
    AppealUpheld,
    AppealDismissed,
}

impl Event {
    /// The move of the rules that this event is.
    const fn action(self) -> Action {
        match self {
            Self::Withdrawn => Action::Withdraw,
            Self::Accepted => Action::Accept,
            Self::Declined => Action::Decline,
            Self::Appealed => Action::Appeal,
            Self::Approved => Action::Approve,
            Self::Refused => Action::Refuse,
            Self::CounterProposed => Action::Counter,
            Self::AppealUpheld => Action::Uphold,
            Self::AppealDismissed => Action::Dismiss,
        }
    }
}

/// Make one move: the request is read again under its lock and judged as it is there (WPM-D244). `apply` fills in the rest, and may
/// refuse. The people it concerns are told in the same transaction, so a move is never made without them being told.
async fn move_to(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    worker: &workers::Model,
    id: i32,
    event: Event,
    apply: impl FnOnce(&mut requests::Model) -> Result<()> + Send,
) -> Result<requests::Model> {
    let mut tx = db::pool(ctx).begin().await?;
    let mut row = sqlx::query_as!(
        requests::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, kind, requested_on,
                  proposed_start, proposed_fte_percent, effect_on_team, how_to_manage, status, decide_by, decided_on,
                  decided_by, decision_reason, decision_note, counter_note, counter_fte_percent, trial_until, appealed_on,
                  appeal_note, appeal_decided_by
             FROM flexible_working_requests WHERE id = $1 FOR UPDATE"#,
        id,
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    let to = rules::next(status_of(&row)?, event.action()).map_err(|e| unprocessable(&e))?;
    apply(&mut row)?;
    to.as_str().clone_into(&mut row.status);
    let saved = sqlx::query_as!(
        requests::Model,
        r#"UPDATE flexible_working_requests
              SET status = $2, decided_on = $3, decided_by = $4, decision_reason = $5, decision_note = $6,
                  counter_note = $7, counter_fte_percent = $8, trial_until = $9, appealed_on = $10, appeal_note = $11,
                  appeal_decided_by = $12
            WHERE id = $1
        RETURNING created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, kind, requested_on,
                  proposed_start, proposed_fte_percent, effect_on_team, how_to_manage, status, decide_by, decided_on,
                  decided_by, decision_reason, decision_note, counter_note, counter_fte_percent, trial_until, appealed_on,
                  appeal_note, appeal_decided_by"#,
        row.id,
        row.status,
        row.decided_on,
        row.decided_by,
        row.decision_reason,
        row.decision_note,
        row.counter_note,
        row.counter_fte_percent,
        row.trial_until,
        row.appealed_on,
        row.appeal_note,
        row.appeal_decided_by,
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    audit_move(&mut tx, worker.pid, event, caller.actor()).await?;
    tell(&mut tx, worker, event, &saved).await?;
    tx.commit().await?;
    Ok(saved)
}

/// Tell whoever a move concerns: the manager of an appeal, and the worker of an answer. The worker's own other moves tell no one.
async fn tell(
    tx: &mut sqlx::PgConnection,
    worker: &workers::Model,
    event: Event,
    saved: &requests::Model,
) -> Result<()> {
    let answer = match event {
        Event::Withdrawn | Event::Accepted | Event::Declined => return Ok(()),
        Event::Appealed => {
            if let Some(manager) = worker.manager_pid {
                db::notify(
                    tx,
                    manager,
                    "flexible_working_appeal",
                    &format!(
                        "{} appealed a flexible working decision.",
                        worker.display_name
                    ),
                    json!({ "worker_pid": worker.pid, "request_pid": saved.pid }),
                )
                .await?;
            }
            return Ok(());
        }
        Event::Approved | Event::Refused | Event::CounterProposed => {
            "Your flexible working request has an answer."
        }
        Event::AppealUpheld | Event::AppealDismissed => {
            "Your flexible working appeal has an answer."
        }
    };
    db::notify(
        tx,
        worker.pid,
        "flexible_working_decided",
        answer,
        json!({ "request_pid": saved.pid, "outcome": saved.status }),
    )
    .await?;
    Ok(())
}

/// Withdraw. Shared with `/api/me/flexible-working/{pid}/withdraw`.
pub(crate) async fn withdraw_for(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    worker: &workers::Model,
    pid: &str,
) -> Result<Response> {
    let row = own_request(ctx, worker, pid).await?;
    let saved = move_to(ctx, caller, worker, row.id, Event::Withdrawn, |_| Ok(())).await?;
    let today = crate::dates::today();
    format::json(view(
        &saved,
        today,
        appeal_days_for(ctx, worker, today).await?,
    ))
}

/// `POST /api/me/flexible-working/{pid}/respond` body.
#[derive(Debug, Deserialize)]
pub(crate) struct RespondPayload {
    /// `accept` or `decline`.
    response: String,
}

/// Answer a counter-proposal. Shared with `/api/me/flexible-working/{pid}/respond`.
pub(crate) async fn respond_for(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    worker: &workers::Model,
    pid: &str,
    payload: RespondPayload,
) -> Result<Response> {
    let event = match payload.response.as_str() {
        "accept" => Event::Accepted,
        "decline" => Event::Declined,
        _ => return Err(unprocessable("response must be accept or decline")),
    };
    let row = own_request(ctx, worker, pid).await?;
    let saved = move_to(ctx, caller, worker, row.id, event, |_| Ok(())).await?;
    let today = crate::dates::today();
    format::json(view(
        &saved,
        today,
        appeal_days_for(ctx, worker, today).await?,
    ))
}

/// `POST /api/me/flexible-working/{pid}/appeal` body.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct AppealPayload {
    #[serde(default)]
    note: Option<String>,
}

/// Appeal a refusal, once, within the window. Shared with `/api/me/flexible-working/{pid}/appeal`.
pub(crate) async fn appeal_for(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    worker: &workers::Model,
    pid: &str,
    payload: AppealPayload,
) -> Result<Response> {
    let mut problems = Problems::new();
    if let Some(t) = &payload.note {
        problems.cap_text("note", t);
    }
    super::ensure_valid(&problems.into_vec())?;
    let row = own_request(ctx, worker, pid).await?;
    let today = crate::dates::today();
    let appeal_days = appeal_days_for(ctx, worker, today).await?;
    let note = clean(payload.note.as_ref());
    let saved = move_to(ctx, caller, worker, row.id, Event::Appealed, |a| {
        if !a
            .decided_on
            .is_some_and(|on| rules::can_appeal(on.get(), today, appeal_days))
        {
            return Err(unprocessable(&format!(
                "an appeal must be made within {appeal_days} calendar days of the refusal"
            )));
        }
        a.appealed_on = Some(SqlDate(today));
        a.appeal_note = note;
        Ok(())
    })
    .await?;
    format::json(view(&saved, today, appeal_days))
}

// ─── The deciding side ──────────────────────────────────────────────────────

/// May this caller decide on this worker's request? A line manager (anywhere up the chain) or a
/// privileged caller, and never the worker themself.
pub(crate) async fn ensure_decider(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    worker: &workers::Model,
) -> Result<()> {
    if !auth::require_auth() {
        return Ok(());
    }
    let claims = caller
        .claims()
        .ok_or_else(|| super::unauthorized("sign in"))?;
    let facts = facts_for(ctx, claims, worker).await?;
    if facts.relation == Relation::Own {
        return Err(unprocessable("nobody decides their own request"));
    }
    if facts.privileged || facts.relation == Relation::Manager {
        Ok(())
    } else {
        Err(forbidden(
            "only the worker's line manager or HR decides a request",
        ))
    }
}

async fn request_and_worker(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    pid: &str,
) -> Result<(requests::Model, workers::Model)> {
    let row = request_by_pid(ctx, records::parse_pid(pid)?, None)
        .await?
        .ok_or(Error::NotFound)?;
    let worker = records::worker_by_pid(ctx, row.worker_pid).await?;
    ensure_org_in_scope(ctx, caller, &worker.organization_ref).await?;
    Ok((row, worker))
}

/// `POST /api/flexible-working/{pid}/decide` body.
#[derive(Debug, Deserialize)]
struct DecidePayload {
    /// `approve`, `refuse` or `counter`.
    outcome: String,
    /// For a refusal: one of the allowed reasons.
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    note: Option<String>,
    /// For an approval: a trial that ends on this day.
    #[serde(default)]
    trial_until: Option<Date>,
    /// For a counter-proposal: what is offered instead.
    #[serde(default)]
    counter_note: Option<String>,
    #[serde(default)]
    counter_fte_percent: Option<i32>,
}

/// `POST /api/flexible-working/{pid}/decide` — approve, refuse (with a reason from the list) or
/// offer something different. Never the worker's own request. An agreed change of hours is a
/// proposal for HR to apply; the contract is not changed here.
#[debug_handler]
async fn decide(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<DecidePayload>,
) -> Result<Response> {
    let (row, worker) = request_and_worker(&ctx, &caller, &pid).await?;
    ensure_decider(&ctx, &caller, &worker).await?;
    let mut problems = Problems::new();
    for (field, text) in [
        ("note", &payload.note),
        ("counter_note", &payload.counter_note),
    ] {
        if let Some(t) = text {
            problems.cap_text(field, t);
        }
    }
    super::ensure_valid(&problems.into_vec())?;
    let today = crate::dates::today();
    let event = match payload.outcome.as_str() {
        "approve" => Event::Approved,
        "refuse" => Event::Refused,
        "counter" => Event::CounterProposed,
        _ => return Err(unprocessable("outcome must be approve, refuse or counter")),
    };
    let scope = Scope::for_worker(crate::db::pool(&ctx), &worker).await?;
    let allowed = refusal_reasons(Some(&scope), today).value;
    let allowed_refs: Vec<&str> = allowed.iter().map(String::as_str).collect();
    match event {
        Event::Refused => {
            let reason = payload
                .reason
                .as_deref()
                .ok_or_else(|| unprocessable("a refusal needs a reason from the list"))?;
            rules::validate_refusal_reason(reason, &allowed_refs).map_err(|e| unprocessable(&e))?;
        }
        Event::CounterProposed => {
            if clean(payload.counter_note.as_ref()).is_none() {
                return Err(unprocessable(
                    "a counter-proposal says what is offered (counter_note)",
                ));
            }
            if payload
                .counter_fte_percent
                .is_some_and(|p| !(1_i32..=100_i32).contains(&p))
            {
                return Err(unprocessable(
                    "counter_fte_percent must be between 1 and 100",
                ));
            }
        }
        _ => {}
    }
    if event == Event::Approved && payload.trial_until.is_some_and(|t| t < row.proposed_start) {
        return Err(unprocessable(
            "a trial cannot end before the arrangement starts",
        ));
    }
    let actor = caller.actor().map(ToString::to_string);
    let (reason, note, counter_note, counter_fte, trial) = (
        payload.reason.clone().filter(|_| event == Event::Refused),
        clean(payload.note.as_ref()),
        clean(payload.counter_note.as_ref()).filter(|_| event == Event::CounterProposed),
        payload
            .counter_fte_percent
            .filter(|_| event == Event::CounterProposed),
        payload.trial_until.filter(|_| event == Event::Approved),
    );
    let saved = move_to(&ctx, &caller, &worker, row.id, event, |a| {
        a.decided_on = Some(SqlDate(today));
        a.decided_by = actor;
        a.decision_reason = reason;
        a.decision_note = note;
        a.counter_note = counter_note;
        a.counter_fte_percent = counter_fte;
        a.trial_until = trial.map(SqlDate);
        Ok(())
    })
    .await?;
    let appeal_days = appeal_calendar_days(Some(&scope), today).value;
    format::json(view(&saved, today, appeal_days))
}

/// `POST /api/flexible-working/{pid}/appeal-decision` body.
#[derive(Debug, Deserialize)]
struct AppealDecisionPayload {
    /// `uphold` (the request is approved) or `dismiss`.
    outcome: String,
    #[serde(default)]
    note: Option<String>,
}

/// `POST /api/flexible-working/{pid}/appeal-decision` — decide an appeal. Made by someone other
/// than who refused the request.
#[debug_handler]
async fn decide_appeal(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<AppealDecisionPayload>,
) -> Result<Response> {
    let (row, worker) = request_and_worker(&ctx, &caller, &pid).await?;
    ensure_decider(&ctx, &caller, &worker).await?;
    let event = match payload.outcome.as_str() {
        "uphold" => Event::AppealUpheld,
        "dismiss" => Event::AppealDismissed,
        _ => return Err(unprocessable("outcome must be uphold or dismiss")),
    };
    let mut problems = Problems::new();
    if let Some(t) = &payload.note {
        problems.cap_text("note", t);
    }
    super::ensure_valid(&problems.into_vec())?;
    let note = clean(payload.note.as_ref());
    let today = crate::dates::today();
    let actor = caller.actor().map(ToString::to_string);
    let saved = move_to(&ctx, &caller, &worker, row.id, event, |a| {
        if actor.is_some() && actor == a.decided_by {
            return Err(unprocessable(
                "an appeal is decided by someone other than who refused the request",
            ));
        }
        a.appeal_decided_by = actor;
        if note.is_some() {
            a.decision_note = note;
        }
        Ok(())
    })
    .await?;
    format::json(view(
        &saved,
        today,
        appeal_days_for(&ctx, &worker, today).await?,
    ))
}

/// Query for the list.
#[derive(Debug, Deserialize)]
struct ListQuery {
    status: Option<String>,
    /// `true` for only those past their decide-by date.
    overdue: Option<bool>,
}

/// `GET /api/flexible-working?status=&overdue=` — requests the caller may decide: for a manager,
/// their reports' (anywhere down the chain); for a privileged caller, those in their organizations.
/// Soonest decide-by date first. Overdue ones are flagged.
#[debug_handler]
async fn list(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Query(query): axa::extract::Query<ListQuery>,
    page: super::Page,
) -> Result<Response> {
    let window = super::window(&page)?;
    if let Some(s) = &query.status
        && Status::parse(s).is_none()
    {
        return Err(unprocessable("unknown status"));
    }
    let today = crate::dates::today();
    let scope = memberships::scope_organization_refs(&ctx, caller.claims()).await?;
    // Each worker's appeal window is from their own chain; an organization's profile is loaded once per request.
    let profiles: std::sync::Mutex<std::collections::BTreeMap<String, Scope>> =
        std::sync::Mutex::default();
    // Who may see a request is decided row by row (privileged, or the worker's manager), so the page reads on until it is full
    // rather than coming back short for the rows the caller may not see (Window::fill).
    let fetch = |limit: i64, offset: i64| {
        let (ctx, caller, query, scope, profiles) = (&ctx, &caller, &query, &scope, &profiles);
        async move {
            let rows = sqlx::query_as!(
                requests::Model,
                r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, kind, requested_on,
                          proposed_start, proposed_fte_percent, effect_on_team, how_to_manage, status, decide_by, decided_on,
                          decided_by, decision_reason, decision_note, counter_note, counter_fte_percent, trial_until, appealed_on,
                          appeal_note, appeal_decided_by
                     FROM flexible_working_requests WHERE ($1::text IS NULL OR status = $1) ORDER BY decide_by, id
                    LIMIT $2 OFFSET $3"#,
                query.status,
                limit,
                offset,
            )
            .fetch_all(db::pool(ctx))
            .await?;
            let mut out = Vec::with_capacity(rows.len());
            for row in rows {
                out.push(shown(ctx, caller, query, scope.as_deref(), profiles, &row, today).await?);
            }
            Ok(out)
        }
    };
    super::filled(&window, fetch).await
}

/// One request as the list shows it to `caller`, or `None` where the caller may not see it or it is filtered out.
async fn shown(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    query: &ListQuery,
    scope: Option<&[String]>,
    profiles: &std::sync::Mutex<std::collections::BTreeMap<String, Scope>>,
    row: &requests::Model,
    today: jiff::civil::Date,
) -> Result<Option<serde_json::Value>> {
    let worker = match records::worker_by_pid(ctx, row.worker_pid).await {
        Ok(worker) => worker,
        Err(Error::NotFound) => return Ok(None),
        Err(e) => return Err(e),
    };
    if scope.is_some_and(|refs| !refs.iter().any(|r| r == &worker.organization_ref)) {
        return Ok(None);
    }
    if auth::require_auth() {
        let Some(claims) = caller.claims() else {
            return Ok(None);
        };
        let facts = facts_for(ctx, claims, &worker).await?;
        if !(facts.privileged || facts.relation == Relation::Manager) {
            return Ok(None);
        }
    }
    // The lock is never held across an await. A poisoned one is a panic elsewhere in this request; its map is still whole.
    let known = profiles
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&worker.organization_ref)
        .cloned();
    let org = if let Some(org) = known {
        org
    } else {
        let loaded = Scope::for_worker(crate::db::pool(ctx), &worker).await?;
        profiles
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(worker.organization_ref.clone(), loaded.clone());
        loaded
    };
    let place = Scope {
        start: worker.work_jurisdiction.clone(),
        ..org
    };
    let appeal_days = appeal_calendar_days(Some(&place), today).value;
    let mut item = view(row, today, appeal_days);
    if query.overdue == Some(true) && item.get("overdue") != Some(&json!(true)) {
        return Ok(None);
    }
    if let Some(object) = item.as_object_mut() {
        object.insert("worker_pid".into(), json!(worker.pid));
        object.insert("worker_number".into(), json!(worker.worker_number));
        object.insert("department".into(), json!(worker.department));
    }
    Ok(Some(item))
}

/// `GET /api/workers/{pid}/flexible-working` — the worker's requests, for the worker, their line
/// managers and HR.
#[debug_handler]
async fn worker_requests(
    State(ctx): State<AppContext>,
    Path(pid): Path<String>,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    list_for(&ctx, &worker).await
}

/// The flexible-working routes.
pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/flexible-working", get(list))
        .add("/flexible-working/{pid}/decide", post(decide))
        .add(
            "/flexible-working/{pid}/appeal-decision",
            post(decide_appeal),
        )
        .add("/workers/{pid}/flexible-working", get(worker_requests))
}
