//! Prometheus metrics endpoint.
//!
//! Exposes the process-wide registry from [`crate::metrics`] at
//! `GET /metrics.prom` (mounted at the **root**, not under `/api`) in
//! Prometheus text-exposition format. The route is **not** public: under
//! blanket auth enforcement (the default) a scraper presents a bearer token
//! whose attributes the ABAC policy allows to read (the reference policy
//! allows `svc`). Configure your scraper with `metrics_path: /metrics.prom`
//! and `authorization` credentials.

use std::collections::BTreeMap;

use axa::prelude::*;
use axum::http::{HeaderValue, StatusCode, header::CONTENT_TYPE};
use axum::response::{IntoResponse, Response};

use crate::metrics::{self, Live, Metrics};

/// Count the workforce and idempotency cleanup lag for the gauges, or `None` when the database does not answer:
/// a scrape then still carries the counters.
async fn count_live(ctx: &AppContext) -> Option<Live> {
    let counts = sqlx::query!(
        r#"SELECT (SELECT count(*) FROM workers WHERE deleted_at IS NULL AND status = 'active') AS "workers_active!",
                  (SELECT count(*) FROM requisitions
                    WHERE deleted_at IS NULL AND status IN ('open', 'interviewing', 'evaluating', 'offer', 'accepted')) AS "requisitions_open!",
                  (SELECT count(*) FROM leave_requests WHERE deleted_at IS NULL AND status = 'requested') AS "leave_pending!""#,
    )
    .fetch_one(crate::db::pool(ctx))
    .await;
    let lag = crate::idempotency::cleanup_lag_seconds(ctx).await;
    match (counts, lag) {
        (Ok(c), Ok(lag_seconds)) => Some(Live {
            workers_active: c.workers_active,
            requisitions_open: c.requisitions_open,
            leave_pending: c.leave_pending,
            idempotency_cleanup_lag_seconds: lag_seconds,
        }),
        (Err(error), _) => {
            tracing::warn!(%error, "the workforce gauges could not be counted and are left out of this scrape");
            None
        }
        (_, Err(error)) => {
            tracing::warn!(%error, "the idempotency cleanup lag could not be read and the live gauges are left out of this scrape");
            None
        }
    }
}

/// Render the process-wide registry in Prometheus text-exposition format.
///
/// Responds `200` with `Content-Type: text/plain; version=0.0.4` (see
/// [`metrics::CONTENT_TYPE`]) and the gathered metric families as the body. The workforce gauges are counted at each scrape, and when each
/// scheduled job last succeeded is read then too.
#[debug_handler]
async fn metrics_prom(State(ctx): State<AppContext>) -> Response {
    let jobs = crate::scheduler::last_successes(crate::db::pool(&ctx))
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "the scheduled jobs' last runs could not be read and are left out of this scrape");
            BTreeMap::new()
        });
    let body = Metrics::global().render(count_live(&ctx).await, &jobs);
    (
        StatusCode::OK,
        [(
            CONTENT_TYPE,
            HeaderValue::from_static(metrics::CONTENT_TYPE),
        )],
        body,
    )
        .into_response()
}

/// The `GET /metrics.prom` route, mounted at the root (no `/api` prefix) to
/// mirror the conventional Prometheus scrape path.
pub fn routes() -> Routes {
    Routes::new().add("/metrics.prom", get(metrics_prom))
}
