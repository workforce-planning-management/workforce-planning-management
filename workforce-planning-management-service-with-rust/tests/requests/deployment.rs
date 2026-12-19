//! One deployment, one database (WPM-R277, WPM-D220, WPM-T603): what the start-up check, the first binding and the rename
//! do against a real database. The decision table itself is unit-tested in the domain crate.

use serial_test::serial;
use workforce_planning_management::deployment::{self, Decision};

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`)"]
async fn a_database_is_bound_to_one_deployment_and_refuses_another() {
    crate::requests::request_open(|_request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let audits = |action: &'static str| async move {
            sqlx::query_scalar::<_, Option<String>>(sqlx::AssertSqlSafe(format!(
                "SELECT snapshot::text FROM audit_logs WHERE entity = 'deployment' AND action = '{action}' ORDER BY id DESC LIMIT 1"
            )))
            .fetch_optional(pool)
            .await
            .unwrap()
            .flatten()
        };
        let bound_count = || async move {
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM audit_logs WHERE entity = 'deployment' AND action = 'deployment_bound'")
                .fetch_one(pool)
                .await
                .unwrap()
        };
        let before = bound_count().await;

        // ── A database bound to no deployment. ──
        assert_eq!(deployment::stored(pool).await.unwrap(), None);
        assert_eq!(deployment::check(pool, None, false).await, Ok(Decision::Warn));
        let production = deployment::check(pool, None, true).await.unwrap_err();
        assert!(production.contains("WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID") && production.contains("production"), "{production}");
        assert_eq!(deployment::check(pool, Some("acme-a"), true).await, Ok(Decision::Bind));
        assert_eq!(deployment::stored(pool).await.unwrap(), None, "the check writes nothing");
        // A rename does not bind an unbound database.
        assert!(deployment::rename(pool, "acme-a", "acme-b").await.is_err());
        assert_eq!(deployment::stored(pool).await.unwrap(), None);

        // ── The first start binds, once, and says so in the audit trail. ──
        assert!(deployment::bind(pool, "Not A Name").await.is_err());
        deployment::bind(pool, "acme-a").await.unwrap();
        assert_eq!(deployment::stored(pool).await.unwrap().as_deref(), Some("acme-a"));
        assert_eq!(bound_count().await, before + 1);
        assert!(audits("deployment_bound").await.unwrap().contains("acme-a"));
        // A second instance of the same deployment starting at the same moment: the same binding, no second entry.
        deployment::bind(pool, "acme-a").await.unwrap();
        assert_eq!(bound_count().await, before + 1);
        // Another deployment racing to bind is refused, and the name stands.
        let lost = deployment::bind(pool, "acme-b").await.unwrap_err();
        assert!(lost.contains("acme-a") && lost.contains("acme-b") && lost.contains("does not start"), "{lost}");
        assert_eq!(deployment::stored(pool).await.unwrap().as_deref(), Some("acme-a"));

        // ── Every later start. ──
        assert_eq!(deployment::check(pool, Some("acme-a"), true).await, Ok(Decision::Start));
        let other = deployment::check(pool, Some("acme-b"), false).await.unwrap_err();
        assert!(other.contains("`acme-a`") && other.contains("`acme-b`"), "it names both deployments: {other}");
        assert!(other.contains("nothing was migrated") && other.contains("does not start"), "{other}");
        assert!(!other.contains("postgres") && !other.contains("://"), "never a connection string: {other}");
        // With no name, in every environment.
        for production in [false, true] {
            let unnamed = deployment::check(pool, None, production).await.unwrap_err();
            assert!(unnamed.contains("is not set") && unnamed.contains("`acme-a`"), "{unnamed}");
        }
        // The database refuses what the rule refuses: no second row, no name that is not one.
        for forbidden in [
            "INSERT INTO deployment (only_row, name) VALUES (false, 'acme-z')",
            "INSERT INTO deployment (name) VALUES ('acme-z')",
            "UPDATE deployment SET name = 'Not A Name'",
            "UPDATE deployment SET name = ''",
        ] {
            assert!(sqlx::query(forbidden).execute(pool).await.is_err(), "{forbidden}");
        }

        // ── The rename is deliberate. ──
        let wrong = deployment::rename(pool, "acme-b", "acme-c").await.unwrap_err();
        assert!(wrong.contains("--from") && wrong.contains("nothing was changed"), "{wrong}");
        assert!(deployment::rename(pool, "acme-a", "Not A Name").await.is_err());
        assert_eq!(deployment::stored(pool).await.unwrap().as_deref(), Some("acme-a"));
        assert_eq!(audits("deployment_renamed").await, None, "a refused rename leaves no entry");
        deployment::rename(pool, "acme-a", "acme-b").await.unwrap();
        assert_eq!(deployment::stored(pool).await.unwrap().as_deref(), Some("acme-b"));
        let entry = audits("deployment_renamed").await.unwrap();
        assert!(entry.contains("acme-a") && entry.contains("acme-b"), "{entry}");
        // The old name no longer starts; the new one does.
        assert!(deployment::check(pool, Some("acme-a"), false).await.is_err());
        assert_eq!(deployment::check(pool, Some("acme-b"), false).await, Ok(Decision::Start));

        // Leave the shared test database unbound for the suites that follow.
        sqlx::query("DELETE FROM deployment").execute(pool).await.unwrap();
    })
    .await;
}
