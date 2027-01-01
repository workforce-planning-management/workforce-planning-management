//! **Idempotency keys** (WPM-R132, WPM-D80): the middleware that recognises a repeated request.
//!
//! A request that changes something and carries an `Idempotency-Key` is run once per caller and key.
//! The response of a success is kept for one calendar day and returned again, with
//! `Idempotent-Replayed: true`, for the same request repeated under the same key. The same key with a
//! different request is refused (`422`); a repeat that arrives while the first is still running is
//! told to wait (`409`). A failure is not kept, so the caller may fix the request and retry under the
//! same key. The key belongs to the caller: it is stored with the caller's identity, so no one can
//! replay another caller's response. A pulse response is the exception: its author is not kept, here either
//! (WPM-D20). A request with no key is untouched. The rules are pure, in
//! [`crate::rules::idempotency`].

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::absent::AbsentIsEmpty as _;
use axa::AppContext;
use axum::{
    body::{Body, to_bytes},
    extract::{Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::auth::MaybeAuthUser;
use crate::rules::idempotency::{self as rules, Decision, Existing};

/// The header a caller names an action with.
pub const HEADER: &str = "idempotency-key";
/// The header that says a response is a replay.
pub const REPLAYED: &str = "idempotent-replayed";
/// The largest response buffered to be stored; a larger one on a keyed request is an error.
const MAX_BUFFERED_RESPONSE_BYTES: usize = 16 * 1024 * 1024;

fn refuse(status: StatusCode, message: &str) -> Response {
    (status, message.to_string()).into_response()
}

fn keep_days() -> i32 {
    i32::try_from(rules::KEEP_CALENDAR_DAYS).unwrap_or(1_i32)
}

/// Delete what is older than the keep period; returns how many rows went.
///
/// Run from the scheduler (`idempotency_purge`, WPM-T669) so an idle installation does not keep replay copies past the
/// keep period, and again before each claim so a busy one never reads an expired row.
///
/// # Errors
/// The database error.
pub async fn purge(ctx: &AppContext) -> Result<u64, sqlx::Error> {
    Ok(sqlx::query(
        "DELETE FROM idempotency_keys WHERE created_at < now() - make_interval(days => $1)",
    )
    .bind(keep_days())
    .execute(crate::db::pool(ctx))
    .await?
    .rows_affected())
}

/// How many seconds the oldest row has been past its keep period (`0` when none is): the cleanup lag. It names no
/// caller, key or response.
///
/// # Errors
/// The database error.
pub async fn cleanup_lag_seconds(ctx: &AppContext) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT COALESCE(MAX(EXTRACT(EPOCH FROM (now() - created_at - make_interval(days => $1)))), 0)::BIGINT
           FROM idempotency_keys WHERE created_at < now() - make_interval(days => $1)",
    )
    .bind(keep_days())
    .fetch_one(crate::db::pool(ctx))
    .await
}

/// How many rows are held now.
///
/// # Errors
/// The database error.
pub async fn held_count(ctx: &AppContext) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT COUNT(*) FROM idempotency_keys")
        .fetch_one(crate::db::pool(ctx))
        .await
}

/// The claim a keyed request owns (WPM-T668). The middleware puts it in the request's extensions; a handler that must not
/// repeat an action takes it and calls [`record_in`] in the transaction that makes the change.
#[derive(Clone, Debug)]
pub struct Claim {
    actor: String,
    key: String,
    token: uuid::Uuid,
    /// Set when another request was found to hold the key, so nothing this one did was kept.
    lost: Arc<AtomicBool>,
}

tokio::task_local! {
    /// The claim of the keyed request being handled, so the shared audit write can stamp it in the change's own transaction.
    static CURRENT: Claim;
}

/// Stamp the current request's claim as committed, **inside the transaction that makes the change** (WPM-T668). Called by the
/// audit write, which every change makes. With no keyed request in scope it does nothing.
///
/// A request that stalled may have had its key taken over by a retry. Its change must not be kept as well as the retry's, so
/// this is then an error, which rolls the change back, and the middleware answers `409` (WPM-T829). A take-over cannot pass
/// between this and the commit: it updates the row this statement has locked, and leaves a committed one alone.
///
/// # Errors
/// The database error, or that the key is another request's now.
pub async fn mark_committed(connection: &mut sqlx::PgConnection) -> Result<(), sqlx::Error> {
    let Ok(claim) = CURRENT.try_with(Clone::clone) else {
        return Ok(());
    };
    let held = sqlx::query(
        "UPDATE idempotency_keys SET committed_at = COALESCE(committed_at, now())
          WHERE actor = $1 AND idem_key = $2 AND claim_token = $3",
    )
    .bind(&claim.actor)
    .bind(&claim.key)
    .bind(claim.token)
    .execute(connection)
    .await?;
    if held.rows_affected() == 0 {
        claim.lost.store(true, Ordering::Relaxed);
        return Err(sqlx::Error::Protocol(
            "the Idempotency-Key was taken over by another request".to_string(),
        ));
    }
    Ok(())
}

impl Claim {
    /// A claim for `actor` and `key` owned by `token`. The middleware makes its own; this is for a caller that builds one
    /// directly, such as a test.
    #[must_use]
    pub fn new(actor: &str, key: &str, token: uuid::Uuid) -> Self {
        Self {
            actor: actor.to_string(),
            key: key.to_string(),
            token,
            lost: Arc::default(),
        }
    }
}

/// Try to claim the key; `true` when this request now owns it.
async fn claim(ctx: &AppContext, claim: &Claim, fingerprint: &str) -> Result<bool, sqlx::Error> {
    Ok(sqlx::query_scalar::<_, i32>(
        "INSERT INTO idempotency_keys (actor, idem_key, fingerprint, claim_token) VALUES ($1, $2, $3, $4)
         ON CONFLICT (actor, idem_key) DO NOTHING RETURNING id",
    )
    .bind(&claim.actor)
    .bind(&claim.key)
    .bind(fingerprint)
    .bind(claim.token)
    .fetch_optional(crate::db::pool(ctx))
    .await?
    .is_some())
}

/// Store the response to replay **inside the transaction that makes the change**, so the change and its receipt commit
/// together: a lost response after commit then replays instead of repeating (WPM-T668). With no claim (a request with no
/// key) it does nothing. The write is conditional on the claim still being this request's: if it was taken over, `Ok(false)`
/// comes back and the caller must roll back.
///
/// # Errors
/// The database error.
pub async fn record_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    claim: Option<&Claim>,
    status: u16,
    json_body: &[u8],
) -> Result<bool, sqlx::Error> {
    let Some(claim) = claim else {
        return Ok(true);
    };
    let done = sqlx::query(
        "UPDATE idempotency_keys
            SET status_code = $4, content_type = 'application/json', response_body = $5, updated_at = now()
          WHERE actor = $1 AND idem_key = $2 AND claim_token = $3 AND status_code IS NULL",
    )
    .bind(&claim.actor)
    .bind(&claim.key)
    .bind(claim.token)
    .bind(i32::from(status))
    .bind(json_body)
    .execute(&mut **tx)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// What is held under the key, with the stored response if there is one.
struct Held {
    existing: Existing,
    status: Option<i32>,
    content_type: Option<String>,
    body: Option<Vec<u8>>,
}

async fn held(ctx: &AppContext, actor: &str, key: &str) -> Result<Option<Held>, sqlx::Error> {
    // A row past its keep period is never read, whether or not the purge has reached it yet (WPM-T669).
    type Row = (
        String,
        Option<i32>,
        Option<String>,
        Option<Vec<u8>>,
        i64,
        bool,
    );
    let row: Option<Row> = sqlx::query_as(
        "SELECT fingerprint, status_code, content_type, response_body,
                EXTRACT(EPOCH FROM (now() - created_at))::BIGINT, committed_at IS NOT NULL
           FROM idempotency_keys
          WHERE actor = $1 AND idem_key = $2 AND created_at >= now() - make_interval(days => $3)",
    )
    .bind(actor)
    .bind(key)
    .bind(keep_days())
    .fetch_optional(crate::db::pool(ctx))
    .await?;
    let Some((fingerprint, status, content_type, body, age, committed)) = row else {
        return Ok(None);
    };
    Ok(Some(Held {
        existing: Existing {
            fingerprint,
            finished: status.is_some(),
            committed,
            age_seconds: age,
        },
        status,
        content_type,
        body,
    }))
}

/// Release a claim this request owns, if it is still unfinished and its change did not commit (a committed change keeps its
/// claim, so a retry is told it happened).
async fn release(ctx: &AppContext, claim: &Claim) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM idempotency_keys
          WHERE actor = $1 AND idem_key = $2 AND claim_token = $3 AND status_code IS NULL AND committed_at IS NULL",
    )
    .bind(&claim.actor)
    .bind(&claim.key)
    .bind(claim.token)
    .execute(crate::db::pool(ctx))
    .await?;
    Ok(())
}

/// Atomically take over an unfinished, uncommitted, stale claim for the same request fingerprint in one statement
/// (WPM-T668). Only one racing retry can win; a claim that committed, finished, has a different fingerprint, or was
/// already taken over is untouched.
async fn take_over(
    ctx: &AppContext,
    claim: &Claim,
    fingerprint: &str,
) -> Result<bool, sqlx::Error> {
    let stale_secs = i32::try_from(rules::IN_PROGRESS_SECONDS).unwrap_or(300_i32);
    Ok(sqlx::query_scalar::<_, i32>(
        "UPDATE idempotency_keys
            SET claim_token = $4, created_at = now(), updated_at = now()
          WHERE actor = $1 AND idem_key = $2 AND fingerprint = $3
            AND status_code IS NULL AND committed_at IS NULL
            AND created_at < now() - make_interval(secs => $5)
          RETURNING id",
    )
    .bind(&claim.actor)
    .bind(&claim.key)
    .bind(fingerprint)
    .bind(claim.token)
    .bind(stale_secs)
    .fetch_optional(crate::db::pool(ctx))
    .await?
    .is_some())
}

/// Store the response, only for the claim's owner and only if a handler has not already stored it.
async fn finish(
    ctx: &AppContext,
    claim: &Claim,
    status: u16,
    content_type: Option<&str>,
    body: &[u8],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE idempotency_keys
            SET status_code = $4, content_type = $5, response_body = $6, updated_at = now()
          WHERE actor = $1 AND idem_key = $2 AND claim_token = $3 AND status_code IS NULL",
    )
    .bind(&claim.actor)
    .bind(&claim.key)
    .bind(claim.token)
    .bind(i32::from(status))
    .bind(content_type)
    .bind(body)
    .execute(crate::db::pool(ctx))
    .await?;
    Ok(())
}

fn replay(h: &Held) -> Response {
    let status = h
        .status
        .and_then(|s| u16::try_from(s).ok())
        .and_then(|s| StatusCode::from_u16(s).ok())
        .unwrap_or(StatusCode::OK);
    let mut response = Response::new(Body::from(h.body.clone().or_empty()));
    *response.status_mut() = status;
    if let Some(content_type) = h
        .content_type
        .as_deref()
        .and_then(|c| HeaderValue::from_str(c).ok())
    {
        response
            .headers_mut()
            .insert(header::CONTENT_TYPE, content_type);
    }
    response
        .headers_mut()
        .insert(REPLAYED, HeaderValue::from_static("true"));
    response
}

fn unavailable(error: &sqlx::Error) -> Response {
    tracing::error!(%error, "idempotency: could not check the key, refusing");
    refuse(
        StatusCode::SERVICE_UNAVAILABLE,
        "could not check the Idempotency-Key",
    )
}

/// The answer to a retry whose change committed but whose response was lost (WPM-T668): it happened, once, and is not repeated.
/// The body of the first response is not available; the caller reads the resource to see the result.
fn already_done() -> Response {
    let mut response = (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        r#"{"committed":true,"detail":"this request already took effect; its original response was not kept"}"#,
    )
        .into_response();
    response
        .headers_mut()
        .insert(REPLAYED, HeaderValue::from_static("true"));
    response
}

fn still_running() -> Response {
    let mut response = refuse(
        StatusCode::CONFLICT,
        "a request with this Idempotency-Key is still running",
    );
    response
        .headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from_static("1"));
    response
}

/// Claim the key for this request. `Ok` means the request should run; `Err` is the response to give
/// instead (a replay, a clash, a wait, or an error).
async fn claim_or_answer(
    ctx: &AppContext,
    mine: &Claim,
    fingerprint: &str,
) -> Result<(), Box<Response>> {
    let (actor, key) = (mine.actor.as_str(), mine.key.as_str());
    purge(ctx).await.map_err(|e| Box::new(unavailable(&e)))?;
    // At most one take-over of an abandoned claim.
    for attempt in 0_i32..2_i32 {
        if claim(ctx, mine, fingerprint)
            .await
            .map_err(|e| Box::new(unavailable(&e)))?
        {
            return Ok(());
        }
        let Some(existing) = held(ctx, actor, key)
            .await
            .map_err(|e| Box::new(unavailable(&e)))?
        else {
            // Deleted between the claim and the read, or past its keep period (expired rows are never read): clear
            // what has expired and try the claim again.
            purge(ctx).await.map_err(|e| Box::new(unavailable(&e)))?;
            continue;
        };
        match rules::decide(Some(&existing.existing), fingerprint) {
            Decision::Replay => return Err(Box::new(replay(&existing))),
            Decision::Clash => {
                return Err(Box::new(refuse(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "this Idempotency-Key was used for a different request",
                )));
            }
            Decision::TakeOver if attempt == 0_i32 => {
                if take_over(ctx, mine, fingerprint)
                    .await
                    .map_err(|e| Box::new(unavailable(&e)))?
                {
                    return Ok(());
                }
            }
            Decision::Committed => return Err(Box::new(already_done())),
            Decision::InProgress | Decision::TakeOver | Decision::Run => {
                return Err(Box::new(still_running()));
            }
        }
    }
    Err(Box::new(still_running()))
}

/// The middleware. It does nothing for a request that does not change anything, for one with no key,
/// and for anything outside `/api`.
pub async fn idempotency_mw(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    req: Request,
    next: Next,
) -> Response {
    if !rules::is_mutating(req.method().as_str())
        || !req.uri().path().starts_with("/api/")
        || rules::response_is_not_kept(req.method().as_str(), req.uri().path())
    {
        return next.run(req).await;
    }
    let Some(raw) = req.headers().get(HEADER) else {
        return next.run(req).await;
    };
    let key = match raw.to_str() {
        Ok(k) => k.to_string(),
        Err(_) => {
            return refuse(
                StatusCode::UNPROCESSABLE_ENTITY,
                "Idempotency-Key is not text",
            );
        }
    };
    if let Err(message) = rules::validate_key(&key) {
        return refuse(StatusCode::UNPROCESSABLE_ENTITY, &message);
    }
    let anonymous = rules::author_is_not_kept(req.method().as_str(), req.uri().path());
    let actor = if anonymous {
        rules::NO_AUTHOR
    } else {
        caller.actor().unwrap_or("anonymous")
    }
    .to_string();
    let (parts, body) = req.into_parts();
    let Ok(bytes) = to_bytes(body, rules::MAX_REQUEST_BYTES).await else {
        return refuse(StatusCode::PAYLOAD_TOO_LARGE, "request body too large");
    };
    let path_and_query = parts
        .uri
        .path_and_query()
        .map_or_else(|| parts.uri.path().to_string(), ToString::to_string);
    let fingerprinted: &[u8] = if anonymous { &[] } else { &bytes };
    let Some(fingerprint) =
        rules::fingerprint(parts.method.as_str(), &path_and_query, fingerprinted)
    else {
        return refuse(
            StatusCode::PAYLOAD_TOO_LARGE,
            "request too large to fingerprint",
        );
    };
    let mine = Claim {
        actor,
        key,
        token: uuid::Uuid::new_v4(),
        lost: Arc::default(),
    };
    if let Err(response) = claim_or_answer(&ctx, &mine, &fingerprint).await {
        return *response;
    }

    let mut parts = parts;
    parts.extensions.insert(mine.clone());
    let response = CURRENT
        .scope(
            mine.clone(),
            next.run(Request::from_parts(parts, Body::from(bytes))),
        )
        .await;
    if mine.lost.load(Ordering::Relaxed) {
        tracing::warn!("idempotency: a stalled request lost its key and was rolled back");
        return still_running();
    }
    let (response_parts, response_body) = response.into_parts();
    let Ok(buffered) = to_bytes(response_body, MAX_BUFFERED_RESPONSE_BYTES).await else {
        let _ = release(&ctx, &mine).await;
        return refuse(
            StatusCode::INTERNAL_SERVER_ERROR,
            "response too large to keep",
        );
    };
    let status = response_parts.status.as_u16();
    if rules::is_storable(status, Some(buffered.len())) {
        let content_type = response_parts
            .headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok());
        if let Err(error) = finish(&ctx, &mine, status, content_type, &buffered).await {
            // The mutation already committed: leave the in-progress claim in place rather than
            // releasing it, so an immediate retry receives 409 instead of double-executing (WPM-T668).
            tracing::error!(%error, "idempotency: could not keep the response");
        }
    } else if let Err(error) = release(&ctx, &mine).await {
        tracing::error!(%error, "idempotency: could not release the key");
    }
    Response::from_parts(response_parts, Body::from(buffered))
}
