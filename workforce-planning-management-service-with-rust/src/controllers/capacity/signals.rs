//! **Allocation signals, reallocation suggestions, and internal-first checks**
//! (`WPM-R259`, `WPM-D210`, `WPM-T563`).
//!
//! Advisory planning signals only — never blocks external requests once a reason is
//! recorded, never applies reallocations automatically, and never names people in
//! capacity signals. Audit entries record the decision and matched slack, never the
//! free-text reason (`WPM-T563`).

use std::collections::{BTreeMap, BTreeSet};

use axa::extract::Json;
use jiff::{Timestamp, civil::Date};
use serde::Deserialize;
use sqlx::Row as _;

use super::{
    AppContext, DEFAULT_MONTHS, MaybeAuthUser, Response, Result, State, Uuid, counts_here,
    debug_handler, demands_on, ensure_org_in_scope, floors_on, format, held_by, json,
    load_org_capacity, rules, today, unprocessable,
};
use crate::absent::AbsentIsEmpty as _;
use crate::controllers::ensure_org_writable;
use crate::rules::allocation_signals::{
    self as signal_rules, DEFAULT_SLACK_THRESHOLD_BP, ExternalRequestKind, MemberSkillProfile,
    NamedClaim, OverPoolMonth, RequiredSkill, SlackPoolMonth, SlackStanding,
};
use crate::sql_time::{SqlDate, SqlTimestamp};

/// Load required skills for a list of role profiles from `role_skill_requirements`.
async fn skills_for_roles(
    ctx: &AppContext,
    role_pids: &[Uuid],
) -> Result<BTreeMap<Uuid, Vec<RequiredSkill>>> {
    let mut map: BTreeMap<Uuid, Vec<RequiredSkill>> = BTreeMap::new();
    if role_pids.is_empty() {
        return Ok(map);
    }
    let rows = sqlx::query(
        "SELECT role_profile_pid, skill_pid, min_proficiency
           FROM role_skill_requirements
          WHERE role_profile_pid = ANY($1)
          ORDER BY role_profile_pid, skill_pid",
    )
    .bind(role_pids)
    .fetch_all(crate::db::pool(ctx))
    .await?;

    for row in rows {
        let role_pid: Uuid = row.try_get("role_profile_pid")?;
        map.entry(role_pid).or_default().push(RequiredSkill {
            skill_pid: row.try_get("skill_pid")?,
            min_proficiency: row.try_get("min_proficiency")?,
        });
    }
    Ok(map)
}

/// Deduplicated required skills for a skill pool (direct skill members plus skills required by its role profiles).
fn required_skills_for_pool(
    members: &[rules::Member],
    role_skills: &BTreeMap<Uuid, Vec<RequiredSkill>>,
) -> Vec<RequiredSkill> {
    let mut highest: BTreeMap<Uuid, i32> = BTreeMap::new();
    for member in members {
        match member {
            rules::Member::Skill {
                skill,
                min_proficiency,
            } => {
                highest
                    .entry(*skill)
                    .and_modify(|cur| *cur = (*cur).max(*min_proficiency))
                    .or_insert(*min_proficiency);
            }
            rules::Member::RoleProfile(role_pid) => {
                if let Some(reqs) = role_skills.get(role_pid) {
                    for req in reqs {
                        highest
                            .entry(req.skill_pid)
                            .and_modify(|cur| *cur = (*cur).max(req.min_proficiency))
                            .or_insert(req.min_proficiency);
                    }
                }
            }
        }
    }
    highest
        .into_iter()
        .map(|(skill_pid, min_proficiency)| RequiredSkill {
            skill_pid,
            min_proficiency,
        })
        .collect()
}

/// Load anonymous member skill profiles (`fte_centi` + declared `(skill_pid, proficiency)`)
/// for workers counting toward one pool in a given month. Never returns names or worker pids.
async fn pool_member_skill_profiles(
    ctx: &AppContext,
    org: &str,
    month: Date,
    members: &[rules::Member],
) -> Result<Vec<MemberSkillProfile>> {
    if members.is_empty() {
        return Ok(Vec::new());
    }
    let first = rules::month_start(month);
    let last = first.last_of_month();
    let held = held_by(members);

    let worker_rows = sqlx::query(
        "SELECT w.pid, greatest(w.fte_percent, 0)::bigint AS fte_centi
           FROM workers w
          WHERE w.deleted_at IS NULL AND w.organization_ref = $1
            AND greatest($2::date, w.hired_on) <= least($3::date, coalesce(w.terminated_on - 1, $3::date))
            AND (EXISTS (SELECT 1 FROM worker_framework_roles r WHERE r.worker_pid = w.pid
                           AND r.ended_at IS NULL AND r.role_profile_pid = ANY($4::uuid[]))
                 OR lower(btrim(w.job_title)) IN (SELECT lower(btrim(p.job_title)) FROM role_profiles p
                                                  WHERE p.pid = ANY($4::uuid[]) AND p.deleted_at IS NULL)
                 OR EXISTS (SELECT 1 FROM worker_skills k
                              JOIN unnest($5::uuid[], $6::int[]) AS need(skill, least_level)
                                ON k.skill_pid = need.skill AND k.proficiency >= need.least_level
                             WHERE k.worker_pid = w.pid AND k.deleted_at IS NULL))",
    )
    .bind(org)
    .bind(SqlDate(first))
    .bind(SqlDate(last))
    .bind(&held.roles)
    .bind(&held.skills)
    .bind(&held.minimums)
    .fetch_all(crate::db::pool(ctx))
    .await?;

    if worker_rows.is_empty() {
        return Ok(Vec::new());
    }
    let mut worker_pids: Vec<Uuid> = Vec::with_capacity(worker_rows.len());
    let mut fte_by_worker: BTreeMap<Uuid, i64> = BTreeMap::new();
    for row in worker_rows {
        let pid: Uuid = row.try_get("pid")?;
        let fte: i64 = row.try_get("fte_centi")?;
        worker_pids.push(pid);
        fte_by_worker.insert(pid, fte);
    }

    let skill_rows = sqlx::query(
        "SELECT worker_pid, skill_pid, proficiency
           FROM worker_skills
          WHERE worker_pid = ANY($1) AND deleted_at IS NULL",
    )
    .bind(&worker_pids)
    .fetch_all(crate::db::pool(ctx))
    .await?;

    let mut skills_by_worker: BTreeMap<Uuid, Vec<(Uuid, i32)>> = BTreeMap::new();
    for row in skill_rows {
        let worker_pid: Uuid = row.try_get("worker_pid")?;
        let skill_pid: Uuid = row.try_get("skill_pid")?;
        let proficiency: i32 = row.try_get("proficiency")?;
        skills_by_worker
            .entry(worker_pid)
            .or_default()
            .push((skill_pid, proficiency));
    }

    Ok(worker_pids
        .into_iter()
        .map(|wpid| MemberSkillProfile {
            fte_centi: fte_by_worker.get(&wpid).copied().unwrap_or(0_i64),
            skills: skills_by_worker.remove(&wpid).or_empty(),
        })
        .collect())
}

struct ComputedSignals {
    months: Vec<Date>,
    pool_slack_rows: Vec<serde_json::Value>,
    critical_conflicts: Vec<serde_json::Value>,
    reallocation_suggestions: Vec<signal_rules::ReallocationSuggestion>,
    slack_pool_months: Vec<SlackPoolMonth>,
}

/// Compute slack standings, critical-service conflicts, and reallocation suggestions for an org window.
#[expect(
    clippy::too_many_lines,
    reason = "Coordinates capacity, claims, floors, and anonymous skill profiles in one read"
)]
async fn compute_org_signals(
    ctx: &AppContext,
    org: &str,
    from: Date,
    count: u32,
    threshold_bp: i32,
) -> Result<ComputedSignals> {
    let capacity = load_org_capacity(ctx, org, from, count).await?;
    let pool_pids: Vec<Uuid> = capacity.pools.iter().map(|p| p.pid).collect();
    let demand_rows = if pool_pids.is_empty() {
        Vec::new()
    } else {
        demands_on(ctx, &pool_pids).await?
    };
    let floors = floors_on(ctx, &pool_pids).await?;

    let mut role_pids_set: BTreeSet<Uuid> = BTreeSet::new();
    for members in capacity.members.values() {
        for member in members {
            if let rules::Member::RoleProfile(rp) = member {
                role_pids_set.insert(*rp);
            }
        }
    }
    let role_pids: Vec<Uuid> = role_pids_set.into_iter().collect();
    let role_skills = skills_for_roles(ctx, &role_pids).await?;

    let mut pool_slack_rows = Vec::with_capacity(capacity.pools.len());
    let mut critical_conflicts = Vec::new();
    let mut over_pool_months: Vec<OverPoolMonth> = Vec::new();
    let mut slack_pool_months: Vec<SlackPoolMonth> = Vec::new();

    for pool in &capacity.pools {
        let key = pool.pid.to_string();
        let Some(view) = capacity.views.get(&key) else {
            continue;
        };
        let linked = pool.peer_pool_ref.is_some();
        let pool_claims: Vec<_> = demand_rows
            .iter()
            .filter(|d| d.pool_pid == pool.pid && counts_here(&d.source, linked))
            .collect();
        let has_recorded_demand = !pool_claims.is_empty();
        let members = capacity.members.get(&key).map_or(&[][..], Vec::as_slice);
        let req_skills = required_skills_for_pool(members, &role_skills);

        let mut cell_entries = Vec::with_capacity(view.cells.len());
        for cell in &view.cells {
            let standing = signal_rules::evaluate_slack(
                cell.supply_centi,
                cell.demand_centi,
                has_recorded_demand,
                view.demand_known,
                threshold_bp,
            )
            .ok_or_else(|| super::super::internal("slack evaluation overflowed"))?;

            match standing {
                SlackStanding::Slack { free_fte_centi } => {
                    cell_entries.push(json!({
                        "month": cell.month,
                        "status": "slack",
                        "free_fte_centi": free_fte_centi,
                    }));
                    let profiles =
                        pool_member_skill_profiles(ctx, org, cell.month, members).await?;
                    slack_pool_months.push(SlackPoolMonth {
                        pool_pid: pool.pid,
                        pool_name: pool.name.clone(),
                        month: cell.month,
                        free_fte_centi,
                        members: profiles,
                    });
                }
                SlackStanding::NoSlack => {
                    cell_entries.push(json!({
                        "month": cell.month,
                        "status": "no_slack",
                        "free_fte_centi": 0_i64,
                    }));
                }
                SlackStanding::Unknown => {
                    cell_entries.push(json!({
                        "month": cell.month,
                        "status": "unknown",
                        "free_fte_centi": serde_json::Value::Null,
                    }));
                }
            }

            if cell.status == rules::CellStatus::Over && cell.remaining_shortfall_centi > 0_i64 {
                over_pool_months.push(OverPoolMonth {
                    pool_pid: pool.pid,
                    pool_name: pool.name.clone(),
                    month: cell.month,
                    shortfall_centi: cell.remaining_shortfall_centi,
                    required_skills: req_skills.clone(),
                });
            }

            // Evaluate critical-service conflicts for this pool-month.
            let active_named: Vec<NamedClaim> = pool_claims
                .iter()
                .filter(|d| d.month.get() == cell.month && d.status == "active")
                .map(|d| NamedClaim {
                    claim_pid: d.pid,
                    source_ref: d.programme_ref.clone(),
                    fte_centi: d.fte_centi,
                })
                .collect();

            for floor in floors
                .iter()
                .filter(|f| f.pool_pid == pool.pid && f.critical)
            {
                let found = signal_rules::find_critical_conflicts(
                    &floor.service_ref,
                    floor.minimum_fte_centi,
                    cell.supply_centi,
                    cell.firm_partner_centi,
                    view.demand_known,
                    &active_named,
                )
                .ok_or_else(|| super::super::internal("critical conflict evaluation overflowed"))?;
                for conflict in found {
                    critical_conflicts.push(json!({
                        "pool_pid": pool.pid.to_string(),
                        "pool_name": pool.name,
                        "month": cell.month,
                        "service_ref": conflict.service_ref,
                        "minimum_fte_centi": conflict.minimum_fte_centi,
                        "claims": conflict.claims,
                        "combined_fte_centi": conflict.combined_fte_centi,
                        "shortfall_centi": conflict.shortfall_centi,
                    }));
                }
            }
        }

        pool_slack_rows.push(json!({
            "pool_pid": pool.pid.to_string(),
            "pool_name": pool.name,
            "cells": cell_entries,
        }));
    }

    let reallocation_suggestions =
        signal_rules::suggest_reallocations(&over_pool_months, &slack_pool_months)
            .ok_or_else(|| super::super::internal("reallocation suggestion overflowed"))?;

    Ok(ComputedSignals {
        months: capacity.months,
        pool_slack_rows,
        critical_conflicts,
        reallocation_suggestions,
        slack_pool_months,
    })
}

/// Query for `GET /api/capacity/signals`.
#[derive(Debug, Deserialize)]
pub(super) struct SignalsQuery {
    organization: Option<String>,
    from: Option<Date>,
    months: Option<u32>,
    slack_threshold_bp: Option<i32>,
}

/// `GET /api/capacity/signals?organization=&from=&months=&slack_threshold_bp=` —
/// under-use (`slack`), critical-service claim conflicts, and advisory reallocation suggestions.
#[debug_handler]
pub(super) async fn capacity_signals(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Query(query): axa::extract::Query<SignalsQuery>,
) -> Result<Response> {
    let org = query
        .organization
        .ok_or_else(|| unprocessable("organization is required"))?;
    ensure_org_in_scope(&ctx, &caller, &org).await?;

    let threshold_bp = query.slack_threshold_bp.unwrap_or(DEFAULT_SLACK_THRESHOLD_BP);
    signal_rules::validate_slack_threshold_bp(threshold_bp).map_err(|e| unprocessable(&e))?;

    let from = query.from.unwrap_or_else(today);
    let count = query.months.unwrap_or(DEFAULT_MONTHS);
    let computed = compute_org_signals(&ctx, &org, from, count, threshold_bp).await?;

    format::json(json!({
        "organization_ref": org,
        "from": computed.months.first(),
        "months": computed.months,
        "slack_threshold_bp": threshold_bp,
        "pools": computed.pool_slack_rows,
        "critical_conflicts": computed.critical_conflicts,
        "reallocation_suggestions": computed.reallocation_suggestions,
        "advisory": "Advisory signals with their evidence; never applied automatically. A person decides.",
    }))
}

fn parse_request_kind(raw: &str) -> Result<ExternalRequestKind> {
    match raw {
        "partner_request" => Ok(ExternalRequestKind::PartnerRequest),
        "contractor_requisition" => Ok(ExternalRequestKind::ContractorRequisition),
        _ => Err(unprocessable(
            "kind must be partner_request or contractor_requisition",
        )),
    }
}

const fn request_kind_str(kind: ExternalRequestKind) -> &'static str {
    match kind {
        ExternalRequestKind::PartnerRequest => "partner_request",
        ExternalRequestKind::ContractorRequisition => "contractor_requisition",
    }
}

/// Query for `GET /api/capacity/internal-first`.
#[derive(Debug, Deserialize)]
pub(super) struct InternalFirstQuery {
    organization: Option<String>,
    kind: Option<String>,
    month: Option<Date>,
    requested_fte_centi: Option<i64>,
    pool_pid: Option<Uuid>,
    role_profile_pid: Option<Uuid>,
    slack_threshold_bp: Option<i32>,
}

struct InternalFirstInput<'a> {
    org: &'a str,
    kind: ExternalRequestKind,
    month: Date,
    requested_fte_centi: i64,
    pool_pid: Option<Uuid>,
    role_profile_pid: Option<Uuid>,
    threshold_bp: i32,
}

async fn run_internal_first_check(
    ctx: &AppContext,
    input: &InternalFirstInput<'_>,
) -> Result<signal_rules::InternalFirstCheck> {
    rules::validate_month(input.month).map_err(|e| unprocessable(&e))?;
    rules::validate_fte_centi(input.requested_fte_centi).map_err(|e| unprocessable(&e))?;
    signal_rules::validate_slack_threshold_bp(input.threshold_bp).map_err(|e| unprocessable(&e))?;

    if input.pool_pid.is_none() && input.role_profile_pid.is_none() {
        return Err(unprocessable(
            "pool_pid or role_profile_pid is required for an internal-first check",
        ));
    }

    let required_skills = if let Some(rp) = input.role_profile_pid {
        let map = skills_for_roles(ctx, &[rp]).await?;
        map.get(&rp).cloned().or_empty()
    } else {
        Vec::new()
    };

    let computed = compute_org_signals(ctx, input.org, input.month, 1_u32, input.threshold_bp).await?;
    signal_rules::check_internal_first(
        input.kind,
        input.month,
        input.requested_fte_centi,
        input.pool_pid,
        &required_skills,
        &computed.slack_pool_months,
    )
    .ok_or_else(|| super::super::internal("internal-first check overflowed"))
}

/// `GET /api/capacity/internal-first?organization=&kind=&month=&requested_fte_centi=&pool_pid=&role_profile_pid=` —
/// shows internal slack matching a partner request or contractor requisition (`WPM-D210`).
#[debug_handler]
pub(super) async fn internal_first_check(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Query(query): axa::extract::Query<InternalFirstQuery>,
) -> Result<Response> {
    let org = query
        .organization
        .ok_or_else(|| unprocessable("organization is required"))?;
    ensure_org_in_scope(&ctx, &caller, &org).await?;

    let kind = parse_request_kind(query.kind.as_deref().unwrap_or(""))?;
    let month = query
        .month
        .ok_or_else(|| unprocessable("month is required (YYYY-MM-01)"))?;
    let requested_fte_centi = query
        .requested_fte_centi
        .ok_or_else(|| unprocessable("requested_fte_centi is required"))?;
    let threshold_bp = query.slack_threshold_bp.unwrap_or(DEFAULT_SLACK_THRESHOLD_BP);

    let check = run_internal_first_check(
        &ctx,
        &InternalFirstInput {
            org: &org,
            kind,
            month,
            requested_fte_centi,
            pool_pid: query.pool_pid,
            role_profile_pid: query.role_profile_pid,
            threshold_bp,
        },
    )
    .await?;

    format::json(json!({
        "organization_ref": org,
        "month": month,
        "slack_threshold_bp": threshold_bp,
        "check": check,
        "advisory": "Internal-first evidence only; proceeding with a recorded reason is never blocked (WPM-D210).",
    }))
}

/// `POST /api/capacity/internal-first/decisions` body.
#[derive(Debug, Deserialize)]
pub(super) struct InternalFirstDecisionPayload {
    organization_ref: String,
    kind: String,
    #[serde(default)]
    request_ref: Option<String>,
    #[serde(default)]
    pool_pid: Option<Uuid>,
    #[serde(default)]
    role_profile_pid: Option<Uuid>,
    month: Date,
    requested_fte_centi: i64,
    /// `proceed` or `use_internal`.
    decision: String,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    slack_threshold_bp: Option<i32>,
}

fn clean_optional_text(raw: Option<&str>, field: &str, max_chars: usize) -> Result<Option<String>> {
    let cleaned = raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    if let Some(ref text) = cleaned
        && text.chars().count() > max_chars
    {
        return Err(unprocessable(&format!(
            "{field} must be at most {max_chars} characters"
        )));
    }
    Ok(cleaned)
}

/// `POST /api/capacity/internal-first/decisions` — record a decision after an internal-first check.
/// Proceeding while matching internal slack exists requires a recorded reason; nothing is blocked.
/// Audits the decision and matched slack only — never the reason text (`WPM-T563`).
#[debug_handler]
pub(super) async fn record_internal_first_decision(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<InternalFirstDecisionPayload>,
) -> Result<Response> {
    ensure_org_in_scope(&ctx, &caller, &payload.organization_ref).await?;
    ensure_org_writable(&ctx, &caller, &payload.organization_ref).await?;

    let kind = parse_request_kind(&payload.kind)?;
    if !matches!(payload.decision.as_str(), "proceed" | "use_internal") {
        return Err(unprocessable("decision must be proceed or use_internal"));
    }
    let request_ref = clean_optional_text(payload.request_ref.as_deref(), "request_ref", 200_usize)?;
    let threshold_bp = payload
        .slack_threshold_bp
        .unwrap_or(DEFAULT_SLACK_THRESHOLD_BP);
    let check = run_internal_first_check(
        &ctx,
        &InternalFirstInput {
            org: &payload.organization_ref,
            kind,
            month: payload.month,
            requested_fte_centi: payload.requested_fte_centi,
            pool_pid: payload.pool_pid,
            role_profile_pid: payload.role_profile_pid,
            threshold_bp,
        },
    )
    .await?;

    let cleaned_reason = clean_optional_text(
        payload.reason.as_deref(),
        "reason",
        signal_rules::MAX_PROCEED_REASON_CHARS,
    )?;
    if payload.decision == "proceed" {
        signal_rules::validate_proceed_reason(&check, cleaned_reason.as_deref())
            .map_err(unprocessable)?;
    }

    let pid = Uuid::new_v4();
    let now = Timestamp::now();
    let mut tx = crate::db::pool(&ctx).begin().await?;
    sqlx::query(
        "INSERT INTO internal_first_decisions
            (pid, organization_ref, request_kind, request_ref, pool_pid, role_profile_pid,
             month, requested_fte_centi, matched_slack_centi, decision, reason, decided_by, decided_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
    )
    .bind(pid)
    .bind(&payload.organization_ref)
    .bind(request_kind_str(kind))
    .bind(&request_ref)
    .bind(payload.pool_pid)
    .bind(payload.role_profile_pid)
    .bind(SqlDate(payload.month))
    .bind(payload.requested_fte_centi)
    .bind(check.total_matching_slack_centi)
    .bind(&payload.decision)
    .bind(&cleaned_reason)
    .bind(caller.actor())
    .bind(SqlTimestamp(now))
    .execute(&mut *tx)
    .await?;

    // Audit the decision and matched slack ONLY — never the free-text reason (WPM-T563).
    crate::db::audit(
        &mut tx,
        "internal_first_decision",
        pid,
        "recorded",
        caller.actor(),
        Some(json!({
            "request_kind": request_kind_str(kind),
            "decision": payload.decision,
            "matched_slack_centi": check.total_matching_slack_centi,
            "reason_required": check.reason_required,
        })),
    )
    .await?;
    tx.commit().await?;

    format::json(json!({
        "pid": pid.to_string(),
        "organization_ref": payload.organization_ref,
        "request_kind": request_kind_str(kind),
        "request_ref": request_ref,
        "pool_pid": payload.pool_pid.map(|u| u.to_string()),
        "role_profile_pid": payload.role_profile_pid.map(|u| u.to_string()),
        "month": payload.month,
        "requested_fte_centi": payload.requested_fte_centi,
        "matched_slack_centi": check.total_matching_slack_centi,
        "decision": payload.decision,
        "reason": cleaned_reason,
        "decided_at": crate::dates::rfc3339_seconds(now),
        "check": check,
    }))
}

/// Query for `GET /api/capacity/internal-first/decisions`.
#[derive(Debug, Deserialize)]
pub(super) struct DecisionsQuery {
    organization: Option<String>,
}

/// `GET /api/capacity/internal-first/decisions?organization=` — recorded internal-first decisions, newest first.
#[debug_handler]
pub(super) async fn list_internal_first_decisions(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Query(query): axa::extract::Query<DecisionsQuery>,
) -> Result<Response> {
    let org = query
        .organization
        .ok_or_else(|| unprocessable("organization is required"))?;
    ensure_org_in_scope(&ctx, &caller, &org).await?;

    let rows = sqlx::query(
        "SELECT pid, organization_ref, request_kind, request_ref, pool_pid, role_profile_pid,
                month, requested_fte_centi, matched_slack_centi, decision, reason, decided_at
           FROM internal_first_decisions
          WHERE organization_ref = $1
          ORDER BY decided_at DESC, id DESC
          LIMIT 100",
    )
    .bind(&org)
    .fetch_all(crate::db::pool(&ctx))
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let pid: Uuid = row.try_get("pid")?;
        let pool_pid: Option<Uuid> = row.try_get("pool_pid")?;
        let role_profile_pid: Option<Uuid> = row.try_get("role_profile_pid")?;
        let month: SqlDate = row.try_get("month")?;
        let decided_at: SqlTimestamp = row.try_get("decided_at")?;
        out.push(json!({
            "pid": pid.to_string(),
            "organization_ref": row.try_get::<String, _>("organization_ref")?,
            "request_kind": row.try_get::<String, _>("request_kind")?,
            "request_ref": row.try_get::<Option<String>, _>("request_ref")?,
            "pool_pid": pool_pid.map(|u| u.to_string()),
            "role_profile_pid": role_profile_pid.map(|u| u.to_string()),
            "month": month.get(),
            "requested_fte_centi": row.try_get::<i64, _>("requested_fte_centi")?,
            "matched_slack_centi": row.try_get::<i64, _>("matched_slack_centi")?,
            "decision": row.try_get::<String, _>("decision")?,
            "reason": row.try_get::<Option<String>, _>("reason")?,
            "decided_at": crate::dates::rfc3339_seconds(decided_at.get()),
        }));
    }
    format::json(out)
}
