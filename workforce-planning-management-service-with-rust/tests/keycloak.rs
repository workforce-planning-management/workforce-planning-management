//! The `keycloak` auth backend against a **real Keycloak** started by
//! Testcontainers (`spec/testcontainers-keycloak/index.md`).
//!
//! A throwaway Keycloak container imports `tests/keycloak/realm-wpm.json`
//! (realm `wpm`, public client `wpm-api` with the audience / realm-role /
//! group / `organization_ref` mappers `spec/auth.md` documents, plus the
//! users `hr-user`, `inspector-user` and `plain-user`). The test fetches real access tokens
//! with the password grant, points the service at the container's issuer
//! and JWKS, boots the app, and hits secured routes with those tokens.
//!
//! Its own test binary (not part of `tests/main.rs`) because the auth
//! `OnceLock`s are process-wide and must be set before the app boots.
//! Built only with `--no-default-features --features keycloak`.
//!
//! `#[ignore]`d: needs PostgreSQL (`DATABASE_URL`) **and** a container
//! runtime. This workspace uses Podman, not Docker — point Testcontainers
//! at the Podman socket and skip Ryuk (rootless Podman cannot run it):
//!
//! ```text
//! export DOCKER_HOST="unix://$(podman machine inspect \
//!     --format '{{.ConnectionInfo.PodmanSocket.Path}}')"
//! export TESTCONTAINERS_RYUK_DISABLED=true
//! cargo test --no-default-features --features keycloak \
//!     --test keycloak -- --ignored
//! ```

use serde_json::{Value, json};
use serial_test::serial;
use testcontainers::core::{IntoContainerPort, WaitFor};
use testcontainers::runners::AsyncRunner;
use testcontainers::{ContainerAsync, GenericImage, ImageExt};
use workforce_planning_management::app::App;

use axa_test::prelude::*;

/// Fully qualified and digest-pinned (Podman refuses short names; WPM-R330).
const KEYCLOAK_IMAGE: &str = "quay.io/keycloak/keycloak";
const KEYCLOAK_TAG: &str = "26.8.3";
const KEYCLOAK_DIGEST: &str =
    "sha256:d4b6ba7b426d96b94d4b47d631d6eaa435c86a4857785491522aec92c51bc222";
const REALM: &str = "wpm";
const CLIENT_ID: &str = "wpm-api";

const REALM_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/keycloak/realm-wpm.json");
const REFERENCE_POLICY_FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/config/abac-policy.reference.json"
);

/// Start Keycloak with the test realm imported; returns the container
/// (keep it alive for the test) and the realm's issuer URL.
async fn start_keycloak() -> (ContainerAsync<GenericImage>, String) {
    let realm = std::fs::read(REALM_FILE).expect("realm file");
    let tag_with_digest = format!("{KEYCLOAK_TAG}@{KEYCLOAK_DIGEST}");
    let container = GenericImage::new(KEYCLOAK_IMAGE, tag_with_digest.as_str())
        .with_exposed_port(8080.tcp())
        .with_wait_for(WaitFor::message_on_stdout("Listening on:"))
        .with_env_var("KC_BOOTSTRAP_ADMIN_USERNAME", "admin")
        .with_env_var("KC_BOOTSTRAP_ADMIN_PASSWORD", "admin")
        .with_copy_to("/opt/keycloak/data/import/realm-wpm.json", realm)
        .with_cmd(["start-dev", "--import-realm"])
        .start()
        .await
        .expect("start Keycloak (is the container runtime reachable?)");
    let host = container.get_host().await.expect("host");
    let port = container.get_host_port_ipv4(8080).await.expect("port");
    (container, format!("http://{host}:{port}/realms/{REALM}"))
}

/// A real access token for `username` (password grant, public client).
async fn token_for(issuer: &str, username: &str) -> String {
    // The test's own reqwest client: no rustls provider of its own, and two in this build (see `install_tls_provider`).
    workforce_planning_management::shared_cache::install_tls_provider();
    let response: Value = reqwest::Client::new()
        .post(format!("{issuer}/protocol/openid-connect/token"))
        .form(&[
            ("grant_type", "password"),
            ("client_id", CLIENT_ID),
            ("username", username),
            ("password", "password"),
        ])
        .send()
        .await
        .expect("token request")
        .json()
        .await
        .expect("token json");
    response["access_token"]
        .as_str()
        .unwrap_or_else(|| panic!("no access_token for {username}: {response}"))
        .to_string()
}

/// One claim of a token's payload as text, without checking the signature: for a test to see what Keycloak states.
fn token_claim(token: &str, name: &str) -> Option<String> {
    use base64::Engine as _;
    let payload = token.split('.').nth(1)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload)
        .ok()?;
    let claims: Value = serde_json::from_slice(&bytes).ok()?;
    match claims.get(name)? {
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`) and a container runtime (Podman)"]
async fn keycloak_tokens_gate_and_authorise() {
    let (_keycloak, issuer) = start_keycloak().await;
    let hr = token_for(&issuer, "hr-user").await;
    let plain = token_for(&issuer, "plain-user").await;
    let inspector = token_for(&issuer, "inspector-user").await;
    // WPM-R269, WPM-T579: the service is told to require the assurance class this Keycloak gives a password sign-in, read
    // from a real token, so every call below passes the check with a real token and a real claim. (That a token without
    // it is refused is pinned by the unit tests: one process holds one setting.)
    let acr = token_claim(&hr, "acr").expect("Keycloak states an acr on its access token");
    eprintln!(
        "Keycloak {KEYCLOAK_TAG} acr for a password sign-in: {acr}; amr: {:?}",
        token_claim(&hr, "amr")
    );

    // The auth OnceLocks read these on first use — set before boot.
    // `set_var` is `unsafe` in edition 2024; single-threaded setup step.
    unsafe {
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH", "1");
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH_CONTEXT",
            format!("amr:not-a-method-keycloak-states,acr:{acr}"),
        );
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_ISSUER", &issuer);
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_AUDIENCE", CLIENT_ID);
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_URL",
            format!("{issuer}/protocol/openid-connect/certs"),
        );
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE",
            REFERENCE_POLICY_FILE,
        );
    }

    request::<App, _, _>(|request, _ctx| async move {
        let bearer = |token: &str| format!("Bearer {token}");

        // Public allow-list stays open; protected routes need a token.
        assert_eq!(request.get("/_health/live").await.status_code(), 200);
        assert_eq!(request.get("/api/workers").await.status_code(), 401);
        assert_eq!(
            request
                .get("/api/workers")
                .add_header("authorization", "Bearer not.a.jwt")
                .await
                .status_code(),
            401,
            "a junk token is refused"
        );

        // A plain realm user (no `wpm-hr` role): reads allowed, writes 403.
        assert_eq!(
            request
                .get("/api/workers")
                .add_header("authorization", bearer(&plain))
                .await
                .status_code(),
            200
        );
        assert_eq!(
            request
                .post("/api/workers")
                .add_header("authorization", bearer(&plain))
                .json(&json!({ "person_ref": "person:x" }))
                .await
                .status_code(),
            403,
            "no hr role ⇒ no write"
        );

        // The `wpm-hr` realm role maps to `attrs.hr = ["true"]`: the
        // write passes the policy gate (the body is then judged on its
        // own merits — 422 for the incomplete payload, never 401/403).
        let status = request
            .post("/api/workers")
            .add_header("authorization", bearer(&hr))
            .json(&json!({ "person_ref": "person:x" }))
            .await
            .status_code();
        assert_ne!(status, 401, "a valid Keycloak token authenticates");
        assert_ne!(status, 403, "wpm-hr role authorises the write");

        // The `wpm-payroll-compliance-inspector` realm role maps to `attrs.payroll_compliance_inspector` (WPM-R316,
        // WPM-T746): the anonymous compliance run list and nothing else. A plain user is refused that list.
        let get = |path: &'static str, token: String| {
            let request = &request;
            async move {
                request
                    .get(path)
                    .add_header("authorization", format!("Bearer {token}"))
                    .await
                    .status_code()
            }
        };
        assert_eq!(get("/api/payroll-compliance/runs", inspector.clone()).await, 200);
        assert_eq!(get("/api/payroll-compliance/runs", plain.clone()).await, 403);
        for path in ["/api/workers", "/api/payroll-runs", "/api/directory", "/api/me"] {
            assert_eq!(get(path, inspector.clone()).await, 403, "{path}: an inspector reads nothing else");
        }
        assert_eq!(
            request
                .post("/api/payroll-runs")
                .add_header("authorization", bearer(&inspector))
                .json(&json!({ "organization_ref": "organization:00000000-0000-0000-0000-000000000001",
                               "period_start": "2026-07-01", "period_end": "2026-07-31" }))
                .await
                .status_code(),
            403,
            "an inspector writes nothing"
        );
    })
    .await;
}
