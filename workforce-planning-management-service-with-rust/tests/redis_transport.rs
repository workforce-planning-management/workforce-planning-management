//! WPM-T852. The private Redis fixture is started by scripts/test-redis-transport.sh.
//! Separate processes keep the client's cached trust roots apart.

use workforce_planning_management::shared_cache::{self as cache, Namespace};

fn required(name: &str) -> String {
    std::env::var(name)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| panic!("missing {name}, run scripts/test-redis-transport.sh"))
}

fn fixture(suffix: &str) -> String {
    let uri = required(&format!(
        "WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_{suffix}_URL"
    ));
    assert!(
        uri.starts_with("rediss://") && !uri.contains('#'),
        "expected a verified TLS URL"
    );
    assert!(std::path::Path::new(&required("SSL_CERT_FILE")).is_file());
    cache::install_tls_provider();
    uri
}

async fn round_trip(uri: &str) {
    let handle = cache::Cache::redis(uri).expect("valid fixture URL");
    let key = uuid::Uuid::new_v4().to_string();
    cache::put_in(&handle, Namespace::OrganizationName, &key, "Org via Redis").await;
    assert_eq!(
        cache::get_in(&handle, Namespace::OrganizationName, &key)
            .await
            .as_deref(),
        Some("Org via Redis")
    );
    assert_eq!(
        cache::get_in(&handle, Namespace::OrganizationName, "other").await,
        None
    );
}

async fn refused(uri: &str) {
    let handle = cache::Cache::redis(uri).expect("valid fixture URL");
    let key = uuid::Uuid::new_v4().to_string();
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        cache::put_in(&handle, Namespace::CourseName, &key, "Course").await;
        assert_eq!(
            cache::get_in(&handle, Namespace::CourseName, &key).await,
            None
        );
    })
    .await
    .expect("a refusal is a bounded cache miss");
}

#[tokio::test]
#[ignore = "requires the trusted Redis fixture from scripts/test-redis-transport.sh"]
async fn redis_transport_accepts_trusted_and_requires_password() {
    let good = fixture("AUTH");
    let wrong = fixture("WRONG_PASSWORD");
    let none = fixture("NO_PASSWORD");
    let tls = fixture("TLS");
    round_trip(&good).await;
    refused(&wrong).await;
    refused(&none).await;
    round_trip(&tls).await;
}

#[tokio::test]
#[ignore = "requires the untrusted Redis fixture from scripts/test-redis-transport.sh"]
async fn redis_transport_refuses_untrusted() {
    let uri = fixture("TLS");
    refused(&uri).await;
}
