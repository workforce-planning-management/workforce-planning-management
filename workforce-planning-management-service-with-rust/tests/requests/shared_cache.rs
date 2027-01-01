//! The shared cache (WPM-D78): non-personal lookups only, fail open, invalidated when the data behind
//! them changes. The Redis provider is checked against a real server when `WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_URL` is set.

use serde_json::Value;
use serial_test::serial;
use workforce_planning_management::shared_cache::{self as cache, Namespace};

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A repeated ESCO search is answered from the cache (proved by changing the table underneath it),
// and invalidating the namespace, as the import does, makes the next search read the table again.
async fn an_esco_search_is_cached_until_the_catalogue_is_invalidated() {
    crate::requests::request_open(|request, ctx| async move {
        let tag = uuid::Uuid::new_v4().simple().to_string();
        let uri = format!("http://data.europa.eu/esco/occupation/{tag}");
        let term = format!("zzcache{}", &tag[..8]);
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "INSERT INTO esco_occupations (uri, label) VALUES ('{uri}', 'Test {term} keeper')"
        )))
        .execute(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        let search = || {
            let (request, term) = (&request, term.clone());
            async move {
                request
                    .get(&format!("/api/esco/occupations?q={term}"))
                    .await
                    .json::<Value>()
            }
        };
        assert_eq!(search().await.as_array().unwrap().len(), 1);
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "DELETE FROM esco_occupations WHERE uri = '{uri}'"
        )))
        .execute(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        assert_eq!(
            search().await.as_array().unwrap().len(),
            1,
            "the second search is the cached answer"
        );
        cache::invalidate(Namespace::EscoOccupations).await;
        assert_eq!(
            search().await.as_array().unwrap().len(),
            0,
            "after invalidation the table is read again"
        );
        // A validation failure is never cached as an answer.
        assert_eq!(
            request.get("/api/esco/occupations?q=a").await.status_code(),
            422
        );
        assert_eq!(
            request.get("/api/esco/occupations?q=a").await.status_code(),
            422
        );
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Namespaces do not see each other, and invalidating one leaves the others alone.
async fn namespaces_are_separate_and_invalidated_one_at_a_time() {
    crate::requests::request_open(|_request, _ctx| async move {
        let key = format!("k-{}", uuid::Uuid::new_v4().simple());
        cache::put(Namespace::OrganizationName, &key, "Org name").await;
        cache::put(Namespace::CourseName, &key, "Course name").await;
        assert_eq!(
            cache::get(Namespace::OrganizationName, &key)
                .await
                .as_deref(),
            Some("Org name")
        );
        assert_eq!(
            cache::get(Namespace::CourseName, &key).await.as_deref(),
            Some("Course name")
        );
        cache::invalidate(Namespace::OrganizationName).await;
        assert_eq!(cache::get(Namespace::OrganizationName, &key).await, None);
        assert_eq!(
            cache::get(Namespace::CourseName, &key).await.as_deref(),
            Some("Course name")
        );
        // An oversized value is not stored.
        let big = "x".repeat(cache::MAX_VALUE_BYTES + 1);
        cache::put(Namespace::CourseName, "big", &big).await;
        assert_eq!(cache::get(Namespace::CourseName, "big").await, None);
    })
    .await;
}

fn redis_url() -> Option<String> {
    std::env::var("WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_URL").ok()
}

async fn redis_cache(uri: &str) -> cache::Cache {
    cache::install_tls_provider();
    cache::Cache::redis(uri).expect("a Redis address")
}

#[tokio::test]
#[serial]
#[ignore = "requires Redis: set WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_URL, run with `cargo test --test main shared_cache -- --ignored`"]
// Against a real Redis: a value is shared between two handles (two instances), invalidation reaches
// both, and a Redis that is not there is a miss inside the time bound, never an error or a hang.
async fn redis_is_shared_between_instances_and_fails_open() {
    let Some(uri) = redis_url() else {
        eprintln!("WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_URL is not set; skipping");
        return;
    };
    let (a, b) = (redis_cache(&uri).await, redis_cache(&uri).await);
    let key = format!("k-{}", uuid::Uuid::new_v4().simple());
    cache::put_in(&a, Namespace::CourseName, &key, "Shared course").await;
    assert_eq!(
        cache::get_in(&b, Namespace::CourseName, &key)
            .await
            .as_deref(),
        Some("Shared course"),
        "the other instance sees it"
    );
    cache::invalidate_in(&b, Namespace::CourseName).await;
    assert_eq!(
        cache::get_in(&a, Namespace::CourseName, &key).await,
        None,
        "and so does the invalidation"
    );

    // Nothing listens on this port: every call is a miss, quickly.
    let down = cache::Cache::redis("redis://127.0.0.1:1");
    if let Ok(down) = down {
        let started = std::time::Instant::now();
        cache::put_in(&down, Namespace::CourseName, "k", "v").await;
        assert_eq!(cache::get_in(&down, Namespace::CourseName, "k").await, None);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(2),
            "bounded, not hung"
        );
    }
}
