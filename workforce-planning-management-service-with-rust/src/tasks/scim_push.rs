//! `cargo run -- task scim_push` — provision workers to an identity provider over SCIM 2.0 (WPM-R150, WPM-D102).
//!
//! It **reconciles** rather than replaying events: for each worker it works out the SCIM `User` that should exist today
//! ([`crate::rules::scim`]), compares its fingerprint with what was last sent, and creates or replaces the user only when it
//! differs. That makes it idempotent, self-healing after an outage and independent of the event transport (the outbox exists
//! under only one of them). A failure is recorded as a status code and retried with back-off; no body, name or contact detail
//! is kept. Managers are sent first so the Enterprise `manager` can carry the provider's own id.
//!
//! Settings: `WORKFORCE_PLANNING_MANAGEMENT_SCIM_BASE_URL` (https, or http to this machine), `WORKFORCE_PLANNING_MANAGEMENT_SCIM_TOKEN` (a bearer token, never logged or stored),
//! `WORKFORCE_PLANNING_MANAGEMENT_SCIM_ORGANIZATION` (optional: only this organization's workers).

use jiff::{Timestamp, civil::Date};
use std::collections::{BTreeMap, HashMap};

use axa::prelude::*;
use axa::task::{TaskInfo, Vars};
use serde::Serialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::models::_entities::{scim_pushes, workers};
use crate::rules::scim::{self, Employment, Step};
use crate::rules::webhook::Disposition;
use crate::sql_time::{SqlDate, SqlTimestamp};

/// Where and how to push.
#[derive(Clone)]
pub struct Config {
    /// The SCIM service base URL, without a trailing slash.
    pub base_url: String,
    /// The bearer token (redacted in `Debug`, never stored or logged).
    pub token: String,
    /// Only this organization's workers, when set.
    pub organization: Option<String>,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("base_url", &self.base_url)
            .field("token", &"<redacted>")
            .field("organization", &self.organization)
            .finish()
    }
}

/// What one run did.
#[derive(Debug, Default, Clone, Serialize, PartialEq, Eq)]
pub struct Summary {
    /// Users created.
    pub created: usize,
    /// Users replaced.
    pub replaced: usize,
    /// People no longer active whom the provider no longer has: there was nothing to deactivate.
    pub gone: usize,
    /// Users already as wanted.
    pub unchanged: usize,
    /// Workers not sent: not yet joined, or deleted and never sent.
    pub skipped: usize,
    /// Workers waiting out a back-off.
    pub waiting: usize,
    /// Deferred pushes that failed this run and will be retried.
    pub failed: usize,
    /// Pushes permanently rejected by the provider; not retried (WPM-D197).
    pub rejected: usize,
    /// Deferred pushes that ran out of retries and were marked given up (WPM-D197).
    pub given_up: usize,
}

/// The settings from the environment, or why there are none.
///
/// # Errors
///
/// When the base URL or the token is missing or the URL is not acceptable.
pub fn config_from_env() -> std::result::Result<Config, String> {
    let base = crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_SCIM_BASE_URL")
        .ok_or("WORKFORCE_PLANNING_MANAGEMENT_SCIM_BASE_URL is not set")?;
    let token = crate::compat::secret_var("WORKFORCE_PLANNING_MANAGEMENT_SCIM_TOKEN")?
        .ok_or("WORKFORCE_PLANNING_MANAGEMENT_SCIM_TOKEN is not set")?;
    Ok(Config {
        base_url: scim::check_base_url(&base)?,
        token,
        organization: crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_SCIM_ORGANIZATION")
            .filter(|o| !o.trim().is_empty()),
    })
}

/// How many managers deep a worker is, so managers go first. A loop in the data stops at a fixed depth.
fn depth(pid: Uuid, manager_of: &HashMap<Uuid, Option<Uuid>>) -> usize {
    let mut at = pid;
    let mut n = 0;
    for level in 1..=65 {
        let Some(Some(up)) = manager_of.get(&at) else {
            break;
        };
        n = level;
        at = *up;
    }
    n
}

/// The attempt count and the time of the next try after a push fails, given the `previous` failures. `attempts` counts this
/// failure; the first retry is one minute away (the webhook task counts the same way).
///
/// # Errors
///
/// When the count or the time does not fit.
fn after_failure(previous: i32, now: Timestamp) -> Result<(i32, Timestamp)> {
    let attempts = previous
        .checked_add(1)
        .ok_or_else(|| Error::string("the SCIM attempt count exceeds the supported range"))?;
    let wait = scim::backoff_seconds(crate::controllers::count_u32(previous)?);
    let retry_at = now
        .checked_add(jiff::SignedDuration::from_secs(wait))
        .map_err(|e| Error::string(&format!("the SCIM retry time leaves the calendar: {e}")))?;
    Ok((attempts, retry_at))
}

enum Outcome {
    Sent(String),
    /// The provider no longer has the user it gave this id for.
    Missing,
    Failed {
        status: Option<u16>,
        reason: String,
    },
}

fn failure(status: reqwest::StatusCode) -> Outcome {
    let code = status.as_u16();
    Outcome::Failed {
        status: Some(code),
        reason: format!("HTTP {code}"),
    }
}

fn transport_failure(reason: &'static str) -> Outcome {
    Outcome::Failed {
        status: None,
        reason: reason.to_string(),
    }
}

fn scim_id_of(body: &Value) -> Option<String> {
    body.get("id").and_then(Value::as_str).map(str::to_string)
}

/// Create the user, or on a conflict find the one the provider already has for this `externalId` and replace it.
async fn create(http: &reqwest::Client, cfg: &Config, body: &Value, external_id: &str) -> Outcome {
    let url = format!("{}/Users", cfg.base_url);
    let sent = http
        .post(&url)
        .bearer_auth(&cfg.token)
        .header("content-type", "application/scim+json")
        .json(body)
        .send()
        .await;
    match sent {
        Ok(r) if r.status().is_success() => {
            match r.json::<Value>().await.ok().as_ref().and_then(scim_id_of) {
                Some(id) => Outcome::Sent(id),
                None => transport_failure("no id in the answer"),
            }
        }
        Ok(r) if r.status() == reqwest::StatusCode::CONFLICT => {
            match find(http, cfg, external_id).await {
                Found::User(id) => replace_only(http, cfg, &id, body).await,
                Found::Nobody | Found::Unknown => failure(reqwest::StatusCode::CONFLICT),
            }
        }
        Ok(r) => failure(r.status()),
        Err(_) => transport_failure("request failed"),
    }
}

/// What a lookup by `externalId` said.
enum Found {
    User(String),
    /// The provider answered, and has no such user.
    Nobody,
    /// No usable answer.
    Unknown,
}

/// Find the provider's user for this `externalId`. An empty list may leave `Resources` out (RFC 7644 §3.4.2).
async fn find(http: &reqwest::Client, cfg: &Config, external_id: &str) -> Found {
    let sent = http
        .get(format!(
            "{}/Users?{}",
            cfg.base_url,
            scim::lookup_query(external_id)
        ))
        .bearer_auth(&cfg.token)
        .send()
        .await;
    let answer = match sent {
        Ok(r) if r.status().is_success() => r.json::<Value>().await.ok(),
        _ => None,
    };
    let Some(answer) = answer else {
        return Found::Unknown;
    };
    if let Some(id) = answer.pointer("/Resources/0").and_then(scim_id_of) {
        return Found::User(id);
    }
    let listed = answer.get("Resources").and_then(Value::as_array);
    let total = answer.get("totalResults").and_then(Value::as_u64);
    match (listed.map(Vec::len), total) {
        (Some(0), None | Some(0)) | (None, Some(0)) => Found::Nobody,
        _ => Found::Unknown,
    }
}

/// The provider answered `404` for a user who is to be deactivated: [`Outcome::Missing`] only when a lookup says that nobody has
/// this `externalId`. A `404` alone may be a wrong address, and a leaver's account must not be taken as closed on that (WPM-T788).
async fn leave_gone(
    http: &reqwest::Client,
    cfg: &Config,
    body: &Value,
    external_id: &str,
) -> Outcome {
    match find(http, cfg, external_id).await {
        Found::User(id) => replace_only(http, cfg, &id, body).await,
        Found::Nobody => Outcome::Missing,
        Found::Unknown => transport_failure("HTTP 404"),
    }
}

/// Replace a user just looked up; one that is missing after all is a failure, to be tried again.
async fn replace_only(http: &reqwest::Client, cfg: &Config, id: &str, body: &Value) -> Outcome {
    match replace(http, cfg, id, body).await {
        Outcome::Missing => failure(reqwest::StatusCode::NOT_FOUND),
        outcome => outcome,
    }
}

async fn replace(http: &reqwest::Client, cfg: &Config, id: &str, body: &Value) -> Outcome {
    let sent = http
        .put(format!("{}/Users/{id}", cfg.base_url))
        .bearer_auth(&cfg.token)
        .header("content-type", "application/scim+json")
        .json(body)
        .send()
        .await;
    match sent {
        Ok(r) if r.status().is_success() => Outcome::Sent(id.to_string()),
        Ok(r) if r.status() == reqwest::StatusCode::NOT_FOUND => Outcome::Missing,
        Ok(r) => failure(r.status()),
        Err(_) => transport_failure("request failed"),
    }
}

/// What to keep after a push: the provider's id, the fingerprint, when it was sent, the failures, the next try, the reason, and the status.
type Saved = (
    Option<String>,
    Option<String>,
    Option<Timestamp>,
    i32,
    Option<Timestamp>,
    Option<String>,
    &'static str,
);

async fn save(ctx: &AppContext, worker: Uuid, saved: Saved) -> Result<scim_pushes::Model> {
    let (scim_id, body_hash, pushed_at, attempts, next_attempt_at, last_error, status) = saved;
    // One row per worker (`worker_pid` is unique): the first push inserts it, every later one updates it in place.
    Ok(sqlx::query_as!(
        scim_pushes::Model,
        r#"INSERT INTO scim_pushes (pid, worker_pid, scim_id, body_hash, pushed_at, attempts, next_attempt_at, last_error, status)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
           ON CONFLICT (worker_pid) DO UPDATE
              SET scim_id = EXCLUDED.scim_id, body_hash = EXCLUDED.body_hash, pushed_at = EXCLUDED.pushed_at,
                  attempts = EXCLUDED.attempts, next_attempt_at = EXCLUDED.next_attempt_at,
                  last_error = EXCLUDED.last_error, status = EXCLUDED.status
           RETURNING created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, scim_id, body_hash,
                     pushed_at AS "pushed_at: _", attempts, next_attempt_at AS "next_attempt_at: _", last_error, status"#,
        Uuid::new_v4(),
        worker,
        scim_id,
        body_hash,
        pushed_at.map(SqlTimestamp),
        attempts,
        next_attempt_at.map(SqlTimestamp),
        last_error,
        status,
    )
    .fetch_one(crate::db::pool(ctx))
    .await?)
}

/// Every worker, or an organization's, soft-deleted ones too: a deleted record is deprovisioned.
async fn workers_in(ctx: &AppContext, organization: Option<&str>) -> Result<Vec<workers::Model>> {
    Ok(sqlx::query_as!(
        workers::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, person_ref,
                  upstream_worker_ref, organization_ref, worker_number, display_name, status, employment_type,
                  fte_percent, department, job_title, location, work_jurisdiction, manager_pid, salary_minor,
                  salary_currency, hired_on, terminated_on, engagement_ends_on, deleted_at AS "deleted_at: _"
             FROM workers WHERE ($1::text IS NULL OR organization_ref = $1)"#,
        organization,
    )
    .fetch_all(crate::db::pool(ctx))
    .await?)
}

/// One reconciliation. `today` is the date employment is judged on and `now` stamps the state.
///
/// # Errors
///
/// A database error. A provider failure is recorded and counted, not returned.
#[expect(
    clippy::too_many_lines,
    reason = "load → classify → push each change → record the outcomes, linearly"
)]
pub async fn run(ctx: &AppContext, cfg: &Config, today: Date, now: Timestamp) -> Result<Summary> {
    let everyone = workers_in(ctx, cfg.organization.as_deref()).await?;
    let manager_of: HashMap<Uuid, Option<Uuid>> =
        everyone.iter().map(|w| (w.pid, w.manager_pid)).collect();
    let mut ordered: Vec<&workers::Model> = everyone.iter().collect();
    ordered.sort_by_key(|w| (depth(w.pid, &manager_of), w.id));

    let mut state: BTreeMap<Uuid, scim_pushes::Model> = sqlx::query_as!(
        scim_pushes::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, scim_id, body_hash,
                  pushed_at AS "pushed_at: _", attempts, next_attempt_at AS "next_attempt_at: _", last_error, status
             FROM scim_pushes"#
    )
    .fetch_all(crate::db::pool(ctx))
    .await?
        .into_iter()
        .map(|p| (p.worker_pid, p))
        .collect();
    crate::shared_cache::install_tls_provider(); // see its doc: reqwest has no provider of its own
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        // The identity provider named in the settings is the only address a person's record is sent to.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| super::super::controllers::internal(&e.to_string()))?;

    let mut summary = Summary::default();
    for w in ordered {
        let employment = Employment {
            pid: w.pid.to_string(),
            worker_number: w.worker_number.clone(),
            display_name: w.display_name.clone(),
            job_title: w.job_title.clone(),
            department: w.department.clone(),
            hired_on: w.hired_on.get(),
            terminated_on: w.terminated_on.map(SqlDate::get),
            deleted: w.deleted_at.is_some(),
        };
        let held = state.get(&w.pid).cloned();
        if held
            .as_ref()
            .is_some_and(|h| matches!(h.status.as_str(), "rejected" | "given_up"))
        {
            crate::controllers::tally::bump(&mut summary.skipped);
            continue;
        }
        if held
            .as_ref()
            .and_then(|h| h.next_attempt_at)
            .is_some_and(|at| at > now)
        {
            crate::controllers::tally::bump(&mut summary.waiting);
            continue;
        }
        let manager_scim = w
            .manager_pid
            .and_then(|m| state.get(&m))
            .and_then(|m| m.scim_id.clone());
        let body = scim::user(&employment, today, manager_scim.as_deref());
        let wanted = scim::fingerprint(&body);
        let known = held.as_ref().and_then(|h| h.scim_id.clone());
        let step = scim::step(
            scim::due(&employment, today),
            employment.deleted,
            known.is_some(),
            held.as_ref().and_then(|h| h.body_hash.as_deref()),
            &wanted,
        );
        let external_id = scim::external_id(&employment.pid);
        let active = scim::active_on(&employment, today);
        let (outcome, created) = match (step, &known) {
            (Step::Skip, _) => {
                crate::controllers::tally::bump(&mut summary.skipped);
                continue;
            }
            (Step::Unchanged, _) => {
                crate::controllers::tally::bump(&mut summary.unchanged);
                continue;
            }
            (Step::Replace, Some(id)) => match replace(&http, cfg, id, &body).await {
                Outcome::Missing if active => (create(&http, cfg, &body, &external_id).await, true),
                Outcome::Missing => (leave_gone(&http, cfg, &body, &external_id).await, false),
                outcome => (outcome, false),
            },
            // Someone who left before they were ever sent: their account is closed if the provider has one, and never created (WPM-T820).
            (Step::Create, _) if !active => {
                (leave_gone(&http, cfg, &body, &external_id).await, false)
            }
            (Step::Create | Step::Replace, _) => {
                (create(&http, cfg, &body, &external_id).await, true)
            }
        };
        let stamp = now;
        let saved = match outcome {
            Outcome::Sent(id) => {
                if created {
                    crate::controllers::tally::bump(&mut summary.created);
                } else {
                    crate::controllers::tally::bump(&mut summary.replaced);
                }
                (
                    Some(id),
                    Some(wanted),
                    Some(stamp),
                    0_i32,
                    None,
                    None,
                    "delivered",
                )
            }
            // Kept as sent in this form, so it is not asked about again; someone who comes back is a change, and is created.
            Outcome::Missing => {
                crate::controllers::tally::bump(&mut summary.gone);
                (
                    known,
                    Some(wanted),
                    Some(stamp),
                    0_i32,
                    None,
                    None,
                    "delivered",
                )
            }
            Outcome::Failed { status, reason } => {
                let (attempts, retry_at) =
                    after_failure(held.as_ref().map_or(0_i32, |h| h.attempts), now)?;
                let (next_status, next_retry) = match scim::classify_attempt(status, attempts) {
                    Disposition::Retry(_) => {
                        crate::controllers::tally::bump(&mut summary.failed);
                        ("pending", Some(retry_at))
                    }
                    Disposition::Rejected => {
                        crate::controllers::tally::bump(&mut summary.rejected);
                        ("rejected", None)
                    }
                    Disposition::GivenUp => {
                        crate::controllers::tally::bump(&mut summary.given_up);
                        ("given_up", None)
                    }
                    Disposition::Accepted => ("delivered", None),
                };
                (
                    known,
                    held.as_ref().and_then(|h| h.body_hash.clone()),
                    held.as_ref()
                        .and_then(|h| h.pushed_at.map(SqlTimestamp::get)),
                    attempts,
                    next_retry,
                    Some(reason),
                    next_status,
                )
            }
        };
        let row = save(ctx, w.pid, saved).await?;
        state.insert(w.pid, row);
    }
    Ok(summary)
}

/// The scheduled task.
pub struct ScimPush;

#[async_trait]
impl Task for ScimPush {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "scim_push".to_string(),
            detail: "Provision workers to the identity provider over SCIM 2.0 (employment facts only); prints a summary".to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, _vars: &Vars) -> Result<()> {
        let cfg = config_from_env().map_err(|e| Error::string(&e))?;
        let summary = run(ctx, &cfg, crate::dates::today(), Timestamp::now()).await?;
        println!("{}", json!(summary));
        if summary.failed > 0 || summary.rejected > 0 || summary.given_up > 0 {
            return Err(Error::string(&format!(
                "{} push(es) deferred, {} rejected, {} given up",
                summary.failed, summary.rejected, summary.given_up
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod arithmetic_tests {
    use super::*;

    #[test]
    fn a_failure_counts_one_more_and_backs_off() {
        let now = Timestamp::UNIX_EPOCH;
        let (attempts, at) = after_failure(0, now).expect("first failure");
        assert_eq!(attempts, 1);
        assert_eq!(at, Timestamp::from_second(60).expect("second"));
        assert!(after_failure(i32::MAX, now).is_err());
        assert!(after_failure(1, Timestamp::MAX).is_err());
    }

    #[test]
    fn depth_counts_managers_and_stops_at_a_loop() {
        let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let chain = HashMap::from([(a, Some(b)), (b, None)]);
        assert_eq!(depth(a, &chain), 1);
        assert_eq!(depth(b, &chain), 0);
        let cycle = HashMap::from([(a, Some(b)), (b, Some(a))]);
        assert_eq!(depth(a, &cycle), 65);
    }

    #[test]
    fn config_debug_redacts_the_bearer_token() {
        let marker = "WPM-SCIM-MARKER-DO-NOT-LOG";
        let cfg = Config {
            base_url: "https://idp.example/scim/v2".to_string(),
            token: marker.to_string(),
            organization: None,
        };
        let rendered = format!("{cfg:?}");
        assert!(!rendered.contains(marker), "{rendered}");
        assert!(rendered.contains("<redacted>"), "{rendered}");
    }
}
