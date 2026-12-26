//! Every PL/pgSQL routine the migrations define is checked statically with `plpgsql_check` (WPM-T690): the audit chain, the position
//! history and the rest. The extension is in the test database image under `postgres-check/`; on the stock image the test says so and
//! passes, unless `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_PLPGSQL_CHECK=1` (the CI job that builds the checked image), when a missing
//! extension fails it.

use serial_test::serial;

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn every_plpgsql_routine_passes_plpgsql_check() {
    crate::requests::request_open(|_request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let required = std::env::var("WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_PLPGSQL_CHECK").is_ok_and(|v| v == "1");
        if sqlx::query("CREATE EXTENSION IF NOT EXISTS plpgsql_check").execute(pool).await.is_err() {
            assert!(!required, "plpgsql_check is required here and the database image does not have it");
            eprintln!("plpgsql_check is not in this database image (see postgres-check/Containerfile): not checked");
            return;
        }
        // Each routine with the table of one trigger that uses it (a trigger function is checked against its table).
        let routines: Vec<(String, Option<i64>, i64)> = sqlx::query_as(
            "SELECT p.oid::regprocedure::text,
                    (SELECT t.tgrelid::bigint FROM pg_trigger t WHERE t.tgfoid = p.oid AND NOT t.tgisinternal LIMIT 1),
                    p.oid::bigint
               FROM pg_proc p
               JOIN pg_language l ON l.oid = p.prolang AND l.lanname = 'plpgsql'
               JOIN pg_namespace n ON n.oid = p.pronamespace AND n.nspname = 'public'
              ORDER BY 1",
        )
        .fetch_all(pool)
        .await
        .unwrap();
        assert!(routines.len() >= 8, "the migrations define their routines: {}", routines.len());
        let mut findings = Vec::new();
        for (name, relid, oid) in &routines {
            let rows: Vec<(String, String)> = sqlx::query_as(
                "SELECT level, message FROM plpgsql_check_function_tb($1::oid::regprocedure, COALESCE($2::bigint::oid::regclass, 0::regclass))
                  WHERE level IN ('error')",
            )
            .bind(oid)
            .bind(relid)
            .fetch_all(pool)
            .await
            .unwrap_or_else(|e| panic!("{name}: {e}"));
            findings.extend(rows.into_iter().map(|(level, message)| format!("{name}: {level}: {message}")));
        }
        assert!(findings.is_empty(), "{} routine(s) checked, findings:\n{}", routines.len(), findings.join("\n"));
        eprintln!("{} PL/pgSQL routines checked, no errors", routines.len());
    })
    .await;
}
