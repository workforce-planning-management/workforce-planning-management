//! Outbound webhooks (WPM-R151, WPM-D106): a subscription is told about an event with a signed reference, a retry is backed
//! off, the log holds no body, and nothing is queued for a change that did not happen.

use jiff::Timestamp;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use serde_json::{Value, json};
use serial_test::serial;
use workforce_planning_management::rules::webhook::{
    ENDED_DATA_KEYS, HIRED_DATA_KEYS, PAYLOAD_FIELDS, PAYLOAD_FIELDS_WITH_DATA, payload_fields,
    verify,
};
use workforce_planning_management::tasks::webhook_deliver::{Summary, run};

use super::{a_person, an_org};
use sqlx::Row;

#[derive(Default)]
struct Stub {
    received: Mutex<Vec<(HeaderMap, String)>>,
    answer: Mutex<u16>,
}

async fn hook(State(s): State<Arc<Stub>>, headers: HeaderMap, body: String) -> StatusCode {
    s.received.lock().unwrap().push((headers, body));
    StatusCode::from_u16(*s.answer.lock().unwrap()).unwrap()
}

async fn serve(stub: Arc<Stub>) -> String {
    let app = Router::new().route("/hook", post(hook)).with_state(stub);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/hook", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

async fn worker(request: &axa_test::TestServer, number: &str) -> String {
    let created: Value = request
        .post("/api/workers")
        .json(&json!({
            "person_ref": a_person(), "organization_ref": an_org(), "worker_number": number,
            "display_name": "Secret Name Person", "employment_type": "permanent",
            "department": "engineering", "job_title": "Engineer", "hired_on": "2020-01-05",
        }))
        .await
        .json();
    created["pid"].as_str().unwrap().to_string()
}

async fn status(request: &axa_test::TestServer, pid: &str, to: &str) {
    request
        .post(&format!("/api/workers/{pid}/status"))
        .json(&json!({ "to": to }))
        .await
        .assert_status_ok();
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
#[allow(clippy::too_many_lines)] // one scenario read top to bottom
async fn a_subscriber_is_told_with_a_signed_reference_and_the_log_holds_no_body() {
    unsafe {
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_TEST",
            "whsec-test-1",
        )
    };
    crate::requests::request_open(|request, ctx| async move {
        let stub: Arc<Stub> = Arc::default();
        *stub.answer.lock().unwrap() = 200;
        let url = serve(stub.clone()).await;

        // Faults are refused with the reason.
        let sub = |extra: Value| {
            let mut b = json!({ "name": "Payroll", "url": url, "kinds": ["worker_terminated"], "secret_ref": "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_TEST" });
            b.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            b
        };
        for bad in [
            json!({ "url": "http://hooks.example/x" }),
            json!({ "url": "https://169.254.169.254/latest" }),
            json!({ "url": "https://hooks.example/x?token=abc" }),
            json!({ "secret_ref": "DATABASE_URL" }),
            json!({ "kinds": ["updated"] }),
            json!({ "kinds": [] }),
        ] {
            assert_eq!(request.post("/api/webhook-subscriptions").json(&sub(bad.clone())).await.status_code(), 422, "{bad}");
        }
        let made: Value = request.post("/api/webhook-subscriptions").json(&sub(json!({}))).await.json();
        let pid = made["pid"].as_str().unwrap().to_string();
        let off: Value = request.post("/api/webhook-subscriptions").json(&sub(json!({ "name": "Off", "active": false, "kinds": ["worker_activated", "worker_terminated"] }))).await.json();
        assert!(off["pid"].is_string());

        // The secret is never returned; whether it is set is.
        let listed: Value = request.get("/api/webhook-subscriptions").await.json();
        let text = listed.to_string();
        assert!(!text.contains("whsec-test-1"), "{text}");
        assert_eq!(listed["subscriptions"][1]["name"], "Payroll");
        assert_eq!(listed["subscriptions"][1]["secret_set"], true);
        assert_eq!(listed["subscriptions"][1]["secret_ref"], "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_TEST");

        // An activation is not what this subscription asked for; a termination is.
        let w = worker(&request, "WH-SECRET-NUMBER").await;
        status(&request, &w, "active").await;
        let queued = sqlx::query("SELECT count(*) AS n FROM webhook_deliveries").fetch_optional(workforce_planning_management::db::pool(&ctx)).await.unwrap().unwrap();
        assert_eq!(queued.try_get::<i64, _>("n").unwrap(), 0, "nothing asked for, and the inactive one gets nothing");
        status(&request, &w, "offboarding").await;
        status(&request, &w, "terminated").await;
        let log: Value = request.get(&format!("/api/webhook-subscriptions/{pid}/deliveries")).await.json();
        assert_eq!(log.as_array().unwrap().len(), 1);
        assert_eq!(log[0]["status"], "pending");
        assert_eq!(log[0]["subject"], format!("worker:{w}"));

        // Send it: signed, with a reference and a kind only.
        // The database clock and this one may differ by a moment; start the clock a minute on so the delivery is due.
        let now = Timestamp::now() + jiff::SignedDuration::from_secs(60);
        assert_eq!(run(&ctx, now).await.unwrap(), Summary { delivered: 1, ..Summary::default() });
        {
            let received = stub.received.lock().unwrap();
            let (headers, body) = &received[0];
            let sent: Value = serde_json::from_str(body).unwrap();
            let mut keys: Vec<&str> = sent.as_object().unwrap().keys().map(String::as_str).collect();
            keys.sort_unstable();
            assert_eq!(keys, PAYLOAD_FIELDS_WITH_DATA, "an ending carries data (proposed WPM-D145)");
            assert_eq!(keys, payload_fields("worker_terminated"));
            let mut data_keys: Vec<&str> = sent["data"].as_object().unwrap().keys().map(String::as_str).collect();
            data_keys.sort_unstable();
            assert_eq!(data_keys, ENDED_DATA_KEYS, "exactly the handoff and the status change");
            assert_eq!((sent["data"]["from"].as_str(), sent["data"]["to"].as_str()), (Some("offboarding"), Some("terminated")));
            assert!(sent["data"]["person_ref"].as_str().unwrap().starts_with("person:"));
            assert!(sent["data"]["organization_ref"].as_str().unwrap().starts_with("organization:"));
            assert_eq!(sent["kind"], "worker_terminated");
            assert_eq!(sent["subject"], format!("worker:{w}"));
            assert!(!body.contains("WH-SECRET-NUMBER") && !body.contains("Secret Name"), "no name or number leaves: {body}");
            assert_eq!(headers["x-wpm-event"], "worker_terminated");
            let signature = headers["x-wpm-signature"].to_str().unwrap();
            assert!(verify(b"whsec-test-1", signature, body.as_bytes(), now.as_second(), 300), "{signature}");
            assert!(!verify(b"other", signature, body.as_bytes(), now.as_second(), 300));
        }
        let after: Value = request.get(&format!("/api/webhook-subscriptions/{pid}/deliveries")).await.json();
        assert_eq!(after[0]["status"], "delivered");
        assert_eq!(after[0]["attempts"], 1);
        // The log has these columns and no body.
        let mut columns: Vec<&str> = after[0].as_object().unwrap().keys().map(String::as_str).collect();
        columns.sort_unstable();
        assert_eq!(columns, ["attempts", "created_at", "delivered_at", "event_id", "kind", "last_error", "last_status", "next_attempt_at", "occurred_at", "pid", "replay_id", "status", "subject", "subscription_pid", "updated_at"]);
        assert_eq!(run(&ctx, now).await.unwrap(), Summary::default(), "delivered once, not again");

        // A subscriber that is down is retried after a back-off, then succeeds.
        let w2 = worker(&request, "WH-2").await;
        status(&request, &w2, "active").await;
        status(&request, &w2, "offboarding").await;
        *stub.answer.lock().unwrap() = 503;
        status(&request, &w2, "terminated").await;
        // The database clock and this one may differ by a moment; start the clock a minute on so the delivery is due.
        let t0 = Timestamp::now() + jiff::SignedDuration::from_secs(60);
        assert_eq!(run(&ctx, t0).await.unwrap(), Summary { retrying: 1, ..Summary::default() });
        assert_eq!(run(&ctx, t0 + jiff::SignedDuration::from_secs(30)).await.unwrap(), Summary::default(), "inside the back-off nothing is sent");
        let row: Value = request.get(&format!("/api/webhook-subscriptions/{pid}/deliveries")).await.json();
        assert_eq!(row[0]["last_error"], "HTTP 503");
        assert_eq!(row[0]["last_status"], 503);
        *stub.answer.lock().unwrap() = 200;
        assert_eq!(run(&ctx, t0 + jiff::SignedDuration::from_secs(90)).await.unwrap(), Summary { delivered: 1, ..Summary::default() });

        // A subscriber that refuses is rejected and not asked again (WPM-D197).
        let w3 = worker(&request, "WH-3").await;
        status(&request, &w3, "active").await;
        status(&request, &w3, "offboarding").await;
        *stub.answer.lock().unwrap() = 400;
        status(&request, &w3, "terminated").await;
        assert_eq!(run(&ctx, Timestamp::now() + jiff::SignedDuration::from_secs(60)).await.unwrap(), Summary { rejected: 1, ..Summary::default() });
        let counts: Value = request.get("/api/webhook-subscriptions").await.json();
        let payroll = counts["subscriptions"].as_array().unwrap().iter().find(|s| s["name"] == "Payroll").unwrap();
        assert_eq!(payroll["deliveries"], json!({ "pending": 0, "delivered": 2, "rejected": 1, "given_up": 0 }));

        // No audit, no subscription (WPM-D107).
        crate::requests::ddl(&ctx, "CREATE FUNCTION refuse_audit() RETURNS trigger AS $$ BEGIN RAISE EXCEPTION 'audit refused'; END $$ LANGUAGE plpgsql;
             CREATE TRIGGER refuse_audit BEFORE INSERT ON audit_logs FOR EACH ROW EXECUTE FUNCTION refuse_audit()").await;
        let refused = request.post("/api/webhook-subscriptions").json(&sub(json!({ "name": "Never" }))).await;
        assert!(refused.status_code().is_server_error());
        crate::requests::ddl(&ctx, "DROP TRIGGER refuse_audit ON audit_logs; DROP FUNCTION refuse_audit()").await;
        let names: Value = request.get("/api/webhook-subscriptions").await.json();
        assert!(!names.to_string().contains("Never"), "nothing was kept");

        // A change that rolls back queues nothing: the delivery is written on the change's own transaction.
        let queued = sqlx::query("SELECT count(*) AS n FROM webhook_deliveries").fetch_optional(workforce_planning_management::db::pool(&ctx)).await.unwrap().unwrap();
        let before = queued.try_get::<i64, _>("n").unwrap();
        {
            let mut txn = workforce_planning_management::db::pool(&ctx).begin().await.unwrap();
            workforce_planning_management::streaming::emit_in(&mut txn, "worker", "worker_terminated", &uuid::Uuid::new_v4().to_string(), "x", None, None).await.unwrap();
            txn.rollback().await.unwrap();
        }
        let queued = sqlx::query("SELECT count(*) AS n FROM webhook_deliveries").fetch_optional(workforce_planning_management::db::pool(&ctx)).await.unwrap().unwrap();
        assert_eq!(queued.try_get::<i64, _>("n").unwrap(), before);

        // A subscription can be renamed and switched off, and then it is told nothing.
        let renamed = request
            .put(&format!("/api/webhook-subscriptions/{pid}"))
            .json(&sub(json!({ "name": "Payroll feed", "active": false })))
            .await;
        assert_eq!(renamed.status_code(), 200, "{}", renamed.text());
        let after_rename: Value = request.get("/api/webhook-subscriptions").await.json();
        assert!(after_rename["subscriptions"].as_array().unwrap().iter().any(|s| s["name"] == "Payroll feed" && s["active"] == false));
        assert_eq!(
            request.put("/api/webhook-subscriptions/11111111-2222-4333-8444-555555555555").json(&sub(json!({}))).await.status_code(),
            404
        );

        // A hire carries the handoff (who, where, from when) and nothing else; an activation carries no data at all.
        let hires: Value = request
            .post("/api/webhook-subscriptions")
            .json(&json!({ "name": "Hires", "url": url, "kinds": ["worker_hired", "worker_activated"], "secret_ref": "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_TEST" }))
            .await
            .json();
        let person = a_person();
        let org = an_org();
        let created: Value = request
            .post("/api/workers")
            .json(&json!({
                "person_ref": person, "organization_ref": org, "worker_number": "WH-HIRE-SECRET",
                "display_name": "Secret Hire Person", "employment_type": "permanent",
                "department": "engineering", "job_title": "Engineer", "hired_on": "2026-02-02",
            }))
            .await
            .json();
        let w4 = created["pid"].as_str().unwrap().to_string();
        status(&request, &w4, "active").await;
        *stub.answer.lock().unwrap() = 200;
        let seen = stub.received.lock().unwrap().len();
        assert_eq!(run(&ctx, Timestamp::now() + jiff::SignedDuration::from_secs(60)).await.unwrap(), Summary { delivered: 2, ..Summary::default() });
        {
            let received = stub.received.lock().unwrap();
            let bodies: Vec<Value> = received[seen..].iter().map(|(_, b)| serde_json::from_str(b).unwrap()).collect();
            let hired = bodies.iter().find(|b| b["kind"] == "worker_hired").expect("the hire was sent");
            let mut keys: Vec<&str> = hired.as_object().unwrap().keys().map(String::as_str).collect();
            keys.sort_unstable();
            assert_eq!(keys, PAYLOAD_FIELDS_WITH_DATA);
            let mut data_keys: Vec<&str> = hired["data"].as_object().unwrap().keys().map(String::as_str).collect();
            data_keys.sort_unstable();
            assert_eq!(data_keys, HIRED_DATA_KEYS);
            assert_eq!(hired["data"], json!({ "person_ref": person, "organization_ref": org, "effective_on": "2026-02-02" }));
            assert_eq!(hired["subject"], format!("worker:{w4}"));
            let activated = bodies.iter().find(|b| b["kind"] == "worker_activated").expect("the activation was sent");
            let mut keys: Vec<&str> = activated.as_object().unwrap().keys().map(String::as_str).collect();
            keys.sort_unstable();
            assert_eq!(keys, PAYLOAD_FIELDS, "an activation has no data, though its event carries from and to");
            let text = format!("{hired}{activated}");
            assert!(!text.contains("WH-HIRE-SECRET") && !text.contains("Secret Hire") && !text.contains("engineering"), "{text}");
        }
        // The log still shows no body: the kept data is not listed.
        let hires_pid = hires["pid"].as_str().unwrap();
        let log: Value = request.get(&format!("/api/webhook-subscriptions/{hires_pid}/deliveries")).await.json();
        assert!(log.as_array().unwrap().iter().all(|row| row.get("data").is_none() && !row.to_string().contains("person:")), "{log}");
        // The schema refuses data on a kind that carries none.
        let refused = sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "INSERT INTO webhook_deliveries (pid, subscription_pid, event_id, kind, subject, data, occurred_at, next_attempt_at)
             VALUES (gen_random_uuid(), '{hires_pid}', gen_random_uuid(), 'leave_approved', 'leave_request:x', '{{}}'::jsonb, now(), now())"
        ))).execute(workforce_planning_management::db::pool(&ctx)).await;
        assert!(refused.is_err(), "data on leave_approved is refused by the schema");

        // Removing the subscription removes its log.
        request.delete(&format!("/api/webhook-subscriptions/{pid}")).await.assert_status_ok();
        let gone = sqlx::query(sqlx::AssertSqlSafe(format!("SELECT count(*) AS n FROM webhook_deliveries WHERE subscription_pid = '{pid}'"))).fetch_optional(workforce_planning_management::db::pool(&ctx)).await.unwrap().unwrap();
        assert_eq!(gone.try_get::<i64, _>("n").unwrap(), 0);
    })
    .await;
    unsafe { std::env::remove_var("WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_TEST") };
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A delivery to a subscription whose secret is not set, to an address nothing answers, and to a subscription switched off
// after the event: each records why it did not go, and the one switched off is given up at once.
async fn a_delivery_that_cannot_go_records_why() {
    unsafe {
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_TEST",
            "whsec-test-1",
        );
        std::env::remove_var("WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_UNSET");
    };
    crate::requests::request_open(|request, ctx| async move {
        let subscribe = |name: &str, url: &str, secret_ref: &str| {
            let (request, body) = (&request, json!({ "name": name, "url": url, "kinds": ["worker_terminated"], "secret_ref": secret_ref }));
            async move {
                let made = request.post("/api/webhook-subscriptions").json(&body).await;
                assert_eq!(made.status_code(), 200, "{}", made.text());
                made.json::<Value>()["pid"].as_str().unwrap().to_string()
            }
        };
        let tag = uuid::Uuid::new_v4().simple().to_string();
        let no_secret = subscribe(&format!("No secret {tag}"), "http://127.0.0.1:1/hook", "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_UNSET").await;
        let nobody = subscribe(&format!("Nobody {tag}"), "http://127.0.0.1:1/hook", "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_TEST").await;
        let switched = subscribe(&format!("Switched off {tag}"), "http://127.0.0.1:1/hook", "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_TEST").await;

        let w = worker(&request, &format!("WF-{tag}")).await;
        for to in ["active", "offboarding", "terminated"] {
            status(&request, &w, to).await;
        }
        request
            .put(&format!("/api/webhook-subscriptions/{switched}"))
            .json(&json!({ "name": format!("Switched off {tag}"), "url": "http://127.0.0.1:1/hook", "kinds": ["worker_terminated"],
                           "secret_ref": "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_TEST", "active": false }))
            .await
            .assert_status_ok();
        run(&ctx, Timestamp::now() + jiff::SignedDuration::from_secs(60)).await.unwrap();

        let last = |pid: String| {
            let request = &request;
            async move {
                let log: Value = request.get(&format!("/api/webhook-subscriptions/{pid}/deliveries")).await.json();
                (log[0]["status"].as_str().unwrap().to_string(), log[0]["last_error"].as_str().map(str::to_string))
            }
        };
        assert_eq!(last(no_secret).await.1.as_deref(), Some("secret not set"));
        assert_eq!(last(nobody).await.1.as_deref(), Some("request failed"));
        assert_eq!(last(switched).await, ("rejected".to_string(), Some("subscription off".to_string())), "rejected at once");
        unsafe { std::env::remove_var("WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_TEST") };
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-T788: a subscriber that is down is tried once and its other deliveries wait, uncounted; another subscriber gets all of its own.
// A host name that resolves to an internal address is refused when the delivery is sent.
async fn a_subscriber_that_is_down_holds_up_no_other_and_recovers() {
    const SECRET: &str = "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_TEST";
    unsafe { std::env::set_var(SECRET, "whsec-test-1") };
    crate::requests::request_open(|request, ctx| async move {
        let (down, up): (Arc<Stub>, Arc<Stub>) = (Arc::default(), Arc::default());
        *down.answer.lock().unwrap() = 503;
        *up.answer.lock().unwrap() = 200;
        let mut pids = Vec::new();
        for (name, url) in [
            ("Down", serve(down.clone()).await),
            ("Up", serve(up.clone()).await),
            ("Inside", "https://localhost./hook".to_string()),
        ] {
            let made = request
                .post("/api/webhook-subscriptions")
                .json(&json!({ "name": name, "url": url, "kinds": ["worker_activated"], "secret_ref": SECRET }))
                .await;
            assert_eq!(made.status_code(), 200, "{}", made.text());
            pids.push(made.json::<Value>()["pid"].as_str().unwrap().to_string());
        }
        for n in 0..3 {
            let w = worker(&request, &format!("WD-{n}")).await;
            status(&request, &w, "active").await;
        }
        let now = Timestamp::now() + jiff::SignedDuration::from_secs(60);
        assert_eq!(
            run(&ctx, now).await.unwrap(),
            Summary { delivered: 3, retrying: 2, waiting: 4, ..Summary::default() }
        );
        assert_eq!(down.received.lock().unwrap().len(), 1);
        let log = |pid: String| {
            let request = &request;
            async move {
                request
                    .get(&format!("/api/webhook-subscriptions/{pid}/deliveries"))
                    .await
                    .json::<Vec<Value>>()
            }
        };
        let attempts: Vec<i64> = log(pids[0].clone()).await.iter().map(|d| d["attempts"].as_i64().unwrap()).collect();
        assert_eq!(attempts, [0, 0, 1], "newest first: the two that waited have not been tried");
        let inside = log(pids[2].clone()).await;
        assert_eq!(inside[2]["last_error"], "endpoint resolved to an internal address");

        // The rest are due at once, not after a lease; when the subscriber is back it gets every one.
        *down.answer.lock().unwrap() = 200;
        let next = run(&ctx, now + jiff::SignedDuration::from_secs(5)).await.unwrap();
        assert_eq!((next.delivered, next.retrying, next.waiting), (2, 1, 1));
        let last = run(&ctx, now + jiff::SignedDuration::from_secs(90)).await.unwrap();
        assert_eq!(last.delivered, 1);
        assert!(log(pids[0].clone()).await.iter().all(|d| d["status"] == "delivered"));
    })
    .await;
    unsafe { std::env::remove_var(SECRET) };
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-D270: the log keeps a delivered delivery for 30 calendar days and a given-up one for 90, and one still waiting for good.
async fn the_log_is_kept_for_its_period_and_no_longer() {
    use workforce_planning_management::tasks::webhook_log_purge::purge;
    crate::requests::request_open(|_request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let subscription = uuid::Uuid::new_v4();
        sqlx::query(
            "INSERT INTO webhook_subscriptions (pid, name, url, kinds, secret_ref)
             VALUES ($1, 'Log', 'https://hooks.example/x', '{worker_hired}', 'WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_TEST')",
        )
        .bind(subscription)
        .execute(pool)
        .await
        .unwrap();
        for (status, days) in [("delivered", 29), ("delivered", 31), ("given_up", 31), ("given_up", 91), ("rejected", 91), ("pending", 400)] {
            sqlx::query(
                "INSERT INTO webhook_deliveries (pid, subscription_pid, event_id, kind, subject, occurred_at, status, delivered_at, updated_at, next_attempt_at)
                 SELECT gen_random_uuid(), $1, gen_random_uuid(), 'worker_hired', $2 || ' ' || $3, t, $2,
                        CASE WHEN $2 = 'delivered' THEN t END, t, CASE WHEN $2 = 'pending' THEN t END
                   FROM (SELECT now() - make_interval(days => $3)) AS at(t)",
            )
            .bind(subscription)
            .bind(status)
            .bind(days)
            .execute(pool)
            .await
            .unwrap();
        }
        assert_eq!(purge(&ctx, Timestamp::now()).await.unwrap(), 3);
        let kept: Vec<String> = sqlx::query_scalar("SELECT subject FROM webhook_deliveries WHERE subscription_pid = $1 ORDER BY subject")
            .bind(subscription)
            .fetch_all(pool)
            .await
            .unwrap();
        assert_eq!(kept, ["delivered 29", "given_up 31", "pending 400"]);
        sqlx::query("DELETE FROM webhook_subscriptions WHERE pid = $1").bind(subscription).execute(pool).await.unwrap();
    })
    .await;
}

/// WPM-T837. Hold the first wave until all 16 slots are occupied (WPM-D240).
/// The oldest subscriber cannot consume the whole batch.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`)"]
async fn a_large_backlog_is_shared_and_sends_are_bounded() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    const SECRET: &str = "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_BACKLOG";
    unsafe { std::env::set_var(SECRET, "synthetic-backlog") };
    crate::requests::request_open(|_request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let peak = Arc::new(AtomicUsize::new(0));
        let seen = peak.clone();
        let active = Arc::new(AtomicUsize::new(0));
        let arrivals = Arc::new(AtomicUsize::new(0));
        let first_wave = Arc::new(tokio::sync::Barrier::new(16));
        let app = Router::new().route("/hook", post(move || {
            let (active, seen) = (active.clone(), seen.clone());
            let (arrivals, first_wave) = (arrivals.clone(), first_wave.clone());
            async move {
                let n = active.fetch_add(1, Ordering::SeqCst);
                seen.fetch_max(n + 1, Ordering::SeqCst);
                if arrivals.fetch_add(1, Ordering::SeqCst) < 16 {
                    first_wave.wait().await;
                }
                active.fetch_sub(1, Ordering::SeqCst);
                StatusCode::NO_CONTENT
            }
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/hook", listener.local_addr().unwrap());
        let receiver = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        sqlx::query(
            "WITH subscriptions AS (
                INSERT INTO webhook_subscriptions (pid, name, url, kinds, secret_ref)
                SELECT gen_random_uuid(), 'Backlog ' || i, $1, '{worker_activated}', $2
                  FROM generate_series(1, 25) i RETURNING pid, id
             )
             INSERT INTO webhook_deliveries (pid, subscription_pid, event_id, kind, subject, occurred_at, next_attempt_at)
             SELECT gen_random_uuid(), pid, gen_random_uuid(), 'worker_activated', 'worker:' || i,
                    now(), now() - interval '1 day' + make_interval(secs => id)
               FROM subscriptions CROSS JOIN generate_series(1, 60) i",
        ).bind(&url).bind(SECRET).execute(pool).await.unwrap();
        let result = run(&ctx, Timestamp::now()).await.unwrap();
        receiver.abort();
        assert_eq!(result, Summary { delivered: 200, ..Summary::default() });
        assert_eq!(peak.load(Ordering::SeqCst), 16);
        let counts: Vec<(i64, i64)> = sqlx::query_as(
            "SELECT count(*) FILTER (WHERE status = 'delivered'),
                    count(*) FILTER (WHERE status = 'pending' AND attempts = 0 AND next_attempt_at <= now())
               FROM webhook_deliveries GROUP BY subscription_pid",
        ).fetch_all(pool).await.unwrap();
        assert_eq!(counts, vec![(8, 52); 25]);
    }).await;
    unsafe { std::env::remove_var(SECRET) };
}

/// WPM-R249, WPM-R250, WPM-D197, WPM-D198: a deferred delivery that exhausts retries is marked given_up
/// (never delivered), can be listed per subscription without payload, and can be replayed in an
/// administrator-chosen batch with the original event id and a new replay id. Re-running is safe,
/// permanently rejected deliveries are not replayed, and the replay is audited with no payload.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
#[allow(clippy::too_many_lines)]
async fn given_up_deliveries_can_be_listed_and_replayed_in_a_chosen_batch() {
    const SECRET: &str = "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_REPLAY_TEST";
    unsafe { std::env::set_var(SECRET, "whsec-replay-1") };
    crate::requests::request_open(|request, ctx| async move {
        let stub: Arc<Stub> = Arc::default();
        *stub.answer.lock().unwrap() = 503;
        let url = serve(stub.clone()).await;

        let made: Value = request
            .post("/api/webhook-subscriptions")
            .json(&json!({
                "name": "Replay Target",
                "url": url,
                "kinds": ["worker_activated"],
                "secret_ref": SECRET,
            }))
            .await
            .json();
        let pid = made["pid"].as_str().unwrap().to_string();

        // Create two deliveries: one deferred until given_up (503 x 10), one rejected (400 x 1).
        let w_give_up = worker(&request, "WH-GIVEUP").await;
        status(&request, &w_give_up, "active").await;

        let mut clock = Timestamp::now() + jiff::SignedDuration::from_secs(60);
        for attempt in 1..=workforce_planning_management::rules::webhook::MAX_ATTEMPTS {
            let summary = run(&ctx, clock).await.unwrap();
            if attempt < workforce_planning_management::rules::webhook::MAX_ATTEMPTS {
                assert_eq!(summary, Summary { retrying: 1, ..Summary::default() }, "attempt {attempt}");
                clock += jiff::SignedDuration::from_hours(25);
            } else {
                assert_eq!(summary, Summary { given_up: 1, ..Summary::default() }, "final attempt {attempt}");
            }
        }

        // A 400 response is permanently rejected and never retried.
        *stub.answer.lock().unwrap() = 400;
        let w_reject = worker(&request, "WH-REJECT").await;
        status(&request, &w_reject, "active").await;
        assert_eq!(
            run(&ctx, Timestamp::now() + jiff::SignedDuration::from_secs(60)).await.unwrap(),
            Summary { rejected: 1, ..Summary::default() }
        );

        // List given-up deliveries for this subscription (WPM-R249): shows reason, last_status, attempts, no payload.
        let given_up: Vec<Value> = request
            .get(&format!("/api/webhook-subscriptions/{pid}/deliveries?status=given_up"))
            .await
            .json();
        assert_eq!(given_up.len(), 1);
        assert_eq!(given_up[0]["status"], "given_up");
        assert_eq!(given_up[0]["last_status"], 503);
        assert_eq!(given_up[0]["last_error"], "HTTP 503");
        assert_eq!(given_up[0]["attempts"], workforce_planning_management::rules::webhook::MAX_ATTEMPTS);
        assert!(given_up[0].get("data").is_none());
        let give_up_pid = given_up[0]["pid"].as_str().unwrap().to_string();
        let original_event_id = given_up[0]["event_id"].as_str().unwrap().to_string();

        // Invalid status filter is refused.
        assert_eq!(
            request.get(&format!("/api/webhook-subscriptions/{pid}/deliveries?status=bogus")).await.status_code(),
            422
        );

        let rejected: Vec<Value> = request
            .get(&format!("/api/webhook-subscriptions/{pid}/deliveries?status=rejected"))
            .await
            .json();
        assert_eq!(rejected.len(), 1);
        let rejected_pid = rejected[0]["pid"].as_str().unwrap().to_string();

        // Empty or duplicate replay batch is refused (WPM-D198).
        assert_eq!(
            request
                .post(&format!("/api/webhook-subscriptions/{pid}/deliveries/replay"))
                .json(&json!({ "delivery_pids": [] }))
                .await
                .status_code(),
            422
        );
        assert_eq!(
            request
                .post(&format!("/api/webhook-subscriptions/{pid}/deliveries/replay"))
                .json(&json!({ "delivery_pids": [&give_up_pid, &give_up_pid] }))
                .await
                .status_code(),
            422
        );

        // Replay the chosen batch including both the given-up and rejected delivery (WPM-R250).
        let replay_res = request
            .post(&format!("/api/webhook-subscriptions/{pid}/deliveries/replay"))
            .json(&json!({ "delivery_pids": [&give_up_pid, &rejected_pid] }))
            .await;
        assert_eq!(replay_res.status_code(), 200, "{}", replay_res.text());
        let replay_body: Value = replay_res.json();
        let replay_id = replay_body["replay_id"].as_str().unwrap().to_string();
        assert_eq!(replay_body["queued"], json!([give_up_pid]));
        assert_eq!(replay_body["not_eligible"], json!([rejected_pid]));

        // Re-running the same replay batch while pending is safe (idempotent).
        let rerun_pending: Value = request
            .post(&format!("/api/webhook-subscriptions/{pid}/deliveries/replay"))
            .json(&json!({ "delivery_pids": [&give_up_pid] }))
            .await
            .json();
        assert_eq!(rerun_pending["queued"], json!([]));
        assert_eq!(rerun_pending["already_pending"], json!([give_up_pid]));

        // Deliver the replayed item: subscriber is back (200), sees original event_id and X-WPM-Replay header.
        *stub.answer.lock().unwrap() = 200;
        let seen_before = stub.received.lock().unwrap().len();
        assert_eq!(
            run(&ctx, Timestamp::now() + jiff::SignedDuration::from_secs(60)).await.unwrap(),
            Summary { delivered: 1, ..Summary::default() }
        );
        {
            let received = stub.received.lock().unwrap();
            let (headers, body) = &received[seen_before];
            let sent: Value = serde_json::from_str(body).unwrap();
            assert_eq!(sent["id"], original_event_id, "original event id is preserved");
            assert_eq!(headers["x-wpm-replay"].to_str().unwrap(), replay_id);
        }

        // Re-running the same replay batch after delivery is also safe (idempotent).
        let rerun_done: Value = request
            .post(&format!("/api/webhook-subscriptions/{pid}/deliveries/replay"))
            .json(&json!({ "delivery_pids": [&give_up_pid] }))
            .await
            .json();
        assert_eq!(rerun_done["queued"], json!([]));
        assert_eq!(rerun_done["already_delivered"], json!([give_up_pid]));

        // Audit log recorded the replay with no payload.
        let audit_count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_logs WHERE entity = 'webhook_subscription' AND action = 'webhook_deliveries_replayed'",
        )
        .fetch_one(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        assert!(audit_count >= 1);
    })
    .await;
    unsafe { std::env::remove_var(SECRET) };
}

// WPM-R250, WPM-T878: nothing is replayed to a subscription that is off, so what was given up stays replayable.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_replay_to_a_subscription_that_is_off_is_refused() {
    const SECRET: &str = "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_REPLAY_OFF_TEST";
    unsafe { std::env::set_var(SECRET, "whsec-replay-off") };
    crate::requests::request_open(|request, ctx| async move {
        let stub: Arc<Stub> = Arc::default();
        *stub.answer.lock().unwrap() = 503;
        let url = serve(stub.clone()).await;
        let mut subscription = json!({ "name": "Replay Off", "url": url, "kinds": ["worker_activated"], "secret_ref": SECRET });
        let made: Value = request.post("/api/webhook-subscriptions").json(&subscription).await.json();
        let pid = made["pid"].as_str().unwrap().to_string();
        let w = worker(&request, "WH-REPLAY-OFF").await;
        status(&request, &w, "active").await;
        let mut clock = Timestamp::now() + jiff::SignedDuration::from_secs(60);
        for _ in 0..workforce_planning_management::rules::webhook::MAX_ATTEMPTS {
            run(&ctx, clock).await.unwrap();
            clock += jiff::SignedDuration::from_hours(25);
        }
        subscription["active"] = json!(false);
        request
            .put(&format!("/api/webhook-subscriptions/{pid}"))
            .json(&subscription)
            .await
            .assert_status_ok();
        let given_up = format!("/api/webhook-subscriptions/{pid}/deliveries?status=given_up");
        let listed: Vec<Value> = request.get(&given_up).await.json();
        assert_eq!(listed.len(), 1, "{listed:?}");
        let replay = request
            .post(&format!("/api/webhook-subscriptions/{pid}/deliveries/replay"))
            .json(&json!({ "delivery_pids": [listed[0]["pid"]] }))
            .await;
        assert_eq!(replay.status_code(), 422, "{}", replay.text());
        let listed: Vec<Value> = request.get(&given_up).await.json();
        assert_eq!(listed.len(), 1, "it is still given up: {listed:?}");
    })
    .await;
}
