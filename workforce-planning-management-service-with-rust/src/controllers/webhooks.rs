//! Outbound webhooks (WPM-R151, WPM-D106): who is told when something happens, and how the telling went. Administrators only.
//!
//! A subscription holds an endpoint, the event kinds it wants and the **name** of the environment variable that holds its signing
//! secret; the secret is never stored, returned or logged. A delivery holds an event id, a kind, the URN of the record and the
//! attempts, never a body. Deliveries are queued in the transaction of the change that caused them (`streaming::emit_in`) and
//! sent by the `webhook_deliver` task. Spec: `spec/integrations.md`.

use crate::absent::AbsentIsEmpty as _;
use axa::extract::{Json, Path};
use axa::prelude::*;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use super::{ensure_valid, forbidden, row_json};
use crate::auth::MaybeAuthUser;
use crate::db::{self, pool};
use crate::models::_entities::{webhook_deliveries, webhook_subscriptions};
use crate::rules::webhook::{self as rules, ReplayDecision};
use crate::sql_time::SqlTimestamp;

/// Only an administrator may see or change webhooks; with sign-in off (a demo) there is no one to ask.
fn administrators_only(caller: &MaybeAuthUser) -> Result<()> {
    if !crate::auth::require_auth() {
        return Ok(());
    }
    let admin = caller
        .claims()
        .and_then(|c| c.attrs.get("access"))
        .is_some_and(|values| values.iter().any(|v| v == "admin"));
    if admin {
        Ok(())
    } else {
        Err(forbidden("webhooks are for administrators"))
    }
}

fn shown(row: &webhook_subscriptions::Model) -> Result<serde_json::Value> {
    let mut out = row_json(row)?;
    // Whether the secret is there to sign with, never what it is.
    if let Some(object) = out.as_object_mut() {
        object.insert(
            "secret_set".into(),
            json!(
                crate::compat::secret_var(&row.secret_ref)
                    .ok()
                    .flatten()
                    .is_some_and(|v| !v.is_empty())
            ),
        );
    }
    Ok(out)
}

/// `GET /api/webhook-subscriptions` — the subscriptions, with how many deliveries wait, were delivered or gave up.
#[debug_handler]
async fn list(State(ctx): State<AppContext>, caller: MaybeAuthUser) -> Result<Response> {
    administrators_only(&caller)?;
    let rows = sqlx::query_as!(
        webhook_subscriptions::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, name, url, kinds, secret_ref, active,
                  created_by
           FROM webhook_subscriptions ORDER BY name"#
    )
    .fetch_all(pool(&ctx))
    .await?;
    let deliveries = sqlx::query!(
        r#"SELECT subscription_pid, status, count(*) AS "count!" FROM webhook_deliveries GROUP BY subscription_pid, status"#
    )
    .fetch_all(pool(&ctx))
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in &rows {
        let count = |status: &str| {
            deliveries
                .iter()
                .find(|d| d.subscription_pid == row.pid && d.status == status)
                .map_or(0, |d| d.count)
        };
        let mut item = shown(row)?;
        if let Some(object) = item.as_object_mut() {
            object.insert(
                "deliveries".into(),
                json!({
                    "pending": count("pending"),
                    "delivered": count("delivered"),
                    "rejected": count("rejected"),
                    "given_up": count("given_up"),
                }),
            );
        }
        out.push(item);
    }
    format::json(json!({ "kinds": rules::kind_names(), "subscriptions": out }))
}

#[derive(Debug, Deserialize)]
struct Payload {
    name: String,
    url: String,
    kinds: Vec<String>,
    secret_ref: String,
    #[serde(default = "yes")]
    active: bool,
}

const fn yes() -> bool {
    true
}

fn problems(payload: &Payload, allow_local: bool) -> Vec<String> {
    let mut out = rules::check_subscription(&payload.name, &payload.kinds)
        .err()
        .or_empty();
    match rules::check_url(&payload.url) {
        Err(e) => out.push(e),
        Ok(ref normalized) if !allow_local && !normalized.starts_with("https://") => {
            out.push("the endpoint must use https in production".to_string());
        }
        Ok(ref normalized)
            if !allow_local
                && normalized.strip_prefix("https://").is_some_and(|rest| {
                    let authority = rest.split('/').next().unwrap_or("");
                    let host = if authority.starts_with('[') {
                        authority
                            .split_once(']')
                            .map_or(authority, |(h, _)| h)
                            .trim_start_matches('[')
                    } else {
                        authority.split(':').next().unwrap_or("")
                    };
                    matches!(host, "localhost" | "127.0.0.1" | "::1")
                }) =>
        {
            out.push("the endpoint must not target localhost in production".to_string());
        }
        Ok(_) => {}
    }
    if let Err(e) = rules::check_secret_ref(&payload.secret_ref) {
        out.push(e);
    }
    out
}

fn allow_local_webhooks(ctx: &AppContext) -> bool {
    !ctx.environment.is_production_like() || ctx.environment.to_string() == "demo"
}

/// `POST /api/webhook-subscriptions` — subscribe an endpoint to event kinds.
#[debug_handler]
async fn create(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<Payload>,
) -> Result<Response> {
    administrators_only(&caller)?;
    ensure_valid(&problems(&payload, allow_local_webhooks(&ctx)))?;
    let pid = Uuid::new_v4();
    let mut tx = pool(&ctx).begin().await?;
    sqlx::query!(
        "INSERT INTO webhook_subscriptions (pid, name, url, kinds, secret_ref, active, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        pid,
        payload.name.trim(),
        payload.url.trim(),
        &payload.kinds,
        payload.secret_ref,
        payload.active,
        caller.actor(),
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "webhook_subscription",
        pid,
        "webhook_subscription_created",
        caller.actor(),
        Some(json!({ "kinds": payload.kinds.len() })),
    )
    .await?;
    tx.commit().await?;
    format::json(json!({ "pid": pid }))
}

/// `PUT /api/webhook-subscriptions/{pid}` — replace a subscription's name, endpoint, kinds, secret reference and whether it is on.
#[debug_handler]
async fn replace(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<Uuid>,
    Json(payload): Json<Payload>,
) -> Result<Response> {
    administrators_only(&caller)?;
    ensure_valid(&problems(&payload, allow_local_webhooks(&ctx)))?;
    let mut tx = pool(&ctx).begin().await?;
    let updated = sqlx::query!(
        "UPDATE webhook_subscriptions SET name = $2, url = $3, kinds = $4, secret_ref = $5, active = $6 WHERE pid = $1",
        pid,
        payload.name.trim(),
        payload.url.trim(),
        &payload.kinds,
        payload.secret_ref,
        payload.active,
    )
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    db::audit(
        &mut tx,
        "webhook_subscription",
        pid,
        "webhook_subscription_updated",
        caller.actor(),
        Some(json!({ "kinds": payload.kinds.len(), "active": payload.active })),
    )
    .await?;
    tx.commit().await?;
    format::json(json!({ "pid": pid }))
}

/// `DELETE /api/webhook-subscriptions/{pid}` — remove a subscription and its delivery log.
#[debug_handler]
async fn remove(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<Uuid>,
) -> Result<Response> {
    administrators_only(&caller)?;
    let mut tx = pool(&ctx).begin().await?;
    let removed = sqlx::query!("DELETE FROM webhook_subscriptions WHERE pid = $1", pid)
        .execute(&mut *tx)
        .await?;
    if removed.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    db::audit(
        &mut tx,
        "webhook_subscription",
        pid,
        "webhook_subscription_deleted",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(json!({ "deleted": pid }))
}

#[derive(Debug, Deserialize)]
struct LogQuery {
    limit: Option<u64>,
    status: Option<String>,
}

/// `GET /api/webhook-subscriptions/{pid}/deliveries?limit=&status=` — the delivery log, newest first: kind, URN, status,
/// attempts, last HTTP status, reason and replay id (WPM-R151, WPM-R249). Filter by `status=given_up` (or `pending`,
/// `delivered`, `rejected`). There is no body to show because none is kept. The log is 100 rows by default and at most 500;
/// a limit of none is refused.
#[debug_handler]
async fn deliveries(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<Uuid>,
    axa::extract::Query(query): axa::extract::Query<LogQuery>,
) -> Result<Response> {
    administrators_only(&caller)?;
    sqlx::query_scalar!("SELECT id FROM webhook_subscriptions WHERE pid = $1", pid)
        .fetch_optional(pool(&ctx))
        .await?
        .ok_or(Error::NotFound)?;
    let log_limit = crate::rules::page_limit::resolve(query.limit, 100, 500)
        .ok_or_else(|| super::unprocessable("limit must be at least 1"))?;
    let status_filter = match query.status.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(s @ ("pending" | "delivered" | "rejected" | "given_up")) => Some(s),
        Some(_) => {
            return Err(super::unprocessable(
                "status must be pending, delivered, rejected or given_up",
            ));
        }
    };
    let rows = sqlx::query_as!(
        webhook_deliveries::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, subscription_pid, event_id, kind,
                  subject, data, occurred_at AS "occurred_at: _", status, attempts, last_status, last_error,
                  next_attempt_at AS "next_attempt_at: _", delivered_at AS "delivered_at: _", replay_id
           FROM webhook_deliveries
          WHERE subscription_pid = $1 AND ($2::text IS NULL OR status = $2)
          ORDER BY id DESC LIMIT $3"#,
        pid,
        status_filter,
        i64::try_from(log_limit).map_err(|_| super::internal("the log limit does not fit"))?,
    )
    .fetch_all(pool(&ctx))
    .await?;
    // The log shows how a delivery went, not what it said: the handoff `data` a hire or an ending keeps is not listed.
    let log = rows
        .iter()
        .map(|row| {
            let mut value = row_json(row)?;
            if let Some(object) = value.as_object_mut() {
                object.remove("data");
            }
            Ok(value)
        })
        .collect::<Result<Vec<_>>>()?;
    format::json(log)
}

#[derive(Debug, Deserialize)]
struct ReplayPayload {
    delivery_pids: Vec<String>,
}

/// `POST /api/webhook-subscriptions/{pid}/deliveries/replay` — replay an administrator-chosen batch of given-up deliveries
/// (WPM-R250, WPM-D198). Each keeps its original event id and gains a new replay id. Re-running the same batch is safe:
/// already-delivered and already-pending deliveries are skipped idempotently, and permanently rejected deliveries are never
/// re-queued. Audited in the same transaction; no payload is logged.
#[debug_handler]
async fn replay(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<Uuid>,
    Json(payload): Json<ReplayPayload>,
) -> Result<Response> {
    administrators_only(&caller)?;
    if let Err(problem) = rules::check_replay_batch(&payload.delivery_pids) {
        return Err(super::unprocessable(&problem));
    }
    let parsed_pids: Vec<Uuid> = payload
        .delivery_pids
        .iter()
        .map(|raw| Uuid::parse_str(raw.trim()))
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|_| super::unprocessable("each delivery_pid must be a valid UUID"))?;

    let mut tx = pool(&ctx).begin().await?;
    // Locked, so it cannot be turned off between this check and the re-queue: a delivery to a subscription that is off is rejected for good.
    let active = sqlx::query_scalar!(
        "SELECT active FROM webhook_subscriptions WHERE pid = $1 FOR UPDATE",
        pid
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    if !active {
        return Err(super::unprocessable(
            "the subscription is off: turn it on before replaying to it",
        ));
    }

    let selected = sqlx::query!(
        "SELECT id, pid, status FROM webhook_deliveries
          WHERE subscription_pid = $1 AND pid = ANY($2)
            FOR UPDATE",
        pid,
        &parsed_pids,
    )
    .fetch_all(&mut *tx)
    .await?;
    if selected.len() != parsed_pids.len() {
        return Err(Error::NotFound);
    }

    let mut to_queue_ids = Vec::new();
    let mut queued = Vec::new();
    let mut already_delivered = Vec::new();
    let mut already_pending = Vec::new();
    let mut not_eligible = Vec::new();

    for row in &selected {
        match rules::replay_decision(&row.status) {
            ReplayDecision::Queue => {
                to_queue_ids.push(row.id);
                queued.push(row.pid);
            }
            ReplayDecision::AlreadyDelivered => already_delivered.push(row.pid),
            ReplayDecision::AlreadyPending => already_pending.push(row.pid),
            ReplayDecision::NotEligible => not_eligible.push(row.pid),
        }
    }

    let replay_id = Uuid::new_v4();
    if !to_queue_ids.is_empty() {
        let now = SqlTimestamp(jiff::Timestamp::now());
        sqlx::query!(
            "UPDATE webhook_deliveries
                SET status = 'pending',
                    attempts = 0,
                    last_status = NULL,
                    last_error = NULL,
                    next_attempt_at = $2,
                    replay_id = $3,
                    updated_at = $2
              WHERE id = ANY($1) AND status = 'given_up'",
            &to_queue_ids,
            now,
            replay_id,
        )
        .execute(&mut *tx)
        .await?;
    }

    db::audit(
        &mut tx,
        "webhook_subscription",
        pid,
        "webhook_deliveries_replayed",
        caller.actor(),
        Some(json!({
            "replay_id": replay_id,
            "queued": queued.len(),
            "already_delivered": already_delivered.len(),
            "already_pending": already_pending.len(),
            "not_eligible": not_eligible.len(),
        })),
    )
    .await?;
    tx.commit().await?;

    format::json(json!({
        "replay_id": replay_id,
        "queued": queued,
        "already_delivered": already_delivered,
        "already_pending": already_pending,
        "not_eligible": not_eligible,
    }))
}

/// The routes.
pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/webhook-subscriptions", get(list))
        .add("/webhook-subscriptions", post(create))
        .add("/webhook-subscriptions/{pid}", put(replace))
        .add("/webhook-subscriptions/{pid}", delete(remove))
        .add("/webhook-subscriptions/{pid}/deliveries", get(deliveries))
        .add(
            "/webhook-subscriptions/{pid}/deliveries/replay",
            post(replay),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(url: &str) -> Payload {
        Payload {
            name: "directory".to_string(),
            url: url.to_string(),
            kinds: vec!["worker_hired".to_string()],
            secret_ref: "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_DIRECTORY".to_string(),
            active: true,
        }
    }

    /// WPM-R305: in production an endpoint is https and not this machine; elsewhere `http` to this machine is allowed.
    #[test]
    fn an_endpoint_is_https_and_not_local_in_production() {
        // (url, allowed in production, allowed in development, test or demo)
        for (url, production, local) in [
            ("https://hooks.example.org/in", true, true),
            ("http://hooks.example.org/in", false, false),
            ("http://localhost:9000/in", false, true),
            ("http://127.0.0.1:9000/in", false, true),
            ("http://[::1]:9000/in", false, true),
            ("https://localhost/in", false, true),
            ("https://127.0.0.1/in", false, false),
            ("https://[::1]:8443/in", false, false),
            ("ftp://hooks.example.org/in", false, false),
        ] {
            assert_eq!(
                problems(&payload(url), false).is_empty(),
                production,
                "{url} in production"
            );
            assert_eq!(
                problems(&payload(url), true).is_empty(),
                local,
                "{url} where local endpoints are allowed"
            );
        }
    }
}
