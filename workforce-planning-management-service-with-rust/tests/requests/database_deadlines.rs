//! Every wait on the database has a deadline (WPM-R307, WPM-D246, WPM-T686): the server's connection URL carries a statement limit and
//! a lock limit, so a statement that runs long or waits for a lock ends with the database's own error and does not hang; a task is not
//! capped.

use serial_test::serial;
use sqlx::{Connection, PgConnection};
use workforce_planning_management::app::App;

/// The URL a server connects with, under the given limits; the process environment is restored after.
fn server_url(statement_ms: &str, lock_ms: &str, serves: bool) -> String {
    let base = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    unsafe {
        std::env::set_var("DB_URL", &base);
        std::env::set_var("DB_STATEMENT_TIMEOUT_MS", statement_ms);
        std::env::set_var("DB_LOCK_TIMEOUT_MS", lock_ms);
    }
    let environment = axa::Environment::Development;
    let config = if serves {
        App::config(&environment)
    } else {
        App::task_config(&environment)
    }
    .expect("the configuration");
    unsafe {
        std::env::remove_var("DB_URL");
        std::env::remove_var("DB_STATEMENT_TIMEOUT_MS");
        std::env::remove_var("DB_LOCK_TIMEOUT_MS");
    }
    config.database.uri
}

fn sqlstate(error: &sqlx::Error) -> Option<String> {
    error
        .as_database_error()
        .and_then(|e| e.code().map(|c| c.to_string()))
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_server_connection_ends_a_long_statement_and_a_lock_wait_and_a_task_connection_does_not()
{
    let url = server_url("400", "300", true);
    let mut conn = PgConnection::connect(&url).await.expect("connect");
    let shown: String = sqlx::query_scalar("SHOW statement_timeout")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    assert_eq!(shown, "400ms");
    let shown: String = sqlx::query_scalar("SHOW lock_timeout")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    assert_eq!(shown, "300ms");

    // A statement that runs past the limit is cancelled by the database (57014), not left to run.
    let started = std::time::Instant::now();
    let error = sqlx::query("SELECT pg_sleep(5)")
        .execute(&mut conn)
        .await
        .expect_err("the statement is cancelled");
    assert_eq!(sqlstate(&error).as_deref(), Some("57014"), "{error}");
    assert!(started.elapsed().as_secs() < 3, "it ended at the limit");

    // A statement that waits for a lock another connection holds gives up (55P03). The row is one the app role may
    // write (no DDL, so this runs as the least-privileged role too), and is removed at the end.
    let mut holder = PgConnection::connect(&url).await.expect("connect");
    sqlx::query("DELETE FROM idempotency_keys WHERE actor = 't686'")
        .execute(&mut holder)
        .await
        .unwrap();
    sqlx::query("INSERT INTO idempotency_keys (actor, idem_key, fingerprint) VALUES ('t686', 't686-lock-key-000001', 'fp')")
        .execute(&mut holder)
        .await
        .unwrap();
    let mut tx = holder.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM idempotency_keys WHERE actor = 't686' FOR UPDATE")
        .execute(&mut *tx)
        .await
        .unwrap();
    let started = std::time::Instant::now();
    let error = sqlx::query("SELECT 1 FROM idempotency_keys WHERE actor = 't686' FOR UPDATE")
        .execute(&mut conn)
        .await
        .expect_err("the lock wait gives up");
    assert_eq!(sqlstate(&error).as_deref(), Some("55P03"), "{error}");
    assert!(started.elapsed().as_secs() < 3, "it ended at the limit");
    tx.rollback().await.unwrap();
    sqlx::query("DELETE FROM idempotency_keys WHERE actor = 't686'")
        .execute(&mut holder)
        .await
        .unwrap();

    // A task, an import or a migration keeps no cap: the same sleep runs to its end.
    let task_url = server_url("400", "300", false);
    let mut task = PgConnection::connect(&task_url).await.expect("connect");
    let shown: String = sqlx::query_scalar("SHOW statement_timeout")
        .fetch_one(&mut task)
        .await
        .unwrap();
    assert_eq!(shown, "0");
    sqlx::query("SELECT pg_sleep(1)")
        .execute(&mut task)
        .await
        .expect("a task is not cut off");
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
/// WPM-R307, WPM-D246, WPM-T686: a real HTTP request that hits a row lock held by another
/// transaction ends promptly at the configured lock deadline instead of hanging.
async fn a_real_http_request_ends_at_the_lock_timeout_when_a_row_is_locked() {
    unsafe {
        std::env::set_var("DB_LOCK_TIMEOUT_MS", "250");
    }
    crate::requests::request_open(|request, ctx| async move {
        let org = super::an_org();
        let created: serde_json::Value = request
            .post("/api/requisitions")
            .json(&serde_json::json!({
                "organization_ref": org,
                "department": "engineering",
                "job_title": "Lock Timeout Probe",
                "headcount": 1,
                "salary_min_minor": 4_000_000,
                "salary_max_minor": 5_000_000,
                "salary_currency": "GBP",
            }))
            .await
            .json();
        let pid = created["pid"].as_str().unwrap().to_string();
        let parsed_pid = uuid::Uuid::parse_str(&pid).unwrap();

        // Hold a row lock on the requisition in a separate transaction.
        let mut holder = workforce_planning_management::db::pool(&ctx)
            .begin()
            .await
            .unwrap();
        sqlx::query("SELECT 1 FROM requisitions WHERE pid = $1 FOR UPDATE")
            .bind(parsed_pid)
            .execute(&mut *holder)
            .await
            .unwrap();

        let started = std::time::Instant::now();
        let res = request
            .post(&format!("/api/requisitions/{pid}/status"))
            .json(&serde_json::json!({ "to": "open" }))
            .await;
        let elapsed = started.elapsed();
        holder.rollback().await.unwrap();

        assert!(
            res.status_code().is_server_error(),
            "expected 5xx on lock timeout, got {}: {}",
            res.status_code(),
            res.text()
        );
        assert!(elapsed.as_secs() < 3, "request hung for {elapsed:?}");

        // The requisition remained in draft.
        let after: serde_json::Value = request
            .get(&format!("/api/requisitions/{pid}"))
            .await
            .json();
        assert_eq!(after["status"], "draft");
    })
    .await;
    unsafe {
        std::env::remove_var("DB_LOCK_TIMEOUT_MS");
    }
}
