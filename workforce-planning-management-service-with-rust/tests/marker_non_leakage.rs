//! Planted-marker non-leakage verification (`WPM-T511`, `WPM-R122`, `WPM-D106`).
//!
//! Sends a distinctive synthetic marker (`WPM-PLANTED-MARKER-9F3A7C2E`) through request queries,
//! headers, invalid path segments, idempotency failures, worker/expense/leave records and failure
//! paths, outbound webhook success and error paths, and worker erasure, then asserts the marker
//! appears in neither error responses, captured tracing logs, outbound webhook payloads, webhook
//! delivery logs, sensitive audit snapshots, nor Prometheus metrics. Every database assertion is
//! scoped to this run's own keys with an exact row count.
//!
//! Its own test binary because it installs the process-wide `tracing` subscriber.
//! `#[ignore]`d: boots the app (needs PostgreSQL via `DATABASE_URL`).
//! Run with `cargo test --test marker_non_leakage -- --ignored`.

use std::io;
use std::sync::{Arc, Mutex};

use axa_test::prelude::*;
use axum::{Router, extract::State, http::StatusCode, routing::post};
use jiff::Timestamp;
use serde_json::{Value, json};
use serial_test::serial;
use tracing_subscriber::fmt::MakeWriter;
use uuid::Uuid;
use workforce_planning_management::app::App;
use workforce_planning_management::tasks::webhook_deliver;

const MARKER: &str = "WPM-PLANTED-MARKER-9F3A7C2E";
const WEBHOOK_SECRET: &str = "whsec-WPM-PLANTED-MARKER-9F3A7C2E";

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Captured {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().expect("log buffer").clone()).expect("utf8 logs")
    }
}

impl io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().expect("log buffer").extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Captured {
    type Writer = Self;
    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

#[derive(Default)]
struct WebhookReceiver {
    bodies: Mutex<Vec<String>>,
    status: Mutex<u16>,
}

async fn receive_hook(
    State(state): State<Arc<WebhookReceiver>>,
    body: String,
) -> (StatusCode, String) {
    state.bodies.lock().expect("bodies").push(body);
    let code = *state.status.lock().expect("status");
    let status = StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    // Remote endpoint echoes the marker back in its error body to verify WPM never logs or persists it.
    (status, format!("remote error echoing {MARKER}"))
}

async fn start_receiver(state: Arc<WebhookReceiver>) -> String {
    let app = Router::new()
        .route("/hook", post(receive_hook))
        .with_state(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind receiver");
    let url = format!("http://{}/hook", listener.local_addr().expect("addr"));
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    url
}

#[tokio::test(flavor = "multi_thread")]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test marker_non_leakage -- --ignored`"]
#[allow(clippy::too_many_lines)]
async fn a_planted_marker_never_leaks_to_logs_errors_audits_metrics_or_webhooks() {
    // SAFETY: single-threaded process setup before app boot.
    unsafe {
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH", "0");
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_RATE_LIMIT_PER_MINUTE", "0");
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_RATE_LIMIT_SENSITIVE_PER_MINUTE",
            "0",
        );
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_MARKER_TEST",
            WEBHOOK_SECRET,
        );
    }

    let captured = Captured::default();
    tracing::subscriber::set_global_default(
        tracing_subscriber::fmt()
            .with_writer(captured.clone())
            .with_ansi(false)
            .with_max_level(tracing::Level::DEBUG)
            .finish(),
    )
    .expect("install global tracing subscriber");

    request::<App, _, _>(|request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let org = format!("organization:{}", Uuid::new_v4());
        let person = format!("person:{}", Uuid::new_v4());

        // 1. Request logging, query string, invalid path segment, auth header, request-id failure path.
        let dir = request
            .get(&format!("/api/directory?q={MARKER}&department={MARKER}"))
            .add_header("authorization", &format!("Bearer {MARKER}"))
            .add_header("x-request-id", &format!("bad {MARKER}"))
            .add_header("user-agent", &format!("Agent/{MARKER}"))
            .await;
        assert_eq!(dir.status_code(), 200);
        assert!(
            !dir.text().contains(MARKER),
            "directory response leaked marker"
        );

        let bad_pid = request.get(&format!("/api/workers/{MARKER}")).await;
        assert!(
            bad_pid.status_code().is_client_error(),
            "expected 4xx on invalid worker pid, got {}",
            bad_pid.status_code()
        );
        assert!(
            !bad_pid.text().contains(MARKER),
            "invalid pid error leaked marker: {}",
            bad_pid.text()
        );

        // 2. Idempotency failure paths: invalid key containing marker, then key clash with body containing marker.
        let bad_key = request
            .post("/api/announcements")
            .add_header("idempotency-key", &format!("bad key {MARKER}"))
            .json(&json!({ "organization_ref": org, "title": "Clean", "body": "Clean" }))
            .await;
        assert_eq!(bad_key.status_code(), 422);
        assert!(
            !bad_key.text().contains(MARKER),
            "invalid idempotency key error leaked marker: {}",
            bad_key.text()
        );

        let clash_key = format!("t511-clash-{}", Uuid::new_v4().simple());
        let first = request
            .post("/api/announcements")
            .add_header("idempotency-key", &clash_key)
            .json(&json!({ "organization_ref": org, "title": "First", "body": "First" }))
            .await;
        assert_eq!(first.status_code(), 200);
        let clash = request
            .post("/api/announcements")
            .add_header("idempotency-key", &clash_key)
            .json(&json!({ "organization_ref": org, "title": MARKER, "body": MARKER }))
            .await;
        assert_eq!(clash.status_code(), 422);
        assert!(
            !clash.text().contains(MARKER),
            "idempotency clash error leaked marker: {}",
            clash.text()
        );
        let idem_rows: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM idempotency_keys WHERE idem_key = $1",
        )
        .bind(&clash_key)
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(idem_rows, 1, "scoped idempotency row count");

        // 3. Outbound webhook subscription: marker in worker display_name and echoed in remote 400/500 responses.
        let receiver: Arc<WebhookReceiver> = Arc::default();
        *receiver.status.lock().expect("status") = 500;
        let hook_url = start_receiver(receiver.clone()).await;

        let sub_res = request
            .post("/api/webhook-subscriptions")
            .json(&json!({
                "name": "T511 Marker Probe",
                "url": hook_url,
                "kinds": ["worker_hired", "worker_terminated"],
                "secret_ref": "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_MARKER_TEST",
            }))
            .await;
        assert_eq!(sub_res.status_code(), 200, "{}", sub_res.text());
        let sub: Value = sub_res.json();
        let sub_pid = Uuid::parse_str(sub["pid"].as_str().expect("sub pid")).expect("uuid");

        let created: Value = request
            .post("/api/workers")
            .json(&json!({
                "person_ref": person,
                "organization_ref": org,
                "worker_number": format!("M-{}", &Uuid::new_v4().simple().to_string()[..8]),
                "display_name": MARKER,
                "employment_type": "permanent",
                "department": "engineering",
                "job_title": "Engineer",
                "hired_on": "2024-01-05",
            }))
            .await
            .json();
        let worker_pid_str = created["pid"].as_str().expect("worker pid").to_string();
        let worker_pid = Uuid::parse_str(&worker_pid_str).expect("uuid");

        // Invalid worker status move (422) does not leak marker.
        let bad_status = request
            .post(&format!("/api/workers/{worker_pid_str}/status"))
            .json(&json!({ "to": MARKER }))
            .await;
        assert_eq!(bad_status.status_code(), 422);
        // Validation says what the allowed moves are and does not repeat what was sent.
        assert!(
            !bad_status.text().contains(MARKER),
            "the refusal repeats its input: {}",
            bad_status.text()
        );
        // Deliver the queued worker_hired webhook while remote returns 500 echoing MARKER.
        let now = Timestamp::now();
        let summary_500 = webhook_deliver::run(&ctx, now).await.expect("deliver 500");
        assert!(summary_500.retrying >= 1 || summary_500.given_up >= 1);

        // Also test permanent rejection (400 echoing MARKER) on a second queued event.
        *receiver.status.lock().expect("status") = 400;
        request
            .post(&format!("/api/workers/{worker_pid_str}/status"))
            .json(&json!({ "to": "active" }))
            .await
            .assert_status_ok();
        // Leave failure path (0 annual balance): error response must not leak marker from reason.
        let leave_bad = request
            .post(&format!("/api/workers/{worker_pid_str}/leave-requests"))
            .json(&json!({
                "kind": "annual",
                "start_on": "2026-07-06",
                "end_on": "2026-07-07",
                "days": 2,
                "reason": MARKER,
            }))
            .await;
        assert_eq!(leave_bad.status_code(), 422);
        assert!(
            !leave_bad.text().contains(MARKER),
            "leave balance error leaked marker: {}",
            leave_bad.text()
        );

        let leave_res = request
            .post(&format!("/api/workers/{worker_pid_str}/leave-requests"))
            .json(&json!({
                "kind": "unpaid",
                "start_on": "2026-07-06",
                "end_on": "2026-07-07",
                "days": 2,
                "reason": MARKER,
            }))
            .await;
        assert_eq!(leave_res.status_code(), 200, "{}", leave_res.text());
        let leave: Value = leave_res.json();
        let leave_pid = Uuid::parse_str(leave["pid"].as_str().expect("leave pid")).expect("uuid");
        request
            .post(&format!("/api/workers/{worker_pid_str}/status"))
            .json(&json!({ "to": "offboarding" }))
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/workers/{worker_pid_str}/status"))
            .json(&json!({ "to": "terminated" }))
            .await
            .assert_status_ok();
        let _ = webhook_deliver::run(&ctx, now + jiff::SignedDuration::from_hours(1))
            .await
            .expect("deliver 400");

        let sent_bodies = receiver.bodies.lock().expect("bodies").clone();
        assert!(!sent_bodies.is_empty(), "webhook receiver got deliveries");
        for body in &sent_bodies {
            assert!(
                !body.contains(MARKER),
                "outbound webhook payload leaked worker display_name marker: {body}"
            );
        }

        let delivery_rows: Vec<(Option<String>, String)> = sqlx::query_as(
            "SELECT last_error, status FROM webhook_deliveries WHERE subscription_pid = $1",
        )
        .bind(sub_pid)
        .fetch_all(pool)
        .await
        .unwrap();
        assert_eq!(
            delivery_rows.len(),
            2,
            "scoped webhook_deliveries row count for subscription"
        );
        for (last_error, _) in &delivery_rows {
            if let Some(err) = last_error {
                assert!(
                    !err.contains(MARKER),
                    "webhook_deliveries.last_error leaked remote marker: {err}"
                );
            }
        }

        let deliveries_api = request
            .get(&format!("/api/webhook-subscriptions/{sub_pid}/deliveries"))
            .await;
        assert_eq!(deliveries_api.status_code(), 200);
        assert!(
            !deliveries_api.text().contains(MARKER),
            "deliveries API leaked marker"
        );

        // 4. Expense claim with marker in title, item description, and receipt_ref: audit rows never contain marker.
        let claim: Value = request
            .post(&format!("/api/workers/{worker_pid_str}/expense-claims"))
            .json(&json!({ "title": MARKER, "currency": "GBP" }))
            .await
            .json();
        let claim_pid_str = claim["pid"].as_str().expect("claim pid").to_string();
        let claim_pid = Uuid::parse_str(&claim_pid_str).expect("uuid");
        let item_ok = request
            .post(&format!("/api/expense-claims/{claim_pid_str}/items"))
            .json(&json!({
                "incurred_on": "2026-06-01",
                "category": "travel",
                "amount_minor": 1250,
                "description": MARKER,
                "receipt_ref": MARKER,
            }))
            .await;
        assert_eq!(item_ok.status_code(), 200, "{}", item_ok.text());
        let item_bad = request
            .post(&format!("/api/expense-claims/{claim_pid_str}/items"))
            .json(&json!({
                "incurred_on": "2026-06-01",
                "category": "invalid_cat",
                "amount_minor": -5,
                "description": MARKER,
                "receipt_ref": MARKER,
            }))
            .await;
        assert_eq!(item_bad.status_code(), 422);
        assert!(
            !item_bad.text().contains(MARKER),
            "invalid expense item error leaked marker: {}",
            item_bad.text()
        );

        let expense_audits: Vec<(String, Option<String>)> = sqlx::query_as(
            "SELECT action, snapshot::text FROM audit_logs WHERE entity = 'expense_claim' AND entity_pid = $1",
        )
        .bind(claim_pid)
        .fetch_all(pool)
        .await
        .unwrap();
        assert_eq!(
            expense_audits.len(),
            2,
            "scoped expense_claim audit count (created + item_added)"
        );
        for (action, snapshot) in &expense_audits {
            assert!(!action.contains(MARKER), "audit action leaked marker");
            if let Some(snap) = snapshot {
                assert!(
                    !snap.contains(MARKER),
                    "expense_claim audit snapshot leaked marker: {snap}"
                );
            }
        }

        // 5. Erasure scrubs worker display_name and leave reason (scoped by pid, exact row counts).
        let erased = request
            .post(&format!("/api/workers/{worker_pid_str}/erase"))
            .await;
        assert_eq!(erased.status_code(), 200, "{}", erased.text());
        assert!(
            !erased.text().contains(MARKER),
            "erasure response leaked marker: {}",
            erased.text()
        );

        let (worker_rows, marker_in_worker): (i64, i64) = sqlx::query_as(
            "SELECT COUNT(*), COUNT(*) FILTER (WHERE display_name LIKE '%' || $2 || '%')
               FROM workers WHERE pid = $1",
        )
        .bind(worker_pid)
        .bind(MARKER)
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(worker_rows, 1, "scoped erased worker row count");
        assert_eq!(marker_in_worker, 0, "worker display_name scrubbed on erasure");

        let (leave_rows, marker_in_leave): (i64, i64) = sqlx::query_as(
            "SELECT COUNT(*), COUNT(*) FILTER (WHERE COALESCE(reason, '') LIKE '%' || $2 || '%')
               FROM leave_requests WHERE pid = $1",
        )
        .bind(leave_pid)
        .bind(MARKER)
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(leave_rows, 1, "scoped leave_requests row count");
        assert_eq!(marker_in_leave, 0, "leave reason scrubbed on erasure");

        // 6. Prometheus metrics never carry the marker.
        let prom = request.get("/metrics.prom").await;
        assert_eq!(prom.status_code(), 200);
        assert!(
            !prom.text().contains(MARKER),
            "metrics.prom leaked marker"
        );

        // 7. Captured tracing log never carries the marker or webhook secret anywhere.
        let log = captured.text();
        assert!(
            log.contains("request finished"),
            "subscriber captured request logs"
        );
        assert!(
            !log.contains(MARKER),
            "captured tracing logs leaked planted marker:\n{log}"
        );
        assert!(
            !log.contains(WEBHOOK_SECRET),
            "captured tracing logs leaked webhook secret:\n{log}"
        );

        // Clean up run-scoped idempotency row.
        sqlx::query("DELETE FROM idempotency_keys WHERE idem_key = $1")
            .bind(&clash_key)
            .execute(pool)
            .await
            .unwrap();
    })
    .await;
}
