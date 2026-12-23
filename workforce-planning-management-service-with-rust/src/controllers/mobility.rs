//! **Skills matching and internal mobility** (WPM-R37, WPM-D28).
//!
//! Employee-facing by design: a worker sees which roles fit **their own**
//! declared skills, which open requisitions exist, and may express interest.
//! Nothing here ranks people against each other or picks anyone — the only
//! ordering is of roles, for one worker, by that worker's own fit — and
//! other people see only **aggregate counts** of interest, never who.
//! The pure rules live in [`crate::rules::mobility`] and
//! [`crate::rules::gap`].

use super::ratio_json;
use crate::sql_time::SqlTimestamp;
use axa::extract::{Json, Path};
use axa::prelude::*;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

use super::{ensure_valid, record_rejection, unprocessable};
use crate::auth::{self, MaybeAuthUser};
use crate::db;
use crate::models::_entities::workers;
use crate::models::records;
use crate::rules::gap as gap_rules;
use crate::rules::mobility as rules;
use crate::rules::talent::ratio;
use crate::validation::Problems;

/// A `{pid}` reference response.
#[derive(Serialize)]
struct PidRef {
    pid: String,
}

/// A role profile, as matching reads it.
struct Profile {
    pid: Uuid,
    job_title: String,
}

/// A role's requirement of one skill.
struct Requirement {
    role_profile_pid: Uuid,
    skill_pid: Uuid,
    min_proficiency: i32,
    importance: String,
}

/// A worker's readiness for one role profile, from their declarations.
fn readiness_for(
    requirements: &[&Requirement],
    declared: &BTreeMap<Uuid, i32>,
) -> gap_rules::Readiness {
    let graded: Vec<(String, &'static str)> = requirements
        .iter()
        .map(|r| {
            (
                r.importance.clone(),
                gap_rules::grade(declared.get(&r.skill_pid).copied(), r.min_proficiency),
            )
        })
        .collect();
    let pairs: Vec<(&str, &str)> = graded.iter().map(|(i, g)| (i.as_str(), *g)).collect();
    gap_rules::readiness(&pairs)
}

/// Everything needed to compute one worker's fit for any role.
struct Fits {
    profiles: Vec<Profile>,
    requirements: Vec<Requirement>,
    declared: BTreeMap<Uuid, i32>,
}

async fn load_fits(ctx: &AppContext, worker_pid: Uuid) -> Result<Fits> {
    let db = db::pool(ctx);
    let profiles = sqlx::query_as!(
        Profile,
        "SELECT pid, job_title FROM role_profiles WHERE deleted_at IS NULL ORDER BY job_title"
    )
    .fetch_all(db)
    .await?;
    let requirements = sqlx::query_as!(
        Requirement,
        "SELECT role_profile_pid, skill_pid, min_proficiency, importance FROM role_skill_requirements ORDER BY id"
    )
    .fetch_all(db)
    .await?;
    let declared: BTreeMap<Uuid, i32> = sqlx::query!(
        "SELECT skill_pid, proficiency FROM worker_skills WHERE worker_pid = $1 AND deleted_at IS NULL",
        worker_pid,
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|d| (d.skill_pid, d.proficiency))
    .collect();
    Ok(Fits {
        profiles,
        requirements,
        declared,
    })
}

impl Fits {
    fn readiness_of(&self, profile_pid: Uuid) -> gap_rules::Readiness {
        let reqs: Vec<&Requirement> = self
            .requirements
            .iter()
            .filter(|r| r.role_profile_pid == profile_pid)
            .collect();
        readiness_for(&reqs, &self.declared)
    }
}

fn fit_json(readiness: &gap_rules::Readiness) -> serde_json::Value {
    serde_json::json!({
        "critical_met": ratio_json(ratio(readiness.critical_met, readiness.critical_total)),
        "all_met": ratio_json(ratio(readiness.met, readiness.total)),
    })
}

/// `GET /api/workers/{pid}/role-matches` — every role profile (other than
/// the worker's current job title) ordered by how well **this worker's own
/// declared skills** fit it: critical requirements first, roles with no
/// requirements last. A self-service view; it compares declarations and
/// never ranks people.
#[debug_handler]
async fn role_matches(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    if auth::acting_for_other(&caller, &worker.person_ref) {
        super::ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    }
    let fits = load_fits(&ctx, worker.pid).await?;
    let mut rows: Vec<(&Profile, gap_rules::Readiness)> = fits
        .profiles
        .iter()
        .filter(|p| !rules::same_title(&p.job_title, &worker.job_title))
        .map(|p| (p, fits.readiness_of(p.pid)))
        .collect();
    rows.sort_by(|a, b| {
        rules::compare_fit(&a.1, &b.1).then_with(|| a.0.job_title.cmp(&b.0.job_title))
    });
    let out: Vec<serde_json::Value> = rows
        .iter()
        .map(|(p, readiness)| {
            serde_json::json!({
                "role_profile_pid": p.pid,
                "job_title": p.job_title,
                "requirements": readiness.total,
                "fit": fit_json(readiness),
            })
        })
        .collect();
    format::json(serde_json::json!({
        "derivation": "roles ordered by the worker's OWN declared-skill fit (critical \
                       requirements first); a role with no requirements has no evidence and \
                       sorts last. This is a self-service view — it never ranks people.",
        "worker_pid": worker.pid,
        "roles": out,
    }))
}

/// `GET /api/workers/{pid}/opportunities` — open requisitions in the
/// worker's organization (other than their own job title), each with the
/// worker's fit when a role profile exists for that title.
#[debug_handler]
async fn opportunities(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    if auth::acting_for_other(&caller, &worker.person_ref) {
        super::ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    }
    let fits = load_fits(&ctx, worker.pid).await?;
    let open = sqlx::query!(
        "SELECT pid, job_title, department, status FROM requisitions
          WHERE deleted_at IS NULL AND organization_ref = $1 AND status IN ('open', 'interviewing')
          ORDER BY id",
        worker.organization_ref,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let out: Vec<serde_json::Value> = open
        .iter()
        .filter(|r| !rules::same_title(&r.job_title, &worker.job_title))
        .map(|r| {
            let profile = fits
                .profiles
                .iter()
                .find(|p| rules::same_title(&p.job_title, &r.job_title));
            serde_json::json!({
                "requisition_pid": r.pid,
                "job_title": r.job_title,
                "department": r.department,
                "status": r.status,
                "fit": profile.map(|p| fit_json(&fits.readiness_of(p.pid))),
            })
        })
        .collect();
    format::json(serde_json::json!({
        "derivation": "open or interviewing requisitions in the worker's own organization, \
                       excluding the worker's current job title; `fit` is null when no role \
                       profile exists for that title (no evidence, not a poor fit)",
        "worker_pid": worker.pid,
        "opportunities": out,
    }))
}

/// `POST /api/workers/{pid}/mobility-interests` body.
#[derive(Debug, Deserialize)]
pub(crate) struct InterestPayload {
    #[serde(default)]
    role_profile_pid: Option<Uuid>,
    #[serde(default)]
    requisition_pid: Option<Uuid>,
    #[serde(default)]
    note: Option<String>,
}

/// `POST /api/workers/{pid}/mobility-interests` — express interest in a
/// role profile or an open requisition.
#[debug_handler]
async fn express_interest(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<InterestPayload>,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    if auth::acting_for_other(&caller, &worker.person_ref) {
        super::ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    }
    express_for(&ctx, &caller, &worker, payload, false).await
}

/// `POST /api/me/mobility-interests` — the caller's own (WPM-T783). A requisition must be of the record's organization, as the
/// opportunities shown to the person are; any other is a `404`.
#[debug_handler]
pub(crate) async fn express_mine(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<InterestPayload>,
) -> Result<Response> {
    let worker = super::me::me_worker(&ctx, &caller).await?;
    express_for(&ctx, &caller, &worker, payload, true).await
}

/// Record this worker's interest. Shared by HR's route and `/api/me` (`own`).
async fn express_for(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    worker: &workers::Model,
    payload: InterestPayload,
    own: bool,
) -> Result<Response> {
    let target = rules::interest_target(
        payload.role_profile_pid.is_some(),
        payload.requisition_pid.is_some(),
    )
    .map_err(|e| unprocessable(&e))?;
    let mut problems = Problems::new();
    if let Some(note) = &payload.note
        && note.chars().count() > rules::MAX_NOTE_LEN
    {
        problems.push(format!(
            "note is longer than {} characters",
            rules::MAX_NOTE_LEN
        ));
    }
    ensure_valid(&problems.into_vec())?;
    let db = db::pool(ctx);
    match target {
        rules::Target::Role => {
            let role = payload.role_profile_pid.ok_or(Error::NotFound)?;
            sqlx::query_scalar!(
                "SELECT id FROM role_profiles WHERE pid = $1 AND deleted_at IS NULL",
                role
            )
            .fetch_optional(db)
            .await?
            .ok_or(Error::NotFound)?;
        }
        rules::Target::Requisition => {
            let requisition = payload.requisition_pid.ok_or(Error::NotFound)?;
            let (status, org_ref): (String, String) = sqlx::query_as(
                "SELECT status, organization_ref FROM requisitions WHERE pid = $1 AND deleted_at IS NULL",
            )
            .bind(requisition)
            .fetch_optional(db)
            .await?
            .ok_or(Error::NotFound)?;
            if auth::acting_for_other(caller, &worker.person_ref) {
                super::ensure_org_writable(ctx, caller, &org_ref).await?;
            }
            if own && org_ref != worker.organization_ref {
                return Err(Error::NotFound);
            }
            if !matches!(status.as_str(), "open" | "interviewing") {
                return Err(unprocessable("the requisition is not open"));
            }
        }
    }
    // Exactly one of the two is given (`interest_target`), so this matches the same target.
    let already = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM mobility_interests
                           WHERE worker_pid = $1 AND deleted_at IS NULL
                             AND role_profile_pid IS NOT DISTINCT FROM $2
                             AND requisition_pid IS NOT DISTINCT FROM $3) AS "exists!""#,
        worker.pid,
        payload.role_profile_pid,
        payload.requisition_pid,
    )
    .fetch_one(db)
    .await?;
    if already {
        return Err(unprocessable("interest already expressed"));
    }
    let interest = Uuid::new_v4();
    let mut tx = db.begin().await?;
    sqlx::query!(
        "INSERT INTO mobility_interests (pid, worker_pid, role_profile_pid, requisition_pid, note) VALUES ($1, $2, $3, $4, $5)",
        interest,
        worker.pid,
        payload.role_profile_pid,
        payload.requisition_pid,
        payload.note,
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "mobility_interest",
        interest,
        "expressed",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(PidRef {
        pid: interest.to_string(),
    })
}

/// `GET /api/workers/{pid}/mobility-interests` — the worker's own
/// expressed interests, with the target's title.
#[debug_handler]
async fn list_interests(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    if auth::acting_for_other(&caller, &worker.person_ref) {
        super::ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    }
    let rows = sqlx::query!(
        "SELECT pid, role_profile_pid, requisition_pid, note FROM mobility_interests
          WHERE worker_pid = $1 AND deleted_at IS NULL ORDER BY id DESC",
        worker.pid,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let titles = target_titles(&ctx).await?;
    let out: Vec<serde_json::Value> = rows
        .iter()
        .map(|r| {
            let target = r.role_profile_pid.or(r.requisition_pid);
            serde_json::json!({
                "pid": r.pid,
                "kind": if r.role_profile_pid.is_some() { "role" } else { "requisition" },
                "target_pid": target,
                "title": target.and_then(|t| titles.get(&t)),
                "note": r.note,
            })
        })
        .collect();
    format::json(out)
}

/// pid → job title for every role profile and requisition.
async fn target_titles(ctx: &AppContext) -> Result<BTreeMap<Uuid, String>> {
    let mut titles = BTreeMap::new();
    for p in sqlx::query!("SELECT pid, job_title FROM role_profiles")
        .fetch_all(db::pool(ctx))
        .await?
    {
        titles.insert(p.pid, p.job_title);
    }
    for r in sqlx::query!("SELECT pid, job_title FROM requisitions")
        .fetch_all(db::pool(ctx))
        .await?
    {
        titles.insert(r.pid, r.job_title);
    }
    Ok(titles)
}

/// Whose live interest this is.
async fn interest_owner(ctx: &AppContext, interest: Uuid) -> Result<Uuid> {
    sqlx::query_scalar(
        "SELECT worker_pid FROM mobility_interests WHERE pid = $1 AND deleted_at IS NULL",
    )
    .bind(interest)
    .fetch_optional(db::pool(ctx))
    .await?
    .ok_or(Error::NotFound)
}

/// `DELETE /api/mobility-interests/{pid}` — withdraw an expressed interest.
#[debug_handler]
async fn withdraw_interest(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let interest_pid = records::parse_pid(&pid)?;
    let worker_pid = interest_owner(&ctx, interest_pid).await?;
    let worker = records::worker_by_pid(&ctx, worker_pid).await?;
    if auth::acting_for_other(&caller, &worker.person_ref) {
        super::ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    }
    auth::authorize_record(
        &caller,
        authentication_verifier::Action::Write,
        &auth::worker_resource_attrs(&worker),
    )
    .map_err(record_rejection)?;
    withdraw_row(&ctx, &caller, interest_pid).await
}

/// `DELETE /api/me/mobility-interests/{pid}` — withdraw one of the caller's own; anyone else's is a `404` (WPM-T783).
#[debug_handler]
pub(crate) async fn withdraw_mine(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let interest_pid = records::parse_pid(&pid)?;
    let worker_pid = interest_owner(&ctx, interest_pid).await?;
    super::me::my_row_owner(&ctx, &caller, worker_pid).await?;
    withdraw_row(&ctx, &caller, interest_pid).await
}

/// Withdraw this interest. Shared by HR's route and `/api/me`.
async fn withdraw_row(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    interest_pid: Uuid,
) -> Result<Response> {
    let mut tx = db::pool(ctx).begin().await?;
    let interest = sqlx::query_scalar!(
        "UPDATE mobility_interests SET deleted_at = $2 WHERE pid = $1 AND deleted_at IS NULL RETURNING pid",
        interest_pid,
        SqlTimestamp(Timestamp::now()),
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    db::audit(
        &mut tx,
        "mobility_interest",
        interest,
        "withdrawn",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::empty_json()
}

/// `GET /api/mobility/interest-summary` — **aggregate only**: per role
/// profile and per open requisition, how many workers have expressed
/// interest. Never who (WPM-D28).
#[debug_handler]
async fn interest_summary(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
) -> Result<Response> {
    let rows: Vec<(Option<Uuid>, Option<Uuid>)> = if let Some(orgs) =
        crate::models::memberships::scope_organization_refs(&ctx, caller.claims()).await?
    {
        sqlx::query_as(
            "SELECT m.role_profile_pid, m.requisition_pid
               FROM mobility_interests m
               JOIN workers w ON w.pid = m.worker_pid AND w.deleted_at IS NULL
              WHERE m.deleted_at IS NULL AND w.organization_ref = ANY($1)",
        )
        .bind(&orgs)
        .fetch_all(db::pool(&ctx))
        .await?
    } else {
        sqlx::query!(
            "SELECT role_profile_pid, requisition_pid FROM mobility_interests WHERE deleted_at IS NULL"
        )
        .fetch_all(db::pool(&ctx))
        .await?
        .into_iter()
        .map(|row| (row.role_profile_pid, row.requisition_pid))
        .collect()
    };
    let titles = target_titles(&ctx).await?;
    let mut counts: BTreeMap<(&'static str, Uuid), usize> = BTreeMap::new();
    for (role_profile_pid, requisition_pid) in &rows {
        if let Some(role) = *role_profile_pid {
            crate::controllers::tally::bump(counts.entry(("role", role)).or_default());
        } else if let Some(requisition) = *requisition_pid {
            crate::controllers::tally::bump(
                counts.entry(("requisition", requisition)).or_default(),
            );
        }
    }
    let mut out: Vec<serde_json::Value> = counts
        .iter()
        .map(|((kind, pid), interested)| {
            serde_json::json!({
                "kind": kind,
                "target_pid": pid,
                "title": titles.get(pid),
                "interested": interested,
            })
        })
        .collect();
    out.sort_by_key(|v| std::cmp::Reverse(v["interested"].as_u64().unwrap_or(0)));
    format::json(serde_json::json!({
        "derivation": "counts of expressed, un-withdrawn interest per target. Aggregate only: \
                       no worker is named (WPM-D28).",
        "targets": out,
    }))
}

/// The mobility routes.
pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/workers/{pid}/role-matches", get(role_matches))
        .add("/workers/{pid}/opportunities", get(opportunities))
        .add("/workers/{pid}/mobility-interests", post(express_interest))
        .add("/workers/{pid}/mobility-interests", get(list_interests))
        .add("/mobility-interests/{pid}", delete(withdraw_interest))
        .add("/mobility/interest-summary", get(interest_summary))
}
