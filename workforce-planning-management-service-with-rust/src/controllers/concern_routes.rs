//! Where to raise a concern: directory of routes and owner-entered quarterly counts (WPM-R298, WPM-D232, WPM-T658).
//!
//! **WPM holds no concerns.** No concern record, no worker link, no retaliation detection, and no
//! psychological safety score exists anywhere here. Only the directory of routes (reachable without
//! signing in if the deployer enables `WORKFORCE_PLANNING_MANAGEMENT_CONCERN_ROUTES_PUBLIC=true`)
//! and owner-entered quarterly counts subject to the small-group floor (`unknown` when unentered).

use axa::extract::{Json, Path, Query};
use axa::prelude::*;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use super::pay_transparency::organization_problems;
use super::{ensure_org_in_scope, ensure_valid, unprocessable};
use crate::auth::MaybeAuthUser;
use crate::db;
use crate::rules::concern_routes::{self as rules, QuarterlyCounts, RouteInput};
use crate::rules::equality_monitoring::DEFAULT_FLOOR;

/// The setting that lets anyone read an organization's active concern routes (WPM-R298).
pub(crate) const PUBLIC_SETTING: &str = "WORKFORCE_PLANNING_MANAGEMENT_CONCERN_ROUTES_PUBLIC";

fn public_directory_enabled() -> bool {
    crate::settings::met_again(crate::settings::flag(PUBLIC_SETTING)).unwrap_or(false)
}

/// Whether a request with no token may go on to the handler: a `GET` of the directory with the setting on. The handler then
/// answers with the active routes only, and refuses anything more (WPM-T875).
pub(crate) fn is_public_read(method: &axum::http::Method, path: &str, has_token: bool) -> bool {
    !has_token
        && method == axum::http::Method::GET
        && path == "/api/concern-routes"
        && public_directory_enabled()
}

#[derive(Debug, Deserialize)]
struct ListQuery {
    organization: String,
    #[serde(default)]
    quarter: Option<String>,
    #[serde(default)]
    include_inactive: bool,
}

/// `GET /api/concern-routes?organization=&quarter=` — directory of routes for raising a concern,
/// with optional quarterly counts (floored, and `unknown` where unentered; WPM-R298, WPM-D232).
#[debug_handler]
async fn list(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Query(query): Query<ListQuery>,
) -> Result<Response> {
    ensure_valid(&organization_problems(&query.organization))?;
    // Only the plain directory of active routes can be public: counts and inactive routes need a caller in scope.
    let more_than_the_directory = query.quarter.is_some() || query.include_inactive;
    if more_than_the_directory && caller.claims().is_none() && crate::auth::require_auth() {
        return Err(Error::Unauthorized("sign in to read this".to_string()));
    }
    if more_than_the_directory || !public_directory_enabled() {
        ensure_org_in_scope(&ctx, &caller, &query.organization).await?;
    }
    if let Some(ref q) = query.quarter
        && let Err(e) = rules::check_quarter(q)
    {
        return Err(unprocessable(&e));
    }
    let rows = sqlx::query!(
        "SELECT pid, name, purpose, confidentiality, received_by, expected_reply_business_days,
                contact_channel, active
           FROM concern_routes
          WHERE organization_ref = $1 AND ($2 OR active)
          ORDER BY name, id",
        query.organization,
        query.include_inactive,
    )
    .fetch_all(db::pool(&ctx))
    .await?;

    let mut counts_by_route: std::collections::HashMap<Uuid, QuarterlyCounts> =
        std::collections::HashMap::new();
    if let Some(ref quarter) = query.quarter {
        let route_pids: Vec<Uuid> = rows.iter().map(|r| r.pid).collect();
        let count_rows = sqlx::query!(
            "SELECT route_pid, received, answered_in_time, led_to_change
               FROM concern_route_quarterly_counts
              WHERE route_pid = ANY($1) AND quarter = $2",
            &route_pids,
            quarter,
        )
        .fetch_all(db::pool(&ctx))
        .await?;
        for c in count_rows {
            counts_by_route.insert(
                c.route_pid,
                QuarterlyCounts {
                    received: c.received,
                    answered_in_time: c.answered_in_time,
                    led_to_change: c.led_to_change,
                },
            );
        }
    }

    let routes: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|r| {
            let mut item = json!({
                "pid": r.pid,
                "name": r.name,
                "purpose": r.purpose,
                "confidentiality": r.confidentiality,
                "received_by": r.received_by,
                "expected_reply_business_days": r.expected_reply_business_days,
                "contact_channel": r.contact_channel,
                "active": r.active,
            });
            if query.quarter.is_some()
                && let Some(obj) = item.as_object_mut()
            {
                let published =
                    rules::publish_counts(counts_by_route.get(&r.pid).copied(), DEFAULT_FLOOR);
                obj.insert("quarterly_counts".to_string(), json!(published));
            }
            item
        })
        .collect();

    format::json(json!({
        "organization": query.organization,
        "quarter": query.quarter,
        "small_group_floor": DEFAULT_FLOOR,
        "holds_concerns": false,
        "routes": routes,
    }))
}

#[derive(Debug, Deserialize)]
struct RoutePayload {
    organization_ref: String,
    name: String,
    purpose: String,
    confidentiality: String,
    received_by: String,
    expected_reply_business_days: i32,
    contact_channel: String,
    #[serde(default = "default_active")]
    active: bool,
}

const fn default_active() -> bool {
    true
}

/// `POST /api/concern-routes` — add a route to the organization's concern directory (WPM-R298).
#[debug_handler]
async fn create(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<RoutePayload>,
) -> Result<Response> {
    ensure_valid(&organization_problems(&payload.organization_ref))?;
    ensure_org_in_scope(&ctx, &caller, &payload.organization_ref).await?;
    rules::check_route(&RouteInput {
        name: &payload.name,
        purpose: &payload.purpose,
        confidentiality: &payload.confidentiality,
        received_by: &payload.received_by,
        expected_reply_business_days: payload.expected_reply_business_days,
        contact_channel: &payload.contact_channel,
    })
    .map_err(|errs| unprocessable(&errs.join("; ")))?;

    let pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        "INSERT INTO concern_routes
             (pid, organization_ref, name, purpose, confidentiality, received_by,
              expected_reply_business_days, contact_channel, active, recorded_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        pid,
        payload.organization_ref,
        payload.name.trim(),
        payload.purpose.trim(),
        payload.confidentiality,
        payload.received_by.trim(),
        payload.expected_reply_business_days,
        payload.contact_channel.trim(),
        payload.active,
        caller.actor(),
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "concern_route",
        pid,
        "concern_route_created",
        caller.actor(),
        Some(json!({ "confidentiality": payload.confidentiality, "active": payload.active })),
    )
    .await?;
    tx.commit().await?;
    format::json(json!({ "pid": pid }))
}

#[derive(Debug, Deserialize)]
struct QuarterlyCountsPayload {
    received: i32,
    answered_in_time: i32,
    led_to_change: i32,
}

/// `PUT /api/concern-routes/{pid}/quarterly-counts/{quarter}` — record owner-entered quarterly counts
/// for one concern route (WPM-R298, WPM-D232). Audited in the same transaction.
#[debug_handler]
async fn set_quarterly_counts(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path((pid, quarter)): Path<(Uuid, String)>,
    Json(payload): Json<QuarterlyCountsPayload>,
) -> Result<Response> {
    let counts = QuarterlyCounts {
        received: payload.received,
        answered_in_time: payload.answered_in_time,
        led_to_change: payload.led_to_change,
    };
    rules::check_counts(&quarter, counts).map_err(|errs| unprocessable(&errs.join("; ")))?;

    let route = sqlx::query!(
        "SELECT pid, organization_ref FROM concern_routes WHERE pid = $1",
        pid,
    )
    .fetch_optional(db::pool(&ctx))
    .await?
    .ok_or(Error::NotFound)?;
    ensure_org_in_scope(&ctx, &caller, &route.organization_ref).await?;

    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        "INSERT INTO concern_route_quarterly_counts
             (route_pid, quarter, received, answered_in_time, led_to_change, recorded_by)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (route_pid, quarter) DO UPDATE
            SET received = EXCLUDED.received,
                answered_in_time = EXCLUDED.answered_in_time,
                led_to_change = EXCLUDED.led_to_change,
                recorded_by = EXCLUDED.recorded_by,
                updated_at = CURRENT_TIMESTAMP",
        route.pid,
        quarter,
        counts.received,
        counts.answered_in_time,
        counts.led_to_change,
        caller.actor(),
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "concern_route",
        route.pid,
        "concern_route_counts_recorded",
        caller.actor(),
        Some(json!({ "quarter": quarter })),
    )
    .await?;
    tx.commit().await?;

    format::json(json!({
        "route_pid": route.pid,
        "quarter": quarter,
        "published": rules::publish_counts(Some(counts), DEFAULT_FLOOR),
    }))
}

/// The routes.
pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/concern-routes", get(list))
        .add("/concern-routes", post(create))
        .add(
            "/concern-routes/{pid}/quarterly-counts/{quarter}",
            put(set_quarterly_counts),
        )
}
