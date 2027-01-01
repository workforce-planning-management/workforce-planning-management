//! `cargo run -- task webhook_deliver` — send the queued webhook deliveries (WPM-R151, WPM-D106).
//!
//! Each due delivery is turned into its payload (an id, a kind, a URN and a time, and for a hire or an ending the handoff `data`,
//! see [`crate::rules::webhook`]), signed with
//! the secret named by its subscription, and posted without following redirects. The answer decides what happens next:
//! delivered, retried after a back-off, or given up on. The log keeps the status code and a short reason, never a body.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use axa::prelude::*;
use axa::task::{TaskInfo, Vars};
use jiff::Timestamp;
use serde::Serialize;
use serde_json::json;
use tokio::task::JoinSet;

use crate::controllers::tally::bump;
use crate::models::_entities::{webhook_deliveries, webhook_subscriptions};
use crate::rules::webhook::{self as rules, Disposition};
use crate::sql_time::SqlTimestamp;

/// Limit memory and the number of outstanding requests independently of subscriber count.
const BATCH: i64 = 200;
const CONCURRENCY: usize = 16;
/// The most deliveries one run sends to one subscriber.
const PER_SUBSCRIBER: i64 = 50;
/// No send starts later than this after the run began.
const SENDING: Duration = Duration::from_secs(120);
/// The longest one send may take, the name lookup included.
const ONE_SEND: Duration = Duration::from_secs(15);
/// How long a claimed pending delivery stays leased to this run before another may pick it up after a crash.
const CLAIM_LEASE: Duration = Duration::from_secs(300);
// The lease outlasts the run, or a second run would send what the first still holds (WPM-T788).
const _: () = assert!(CLAIM_LEASE.as_secs() > SENDING.as_secs() + ONE_SEND.as_secs());

/// What one run did (WPM-R249, WPM-D197).
#[derive(Debug, Default, Clone, Serialize, PartialEq, Eq)]
pub struct Summary {
    /// Accepted by the subscriber.
    pub delivered: usize,
    /// Deferred with retries remaining; will be tried again.
    pub retrying: usize,
    /// Rejected permanently by the subscriber (or subscription off); not retried.
    pub rejected: usize,
    /// Deferred delivery that ran out of retries; given up and eligible for replay.
    pub given_up: usize,
    /// Due, and left for the next run: the subscriber failed just before, or the run was out of time.
    pub waiting: usize,
}

/// The run's clock: the time it was started with, and what has passed since. A signature carries the time it was made, so a
/// delivery sent late in a run is not stale when it arrives.
#[derive(Clone, Copy)]
struct Clock {
    at: Timestamp,
    started: Instant,
}

impl Clock {
    fn now(self) -> Result<Timestamp> {
        jiff::SignedDuration::try_from(self.started.elapsed())
            .and_then(|passed| self.at.checked_add(passed))
            .map_err(|e| Error::string(&format!("the time leaves the calendar: {e}")))
    }
}

/// Send a bounded batch, in order for each subscriber. Refill each slot as soon as it is free.
///
/// # Errors
///
/// A database error, once every subscriber has been served. A subscriber's failure is recorded and counted, not returned.
pub async fn run(ctx: &AppContext, now: Timestamp) -> Result<Summary> {
    let clock = Clock {
        at: now,
        started: Instant::now(),
    };
    // reqwest has no rustls provider of its own: choose one before building a client, whatever ran first (idempotent).
    crate::shared_cache::install_tls_provider();
    let mut sending = JoinSet::new();
    let mut pending = claim(ctx, now).await?.into_values();
    for due in pending.by_ref().take(CONCURRENCY) {
        sending.spawn(send_in_turn(ctx.clone(), clock, due));
    }
    let mut summary = Summary::default();
    let mut fault = None;
    while let Some(done) = sending.join_next().await {
        if let Some(due) = pending.next() {
            sending.spawn(send_in_turn(ctx.clone(), clock, due));
        }
        match done {
            Ok(Ok(outcomes)) => {
                for outcome in outcomes {
                    bump(match outcome {
                        Some(Disposition::Accepted) => &mut summary.delivered,
                        Some(Disposition::Retry(_)) => &mut summary.retrying,
                        Some(Disposition::Rejected) => &mut summary.rejected,
                        Some(Disposition::GivenUp) => &mut summary.given_up,
                        None => &mut summary.waiting,
                    });
                }
            }
            Ok(Err(e)) => fault = Some(e),
            Err(e) => fault = Some(Error::string(&format!("a subscriber's sends stopped: {e}"))),
        }
    }
    fault.map_or(Ok(summary), Err)
}

/// Claim what is due, by subscriber: at most [`PER_SUBSCRIBER`] each, the longest due first. `FOR UPDATE SKIP LOCKED` and a lease in
/// `next_attempt_at` keep two runs from sending the same delivery, while a crashed run's rows fall due again once the lease ends.
async fn claim(
    ctx: &AppContext,
    now: Timestamp,
) -> Result<BTreeMap<uuid::Uuid, Vec<webhook_deliveries::Model>>> {
    let lease_until = retry_time(now, CLAIM_LEASE.as_secs().cast_signed())?;
    let mut tx = crate::db::pool(ctx).begin().await?;
    // Rank IDs first. Lock only the selected rows, so a worker never locks every
    // subscriber's backlog just to discard most of it at the outer limit.
    let due = sqlx::query_as!(
        webhook_deliveries::Model,
        r#"WITH ranked AS (
               SELECT id, row_number() OVER (
                   PARTITION BY subscription_pid ORDER BY next_attempt_at, id
               ) AS turn
                 FROM webhook_deliveries
                WHERE status = 'pending' AND next_attempt_at <= $1
           )
           SELECT d.created_at AS "created_at: _", d.updated_at AS "updated_at: _",
                  d.id, d.pid, d.subscription_pid, d.event_id, d.kind, d.subject, d.data,
                  d.occurred_at AS "occurred_at: _", d.status, d.attempts, d.last_status, d.last_error,
                  d.next_attempt_at AS "next_attempt_at: _", d.delivered_at AS "delivered_at: _",
                  d.replay_id
             FROM ranked JOIN webhook_deliveries d USING (id)
            WHERE ranked.turn <= $2 AND d.status = 'pending' AND d.next_attempt_at <= $1
            ORDER BY ranked.turn, d.next_attempt_at, d.id
            LIMIT $3
              FOR UPDATE OF d SKIP LOCKED"#,
        SqlTimestamp(now),
        PER_SUBSCRIBER,
        BATCH,
    )
    .fetch_all(&mut *tx)
    .await?;
    let ids: Vec<i32> = due.iter().map(|d| d.id).collect();
    due_at(&mut *tx, &ids, lease_until).await?;
    tx.commit().await?;
    let mut by_subscriber: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for delivery in due {
        by_subscriber
            .entry(delivery.subscription_pid)
            .or_default()
            .push(delivery);
    }
    Ok(by_subscriber)
}

/// Make these pending deliveries due at `at`.
async fn due_at(on: impl sqlx::PgExecutor<'_>, ids: &[i32], at: Timestamp) -> Result<()> {
    sqlx::query(
        "UPDATE webhook_deliveries SET next_attempt_at = $2 WHERE id = ANY($1) AND status = 'pending'",
    )
    .bind(ids)
    .bind(SqlTimestamp(at))
    .execute(on)
    .await?;
    Ok(())
}

/// Send one subscriber's deliveries in turn, and say how each went (`None`: not tried). After one that must be retried the rest
/// wait for the next run, as they do when the run is out of time: they are due again at once, and it does not count as an attempt.
async fn send_in_turn(
    ctx: AppContext,
    clock: Clock,
    due: Vec<webhook_deliveries::Model>,
) -> Result<Vec<Option<Disposition>>> {
    let mut outcomes = Vec::with_capacity(due.len());
    let mut waiting = Vec::new();
    let mut stopped = false;
    for delivery in due {
        if stopped || clock.started.elapsed() >= SENDING {
            waiting.push(delivery.id);
            outcomes.push(None);
            continue;
        }
        let next = attempt(&ctx, clock, &delivery).await?;
        if next.is_none() {
            waiting.push(delivery.id);
        }
        stopped = matches!(next, None | Some(Disposition::Retry(_)));
        outcomes.push(next);
    }
    if !waiting.is_empty() {
        due_at(crate::db::pool(&ctx), &waiting, clock.at).await?;
    }
    Ok(outcomes)
}

/// A lookup can consume the remaining window even if its future returns ready when polled.
/// In either case release the claim without charging the subscriber for an attempt.
async fn lookup_before_deadline<T>(
    elapsed: impl Fn() -> Duration,
    lookup: impl Future<Output = T>,
) -> Option<T> {
    let remaining = SENDING.checked_sub(elapsed())?;
    let result = tokio::time::timeout(remaining.min(ONE_SEND), lookup)
        .await
        .ok()?;
    (elapsed() < SENDING).then_some(result)
}

/// Send one delivery and record how it went. None means the send never began.
async fn attempt(
    ctx: &AppContext,
    clock: Clock,
    delivery: &webhook_deliveries::Model,
) -> Result<Option<Disposition>> {
    let allow_local =
        !ctx.environment.is_production_like() || ctx.environment.to_string() == "demo";
    let lookup = sqlx::query_as!(
        webhook_subscriptions::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, name, url, kinds, secret_ref,
                  active, created_by
             FROM webhook_subscriptions WHERE pid = $1"#,
        delivery.subscription_pid,
    )
    .fetch_optional(crate::db::pool(ctx));
    let Some(subscription) = lookup_before_deadline(|| clock.started.elapsed(), lookup).await
    else {
        return Ok(None);
    };
    let attempts = next_attempt(delivery.attempts)?;
    let (status, reason) = match subscription?.filter(|s| s.active) {
        None => (None, Some("subscription off".to_string())),
        Some(s) => {
            match tokio::time::timeout(ONE_SEND, send(allow_local, &s, delivery, clock)).await {
                Ok(SendOutcome::Deferred) => return Ok(None),
                Ok(SendOutcome::Response(code)) => (Some(code), None),
                Ok(SendOutcome::Failed(why)) => (None, Some(why.to_string())),
                Err(_) => (None, Some("timed out".to_string())),
            }
        }
    };
    let next = if reason.as_deref() == Some("subscription off") {
        Disposition::Rejected
    } else {
        rules::classify_attempt(status, attempts)
    };
    let last_error = match next {
        Disposition::Accepted => None,
        _ => reason.or_else(|| status.map(|s| format!("HTTP {s}"))),
    };
    let ended = clock.now()?;
    let (state, delivered_at, next_attempt_at) = match next {
        Disposition::Accepted => ("delivered", Some(ended), None),
        Disposition::Retry(wait) => ("pending", None, Some(retry_time(ended, wait)?)),
        Disposition::Rejected => ("rejected", None, None),
        Disposition::GivenUp => ("given_up", None, None),
    };
    sqlx::query!(
        "UPDATE webhook_deliveries
            SET attempts = $2, last_status = $3, last_error = $4, status = $5, delivered_at = $6, next_attempt_at = $7,
                updated_at = $8
          WHERE id = $1",
        delivery.id,
        attempts,
        status.map(i32::from),
        last_error,
        state,
        delivered_at.map(SqlTimestamp),
        next_attempt_at.map(SqlTimestamp),
        SqlTimestamp(ended),
    )
    .execute(crate::db::pool(ctx))
    .await?;
    Ok(Some(next))
}

/// The attempt number after `previous` attempts.
///
/// # Errors
///
/// When the count does not fit.
fn next_attempt(previous: i32) -> Result<i32> {
    previous
        .checked_add(1)
        .ok_or_else(|| Error::string("the delivery attempt count exceeds the supported range"))
}

/// The time `wait` seconds after `now`.
///
/// # Errors
///
/// When it is outside the supported calendar.
fn retry_time(now: Timestamp, wait: i64) -> Result<Timestamp> {
    now.checked_add(jiff::SignedDuration::from_secs(wait))
        .map_err(|e| Error::string(&format!("the retry time leaves the calendar: {e}")))
}

enum SendOutcome {
    Deferred,
    Response(u16),
    Failed(&'static str),
}

/// Resolve DNS first, refuse internal addresses and pin the validated addresses on the request client.
async fn send(
    allow_local: bool,
    subscription: &webhook_subscriptions::Model,
    delivery: &webhook_deliveries::Model,
    clock: Clock,
) -> SendOutcome {
    let Some(secret) = crate::compat::secret_var(&subscription.secret_ref)
        .ok()
        .flatten()
        .filter(|s| !s.is_empty())
    else {
        return SendOutcome::Failed("secret not set");
    };
    let Ok(parsed) = reqwest::Url::parse(&subscription.url) else {
        return SendOutcome::Failed("invalid endpoint url");
    };
    if parsed.scheme() != "https" && !allow_local {
        return SendOutcome::Failed("endpoint must be https");
    }
    let Some(host) = parsed.host_str() else {
        return SendOutcome::Failed("endpoint has no host");
    };
    let Some(port) = parsed.port_or_known_default() else {
        return SendOutcome::Failed("endpoint has no port");
    };
    let literal_local = matches!(host, "localhost" | "127.0.0.1" | "::1" | "[::1]");
    let Ok(resolved) = tokio::net::lookup_host((host, port)).await else {
        return SendOutcome::Failed("dns lookup failed");
    };
    let addrs: Vec<std::net::SocketAddr> = resolved.collect();
    if addrs.is_empty() {
        return SendOutcome::Failed("dns lookup returned no addresses");
    }
    if !(allow_local && literal_local) && addrs.iter().any(|addr| rules::is_internal_ip(addr.ip()))
    {
        return SendOutcome::Failed("endpoint resolved to an internal address");
    }
    let Ok(http) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .resolve_to_addrs(host, &addrs)
        .build()
    else {
        return SendOutcome::Failed("client build failed");
    };
    let body = rules::payload(
        &delivery.event_id.to_string(),
        &delivery.kind,
        &delivery.subject,
        delivery.occurred_at.get(),
        delivery.data.as_ref(),
    )
    .to_string();
    let Ok(now) = clock.now() else {
        return SendOutcome::Failed("invalid signing time");
    };
    let header = rules::signature(secret.as_bytes(), now.as_second(), body.as_bytes());
    let mut request = http
        .post(&subscription.url)
        .header("content-type", "application/json")
        .header("x-wpm-event", &delivery.kind)
        .header("x-wpm-delivery", delivery.pid.to_string())
        .header("x-wpm-signature", header);
    if let Some(replay_id) = delivery.replay_id {
        request = request.header(rules::REPLAY_HEADER, replay_id.to_string());
    }
    let request = request.body(body);
    // DNS, signing and client construction can also take us past the deadline.
    if clock.started.elapsed() >= SENDING {
        return SendOutcome::Deferred;
    }
    match request.send().await {
        Ok(r) => SendOutcome::Response(r.status().as_u16()),
        Err(_) => SendOutcome::Failed("request failed"),
    }
}

/// The scheduled task.
pub struct WebhookDeliver;

#[async_trait]
impl Task for WebhookDeliver {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "webhook_deliver".to_string(),
            detail: "Send the queued webhook deliveries (references and kinds only, signed); prints a summary".to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, _vars: &Vars) -> Result<()> {
        let summary = run(ctx, Timestamp::now()).await?;
        println!("{}", json!(summary));
        Ok(())
    }
}

#[cfg(test)]
mod arithmetic_tests {
    use super::*;

    #[tokio::test]
    async fn a_subscription_read_that_finishes_at_the_deadline_cannot_start_a_send() {
        let elapsed = std::cell::Cell::new(Duration::from_secs(119));
        let lookup = async {
            elapsed.set(SENDING);
            "active"
        };
        assert_eq!(lookup_before_deadline(|| elapsed.get(), lookup).await, None);
        assert_eq!(
            lookup_before_deadline(|| Duration::ZERO, async { "active" }).await,
            Some("active")
        );
        assert_eq!(
            lookup_before_deadline(|| SENDING, std::future::pending::<()>()).await,
            None
        );
    }

    #[test]
    fn attempts_and_retry_times_refuse_overflow() {
        assert_eq!(next_attempt(2).ok(), Some(3));
        assert!(next_attempt(i32::MAX).is_err());
        let now = Timestamp::UNIX_EPOCH;
        assert_eq!(
            retry_time(now, 60).ok(),
            Some(Timestamp::from_second(60).expect("second"))
        );
        assert!(retry_time(Timestamp::MAX, 1).is_err());
        assert!(retry_time(now, i64::MAX).is_err());
    }

    /// The run's clock moves on from the time it was given, and a time past the calendar is an error.
    #[test]
    fn the_clock_moves_on_during_a_run() {
        let at = Timestamp::UNIX_EPOCH;
        let started = Instant::now();
        let clock = Clock { at, started };
        let first = clock.now().expect("time");
        assert!(first >= at);
        while started.elapsed().is_zero() {}
        assert!(clock.now().expect("time") > at);
        let last = Clock {
            at: Timestamp::MAX,
            started,
        };
        assert!(last.now().is_err());
    }
}
