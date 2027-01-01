//! Request-level test suites: the hire journey + worker lifecycle
//! in [`hr`], the time / leave / shift flows in [`workforce`], the
//! payroll derivation in [`payroll`], the L&D surface in [`learning`],
//! the aptitude / personality / psychometric / selection tests in
//! [`assessments`], and the talent-strategy surface (development plans,
//! pipelines, early careers, workforce intelligence) in [`talent`].

use jiff::Timestamp;
mod adjustments;
mod ai_register;
mod allocations;
mod analysis_signals;
mod announcements;
mod appraisals;
mod assessments;
mod assignments;
mod audit_chain;
mod audit_export;
mod bargaining;
mod capacity;
mod change;
mod concern_routes;
mod concurrent_writes;
mod consultations;
mod contacts;
mod coverage_evidence;
mod cpd_overview;
mod cpd_requirements;
mod crosswalk;
mod database_deadlines;
mod deployment;
mod development;
mod directory_paging;
mod duplicates;
mod ending;
mod engagements;
mod equipment;
mod erasure_complete;
mod erasure_replay;
mod ergonomics;
mod escalations;
mod expenses;
mod extractors;
mod financial_planning;
mod grades;
mod health_detail;
mod hr;
mod human_capital;
mod idempotency;
mod intelligence_overview;
mod job_levels;
mod jurisdictions;
mod learning;
mod lists;
mod lms_links;
mod mandatory_learning;
mod mcp;
mod mobility;
mod movements;
mod org_shape;
mod organizations;
mod pagination;
mod pay_assessment;
mod pay_information;
mod pay_positions;
mod pay_range;
mod pay_scales;
mod pay_transparency;
mod payroll;
mod phone_forms;
mod plan_views;
mod planning_followups;
mod plpgsql_check;
mod policies;
mod policy_loading;
mod positions;
mod privacy;
mod problem;
mod qualifications;
mod removals;
mod rotas;
mod scale;
mod scim;
mod seed_task;
mod sfia_import;
mod shared_cache;
mod skill_gaps;
mod statutory_defaults;
mod talent;
mod tolerances;
mod webhooks;
mod wellbeing;
mod workforce;
mod workforce_analysis;

/// A fresh synthetic `person:` URN.
pub fn a_person() -> String {
    format!("person:{}", uuid::Uuid::new_v4())
}

/// A fresh synthetic `organization:` URN.
/// Give `org` a working-time profile under the code `code` (`(weeks, ceiling minutes, rest minutes)`, `example` rows from
/// 2000-01-01) and record `workers` as working there (WPM-D144, WPM-T380). Returns nothing; each call asserts success.
pub async fn working_time_profile(
    request: &axa_test::TestServer,
    org: &str,
    code: &str,
    (weeks, ceiling, rest): (i64, i64, i64),
    workers: &[&str],
) {
    for (key, value) in [
        ("working_time.reference_weeks", weeks),
        ("working_time.max_average_weekly_minutes", ceiling),
        ("working_time.min_daily_rest_minutes", rest),
    ] {
        request
            .post("/api/jurisdiction-parameters")
            .json(&serde_json::json!({
                "organization_ref": org, "code": code, "key": key, "value": value,
                "effective_from": "2000-01-01", "source": "synthetic test profile", "status": "example",
            }))
            .await
            .assert_status_ok();
    }
    for worker in workers {
        request
            .put(&format!("/api/workers/{worker}"))
            .json(&serde_json::json!({ "work_jurisdiction": code }))
            .await
            .assert_status_ok();
    }
}

pub fn an_org() -> String {
    format!("organization:{}", uuid::Uuid::new_v4())
}

/// A fresh synthetic `worker:` URN.
pub fn a_worker() -> String {
    format!("worker:{}", uuid::Uuid::new_v4())
}

/// A JSON value as text with its random ids and its timestamps blanked, for a test that checks the text
/// carries no figure: a figure such as "5500" can occur by chance inside a UUID (it did, in CI on 2026-10-30)
/// or a timestamp, and that is not a leak.
pub fn text_without_ids(value: &serde_json::Value) -> String {
    fn blank(v: &serde_json::Value) -> serde_json::Value {
        match v {
            serde_json::Value::String(s)
                if uuid::Uuid::parse_str(s).is_ok() || s.parse::<Timestamp>().is_ok() =>
            {
                serde_json::Value::String(String::new())
            }
            serde_json::Value::Array(a) => serde_json::Value::Array(a.iter().map(blank).collect()),
            serde_json::Value::Object(o) => {
                serde_json::Value::Object(o.iter().map(|(k, v)| (k.clone(), blank(v))).collect())
            }
            other => other.clone(),
        }
    }
    serde_json::to_string(&blank(value)).unwrap_or_default()
}

/// Create one active worker (no onboarding gate: the status stays
/// `onboarding` unless a test activates it). Expands to a value
/// (`String`, the worker pid), await it like a function call.
///
/// A macro, not a function: the `request` handed to each test by
/// the test harness's `request()` helper is an `axa_test`-pinned
/// `axa_test::TestServer` — a type this crate cannot name directly
/// without pulling in that exact same `axum-test` version as a direct
/// dependency (defeating the point of tracking a newer one for the
/// dev-dependency's own sake). Expanding inline sidesteps naming the
/// type at all; the actual value's type is inferred at each call site.
macro_rules! seed_worker {
    ($request:expr, $org:expr, $number:expr, $salary_minor:expr) => {
        async {
            let request = $request;
            let org = $org;
            let number = $number;
            let salary_minor: Option<i64> = $salary_minor;
            let body = serde_json::json!({
                "person_ref": $crate::requests::a_person(),
                "organization_ref": org,
                "worker_number": number,
                "display_name": format!("Test Worker {number}"),
                "employment_type": "permanent",
                "department": "engineering",
                "job_title": "Engineer",
                "salary_minor": salary_minor,
                "salary_currency": salary_minor.map(|_| "GBP"),
                "hired_on": "2026-01-05",
            });
            let created: serde_json::Value =
                request.post("/api/workers").json(&body).await.json();
            created["pid"].as_str().expect("worker pid").to_string()
        }
    };
}
pub(crate) use seed_worker;

/// Activate a worker (no mandatory onboarding items exist in the
/// test flows unless a test adds them). Same macro rationale as
/// [`seed_worker`].
macro_rules! activate {
    ($request:expr, $pid:expr) => {
        async {
            let request = $request;
            let pid = $pid;
            let response = request
                .post(&format!("/api/workers/{pid}/status"))
                .json(&serde_json::json!({ "to": "active" }))
                .await;
            assert_eq!(response.status_code(), 200, "activate {pid}");
        }
    };
}
pub(crate) use activate;

/// Boot the app and run `callback` with sign-in enforcement and rate limits
/// **explicitly off**. Enforcement is on by default (WPM-D52), so every suite that is not
/// about authentication says so here. The flag is read once per process, so
/// it is set before the first boot; the auth behaviour itself is covered by
/// the `enforcement*` and `keycloak` test binaries, each in its own process.
#[allow(clippy::future_not_send)]
pub async fn request_open<F, Fut>(callback: F)
where
    F: FnOnce(axa_test::TestServer, axa::AppContext) -> Fut,
    Fut: std::future::Future<Output = ()>,
{
    static OPEN: std::sync::Once = std::sync::Once::new();
    OPEN.call_once(|| {
        // `set_var` is `unsafe` in edition 2024; this runs once, before any
        // boot reads the flag.
        unsafe {
            std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH", "0");
            // The suites share one caller bucket; the limiter has its own
            // test binary (`tests/security.rs`).
            std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_RATE_LIMIT_PER_MINUTE", "0");
            std::env::set_var(
                "WORKFORCE_PLANNING_MANAGEMENT_RATE_LIMIT_SENSITIVE_PER_MINUTE",
                "0",
            );
        };
    });
    axa_test::prelude::request::<workforce_planning_management::app::App, _, _>(callback).await;
}

/// Run set-up DDL for a test (a trigger that refuses audit rows, and its removal). The runtime database role may not change the schema,
/// so the least-privilege drill (`scripts/verify-db-roles.sh`, WPM-R123) sets `WORKFORCE_PLANNING_MANAGEMENT_TEST_DDL_URL` to the schema owner's URL and the DDL
/// goes through that connection; everywhere else it goes through the test's own connection.
pub(crate) async fn ddl(ctx: &axa::AppContext, sql: &str) {
    match std::env::var("WORKFORCE_PLANNING_MANAGEMENT_TEST_DDL_URL")
        .ok()
        .filter(|u| !u.trim().is_empty())
    {
        Some(url) => {
            use sqlx::Connection;
            let mut owner = sqlx::PgConnection::connect(&url)
                .await
                .expect("the schema owner's connection");
            sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
                .execute(&mut owner)
                .await
                .expect("the DDL runs as the schema owner");
            owner
                .close()
                .await
                .expect("the schema owner's connection closes");
        }
        None => {
            sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
                .execute(workforce_planning_management::db::pool(ctx))
                .await
                .expect("the DDL runs");
        }
    }
}

/// WPM-T851. Let both jobs finish reading, then release both inserts together.
/// A SHARE lock permits the old history lookup but blocks the writes.
async fn race_reminders<F>(ctx: &axa::AppContext, run: impl Fn() -> F)
where
    F: std::future::Future<Output = axa::Result<usize>>,
{
    let mut tx = workforce_planning_management::db::pool(ctx)
        .begin()
        .await
        .unwrap();
    sqlx::query("LOCK TABLE notifications IN SHARE MODE")
        .execute(&mut *tx)
        .await
        .unwrap();
    let (first, second, ()) = tokio::join!(run(), run(), async {
        wait_for_blocked_clients(&mut tx, 2).await;
        tx.commit().await.unwrap();
    });
    let mut sent = [first.unwrap(), second.unwrap()];
    sent.sort_unstable();
    assert_eq!(sent, [0, 1], "only the inserting job counts the reminder");
}

/// Count only clients waiting for this connection's lock. Other requests and
/// parallel suites on the same PostgreSQL server cannot release the test early.
async fn wait_for_blocked_clients(connection: &mut sqlx::PgConnection, expected: i64) {
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let waiting: i64 = sqlx::query_scalar(
                "SELECT count(DISTINCT pid) FROM pg_locks
                 WHERE NOT granted AND pg_backend_pid() = ANY(pg_blocking_pids(pid))",
            )
            .fetch_one(&mut *connection)
            .await
            .unwrap();
            if waiting == expected {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the expected clients reached the held lock");
}
