//! Idempotency keys (WPM-R132, WPM-D80): a repeat of the same request under the same key returns the
//! first response and runs nothing again; the same key with a different request is refused; a failure
//! is not kept; a request with no key is untouched; a stored response expires.

use serde_json::{Value, json};
use serial_test::serial;

use super::an_org;

const KEY: &str = "0123456789abcdef-test-key";

async fn count(request: &axa_test::TestServer, org: &str, title: &str) -> usize {
    let feed: Value = request
        .get(&format!("/api/announcements?organization={org}"))
        .await
        .json();
    feed.as_array()
        .unwrap()
        .iter()
        .filter(|a| a["title"] == title)
        .count()
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
#[allow(clippy::too_many_lines)] // one scenario read top to bottom
async fn a_repeated_request_under_one_key_runs_once_and_gets_the_first_answer() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let tag = uuid::Uuid::new_v4().simple().to_string();
        let title = format!("Idem {tag}");
        let body = json!({ "organization_ref": org, "title": title, "body": "once" });
        let key = |k: &str| axum::http::HeaderValue::from_str(k).unwrap();
        let name = axum::http::HeaderName::from_static("idempotency-key");

        // The first request runs; the repeat is answered from the stored response and creates nothing.
        let first = request
            .post("/api/announcements")
            .add_header(name.clone(), key(KEY))
            .json(&body)
            .await;
        assert_eq!(first.status_code(), 200, "{}", first.text());
        assert!(first.maybe_header("idempotent-replayed").is_none());
        let again = request
            .post("/api/announcements")
            .add_header(name.clone(), key(KEY))
            .json(&body)
            .await;
        assert_eq!(again.status_code(), 200);
        assert_eq!(again.header("idempotent-replayed"), "true");
        assert_eq!(again.text(), first.text(), "the same answer");
        assert_eq!(count(&request, &org, &title).await, 1, "and nothing was created twice");

        // The same key with a different request is refused, and nothing runs.
        let other = json!({ "organization_ref": org, "title": title, "body": "different" });
        let clash = request
            .post("/api/announcements")
            .add_header(name.clone(), key(KEY))
            .json(&other)
            .await;
        assert_eq!(clash.status_code(), 422);
        assert!(clash.text().contains("different request"));
        assert_eq!(count(&request, &org, &title).await, 1);

        // The same body on a different path is a different request too.
        let elsewhere = request
            .put("/api/announcements/00000000-0000-0000-0000-000000000000")
            .add_header(name.clone(), key(KEY))
            .json(&body)
            .await;
        assert_eq!(elsewhere.status_code(), 422);

        // With no key, a repeat runs again.
        for _ in 0..2 {
            request.post("/api/announcements").json(&body).await.assert_status_ok();
        }
        assert_eq!(count(&request, &org, &title).await, 3);

        // A key on a read is ignored.
        let read = request
            .get(&format!("/api/announcements?organization={org}"))
            .add_header(name.clone(), key("short"))
            .await;
        assert_eq!(read.status_code(), 200);

        // A key that is not a plain token is refused before anything runs.
        for bad in ["short", "has space in the key 123", &"x".repeat(65)] {
            let r = request
                .post("/api/announcements")
                .add_header(name.clone(), key(bad))
                .json(&body)
                .await;
            assert_eq!(r.status_code(), 422, "{bad}");
        }
        assert_eq!(count(&request, &org, &title).await, 3);

        // A failure is not kept: fix the request and retry under the same key.
        let retry = "retry-after-a-failure-0001";
        let bad_body = json!({ "organization_ref": org, "title": " ", "body": "x" });
        let failed = request
            .post("/api/announcements")
            .add_header(name.clone(), key(retry))
            .json(&bad_body)
            .await;
        assert_eq!(failed.status_code(), 422);
        let kept: i64 =
            sqlx::query_scalar("SELECT count(*) AS n FROM idempotency_keys WHERE idem_key = 'retry-after-a-failure-0001'")
                .fetch_one(workforce_planning_management::db::pool(&ctx))
                .await
                .unwrap();
        assert_eq!(kept, 0, "a failure leaves no claim behind");
        // A request that differs but is valid now runs under that key.
        let fixed = request
            .post("/api/announcements")
            .add_header(name.clone(), key(retry))
            .json(&body)
            .await;
        assert_eq!(fixed.status_code(), 200);
        assert_eq!(count(&request, &org, &title).await, 4);

        // A request still running makes a repeat wait; one abandoned long ago is taken over.
        let fingerprint = workforce_planning_management::rules::idempotency::fingerprint(
            "POST",
            "/api/announcements",
            body.to_string().as_bytes(),
        )
        .unwrap();
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("INSERT INTO idempotency_keys (actor, idem_key, fingerprint) VALUES ('anonymous', 'stuck-request-key-00001', '{fingerprint}')")))
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        let busy = request
            .post("/api/announcements")
            .add_header(name.clone(), key("stuck-request-key-00001"))
            .json(&body)
            .await;
        assert_eq!(busy.status_code(), 409, "{}", busy.text());
        assert_eq!(busy.header("retry-after"), "1");
        assert_eq!(count(&request, &org, &title).await, 4, "and it did not run");
        sqlx::raw_sql("UPDATE idempotency_keys SET created_at = now() - interval '10 minutes' WHERE idem_key = 'stuck-request-key-00001'")
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        let taken = request
            .post("/api/announcements")
            .add_header(name.clone(), key("stuck-request-key-00001"))
            .json(&body)
            .await;
        assert_eq!(taken.status_code(), 200, "{}", taken.text());
        assert_eq!(count(&request, &org, &title).await, 5, "an abandoned claim is taken over");

        // Expiry: a stored response older than the keep period is gone, so the same key runs again.
        sqlx::query("UPDATE idempotency_keys SET created_at = now() - interval '2 days' WHERE idem_key = $1")
            .bind("0123456789abcdef-test-key")
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        let after = request
            .post("/api/announcements")
            .add_header(name.clone(), key(KEY))
            .json(&body)
            .await;
        assert_eq!(after.status_code(), 200);
        assert!(after.maybe_header("idempotent-replayed").is_none());
        assert_eq!(count(&request, &org, &title).await, 6, "it ran again after the keep period");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A key that is not text is refused before anything runs, and a keyed body over 1 MiB is refused as too large.
async fn a_key_that_is_not_text_and_a_body_too_large_are_refused() {
    crate::requests::request_open(|request, _ctx| async move {
        let name = axum::http::HeaderName::from_static("idempotency-key");
        let not_text =
            axum::http::HeaderValue::from_bytes(b"key-\xff\xfe-0123456789abcdef").unwrap();
        let refused = request
            .post("/api/announcements")
            .add_header(name.clone(), not_text)
            .json(&json!({ "organization_ref": an_org(), "title": "x", "body": "y" }))
            .await;
        assert_eq!(refused.status_code(), 422, "{}", refused.text());
        assert!(refused.text().contains("not text"), "{}", refused.text());

        let big = "x".repeat(1024 * 1024 + 1);
        let too_large = request
            .post("/api/announcements")
            .add_header(
                name,
                axum::http::HeaderValue::from_static("0123456789abcdef-too-large"),
            )
            .json(&json!({ "organization_ref": an_org(), "title": "x", "body": big }))
            .await;
        assert_eq!(too_large.status_code(), 413, "{}", too_large.text());
        assert!(
            too_large.text().contains("request body too large"),
            "refused by the key check: {}",
            too_large.text()
        );
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-T669: the maintenance task removes expired copies with no keyed request in between; fresh ones survive; the
// lag is measured and an expired row is never read before it is deleted.
async fn the_purge_task_removes_expired_copies_and_keeps_fresh_ones() {
    use axa::task::{Task as _, Vars};
    use workforce_planning_management::{idempotency, tasks::idempotency_purge::IdempotencyPurge};
    crate::requests::request_open(|_request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        sqlx::query("DELETE FROM idempotency_keys").execute(pool).await.unwrap();
        for (key, age) in [("purge-old-key-0000000001", "3 days"), ("purge-new-key-0000000001", "1 minute")] {
            sqlx::query(
                "INSERT INTO idempotency_keys (actor, idem_key, fingerprint, status_code, response_body, created_at)
                 VALUES ('synthetic', $1, 'fp', 200, '\\x7b7d', now() - $2::interval)",
            )
            .bind(key)
            .bind(age)
            .execute(pool)
            .await
            .unwrap();
        }
        // Past its keep period the old copy is not read, even before anything deletes it.
        let lag = idempotency::cleanup_lag_seconds(&ctx).await.unwrap();
        assert!(lag >= 2 * 86_400 - 5, "two days past the deadline, got {lag}");
        IdempotencyPurge.run(&ctx, &Vars::default()).await.unwrap();
        let keys: Vec<String> = sqlx::query_scalar("SELECT idem_key FROM idempotency_keys ORDER BY idem_key")
            .fetch_all(pool)
            .await
            .unwrap();
        assert_eq!(keys, ["purge-new-key-0000000001"], "only the fresh copy is left");
        assert_eq!(idempotency::cleanup_lag_seconds(&ctx).await.unwrap(), 0);
        sqlx::query("DELETE FROM idempotency_keys").execute(pool).await.unwrap();
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-T668: opening a payroll run stores its replay response in the same transaction as the run, so a committed run
// always has its receipt; a claim that was taken over stores nothing and the change is not kept.
async fn a_payroll_run_and_its_receipt_commit_in_one_transaction() {
    use workforce_planning_management::idempotency::{Claim, record_in};
    crate::requests::request_open(|request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        // Log the transaction id of the run's insert and of the receipt's write. This is DDL, so it goes through the schema
        // owner's connection where the least-privilege drill runs the suite as the app role (`requests::ddl`).
        for sql in [
            "DROP TABLE IF EXISTS t668_txlog",
            "CREATE TABLE t668_txlog (tag TEXT, txid BIGINT)",
            "GRANT ALL ON t668_txlog TO PUBLIC",
            "CREATE OR REPLACE FUNCTION t668_log() RETURNS trigger AS $$ BEGIN
                 INSERT INTO t668_txlog VALUES (TG_ARGV[0], txid_current()); RETURN NEW; END $$ LANGUAGE plpgsql",
            "CREATE TRIGGER t668_run AFTER INSERT ON payroll_runs FOR EACH ROW EXECUTE FUNCTION t668_log('run')",
            "CREATE TRIGGER t668_receipt AFTER UPDATE ON idempotency_keys FOR EACH ROW
                 WHEN (OLD.status_code IS NULL) EXECUTE FUNCTION t668_log('receipt')",
        ] {
            crate::requests::ddl(&ctx, sql).await;
        }
        let key = "t668-payroll-key-000000001";
        let body = json!({ "organization_ref": an_org(), "period_start": "2026-11-01", "period_end": "2026-11-30" });
        let name = axum::http::HeaderName::from_static("idempotency-key");
        let first = request
            .post("/api/payroll-runs")
            .add_header(name.clone(), axum::http::HeaderValue::from_static(key))
            .json(&body)
            .await;
        assert_eq!(first.status_code(), 200, "{}", first.text());
        let again = request
            .post("/api/payroll-runs")
            .add_header(name, axum::http::HeaderValue::from_static(key))
            .json(&body)
            .await;
        assert_eq!(again.header("idempotent-replayed"), "true");
        assert_eq!(again.text(), first.text(), "the same run comes back");
        let tags: Vec<(String, i64)> = sqlx::query_as("SELECT tag, txid FROM t668_txlog ORDER BY tag")
            .fetch_all(pool)
            .await
            .unwrap();
        // The audit write stamps the claim and the handler stores the receipt: both in the run's transaction.
        assert_eq!(
            tags.iter().filter(|t| t.0 == "run").count(),
            1,
            "one run: {tags:?}"
        );
        assert!(
            tags.iter().any(|t| t.0 == "receipt"),
            "the claim was written: {tags:?}"
        );
        assert!(
            tags.iter().all(|t| t.1 == tags[0].1),
            "the run and every write to its claim share a transaction: {tags:?}"
        );
        for sql in [
            "DROP TRIGGER t668_run ON payroll_runs",
            "DROP TRIGGER t668_receipt ON idempotency_keys",
            "DROP FUNCTION t668_log()",
            "DROP TABLE t668_txlog",
        ] {
            crate::requests::ddl(&ctx, sql).await;
        }

        // A claim another request now owns cannot store a receipt; no claim means nothing to store.
        let stored_key = "t668-taken-over-key-000001";
        sqlx::query("INSERT INTO idempotency_keys (actor, idem_key, fingerprint, claim_token) VALUES ('a', $1, 'fp', $2)")
            .bind(stored_key)
            .bind(uuid::Uuid::new_v4())
            .execute(pool)
            .await
            .unwrap();
        let mut tx = pool.begin().await.unwrap();
        let stale = Claim::new("a", stored_key, uuid::Uuid::new_v4());
        assert!(!record_in(&mut tx, Some(&stale), 200, b"{}").await.unwrap(), "a stale owner stores nothing");
        assert!(record_in(&mut tx, None, 200, b"{}").await.unwrap(), "no key, nothing to do");
        tx.rollback().await.unwrap();
        let finished: Option<i32> = sqlx::query_scalar("SELECT status_code FROM idempotency_keys WHERE idem_key = $1")
            .bind(stored_key)
            .fetch_one(pool)
            .await
            .unwrap();
        assert!(finished.is_none(), "the new owner's claim is untouched");
        sqlx::query("DELETE FROM idempotency_keys WHERE idem_key IN ($1, $2)")
            .bind(stored_key)
            .bind(key)
            .execute(pool)
            .await
            .unwrap();
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-T668: any audited change stamps its claim in its own transaction. When the response was lost after commit, a retry,
// even after the takeover age, is told the change happened and does not run it again.
async fn a_change_that_committed_is_not_repeated_when_its_response_was_lost() {
    crate::requests::request_open(|request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let org = an_org();
        let title = format!("Lost {}", uuid::Uuid::new_v4().simple());
        let body = json!({ "organization_ref": org, "title": title, "body": "once" });
        let name = axum::http::HeaderName::from_static("idempotency-key");
        let key = "t668-lost-response-key-001";
        let send = || async {
            request
                .post("/api/announcements")
                .add_header(name.clone(), axum::http::HeaderValue::from_static(key))
                .json(&body)
                .await
        };
        assert_eq!(send().await.status_code(), 200);
        let stamped: bool = sqlx::query_scalar("SELECT committed_at IS NOT NULL FROM idempotency_keys WHERE idem_key = $1")
            .bind(key)
            .fetch_one(pool)
            .await
            .unwrap();
        assert!(stamped, "the audit write stamped the claim");
        // The response was lost: nothing stored, and the claim is old enough to be taken over.
        sqlx::query(
            "UPDATE idempotency_keys SET status_code = NULL, content_type = NULL, response_body = NULL,
                    created_at = now() - interval '10 minutes' WHERE idem_key = $1",
        )
        .bind(key)
        .execute(pool)
        .await
        .unwrap();
        for _ in 0..2 {
            let again = send().await;
            assert_eq!(again.status_code(), 200, "{}", again.text());
            assert_eq!(again.header("idempotent-replayed"), "true");
            assert_eq!(again.json::<Value>()["committed"], true);
        }
        assert_eq!(count(&request, &org, &title).await, 1, "it ran once");
        sqlx::query("DELETE FROM idempotency_keys WHERE idem_key = $1").bind(key).execute(pool).await.unwrap();
    })
    .await;
}

/// A key the service cannot check is refused with `503`: running the request anyway could do it twice, which is what the caller sent
/// the key to prevent. Without a key the same request is not held up.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_request_whose_key_cannot_be_checked_does_not_run() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let title = format!("Unchecked {}", uuid::Uuid::new_v4().simple());
        let body = json!({ "organization_ref": org, "title": title, "body": "once" });
        let send = |key: Option<&'static str>| {
            let mut call = request.post("/api/announcements").json(&body);
            if let Some(key) = key {
                call = call.add_header("idempotency-key", key);
            }
            async move { call.await.status_code().as_u16() }
        };
        crate::requests::ddl(
            &ctx,
            "ALTER TABLE idempotency_keys RENAME TO idempotency_keys_away",
        )
        .await;
        let keyed = send(Some("0123456789abcdef-unchecked")).await;
        let made = count(&request, &org, &title).await;
        let unkeyed = send(None).await;
        crate::requests::ddl(
            &ctx,
            "ALTER TABLE idempotency_keys_away RENAME TO idempotency_keys",
        )
        .await;
        assert_eq!(keyed, 503);
        assert_eq!(made, 0, "refused before it ran");
        assert_eq!(unkeyed, 200);
        // Once the key can be checked again, the same request under the same key runs.
        assert_eq!(send(Some("0123456789abcdef-unchecked")).await, 200);
        assert_eq!(count(&request, &org, &title).await, 2);
    })
    .await;
}

/// A request that stalled until a retry took its key over keeps nothing: the retry's change is the only one (WPM-T829).
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_stalled_request_whose_key_was_taken_over_keeps_nothing() {
    crate::requests::request_open(|request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let made: Value = request
            .post("/api/workers")
            .json(&json!({
                "person_ref": crate::requests::a_person(), "organization_ref": an_org(), "worker_number": "T829-1",
                "display_name": "Stalled Person", "employment_type": "permanent",
                "department": "engineering", "job_title": "Engineer", "hired_on": "2020-01-05",
            }))
            .await
            .json();
        let worker = made["pid"].as_str().unwrap().to_string();
        let send = |key: &'static str| {
            request
                .post(&format!("/api/workers/{worker}/status"))
                .add_header("idempotency-key", key)
                .json(&json!({ "to": "active" }))
        };
        let status = || async {
            request
                .get(&format!("/api/workers/{worker}"))
                .await
                .json::<Value>()["status"]
                .clone()
        };
        let before = status().await;
        // The request waits for the worker's row; meanwhile another request becomes the key's owner.
        let stalled = crate::while_locked::while_locked(
            &ctx,
            &worker,
            "SELECT id FROM workers WHERE pid = $1 FOR UPDATE",
            "UPDATE idempotency_keys SET claim_token = $1 WHERE idem_key = 't829-taken-over-key-0001'",
            send("t829-taken-over-key-0001"),
        )
        .await;
        assert_eq!(stalled.status_code(), 409, "{}", stalled.text());
        assert_eq!(status().await, before, "its change was rolled back");
        let (owner, committed): (uuid::Uuid, bool) = sqlx::query_as(
            "SELECT claim_token, committed_at IS NOT NULL FROM idempotency_keys WHERE idem_key = 't829-taken-over-key-0001'",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!((owner.to_string(), committed), (worker.clone(), false), "the new owner's claim is untouched");
        // The same request under a key it holds goes through.
        let kept = send("t829-kept-key-0000000001").await;
        assert_eq!(kept.status_code(), 200, "{}", kept.text());
        assert_eq!(status().await, "active");
        sqlx::query("DELETE FROM idempotency_keys WHERE idem_key LIKE 't829-%'")
            .execute(pool)
            .await
            .unwrap();
    })
    .await;
}

/// Many retries at once of one abandoned request: one of them runs, and the rest wait or get its answer (WPM-T668).
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn retries_that_race_for_an_abandoned_key_run_it_once() {
    crate::requests::request_open(|request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let org = an_org();
        let title = format!("Raced {}", uuid::Uuid::new_v4().simple());
        let body = json!({ "organization_ref": org, "title": title, "body": "once" });
        let send = || async {
            request
                .post("/api/announcements")
                .add_header("idempotency-key", "t668-raced-key-000000001")
                .json(&body)
                .await
        };
        assert_eq!(send().await.status_code(), 200);
        for round in 2..12 {
            // As an abandoned claim is: nothing stored, nothing committed, and old enough to take over.
            sqlx::query(
                "UPDATE idempotency_keys SET status_code = NULL, content_type = NULL, response_body = NULL, committed_at = NULL,
                        created_at = now() - interval '10 minutes' WHERE idem_key = 't668-raced-key-000000001'",
            )
            .execute(pool)
            .await
            .unwrap();
            let (a, b, c, d) = tokio::join!(send(), send(), send(), send());
            let ran = [&a, &b, &c, &d]
                .iter()
                .filter(|r| r.status_code() == 200 && r.maybe_header("idempotent-replayed").is_none())
                .count();
            assert_eq!(ran, 1, "round {round}");
            assert!(
                [&a, &b, &c, &d].iter().all(|r| matches!(r.status_code().as_u16(), 200 | 409)),
                "round {round}"
            );
            assert_eq!(count(&request, &org, &title).await, round, "one more each round");
        }
        sqlx::query("DELETE FROM idempotency_keys WHERE idem_key = 't668-raced-key-000000001'")
            .execute(pool)
            .await
            .unwrap();
    })
    .await;
}

/// Taking over an abandoned uncommitted claim updates the row in place in one statement (no delete-then-insert gap),
/// rotates `claim_token`, refreshes `created_at`, and still refuses a different request under the same key (WPM-T668).
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn atomic_takeover_updates_the_stale_claim_in_place_and_refuses_a_clash() {
    crate::requests::request_open(|request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let org = an_org();
        let title = format!("AtomicTakeover {}", uuid::Uuid::new_v4().simple());
        let body = json!({ "organization_ref": org, "title": title, "body": "same" });
        let other = json!({ "organization_ref": org, "title": title, "body": "different" });
        let key = "t668-atomic-takeover-0001";
        let fp = workforce_planning_management::rules::idempotency::fingerprint(
            "POST",
            "/api/announcements",
            body.to_string().as_bytes(),
        )
        .unwrap();
        let old_token = uuid::Uuid::new_v4();
        let original_id: i32 = sqlx::query_scalar(
            "INSERT INTO idempotency_keys (actor, idem_key, fingerprint, claim_token, created_at)
             VALUES ('anonymous', $1, $2, $3, now() - interval '10 minutes')
             RETURNING id",
        )
        .bind(key)
        .bind(&fp)
        .bind(old_token)
        .fetch_one(pool)
        .await
        .unwrap();

        // A different request under the stale key is refused and leaves the claim untouched.
        let clash = request
            .post("/api/announcements")
            .add_header("idempotency-key", key)
            .json(&other)
            .await;
        assert_eq!(clash.status_code(), 422, "{}", clash.text());

        // The matching retry takes over the exact same row in place and succeeds once.
        let taken = request
            .post("/api/announcements")
            .add_header("idempotency-key", key)
            .json(&body)
            .await;
        assert_eq!(taken.status_code(), 200, "{}", taken.text());
        assert!(taken.maybe_header("idempotent-replayed").is_none());

        let (after_id, after_token, status_code, age_secs): (
            i32,
            Option<uuid::Uuid>,
            Option<i32>,
            i64,
        ) = sqlx::query_as(
            "SELECT id, claim_token, status_code, EXTRACT(EPOCH FROM (now() - created_at))::BIGINT
                   FROM idempotency_keys WHERE idem_key = $1",
        )
        .bind(key)
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(
            after_id, original_id,
            "taken over in place without deleting and reinserting"
        );
        assert_ne!(after_token, Some(old_token), "claim token rotated");
        assert_eq!(status_code, Some(200));
        assert!(
            age_secs < 60,
            "created_at refreshed on takeover, got {age_secs}s"
        );
        assert_eq!(count(&request, &org, &title).await, 1);

        sqlx::query("DELETE FROM idempotency_keys WHERE idem_key = $1")
            .bind(key)
            .execute(pool)
            .await
            .unwrap();
    })
    .await;
}

/// WPM-T668: drop a real in-flight HTTP/1.1 connection right after a payroll run commits, then
/// overlap two retries under the same `Idempotency-Key`: both resolve to the same committed run
/// with `Idempotent-Replayed: true`, and exactly one run, one audit entry, and one outbox event exist.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_dropped_in_flight_http_response_after_commit_replays_to_overlapping_retries() {
    use tokio::io::AsyncWriteExt as _;

    crate::requests::request_open(|_request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let router = workforce_planning_management::app::App::router(&ctx)
            .await
            .expect("build app router");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback listener");
        let addr = listener.local_addr().expect("listener address");
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });

        let org = an_org();
        let key = "t668-dropped-response-001";
        let payload = json!({
            "organization_ref": org,
            "period_start": "2026-12-01",
            "period_end": "2026-12-31",
        })
        .to_string();

        // Send a real HTTP/1.1 request on a raw socket and drop the socket as soon as the DB commit is visible.
        let mut stream = tokio::net::TcpStream::connect(addr)
            .await
            .expect("connect to server");
        let raw_request = format!(
            "POST /api/payroll-runs HTTP/1.1\r\n\
             Host: {addr}\r\n\
             Content-Type: application/json\r\n\
             Idempotency-Key: {key}\r\n\
             Content-Length: {}\r\n\
             Connection: close\r\n\r\n\
             {payload}",
            payload.len()
        );
        stream
            .write_all(raw_request.as_bytes())
            .await
            .expect("write HTTP request");
        stream.flush().await.expect("flush HTTP request");

        let committed_pid: uuid::Uuid =
            tokio::time::timeout(std::time::Duration::from_secs(10), async {
                loop {
                    let found: Option<uuid::Uuid> = sqlx::query_scalar(
                        "SELECT pid FROM payroll_runs WHERE organization_ref = $1",
                    )
                    .bind(&org)
                    .fetch_optional(pool)
                    .await
                    .unwrap();
                    if let Some(pid) = found {
                        return pid;
                    }
                    tokio::task::yield_now().await;
                }
            })
            .await
            .expect("the payroll run committed");
        // Drop the client connection without reading any response bytes.
        drop(stream);

        // Overlap two concurrent recoveries with the same key and request body.
        let client = reqwest::Client::new();
        let url = format!("http://{addr}/api/payroll-runs");
        let retry = || {
            let client = client.clone();
            let url = url.clone();
            let payload = payload.clone();
            async move {
                let res = client
                    .post(&url)
                    .header("content-type", "application/json")
                    .header("idempotency-key", key)
                    .body(payload)
                    .send()
                    .await
                    .expect("retry HTTP response");
                let status = res.status().as_u16();
                let replayed = res
                    .headers()
                    .get("idempotent-replayed")
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_string);
                let body: Value = res.json().await.expect("retry JSON");
                (status, replayed, body)
            }
        };
        let (first_retry, second_retry) = tokio::join!(retry(), retry());
        for (status, replayed, body) in [first_retry, second_retry] {
            assert_eq!(status, 200, "body: {body}");
            assert_eq!(replayed.as_deref(), Some("true"), "body: {body}");
            assert_eq!(
                body["pid"].as_str(),
                Some(committed_pid.to_string().as_str()),
                "resolved to the exact committed run: {body}"
            );
        }

        let run_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM payroll_runs WHERE organization_ref = $1")
                .bind(&org)
                .fetch_one(pool)
                .await
                .unwrap();
        assert_eq!(run_count, 1, "exactly one payroll run exists");

        let audit_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM audit_logs WHERE entity = 'payroll_run' AND entity_pid = $1",
        )
        .bind(committed_pid)
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(audit_count, 1, "exactly one audit entry exists");

        let committed_pid_str = committed_pid.to_string();
        let event_count = workforce_planning_management::streaming::recent(200)
            .into_iter()
            .filter(|e| e.pid == committed_pid_str)
            .count();
        assert_eq!(event_count, 1, "exactly one event was emitted");

        server.abort();
        sqlx::query("DELETE FROM idempotency_keys WHERE idem_key = $1")
            .bind(key)
            .execute(pool)
            .await
            .unwrap();
    })
    .await;
}
