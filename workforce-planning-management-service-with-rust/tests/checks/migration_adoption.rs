//! A database a `SeaORM` release migrated is adopted, not migrated again (WPM-D193): its `seaql_migrations` history is recorded
//! as applied, and only the newer migrations run.
//!
//! `#[ignore]`d: it needs PostgreSQL (`DATABASE_URL`, a role that may create a database). Run with
//! `cargo test --test main -- --ignored --test-threads=1`. It makes and drops its own database.

use std::borrow::Cow;

use sqlx::migrate::Migrator;
use sqlx::postgres::PgPoolOptions;
use sqlx::{Connection, Executor, PgConnection};
use workforce_planning_management::migrations::{MIGRATOR, REWORDED_AFTER_V0_1_4, up};

/// Where a SeaORM release stopped: the first this many migrations.
const STOPPED_AT: usize = 100;

fn admin_url() -> String {
    std::env::var("DATABASE_URL").expect("DATABASE_URL")
}

/// `admin_url` with its database name replaced.
fn url_for(name: &str) -> String {
    let admin = admin_url();
    let (base, _) = admin
        .rsplit_once('/')
        .expect("a database name in DATABASE_URL");
    format!("{base}/{name}")
}

#[tokio::test]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test main -- --ignored`"]
async fn a_seaorm_history_is_adopted_and_only_the_newer_migrations_run() {
    let name = format!(
        "wpm_adoption_{}",
        &uuid::Uuid::new_v4().simple().to_string()[..12]
    );
    let mut admin = PgConnection::connect(&admin_url()).await.expect("connect");
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&mut admin)
        .await
        .expect("create");
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url_for(&name))
        .await
        .expect("pool");

    // The schema a SeaORM release left at migration 100, with SeaORM's history and none of sqlx's.
    let first: Vec<_> = MIGRATOR.iter().take(STOPPED_AT).cloned().collect();
    let last_adopted = first.last().expect("migrations").version;
    let partial = Migrator {
        migrations: Cow::Owned(first.clone()),
        ..Migrator::DEFAULT
    };
    partial.run(&pool).await.expect("the first migrations");
    pool.execute("DROP TABLE _sqlx_migrations")
        .await
        .expect("drop sqlx's history");
    pool.execute(
        "CREATE TABLE seaql_migrations (version VARCHAR PRIMARY KEY, applied_at BIGINT NOT NULL)",
    )
    .await
    .expect("seaql_migrations");
    for m in &first {
        let v = m.version.to_string();
        sqlx::query("INSERT INTO seaql_migrations (version, applied_at) VALUES ($1, 0)")
            .bind(format!(
                "m{}_{}_{}",
                &v[..8],
                &v[8..],
                m.description.replace(' ', "_")
            ))
            .execute(&pool)
            .await
            .expect("history");
    }

    up(&pool).await.expect("adopt and migrate");

    let rows: Vec<(i64, i64, bool)> = sqlx::query_as(
        "SELECT version, execution_time, success FROM _sqlx_migrations ORDER BY version",
    )
    .fetch_all(&pool)
    .await
    .expect("history");
    assert_eq!(
        rows.len(),
        MIGRATOR.iter().count(),
        "every migration is recorded"
    );
    for (version, execution_time, success) in &rows {
        assert!(success, "{version}");
        // `sqlx` records a skipped migration with no execution time and one it ran with how long it took.
        if *version <= last_adopted {
            assert_eq!(*execution_time, -1, "{version} was adopted, not run again");
        } else {
            assert!(*execution_time >= 0, "{version} ran");
        }
    }
    // A second boot changes nothing.
    up(&pool).await.expect("again");
    let again: i64 = sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(again, i64::try_from(rows.len()).unwrap());

    pool.close().await;
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "DROP DATABASE {name} WITH (FORCE)"
    )))
    .execute(&mut admin)
    .await
    .expect("drop");
}

/// How many migrations v0.1.4 shipped.
const V0_1_4: usize = 133;

#[tokio::test]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test main -- --ignored`"]
async fn a_v0_1_4_database_is_upgraded() {
    let name = format!(
        "wpm_adoption_{}",
        &uuid::Uuid::new_v4().simple().to_string()[..12]
    );
    let mut admin = PgConnection::connect(&admin_url()).await.expect("connect");
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&mut admin)
        .await
        .expect("create");
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url_for(&name))
        .await
        .expect("pool");

    // What v0.1.4 left: its 133 migrations, five of them under their earlier checksums, and the webhook table's earlier rule.
    let shipped: Vec<_> = MIGRATOR.iter().take(V0_1_4).cloned().collect();
    Migrator {
        migrations: Cow::Owned(shipped),
        ..Migrator::DEFAULT
    }
    .run(&pool)
    .await
    .expect("v0.1.4's migrations");
    for (version, earlier) in REWORDED_AFTER_V0_1_4 {
        let changed = sqlx::query(
            "UPDATE _sqlx_migrations SET checksum = decode($1, 'hex') WHERE version = $2",
        )
        .bind(earlier)
        .bind(version)
        .execute(&pool)
        .await
        .expect("earlier checksum")
        .rows_affected();
        assert_eq!(changed, 1, "{version}");
    }
    sqlx::raw_sql(
        "ALTER TABLE webhook_subscriptions DROP CONSTRAINT webhook_subscriptions_secret_ref_check;
         ALTER TABLE webhook_subscriptions ADD CONSTRAINT webhook_subscriptions_secret_ref_check
             CHECK (secret_ref ~ '^WPM_WEBHOOK_SECRET_[A-Z0-9_]{1,60}$');
         INSERT INTO webhook_subscriptions (pid, name, url, kinds, secret_ref)
             VALUES (gen_random_uuid(), 'Payroll', 'https://hooks.example/wpm', ARRAY['worker_terminated'], 'WPM_WEBHOOK_SECRET_PAYROLL');
         INSERT INTO payroll_runs (pid, organization_ref, period_start, period_end, status, notes)
             VALUES (gen_random_uuid(), 'organization:a', '2026-07-01', '2026-07-31', 'draft', 'second'),
                    (gen_random_uuid(), 'organization:a', '2026-07-01', '2026-07-31', 'paid', 'first'),
                    (gen_random_uuid(), 'organization:b', '2026-07-01', '2026-07-31', 'draft', 'only');
         INSERT INTO workers (pid, person_ref, organization_ref, worker_number, display_name, status, employment_type, fte_percent,
                              department, job_title, salary_minor, salary_currency, hired_on)
             VALUES (gen_random_uuid(), 'person:a', 'organization:a', '1', 'a', 'active', 'permanent', 150, 'd', 't', NULL, NULL, '2026-01-05'),
                    (gen_random_uuid(), 'person:b', 'organization:a', '2', 'b', 'active', 'permanent', 100, 'd', 't', 1, NULL, '2026-01-05'),
                    (gen_random_uuid(), 'person:c', 'organization:a', '3', 'c', 'active', 'permanent', 100, 'd', 't', 1, 'GBP', '2026-01-05');",
    )
    .execute(&pool)
    .await
    .expect("v0.1.4's rows");

    // WPM-T851. Earlier schedulers could both send the same reminder.
    sqlx::query(
        "INSERT INTO notifications (pid, worker_pid, kind, body, data, read_at)
         SELECT gen_random_uuid(), w.pid, event.kind, 'reminder', event.data,
                CASE WHEN copy = 2 THEN now() END
         FROM workers w CROSS JOIN (VALUES
             ('on_call_reminder', jsonb_build_object('rota_pid', 'r', 'starts_on', '2026-12-28')),
             ('policy_due', jsonb_build_object('version_pid', 'v', 'due_on', '2026-12-28')),
             ('rota_added', '{}'::jsonb)
         ) event(kind, data) CROSS JOIN generate_series(1, 2) copy
         WHERE w.worker_number = '1' ORDER BY copy, event.kind",
    )
    .execute(&pool)
    .await
    .unwrap();

    up(&pool).await.expect("upgrade");

    check_reminder_history(&pool).await;

    let applied: i64 = sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations WHERE success")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(applied, i64::try_from(MIGRATOR.iter().count()).unwrap());
    let secret: String = sqlx::query_scalar("SELECT secret_ref FROM webhook_subscriptions")
        .fetch_one(&pool)
        .await
        .expect("subscription");
    assert_eq!(
        secret,
        "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_PAYROLL"
    );
    // Two runs for one month: the paid one keeps it, the other is marked and nothing is deleted (WPM-R322).
    let runs: Vec<(String, bool)> =
        sqlx::query_as("SELECT notes, repeats_month FROM payroll_runs ORDER BY id")
            .fetch_all(&pool)
            .await
            .expect("runs");
    assert_eq!(
        runs,
        [
            ("second".to_string(), true),
            ("first".to_string(), false),
            ("only".to_string(), false)
        ]
    );

    // Figures a hire once stored outside the worker rules are marked and stay writable; a new row outside them is refused (WPM-R324).
    let marked: Vec<(String, bool)> =
        sqlx::query_as("SELECT worker_number, figures_before_rules FROM workers ORDER BY id")
            .fetch_all(&pool)
            .await
            .expect("workers");
    assert_eq!(
        marked,
        [
            ("1".to_string(), true),
            ("2".to_string(), true),
            ("3".to_string(), false)
        ]
    );
    sqlx::query("UPDATE workers SET display_name = 'erased'")
        .execute(&pool)
        .await
        .expect("a marked row is still writable");
    for figures in [
        "fte_percent = 101",
        "salary_minor = -1",
        "salary_currency = NULL",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE workers SET {figures} WHERE worker_number = '3'"
        )))
        .execute(&pool)
        .await
        .expect_err("figures outside the rules are refused");
    }

    // Any other difference still stops the boot.
    sqlx::query("UPDATE _sqlx_migrations SET checksum = '\\x00' WHERE version = $1")
        .bind(REWORDED_AFTER_V0_1_4[0].0)
        .execute(&pool)
        .await
        .expect("a checksum no release wrote");
    up(&pool).await.expect_err("an unknown wording is refused");

    pool.close().await;
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "DROP DATABASE {name} WITH (FORCE)"
    )))
    .execute(&mut admin)
    .await
    .expect("drop");
}

#[tokio::test]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test main -- --ignored`"]
async fn a_seaorm_history_with_a_gap_stops_the_boot() {
    let name = format!(
        "wpm_adoption_{}",
        &uuid::Uuid::new_v4().simple().to_string()[..12]
    );
    let mut admin = PgConnection::connect(&admin_url()).await.expect("connect");
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&mut admin)
        .await
        .expect("create");
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url_for(&name))
        .await
        .expect("pool");
    pool.execute(
        "CREATE TABLE seaql_migrations (version VARCHAR PRIMARY KEY, applied_at BIGINT NOT NULL)",
    )
    .await
    .expect("seaql_migrations");
    pool.execute("INSERT INTO seaql_migrations VALUES ('m20220101_000001_workers', 0), ('m20220101_000003_workforce', 0)")
        .await
        .expect("history");

    let error = up(&pool).await.expect_err("a gap is refused");
    assert!(
        error.to_string().contains("m20220101_000003_workforce"),
        "{error}"
    );
    let ran: bool = sqlx::query_scalar("SELECT to_regclass('workers') IS NOT NULL")
        .fetch_one(&pool)
        .await
        .expect("check");
    assert!(!ran, "nothing was migrated");

    pool.close().await;
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "DROP DATABASE {name} WITH (FORCE)"
    )))
    .execute(&mut admin)
    .await
    .expect("drop");
}

/// A service that migrates when it starts does so on connections that carry a request's limits. The migrations are not held to them
/// (WPM-T791): with a limit of one millisecond, none of the larger ones could finish.
#[tokio::test]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test main -- --ignored`"]
async fn a_start_migrates_without_the_limits_of_a_request() {
    let name = format!(
        "wpm_adoption_{}",
        &uuid::Uuid::new_v4().simple().to_string()[..12]
    );
    let mut admin = PgConnection::connect(&admin_url()).await.expect("connect");
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&mut admin)
        .await
        .expect("create");
    let limited = url_for(&name)
        .parse::<sqlx::postgres::PgConnectOptions>()
        .expect("options")
        .options([("statement_timeout", "1"), ("lock_timeout", "1")]);
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(limited)
        .await
        .expect("pool");
    let slow = pool.execute("SELECT pg_sleep(0.2)").await;
    assert!(slow.is_err(), "the limit is in force on the server's pool");
    up(&pool).await.expect("migrate");
    // The server's own connections keep their limits.
    let limit: String = sqlx::query_scalar("SHOW statement_timeout")
        .fetch_one(&pool)
        .await
        .expect("limit");
    assert_eq!(limit, "1ms");
    pool.close().await;
    let mut check = PgConnection::connect(&url_for(&name)).await.expect("check");
    let applied: i64 = sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations WHERE success")
        .fetch_one(&mut check)
        .await
        .expect("count");
    assert_eq!(applied, i64::try_from(MIGRATOR.iter().count()).unwrap());
    check.close().await.expect("close");
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "DROP DATABASE {name} WITH (FORCE)"
    )))
    .execute(&mut admin)
    .await
    .expect("drop");
}

/// Historical repeats retain their read state. Only the event references identify a new reminder.
async fn check_reminder_history(pool: &sqlx::PgPool) {
    let history: Vec<(bool, bool)> = sqlx::query_as(
        "SELECT repeats_reminder, read_at IS NOT NULL FROM notifications ORDER BY id",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(
        history,
        [
            (false, false),
            (false, false),
            (false, false),
            (true, true),
            (true, true),
            (false, true)
        ]
    );
    // Only an ordinary notification can be repeated. Changing a due date alone is the same policy version.
    let inserted: Vec<String> = sqlx::query_scalar(
        "INSERT INTO notifications (pid, worker_pid, kind, body, data)
         SELECT gen_random_uuid(), worker_pid, kind, 'again',
                CASE WHEN kind = 'policy_due' THEN data || jsonb_build_object('due_on', '2026-12-31') ELSE data END
         FROM notifications WHERE read_at IS NULL ON CONFLICT DO NOTHING RETURNING kind",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(inserted, ["rota_added"]);
    let other_events = sqlx::query(
        "INSERT INTO notifications (pid, worker_pid, kind, body, data)
         SELECT gen_random_uuid(), worker_pid, kind, 'another event', data || changes
         FROM notifications JOIN (VALUES
             ('on_call_reminder', jsonb_build_object('rota_pid', 's')),
             ('on_call_reminder', jsonb_build_object('starts_on', '2027-01-04')),
             ('policy_due', jsonb_build_object('version_pid', 'w'))
         ) event(kind, changes) USING (kind)
         WHERE read_at IS NULL",
    )
    .execute(pool)
    .await
    .unwrap();
    assert_eq!(other_events.rows_affected(), 3);
}
