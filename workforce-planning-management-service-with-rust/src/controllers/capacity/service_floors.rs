//! **Critical-service floors, service delivery models, and per-service operations reservations**
//! (`WPM-R258`, `WPM-T561`).
//!
//! Reference and aggregate records only: no person or worker columns. Products and services are
//! owned elsewhere; WPM holds `service:` URNs and skill-pool references only (`WPM-D134`).

use std::collections::BTreeMap;

use axa::extract::{Json, Path};
use jiff::Timestamp;
use serde::Deserialize;
use sqlx::Row as _;

use super::{
    AppContext, Error, MaybeAuthUser, Response, Result, State, Uuid, debug_handler,
    ensure_org_in_scope, ensure_valid, format, json, live_pool, pid_ref, records, unprocessable,
};
use crate::absent::AbsentIsEmpty as _;
use crate::controllers::ensure_org_writable;
use crate::rules::service_floors::{
    self as floor_rules, DemandSourceKind, ServiceFloor, ServiceReservation,
};
use crate::sql_time::SqlTimestamp;

/// Maximum length of an organizational unit reference/label in `service_delivery`.
const MAX_UNIT_REF_LEN: usize = 200_usize;

/// Load all live [`ServiceFloor`] rows on `pools`.
pub(super) async fn floors_on(ctx: &AppContext, pools: &[Uuid]) -> Result<Vec<ServiceFloor>> {
    if pools.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query(
        "SELECT service_ref, pool_pid, critical, minimum_fte_centi
           FROM service_floors
          WHERE pool_pid = ANY($1) AND deleted_at IS NULL
          ORDER BY service_ref, id",
    )
    .bind(pools)
    .fetch_all(crate::db::pool(ctx))
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(ServiceFloor {
            service_ref: row.try_get("service_ref")?,
            pool_pid: row.try_get("pool_pid")?,
            critical: row.try_get("critical")?,
            minimum_fte_centi: row.try_get("minimum_fte_centi")?,
        });
    }
    Ok(out)
}

/// Load per-service operations reservation slices for `pools`, keyed by `pool_pid`.
pub(super) async fn reservations_on(
    ctx: &AppContext,
    pools: &[Uuid],
) -> Result<BTreeMap<Uuid, Vec<ServiceReservation>>> {
    let mut map: BTreeMap<Uuid, Vec<ServiceReservation>> = BTreeMap::new();
    if pools.is_empty() {
        return Ok(map);
    }
    let rows = sqlx::query(
        "SELECT pool_pid, service_ref, reservation_bp
           FROM service_reservations
          WHERE pool_pid = ANY($1)
          ORDER BY service_ref, id",
    )
    .bind(pools)
    .fetch_all(crate::db::pool(ctx))
    .await?;

    for row in rows {
        let pool_pid: Uuid = row.try_get("pool_pid")?;
        map.entry(pool_pid).or_default().push(ServiceReservation {
            service_ref: row.try_get("service_ref")?,
            reservation_bp: row.try_get("reservation_bp")?,
        });
    }
    Ok(map)
}

/// `PUT /api/service-floors` body.
#[derive(Debug, Deserialize)]
pub(super) struct ServiceFloorPayload {
    service_ref: String,
    pool_pid: Uuid,
    #[serde(default = "default_true")]
    critical: bool,
    minimum_fte_centi: i64,
}

const fn default_true() -> bool {
    true
}

/// `PUT /api/service-floors` — define or update a service's minimum FTE floor on a skill pool.
#[debug_handler]
pub(super) async fn set_service_floor(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<ServiceFloorPayload>,
) -> Result<Response> {
    let floor = ServiceFloor {
        service_ref: payload.service_ref.trim().to_string(),
        pool_pid: payload.pool_pid,
        critical: payload.critical,
        minimum_fte_centi: payload.minimum_fte_centi,
    };
    if let Err(problems) = floor_rules::validate_service_floor(&floor) {
        ensure_valid(&problems)?;
    }
    let pool = live_pool(&ctx, &caller, &floor.pool_pid.to_string()).await?;
    ensure_org_writable(&ctx, &caller, &pool.organization_ref).await?;

    let mut tx = crate::db::pool(&ctx).begin().await?;
    let pid: Uuid = sqlx::query_scalar(
        "INSERT INTO service_floors (pid, organization_ref, service_ref, pool_pid, critical, minimum_fte_centi)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (pool_pid, service_ref) WHERE deleted_at IS NULL
         DO UPDATE SET critical = EXCLUDED.critical,
                       minimum_fte_centi = EXCLUDED.minimum_fte_centi,
                       updated_at = CURRENT_TIMESTAMP
         RETURNING pid",
    )
    .bind(Uuid::new_v4())
    .bind(&pool.organization_ref)
    .bind(&floor.service_ref)
    .bind(pool.pid)
    .bind(floor.critical)
    .bind(floor.minimum_fte_centi)
    .fetch_one(&mut *tx)
    .await?;

    crate::db::audit(
        &mut tx,
        "service_floor",
        pid,
        "set",
        caller.actor(),
        Some(json!({
            "service_ref": floor.service_ref,
            "pool_pid": pool.pid.to_string(),
            "critical": floor.critical,
            "minimum_fte_centi": floor.minimum_fte_centi,
        })),
    )
    .await?;
    tx.commit().await?;

    format::json(json!({
        "pid": pid.to_string(),
        "organization_ref": pool.organization_ref,
        "service_ref": floor.service_ref,
        "pool_pid": pool.pid.to_string(),
        "critical": floor.critical,
        "minimum_fte_centi": floor.minimum_fte_centi,
    }))
}

/// Query for `GET /api/service-floors`.
#[derive(Debug, Deserialize)]
pub(super) struct ServiceFloorsQuery {
    organization: Option<String>,
    pool: Option<Uuid>,
}

/// `GET /api/service-floors?organization=&pool=` — list configured service floors for an organization.
#[debug_handler]
pub(super) async fn list_service_floors(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Query(query): axa::extract::Query<ServiceFloorsQuery>,
) -> Result<Response> {
    let org = query
        .organization
        .ok_or_else(|| unprocessable("organization is required"))?;
    ensure_org_in_scope(&ctx, &caller, &org).await?;

    let rows = sqlx::query(
        "SELECT f.pid, f.organization_ref, f.service_ref, f.pool_pid, p.name AS pool_name,
                f.critical, f.minimum_fte_centi
           FROM service_floors f
           JOIN skill_pools p ON p.pid = f.pool_pid AND p.deleted_at IS NULL
          WHERE f.organization_ref = $1 AND f.deleted_at IS NULL
            AND ($2::uuid IS NULL OR f.pool_pid = $2)
          ORDER BY f.service_ref, p.name, f.id",
    )
    .bind(&org)
    .bind(query.pool)
    .fetch_all(crate::db::pool(&ctx))
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let pid: Uuid = row.try_get("pid")?;
        let pool_pid: Uuid = row.try_get("pool_pid")?;
        out.push(json!({
            "pid": pid.to_string(),
            "organization_ref": row.try_get::<String, _>("organization_ref")?,
            "service_ref": row.try_get::<String, _>("service_ref")?,
            "pool_pid": pool_pid.to_string(),
            "pool_name": row.try_get::<String, _>("pool_name")?,
            "critical": row.try_get::<bool, _>("critical")?,
            "minimum_fte_centi": row.try_get::<i64, _>("minimum_fte_centi")?,
        }));
    }
    format::json(out)
}

/// `DELETE /api/service-floors/{pid}` — soft-delete a service floor.
#[debug_handler]
pub(super) async fn delete_service_floor(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let parsed = records::parse_pid(&pid)?;
    let row = sqlx::query(
        "SELECT id, pid, organization_ref FROM service_floors WHERE pid = $1 AND deleted_at IS NULL",
    )
    .bind(parsed)
    .fetch_optional(crate::db::pool(&ctx))
    .await?
    .ok_or(Error::NotFound)?;

    let id: i32 = row.try_get("id")?;
    let row_pid: Uuid = row.try_get("pid")?;
    let org: String = row.try_get("organization_ref")?;
    ensure_org_in_scope(&ctx, &caller, &org).await?;
    ensure_org_writable(&ctx, &caller, &org).await?;

    let mut tx = crate::db::pool(&ctx).begin().await?;
    sqlx::query("UPDATE service_floors SET deleted_at = $2 WHERE id = $1")
        .bind(id)
        .bind(SqlTimestamp(Timestamp::now()))
        .execute(&mut *tx)
        .await?;
    crate::db::audit(
        &mut tx,
        "service_floor",
        row_pid,
        "deleted",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(pid_ref(row_pid))
}

/// `PUT /api/service-delivery` body — maps an organizational unit, a service, and a skill pool.
#[derive(Debug, Deserialize)]
pub(super) struct ServiceDeliveryPayload {
    organization_ref: String,
    unit_ref: String,
    service_ref: String,
    pool_pid: Uuid,
}

/// `PUT /api/service-delivery` — record which unit delivers which service using which pool (`WPM-R258`).
#[debug_handler]
pub(super) async fn set_service_delivery(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<ServiceDeliveryPayload>,
) -> Result<Response> {
    let mut problems = Vec::new();
    let unit_ref = payload.unit_ref.trim().to_string();
    if unit_ref.is_empty() || unit_ref.chars().count() > MAX_UNIT_REF_LEN {
        problems.push(format!(
            "unit_ref must be 1 to {MAX_UNIT_REF_LEN} characters"
        ));
    }
    let service_ref = match floor_rules::parse_demand_source(&payload.service_ref) {
        Ok(src) if src.kind == DemandSourceKind::Service => src.urn,
        Ok(_) => {
            problems.push("service_ref must be a service: URN".to_string());
            String::new()
        }
        Err(msg) => {
            problems.push(msg);
            String::new()
        }
    };
    ensure_valid(&problems)?;

    let pool = live_pool(&ctx, &caller, &payload.pool_pid.to_string()).await?;
    if pool.organization_ref != payload.organization_ref {
        return Err(unprocessable(
            "pool_pid does not belong to organization_ref",
        ));
    }
    ensure_org_writable(&ctx, &caller, &pool.organization_ref).await?;

    let mut tx = crate::db::pool(&ctx).begin().await?;
    let pid: Uuid = sqlx::query_scalar(
        "INSERT INTO service_delivery (pid, organization_ref, unit_ref, service_ref, pool_pid)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (organization_ref, unit_ref, service_ref, pool_pid) WHERE deleted_at IS NULL
         DO UPDATE SET updated_at = CURRENT_TIMESTAMP
         RETURNING pid",
    )
    .bind(Uuid::new_v4())
    .bind(&pool.organization_ref)
    .bind(&unit_ref)
    .bind(&service_ref)
    .bind(pool.pid)
    .fetch_one(&mut *tx)
    .await?;

    crate::db::audit(
        &mut tx,
        "service_delivery",
        pid,
        "set",
        caller.actor(),
        Some(json!({
            "unit_ref": unit_ref,
            "service_ref": service_ref,
            "pool_pid": pool.pid.to_string(),
        })),
    )
    .await?;
    tx.commit().await?;

    format::json(json!({
        "pid": pid.to_string(),
        "organization_ref": pool.organization_ref,
        "unit_ref": unit_ref,
        "service_ref": service_ref,
        "pool_pid": pool.pid.to_string(),
        "pool_name": pool.name,
    }))
}

/// Query for `GET /api/service-delivery`.
#[derive(Debug, Deserialize)]
pub(super) struct ServiceDeliveryQuery {
    organization: Option<String>,
    service: Option<String>,
    pool: Option<Uuid>,
}

/// `GET /api/service-delivery?organization=&service=&pool=` — list service delivery mappings.
#[debug_handler]
pub(super) async fn list_service_delivery(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Query(query): axa::extract::Query<ServiceDeliveryQuery>,
) -> Result<Response> {
    let org = query
        .organization
        .ok_or_else(|| unprocessable("organization is required"))?;
    ensure_org_in_scope(&ctx, &caller, &org).await?;

    let rows = sqlx::query(
        "SELECT d.pid, d.organization_ref, d.unit_ref, d.service_ref, d.pool_pid, p.name AS pool_name
           FROM service_delivery d
           JOIN skill_pools p ON p.pid = d.pool_pid AND p.deleted_at IS NULL
          WHERE d.organization_ref = $1 AND d.deleted_at IS NULL
            AND ($2::text IS NULL OR d.service_ref = $2)
            AND ($3::uuid IS NULL OR d.pool_pid = $3)
          ORDER BY d.service_ref, d.unit_ref, p.name, d.id",
    )
    .bind(&org)
    .bind(query.service)
    .bind(query.pool)
    .fetch_all(crate::db::pool(&ctx))
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let pid: Uuid = row.try_get("pid")?;
        let pool_pid: Uuid = row.try_get("pool_pid")?;
        out.push(json!({
            "pid": pid.to_string(),
            "organization_ref": row.try_get::<String, _>("organization_ref")?,
            "unit_ref": row.try_get::<String, _>("unit_ref")?,
            "service_ref": row.try_get::<String, _>("service_ref")?,
            "pool_pid": pool_pid.to_string(),
            "pool_name": row.try_get::<String, _>("pool_name")?,
        }));
    }
    format::json(out)
}

/// `DELETE /api/service-delivery/{pid}` — soft-delete a service delivery mapping.
#[debug_handler]
pub(super) async fn delete_service_delivery(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let parsed = records::parse_pid(&pid)?;
    let row = sqlx::query(
        "SELECT id, pid, organization_ref FROM service_delivery WHERE pid = $1 AND deleted_at IS NULL",
    )
    .bind(parsed)
    .fetch_optional(crate::db::pool(&ctx))
    .await?
    .ok_or(Error::NotFound)?;

    let id: i32 = row.try_get("id")?;
    let row_pid: Uuid = row.try_get("pid")?;
    let org: String = row.try_get("organization_ref")?;
    ensure_org_in_scope(&ctx, &caller, &org).await?;
    ensure_org_writable(&ctx, &caller, &org).await?;

    let mut tx = crate::db::pool(&ctx).begin().await?;
    sqlx::query("UPDATE service_delivery SET deleted_at = $2 WHERE id = $1")
        .bind(id)
        .bind(SqlTimestamp(Timestamp::now()))
        .execute(&mut *tx)
        .await?;
    crate::db::audit(
        &mut tx,
        "service_delivery",
        row_pid,
        "deleted",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(pid_ref(row_pid))
}

/// `PUT /api/skill-pools/{pid}/service-reservations` body.
#[derive(Debug, Deserialize)]
pub(super) struct ServiceReservationsPayload {
    slices: Vec<ServiceReservation>,
}

/// `GET /api/skill-pools/{pid}/service-reservations` — per-service breakdown of a pool's operations reservation.
#[debug_handler]
pub(super) async fn get_service_reservations(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let pool = live_pool(&ctx, &caller, &pid).await?;
    let map = reservations_on(&ctx, &[pool.pid]).await?;
    let slices = map.get(&pool.pid).cloned().or_empty();
    let breakdown =
        floor_rules::reservation_breakdown(0_i64, pool.operations_reservation_bp, &slices)
            .map_err(|problems| unprocessable(&problems.join("; ")))?;

    format::json(json!({
        "pool_pid": pool.pid.to_string(),
        "pool_name": pool.name,
        "operations_reservation_bp": pool.operations_reservation_bp,
        "slices": slices,
        "unassigned_bp": breakdown.unassigned_bp,
    }))
}

/// `PUT /api/skill-pools/{pid}/service-reservations` — replace a pool's per-service operations reservation breakdown.
#[debug_handler]
pub(super) async fn set_service_reservations(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<ServiceReservationsPayload>,
) -> Result<Response> {
    let pool = live_pool(&ctx, &caller, &pid).await?;
    ensure_org_writable(&ctx, &caller, &pool.organization_ref).await?;

    let normalized: Vec<ServiceReservation> = payload
        .slices
        .into_iter()
        .map(|s| ServiceReservation {
            service_ref: s.service_ref.trim().to_string(),
            reservation_bp: s.reservation_bp,
        })
        .collect();
    if let Err(problems) =
        floor_rules::validate_service_reservations(pool.operations_reservation_bp, &normalized)
    {
        ensure_valid(&problems)?;
    }

    let mut tx = crate::db::pool(&ctx).begin().await?;
    sqlx::query("DELETE FROM service_reservations WHERE pool_pid = $1")
        .bind(pool.pid)
        .execute(&mut *tx)
        .await?;
    for slice in &normalized {
        sqlx::query(
            "INSERT INTO service_reservations (pid, pool_pid, service_ref, reservation_bp)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(Uuid::new_v4())
        .bind(pool.pid)
        .bind(&slice.service_ref)
        .bind(slice.reservation_bp)
        .execute(&mut *tx)
        .await?;
    }
    crate::db::audit(
        &mut tx,
        "skill_pool",
        pool.pid,
        "service_reservations_set",
        caller.actor(),
        Some(json!({ "slice_count": normalized.len() })),
    )
    .await?;
    tx.commit().await?;

    let breakdown =
        floor_rules::reservation_breakdown(0_i64, pool.operations_reservation_bp, &normalized)
            .map_err(|problems| unprocessable(&problems.join("; ")))?;

    format::json(json!({
        "pool_pid": pool.pid.to_string(),
        "pool_name": pool.name,
        "operations_reservation_bp": pool.operations_reservation_bp,
        "slices": normalized,
        "unassigned_bp": breakdown.unassigned_bp,
    }))
}
