//! Pool-level actuals and planned-versus-actual variance view (`WPM-R260`, `WPM-D211`, `WPM-T564`).
//!
//! Aggregate only: per skill pool, demand source URN, and calendar month. Never names a person.

use std::collections::{BTreeMap, BTreeSet};

use axa::extract::Json;
use jiff::{Timestamp, civil::Date};
use serde::Deserialize;
use sqlx::Row as _;

use super::{
    AppContext, DEFAULT_MONTHS, MaybeAuthUser, Response, Result, State, Uuid, debug_handler,
    ensure_org_in_scope, format, json, live_pool, pools_of, rules, today, unprocessable,
};
use crate::absent::AbsentIsEmpty as _;
use crate::controllers::ensure_org_writable;
use crate::rules::pool_actuals::{self, ActualSource, PlannedBasis, RecordedActual};
use crate::sql_time::{SqlDate, SqlTimestamp};

/// `PUT /api/capacity/actuals` body.
#[derive(Debug, Deserialize)]
pub(super) struct ActualPayload {
    pool_pid: Uuid,
    source_ref: String,
    month: Date,
    actual_fte_centi: i32,
    #[serde(default = "default_source")]
    source: String,
}

fn default_source() -> String {
    ActualSource::PoolOwner.as_str().to_string()
}

/// `PUT /api/capacity/actuals` — record or update an aggregate actual FTE for `(pool, source_ref, month)`.
#[debug_handler]
pub(super) async fn set_actual(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<ActualPayload>,
) -> Result<Response> {
    let source = pool_actuals::validate_actual(
        &payload.source_ref,
        payload.month,
        payload.actual_fte_centi,
        &payload.source,
    )
    .map_err(|e| unprocessable(&e))?;
    let source_ref = payload.source_ref.trim().to_string();
    let pool = live_pool(&ctx, &caller, &payload.pool_pid.to_string()).await?;
    ensure_org_writable(&ctx, &caller, &pool.organization_ref).await?;

    let mut tx = crate::db::pool(&ctx).begin().await?;
    let now = Timestamp::now();
    let row = sqlx::query(
        "INSERT INTO pool_actuals (pid, organization_ref, pool_pid, source_ref, month, actual_fte_centi, source, recorded_by, recorded_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (pool_pid, source_ref, month) DO UPDATE
            SET actual_fte_centi = EXCLUDED.actual_fte_centi,
                source = EXCLUDED.source,
                recorded_by = EXCLUDED.recorded_by,
                recorded_at = EXCLUDED.recorded_at,
                updated_at = CURRENT_TIMESTAMP
         RETURNING pid, recorded_at",
    )
    .bind(Uuid::new_v4())
    .bind(&pool.organization_ref)
    .bind(pool.pid)
    .bind(&source_ref)
    .bind(SqlDate(payload.month))
    .bind(payload.actual_fte_centi)
    .bind(source.as_str())
    .bind(caller.actor())
    .bind(SqlTimestamp(now))
    .fetch_one(&mut *tx)
    .await?;

    let pid: Uuid = row.try_get("pid")?;
    let recorded_at: SqlTimestamp = row.try_get("recorded_at")?;
    crate::db::audit(&mut tx, "pool_actual", pid, "recorded", caller.actor(), None).await?;
    tx.commit().await?;

    format::json(json!({
        "pid": pid.to_string(),
        "pool_pid": pool.pid.to_string(),
        "source_ref": source_ref,
        "month": payload.month,
        "actual_fte_centi": payload.actual_fte_centi,
        "source": source.as_str(),
        "recorded_at": crate::dates::rfc3339_seconds(recorded_at.get()),
    }))
}

/// `GET /api/capacity/planned-vs-actual` query.
#[derive(Debug, Deserialize)]
pub(super) struct PlannedVsActualQuery {
    organization: Option<String>,
    from: Option<Date>,
    months: Option<u32>,
    pool: Option<Uuid>,
    source: Option<String>,
}

type PoolSourceKey = (Uuid, String);
type PlannedMap = BTreeMap<PoolSourceKey, BTreeMap<Date, i64>>;
type ActualsMap = BTreeMap<PoolSourceKey, BTreeMap<Date, RecordedActual>>;

async fn load_planned(
    db: &sqlx::PgPool,
    org: &str,
    tracked: bool,
    pool_pids: &[Uuid],
    months: &[Date],
    source_filter: Option<&str>,
) -> Result<PlannedMap> {
    let mut planned: PlannedMap = BTreeMap::new();
    let Some(&first_month) = months.first() else {
        return Ok(planned);
    };
    let Some(&last_month) = months.last() else {
        return Ok(planned);
    };
    if tracked {
        let rows = sqlx::query(
            "SELECT pool_pid, source_ref, from_month, to_month, fte_centi
               FROM allocations
              WHERE organization_ref = $1 AND deleted_at IS NULL AND status = 'confirmed'
                AND pool_pid = ANY($2) AND to_month >= $3 AND from_month <= $4",
        )
        .bind(org)
        .bind(pool_pids)
        .bind(SqlDate(first_month))
        .bind(SqlDate(last_month))
        .fetch_all(db)
        .await?;

        for row in rows {
            let pool_pid: Uuid = row.try_get("pool_pid")?;
            let source_ref: String = row.try_get("source_ref")?;
            if source_filter.is_some_and(|s| s != source_ref) {
                continue;
            }
            let from_m: SqlDate = row.try_get("from_month")?;
            let to_m: SqlDate = row.try_get("to_month")?;
            let fte: i32 = row.try_get("fte_centi")?;
            let by_month = planned.entry((pool_pid, source_ref)).or_default();
            for &m in months {
                if m >= from_m.get() && m <= to_m.get() {
                    let entry = by_month.entry(m).or_insert(0_i64);
                    *entry = entry.checked_add(i64::from(fte)).ok_or_else(|| {
                        unprocessable("planned allocation total exceeds supported range")
                    })?;
                }
            }
        }
    } else {
        let rows = sqlx::query(
            "SELECT pool_pid, programme_ref, month, fte_centi
               FROM programme_demands
              WHERE pool_pid = ANY($1) AND deleted_at IS NULL AND status = 'active'
                AND month >= $2 AND month <= $3",
        )
        .bind(pool_pids)
        .bind(SqlDate(first_month))
        .bind(SqlDate(last_month))
        .fetch_all(db)
        .await?;

        for row in rows {
            let pool_pid: Uuid = row.try_get("pool_pid")?;
            let source_ref: String = row.try_get("programme_ref")?;
            if source_filter.is_some_and(|s| s != source_ref) {
                continue;
            }
            let m: SqlDate = row.try_get("month")?;
            let fte: i64 = row.try_get("fte_centi")?;
            let by_month = planned.entry((pool_pid, source_ref)).or_default();
            let entry = by_month.entry(m.get()).or_insert(0_i64);
            *entry = entry
                .checked_add(fte)
                .ok_or_else(|| unprocessable("planned demand total exceeds supported range"))?;
        }
    }
    Ok(planned)
}

async fn load_actuals(
    db: &sqlx::PgPool,
    org: &str,
    pool_pids: &[Uuid],
    first_month: Date,
    last_month: Date,
    source_filter: Option<&str>,
) -> Result<ActualsMap> {
    let mut actuals: ActualsMap = BTreeMap::new();
    let actual_rows = sqlx::query(
        "SELECT pool_pid, source_ref, month, actual_fte_centi, source, recorded_at
           FROM pool_actuals
          WHERE organization_ref = $1 AND pool_pid = ANY($2)
            AND month >= $3 AND month <= $4",
    )
    .bind(org)
    .bind(pool_pids)
    .bind(SqlDate(first_month))
    .bind(SqlDate(last_month))
    .fetch_all(db)
    .await?;

    for row in actual_rows {
        let pool_pid: Uuid = row.try_get("pool_pid")?;
        let source_ref: String = row.try_get("source_ref")?;
        if source_filter.is_some_and(|s| s != source_ref) {
            continue;
        }
        let m: SqlDate = row.try_get("month")?;
        let fte: i32 = row.try_get("actual_fte_centi")?;
        let source_str: String = row.try_get("source")?;
        let recorded_at: SqlTimestamp = row.try_get("recorded_at")?;
        let Some(source) = ActualSource::parse(&source_str) else {
            continue;
        };
        let ts = recorded_at.get();
        let recorded_on = crate::dates::date_of(ts);
        actuals.entry((pool_pid, source_ref)).or_default().insert(
            m.get(),
            RecordedActual {
                actual_fte_centi: i64::from(fte),
                source,
                recorded_at: ts,
                recorded_on,
            },
        );
    }
    Ok(actuals)
}

/// `GET /api/capacity/planned-vs-actual?organization=&from=&months=&pool=&source=` — monthly and cumulative
/// planned-versus-actual variance per `(pool, demand_source)`.
#[debug_handler]
pub(super) async fn planned_vs_actual(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Query(query): axa::extract::Query<PlannedVsActualQuery>,
) -> Result<Response> {
    let org = query
        .organization
        .ok_or_else(|| unprocessable("organization is required"))?;
    ensure_org_in_scope(&ctx, &caller, &org).await?;

    let as_of = today();
    let start = rules::month_start(query.from.unwrap_or(as_of));
    let count = query.months.unwrap_or(DEFAULT_MONTHS);
    let months = rules::months(start, count).map_err(|e| unprocessable(&e))?;
    let first_month = months.first().copied().unwrap_or(start);
    let last_month = months.last().copied().unwrap_or(start);

    let db = crate::db::pool(&ctx);
    let tracked: bool = sqlx::query_scalar(
        "SELECT allocation_tracked FROM capacity_settings WHERE organization_ref = $1",
    )
    .bind(&org)
    .fetch_optional(db)
    .await?
    .unwrap_or(false);
    let planned_basis = if tracked {
        PlannedBasis::ConfirmedAllocations
    } else {
        PlannedBasis::ActiveClaim
    };

    let mut pools = pools_of(&ctx, &org).await?;
    if let Some(pool_filter) = query.pool {
        pools.retain(|p| p.pid == pool_filter);
    }
    let pool_pids: Vec<Uuid> = pools.iter().map(|p| p.pid).collect();
    let pool_names: BTreeMap<Uuid, String> =
        pools.iter().map(|p| (p.pid, p.name.clone())).collect();

    let (planned, actuals) = if pool_pids.is_empty() {
        (BTreeMap::new(), BTreeMap::new())
    } else {
        let p = load_planned(
            db,
            &org,
            tracked,
            &pool_pids,
            &months,
            query.source.as_deref(),
        )
        .await?;
        let a = load_actuals(
            db,
            &org,
            &pool_pids,
            first_month,
            last_month,
            query.source.as_deref(),
        )
        .await?;
        (p, a)
    };

    let mut keys: BTreeSet<PoolSourceKey> = BTreeSet::new();
    keys.extend(planned.keys().cloned());
    keys.extend(actuals.keys().cloned());

    let empty_plan = BTreeMap::new();
    let empty_actual = BTreeMap::new();
    let series: Vec<serde_json::Value> = keys
        .into_iter()
        .map(|key| {
            let report = pool_actuals::variance_series(
                planned_basis,
                &months,
                planned.get(&key).unwrap_or(&empty_plan),
                actuals.get(&key).unwrap_or(&empty_actual),
                as_of,
            );
            json!({
                "pool_pid": key.0.to_string(),
                "pool_name": pool_names.get(&key.0).cloned().or_empty(),
                "source_ref": key.1,
                "planned_basis": report.planned_basis,
                "months": report.months,
                "cumulative": report.cumulative,
            })
        })
        .collect();

    format::json(json!({
        "organization_ref": org,
        "as_of": as_of,
        "from": first_month,
        "months": months.len(),
        "planned_basis": planned_basis,
        "series": series,
    }))
}
