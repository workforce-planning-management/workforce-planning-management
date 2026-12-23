//! The `outbox` event transport (WPM-R16; [integrations](../../spec/integrations.md) "Events"): a change writes its event to `event_outbox` in the same transaction, and the
//! flat event view reads it back from there rather than from the in-process ring.
//!
//! Its own test binary because the transport is read once per process. `#[ignore]`d: boots the app (needs PostgreSQL).
//! Run with `cargo test --test event_outbox -- --ignored`.

use axa_test::prelude::*;
use serde_json::{Value, json};
use serial_test::serial;
use workforce_planning_management::app::App;
use workforce_planning_management::controllers::privacy::replay_erasures;
use workforce_planning_management::db;

const ERASED_EVENTS_SQL: &str =
    include_str!("../migrations/20261224000150_erased_people_events.sql");

/// `set_var` is `unsafe` in edition 2024; set before the app boots and reads it.
fn use_the_outbox() {
    unsafe {
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_EVENT_TRANSPORT", "outbox");
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH", "0");
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_RATE_LIMIT_PER_MINUTE", "0");
    }
}

async fn run(ctx: &axa::AppContext, sql: &str) {
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(db::pool(ctx))
        .await
        .unwrap();
}

/// How many stored events hold `text` anywhere.
async fn events_with(ctx: &axa::AppContext, text: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM event_outbox WHERE payload::text LIKE '%' || $1 || '%'",
    )
    .bind(text)
    .fetch_one(db::pool(ctx))
    .await
    .unwrap()
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test event_outbox -- --ignored`"]
async fn a_change_is_written_to_the_outbox_and_read_back_from_it() {
    use_the_outbox();
    request::<App, _, _>(|request, ctx| async move {
        assert!(workforce_planning_management::streaming::transport().is_outbox());
        let created = request
            .post("/api/workers")
            .json(&json!({
                "person_ref": format!("person:{}", uuid::Uuid::new_v4()),
                "organization_ref": format!("organization:{}", uuid::Uuid::new_v4()),
                "worker_number": format!("OB-{}", uuid::Uuid::new_v4().simple()),
                "display_name": "Outbox Worker", "employment_type": "permanent", "department": "engineering",
                "job_title": "Engineer", "hired_on": "2026-01-05",
            }))
            .await;
        assert_eq!(created.status_code(), 200, "{}", created.text());
        let pid = created.json::<Value>()["pid"].as_str().unwrap().to_string();

        let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM event_outbox WHERE payload::text LIKE '%' || $1 || '%'")
            .bind(&pid)
            .fetch_one(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        assert!(stored >= 1, "the change's event is in the outbox");
        let recent: Value = request.get("/api/events/recent").await.json();
        assert!(
            recent.as_array().unwrap().iter().any(|e| e["pid"] == pid.as_str()),
            "the flat view reads the outbox: {recent}"
        );
    })
    .await;
}

/// An erasure leaves no event that says who the person was: not now, not after a restore, and not for someone erased by an
/// earlier release (WPM-D22). A colleague's events are untouched.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test event_outbox -- --ignored`"]
async fn an_erasure_leaves_no_event_that_identifies_the_person() {
    use_the_outbox();
    request::<App, _, _>(|request, ctx| async move {
        let organization = format!("organization:{}", uuid::Uuid::new_v4());
        let (number, theirs) = (
            format!("EV-{}", uuid::Uuid::new_v4().simple()),
            format!("EV-{}", uuid::Uuid::new_v4().simple()),
        );
        let (person, colleague) = (
            format!("person:{}", uuid::Uuid::new_v4()),
            format!("person:{}", uuid::Uuid::new_v4()),
        );
        let post = async |path: String, body: Value| {
            let answer = request.post(&path).json(&body).await;
            assert_eq!(answer.status_code(), 200, "{path}: {}", answer.text());
            answer.json::<Value>()
        };
        let mut workers = Vec::new();
        for (person_ref, worker_number) in [(&person, &number), (&colleague, &theirs)] {
            let made = post("/api/workers".into(), json!({
                "person_ref": person_ref, "organization_ref": organization, "worker_number": worker_number,
                "display_name": "Event Worker", "employment_type": "permanent", "department": "engineering",
                "job_title": "Engineer", "hired_on": "2026-01-05",
            })).await;
            let pid = made["pid"].as_str().unwrap().to_string();
            post(format!("/api/workers/{pid}/status"), json!({ "to": "active" })).await;
            post(format!("/api/workers/{pid}/time-entries"), json!({ "worked_on": "2026-01-06", "minutes": 60 })).await;
            post(format!("/api/workers/{pid}/leave-requests"),
                json!({ "kind": "unpaid", "start_on": "2026-02-02", "end_on": "2026-02-03" })).await;
            post(format!("/api/workers/{pid}/development-plans"), json!({ "kind": "upskill" })).await;
            workers.push(pid);
        }
        let worker = &workers[0];
        for to in ["offboarding", "terminated"] {
            post(format!("/api/workers/{worker}/status"), json!({ "to": to })).await;
        }
        let (named, colleagues) = (events_with(&ctx, &number).await, events_with(&ctx, &theirs).await);
        assert!(named >= 7, "hire, moves, time, leave and plan events carry the number: {named}");
        assert!(events_with(&ctx, &person).await >= 1);
        run(&ctx, "DROP TABLE IF EXISTS events_before; CREATE TABLE events_before AS SELECT * FROM event_outbox").await;

        post(format!("/api/workers/{worker}/erase"), json!({})).await;
        let identifying = async || events_with(&ctx, &number).await + events_with(&ctx, &person).await;
        assert_eq!(identifying().await, 0, "after the erasure");
        assert_eq!(events_with(&ctx, &theirs).await, colleagues, "a colleague's events stay as they were");
        let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM event_outbox e JOIN events_before b USING (event_id) WHERE b.payload::text LIKE '%' || $1 || '%'")
            .bind(&number).fetch_one(db::pool(&ctx)).await.unwrap();
        assert_eq!(kept, 3, "the time, leave and plan events stay, without the number");

        // Put the events back, as a restore does with the worker, or as an earlier release left them.
        let restore = "DELETE FROM event_outbox; INSERT INTO event_outbox SELECT * FROM events_before;";
        run(&ctx, &format!("{restore} UPDATE workers SET worker_number = '{number}', person_ref = '{person}', deleted_at = NULL WHERE pid = '{worker}'")).await;
        assert!(identifying().await > 0);
        replay_erasures(db::pool(&ctx), None).await.unwrap();
        assert_eq!(identifying().await, 0, "after a replay");

        run(&ctx, restore).await;
        assert!(identifying().await > 0);
        run(&ctx, ERASED_EVENTS_SQL).await;
        assert_eq!(identifying().await, 0, "after the migration");
        assert_eq!(events_with(&ctx, &theirs).await, colleagues);
        run(&ctx, "DROP TABLE events_before").await;
    })
    .await;
}
