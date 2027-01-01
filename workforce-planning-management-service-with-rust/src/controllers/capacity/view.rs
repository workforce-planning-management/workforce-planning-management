//! The view (part of [`super`]).

// A section of one controller: it shares the parent module's imports.
use super::{
    AppContext, BTreeMap, DEFAULT_MONTHS, Deserialize, MaybeAuthUser, Response, Result, State,
    Uuid, commitments_to, debug_handler, demands_on, ensure_org_in_scope, floors_on, format, json,
    members_in, partner_commitments, pools_of, programme_demands, reservations_on, rules,
    skill_pools, today, unprocessable, wip_limit_of,
};
use crate::absent::AbsentIsEmpty as _;
use crate::rules::service_floors::{
    ActiveClaim, PoolMonthFloorCheck, ServiceFloor, ServiceReservation, evaluate_pool_month_floors,
    reservation_breakdown,
};
use crate::sql_time::SqlDate;
use jiff::civil::Date;

/// Everything the view and the start check work from, for one organization.
pub(crate) struct OrgCapacity {
    pub(crate) months: Vec<Date>,
    pub(crate) pools: Vec<skill_pools::Model>,
    pub(crate) views: BTreeMap<String, rules::PoolView>,
    pub(crate) demand: BTreeMap<String, Vec<rules::Demand>>,
    pub(crate) member_counts: BTreeMap<String, usize>,
    /// What makes a worker count towards each pool, by pool.
    pub(crate) members: BTreeMap<String, Vec<rules::Member>>,
    /// How many workers count towards each pool in each month (employed on any day of it), by pool; used to floor what leaves.
    pub(crate) workers: BTreeMap<String, Vec<usize>>,
    /// Each pool's service slices of its operations reservation, and its supply by month before any reservation.
    reservations: BTreeMap<Uuid, Vec<ServiceReservation>>,
    gross: BTreeMap<String, Vec<i64>>,
}

impl OrgCapacity {
    /// What a pool's operations reservation holds for each named service in a month, in centi-FTE (WPM-R258, WPM-D305).
    /// Slices that no longer fit the pool's reservation hold nothing, so a floor is warned about rather than assumed met.
    pub(crate) fn held_for_services(
        &self,
        pool: &skill_pools::Model,
        month: Date,
    ) -> BTreeMap<String, i64> {
        let gross = self
            .months
            .iter()
            .position(|m| *m == month)
            .and_then(|i| self.gross.get(&pool.pid.to_string())?.get(i).copied());
        gross
            .zip(self.reservations.get(&pool.pid))
            .and_then(|(gross, slices)| {
                reservation_breakdown(gross, pool.operations_reservation_bp, slices).ok()
            })
            .map(|breakdown| {
                breakdown
                    .by_service
                    .into_iter()
                    .map(|slice| (slice.service_ref, slice.reserved_centi))
                    .collect()
            })
            .or_empty()
    }
}

/// A pool's partner commitments as the rules read them; a row with a status the rules do not know is left out.
fn commitments_of(rows: &[partner_commitments::Model], pool: Uuid) -> Vec<rules::Commitment> {
    rows.iter()
        .filter(|c| c.pool_pid == pool)
        .filter_map(|c| {
            Some(rules::Commitment {
                partner: c.partner_ref.clone(),
                month: c.month.get(),
                fte_centi: c.fte_centi,
                status: rules::CommitmentStatus::parse(&c.status)?,
            })
        })
        .collect()
}

/// Whether a demand claim counts in a pool: only the claims of the source the pool takes its demand from (WPM-D140).
pub(super) fn counts_here(source: &str, pool_linked: bool) -> bool {
    source == rules::counted_source(pool_linked)
}

pub(super) fn parse_demand_rows(rows: &[programme_demands::Model]) -> Vec<rules::Demand> {
    rows.iter()
        .filter_map(|r| {
            Some(rules::Demand {
                programme: r.programme_ref.clone(),
                month: r.month.get(),
                fte_centi: r.fte_centi,
                status: rules::DemandStatus::parse(&r.status)?,
            })
        })
        .collect()
}

/// What makes a worker count towards a pool, as the arrays a fixed statement takes (WPM-D184): the role profiles held
/// (chosen, or by job title), and the skills with the minimum level of each. A worker counts if any one holds.
pub(super) struct Held {
    pub(super) roles: Vec<Uuid>,
    pub(super) skills: Vec<Uuid>,
    pub(super) minimums: Vec<i32>,
}

/// The pool's members as [`Held`].
pub(super) fn held_by(members: &[rules::Member]) -> Held {
    let mut held = Held {
        roles: Vec::new(),
        skills: Vec::new(),
        minimums: Vec::new(),
    };
    for member in members {
        match member {
            rules::Member::RoleProfile(role) => held.roles.push(*role),
            rules::Member::Skill {
                skill,
                min_proficiency,
            } => {
                held.skills.push(*skill);
                held.minimums.push(*min_proficiency);
            }
        }
    }
    held
}

/// For each pool and month, the summed [`rules::pool_weighted_days`] over the organization's workers,
/// worked out by the database (WPM-D95): one query per pool returns a row per month, so neither the
/// time nor the memory of the view depends on how many workers there are. The definitions are the
/// rules': a worker counts if they hold one of the pool's role profiles (chosen, or by job title) or
/// a skill at its minimum; the days are the employed days of the month less the merged approved
/// leave, clipped to employment (`rules::available_days`, which the test walking every day pins).
/// One fixed statement (WPM-D184): the months and the pool's members are arrays.
async fn weighted_days(
    ctx: &AppContext,
    org: &str,
    months: &[Date],
    members_by_pool: &[Vec<rules::Member>],
) -> Result<(Vec<Vec<i64>>, Vec<Vec<usize>>)> {
    let mut weighted = vec![vec![0_i64; months.len()]; members_by_pool.len()];
    let mut heads = vec![vec![0_usize; months.len()]; members_by_pool.len()];
    let firsts: Vec<Date> = months.iter().map(|m| rules::month_start(*m)).collect();
    let lasts: Vec<Date> = firsts.iter().map(|first| first.last_of_month()).collect();
    let sql_firsts: Vec<SqlDate> = firsts.iter().copied().map(SqlDate).collect();
    let sql_lasts: Vec<SqlDate> = lasts.iter().copied().map(SqlDate).collect();
    for ((members, sums), counts) in members_by_pool
        .iter()
        .zip(weighted.iter_mut())
        .zip(heads.iter_mut())
    {
        if members.is_empty() || months.is_empty() {
            continue;
        }
        let held = held_by(members);
        let rows = sqlx::query!(
            r#"WITH m(first, last) AS (SELECT * FROM unnest($2::date[], $3::date[])),
             span AS (
               SELECT w.pid, greatest(w.fte_percent, 0) AS fte, m.first,
                      greatest(m.first, w.hired_on) AS f,
                      least(m.last, coalesce(w.terminated_on - 1, m.last)) AS t
               FROM workers w CROSS JOIN m
               WHERE w.deleted_at IS NULL AND w.organization_ref = $1
                 AND (EXISTS (SELECT 1 FROM worker_framework_roles r WHERE r.worker_pid = w.pid
                                AND r.ended_at IS NULL AND r.role_profile_pid = ANY($4::uuid[]))
                      OR lower(btrim(w.job_title)) IN (SELECT lower(btrim(p.job_title)) FROM role_profiles p
                                                       WHERE p.pid = ANY($4::uuid[]) AND p.deleted_at IS NULL)
                      OR EXISTS (SELECT 1 FROM worker_skills k
                                   JOIN unnest($5::uuid[], $6::int[]) AS need(skill, least_level)
                                     ON k.skill_pid = need.skill AND k.proficiency >= need.least_level
                                  WHERE k.worker_pid = w.pid AND k.deleted_at IS NULL))
                 AND greatest(m.first, w.hired_on) <= least(m.last, coalesce(w.terminated_on - 1, m.last))),
             clipped AS (
               SELECT s.pid, s.first, s.f, greatest(l.start_on, s.f) AS ls, least(l.end_on, s.t) AS le
               FROM span s JOIN leave_requests l
                 ON l.worker_pid = s.pid AND l.status = 'approved' AND l.deleted_at IS NULL
                AND l.start_on <= s.t AND l.end_on >= s.f),
             away AS (
               SELECT pid, first, sum(greatest(0, le - greatest(ls, coalesce(covered, f - 1) + 1) + 1)) AS days
               FROM (SELECT c.*, max(le) OVER (PARTITION BY pid, first ORDER BY ls, le
                                               ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING) AS covered
                     FROM clipped c) c
               GROUP BY pid, first)
             SELECT s.first AS "first!",
                    coalesce(sum(s.fte::bigint * ((s.t - s.f + 1) - coalesce(a.days, 0))), 0)::bigint AS "total!",
                    count(DISTINCT s.pid)::bigint AS "workers!"
             FROM span s LEFT JOIN away a ON a.pid = s.pid AND a.first = s.first
             GROUP BY s.first"#,
            org,
            &sql_firsts,
            &sql_lasts,
            &held.roles,
            &held.skills,
            &held.minimums,
        )
        .fetch_all(crate::db::pool(ctx))
        .await?;
        for row in rows {
            if let Some(i) = months.iter().position(|m| *m == row.first)
                && let (Some(sum), Some(count)) = (sums.get_mut(i), counts.get_mut(i))
            {
                *sum = row.total;
                *count = crate::controllers::count_usize(row.workers)?;
            }
        }
    }
    Ok((weighted, heads))
}

pub(crate) async fn load_org_capacity(
    ctx: &AppContext,
    org: &str,
    from: Date,
    count: u32,
) -> Result<OrgCapacity> {
    let months = rules::months(from, count).map_err(|e| unprocessable(&e))?;
    let pools = pools_of(ctx, org).await?;
    let pool_pids: Vec<Uuid> = pools.iter().map(|p| p.pid).collect();
    let member_rows = members_in(ctx, &pool_pids).await?;
    let demand_rows = demands_on(ctx, &pool_pids).await?;
    let commitment_rows = commitments_to(ctx, &pool_pids).await?;
    let members_by_pool: Vec<Vec<rules::Member>> = pools
        .iter()
        .map(|pool| {
            member_rows
                .iter()
                .filter(|m| m.pool_pid == pool.pid)
                .filter_map(
                    |m| match (m.role_profile_pid, m.skill_pid, m.min_proficiency) {
                        (Some(role), None, _) => Some(rules::Member::RoleProfile(role)),
                        (None, Some(skill), Some(min_proficiency)) => Some(rules::Member::Skill {
                            skill,
                            min_proficiency,
                        }),
                        _ => None,
                    },
                )
                .collect()
        })
        .collect();
    let (weighted, heads) = weighted_days(ctx, org, &months, &members_by_pool).await?;
    let reservations = reservations_on(ctx, &pool_pids).await?;
    let mut gross = BTreeMap::new();
    let mut views = BTreeMap::new();
    let mut demand_by_pool = BTreeMap::new();
    let mut member_counts = BTreeMap::new();
    for ((pool, members), sums) in pools.iter().zip(&members_by_pool).zip(&weighted) {
        let supply: Vec<i64> = months
            .iter()
            .zip(sums)
            .map(|(month, total)| {
                rules::supply_from_weighted(*total, pool.operations_reservation_bp, *month)
            })
            .collect::<Option<_>>()
            .ok_or_else(|| super::super::internal("a pool's supply overflowed"))?;
        let linked = pool.peer_pool_ref.is_some();
        let demand = parse_demand_rows(
            &demand_rows
                .iter()
                .filter(|d| {
                    // A claim outside the months looked at does not count, so a finished programme is not one drawing on the pool.
                    d.pool_pid == pool.pid
                        && counts_here(&d.source, linked)
                        && months.contains(&d.month.get())
                })
                .cloned()
                .collect::<Vec<_>>(),
        );
        let commitments = commitments_of(&commitment_rows, pool.pid);
        let key = pool.pid.to_string();
        let mut view = rules::build_pool(&months, &supply, &demand, &commitments)
            .ok_or_else(|| super::super::internal("a pool's view overflowed"))?;
        // A linked pool the peer has sent nothing to has unknown demand, not none (WPM-D141).
        if linked
            && !demand_rows
                .iter()
                .any(|d| d.pool_pid == pool.pid && d.source == "ppm")
        {
            view = rules::with_demand_unknown(view);
        }
        let before_reservation: Vec<i64> = months
            .iter()
            .zip(sums)
            .map(|(month, total)| rules::supply_from_weighted(*total, 0_i32, *month))
            .collect::<Option<_>>()
            .ok_or_else(|| super::super::internal("a pool's supply overflowed"))?;
        gross.insert(key.clone(), before_reservation);
        views.insert(key.clone(), view);
        member_counts.insert(key.clone(), members.len());
        demand_by_pool.insert(key, demand);
    }
    let workers = pools.iter().map(|p| p.pid.to_string()).zip(heads).collect();
    let members = pools
        .iter()
        .map(|p| p.pid.to_string())
        .zip(members_by_pool)
        .collect();
    Ok(OrgCapacity {
        months,
        pools,
        views,
        demand: demand_by_pool,
        member_counts,
        members,
        workers,
        reservations,
        gross,
    })
}

pub(super) fn constraint_of(capacity: &OrgCapacity) -> Option<String> {
    let pairs: Vec<(&str, &rules::PoolView)> = capacity
        .views
        .iter()
        .map(|(k, v)| (k.as_str(), v))
        .collect();
    rules::constraint_pool(&pairs).map(ToString::to_string)
}

pub(super) fn cell_json(
    cell: &rules::Cell,
    floor_check: &PoolMonthFloorCheck,
) -> serde_json::Value {
    json!({
        "month": cell.month,
        "supply_centi": cell.supply_centi,
        "demand_centi": cell.demand_centi,
        "proposed_centi": cell.proposed_centi,
        "own_balance_centi": cell.own_balance_centi,
        "firm_partner_centi": cell.firm_partner_centi,
        "remaining_shortfall_centi": cell.remaining_shortfall_centi,
        "status": cell.status.as_str(),
        "below_floor": floor_check.below_floor,
        "floor_unknown": floor_check.floor_unknown,
        "service_floors": floor_check.services,
        "partners": cell.partners.iter().map(|p| json!({
            "partner": p.partner,
            "status": p.commitment.map(|(s, _)| s.as_str()),
            "fte_centi": p.commitment.map(|(_, f)| f),
        })).collect::<Vec<_>>(),
    })
}

fn evaluate_cell_floors(
    pool_pid: Uuid,
    view: &rules::PoolView,
    cell: &rules::Cell,
    demands: &[rules::Demand],
    floors: &[ServiceFloor],
    held: &BTreeMap<String, i64>,
) -> PoolMonthFloorCheck {
    let active_claims: Vec<ActiveClaim> = demands
        .iter()
        .filter(|d| d.month == cell.month && d.status == rules::DemandStatus::Active)
        .map(|d| ActiveClaim {
            source_ref: d.programme.clone(),
            fte_centi: d.fte_centi,
        })
        .collect();
    evaluate_pool_month_floors(
        pool_pid,
        cell.status,
        view.demand_known,
        cell.supply_centi,
        cell.firm_partner_centi,
        &active_claims,
        floors,
        held,
    )
    .unwrap_or_else(|| PoolMonthFloorCheck {
        cell_status: cell.status.as_str(),
        below_floor: false,
        floor_unknown: false,
        services: Vec::new(),
    })
}

/// Query for the view.
#[derive(Debug, Deserialize)]
pub(super) struct ViewQuery {
    organization: Option<String>,
    from: Option<Date>,
    pub(super) months: Option<u32>,
}

/// `GET /api/capacity?organization=&from=&months=` — pool × month supply against demand.
/// The capacity view for the monthly pack: the pool × month result and nothing finer. A pool is named
/// (a pool is a skill, not a person); no member, no partner and no programme appears.
pub(crate) async fn pack_view(
    ctx: &AppContext,
    org: &str,
    from: Date,
) -> Result<serde_json::Value> {
    let capacity = load_org_capacity(ctx, org, from, DEFAULT_MONTHS).await?;
    let constraint = constraint_of(&capacity).and_then(|key| {
        capacity
            .pools
            .iter()
            .find(|p| p.pid.to_string() == key)
            .map(|p| p.name.clone())
    });
    let pools: Vec<serde_json::Value> = capacity
        .pools
        .iter()
        .filter_map(|pool| {
            let view = capacity.views.get(&pool.pid.to_string())?;
            Some(json!({
                "name": pool.name,
                "over_months": view.over_months,
                "unknown_months": view.unknown_months,
                "demand_known": view.demand_known,
                "cells": view.cells.iter().map(|c| json!({
                    "month": c.month,
                    "supply_centi": c.supply_centi,
                    "demand_centi": c.demand_centi,
                    "remaining_shortfall_centi": c.remaining_shortfall_centi,
                    "status": c.status.as_str(),
                })).collect::<Vec<_>>(),
            }))
        })
        .collect();
    Ok(json!({
        "from": capacity.months.first(),
        "months": capacity.months,
        "pools": pools,
        "constraint_pool": constraint,
        "derivation": rules::DERIVATION,
    }))
}

#[debug_handler]
pub(super) async fn capacity_view(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Query(query): axa::extract::Query<ViewQuery>,
) -> Result<Response> {
    let org = query
        .organization
        .ok_or_else(|| unprocessable("organization is required"))?;
    ensure_org_in_scope(&ctx, &caller, &org).await?;
    let from = query.from.unwrap_or_else(today);
    let capacity =
        load_org_capacity(&ctx, &org, from, query.months.unwrap_or(DEFAULT_MONTHS)).await?;
    let pool_pids: Vec<Uuid> = capacity.pools.iter().map(|p| p.pid).collect();
    let floors = floors_on(&ctx, &pool_pids).await?;
    let constraint = constraint_of(&capacity);
    let wip_limit = wip_limit_of(&ctx, &org).await?;
    let wip = constraint.as_ref().map(|key| {
        let active =
            rules::programmes_drawing(capacity.demand.get(key).map_or(&[][..], Vec::as_slice));
        json!({ "pool_pid": key, "active": active.len(), "limit": wip_limit })
    });
    let pools: Vec<serde_json::Value> = capacity
        .pools
        .iter()
        .filter_map(|pool| {
            let key = pool.pid.to_string();
            let view = capacity.views.get(&key)?;
            let pool_demands = capacity.demand.get(&key).map_or(&[][..], Vec::as_slice);
            let checks: Vec<PoolMonthFloorCheck> = view
                .cells
                .iter()
                .map(|cell| {
                    let held = capacity.held_for_services(pool, cell.month);
                    evaluate_cell_floors(pool.pid, view, cell, pool_demands, &floors, &held)
                })
                .collect();
            let below_floor_months = checks.iter().filter(|check| check.below_floor).count();
            let cells: Vec<serde_json::Value> = view
                .cells
                .iter()
                .zip(&checks)
                .map(|(cell, check)| cell_json(cell, check))
                .collect();
            let slices = capacity.reservations.get(&pool.pid).cloned().or_empty();
            Some(json!({
                "pid": pool.pid,
                "name": pool.name,
                "operations_reservation_bp": pool.operations_reservation_bp,
                "service_reservations": slices,
                "members": capacity.member_counts.get(&key).copied().unwrap_or(0_usize),
                "over_months": view.over_months,
                "unknown_months": view.unknown_months,
                "below_floor_months": below_floor_months,
                "demand_known": view.demand_known,
                "over_total_centi": view.over_total_centi,
                "cells": cells,
            }))
        })
        .collect();
    format::json(json!({
        "organization_ref": org,
        "from": capacity.months.first(),
        "months": capacity.months,
        "pools": pools,
        "constraint_pool": constraint,
        "wip": wip,
        "derivation": rules::DERIVATION,
    }))
}
