//! The duplicate check under enforcement (WPM-R136, WPM-D87): an HR caller with a membership is
//! checked only against the organizations they can read, and is refused one they cannot.
//!
//! Its own test binary (the auth flag and policy are cached in process-wide `OnceLock`s). It runs
//! against the shipped reference policy.

use axa_test::prelude::*;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::SigningKey;
use rusty_paseto::core::{Footer, Key, Paseto, PasetoAsymmetricPrivateKey, Payload, Public, V4};
use serde_json::{Value, json};
use serial_test::serial;
use sha2::{Digest, Sha256};
use workforce_planning_management::app::App;

const ISSUER: &str = "authentication-service";
const AUDIENCE: &str = "main-x-service";
/// Throwaway Ed25519 seed — mints test tokens only, never a secret.
const SEED: [u8; 32] = [9; 32];

/// The published-key-set JSON + `kid` for the test key.
fn keys_and_kid() -> (Value, String) {
    let public = SigningKey::from_bytes(&SEED).verifying_key().to_bytes();
    let kid = URL_SAFE_NO_PAD.encode(Sha256::digest(public));
    let keys = json!({
        "keys": [{ "kty": "OKP", "crv": "Ed25519", "use": "sig",
                   "kid": kid, "x": URL_SAFE_NO_PAD.encode(public) }]
    });
    (keys, kid)
}

/// Mint a PASETO `v4.public` with a given `sub` and ABAC attributes.
fn sign_as(kid: &str, sub: &str, attrs: &[(&str, &[&str])]) -> String {
    let attrs_map: serde_json::Map<String, Value> = attrs
        .iter()
        .map(|(key, values)| ((*key).to_string(), json!(values)))
        .collect();
    let iat: i64 = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .expect("the clock is after 1970");
    let payload = json!({
        "sub": sub,
        "email": "person@example.com", "name": "Test Person",
        "iss": ISSUER, "aud": AUDIENCE,
        "exp": iat + 3_600, "iat": iat,
        "sid": "test-sid", "attrs": attrs_map,
    })
    .to_string();
    let keypair = SigningKey::from_bytes(&SEED).to_keypair_bytes();
    let key = Key::<64>::from(keypair);
    let private = PasetoAsymmetricPrivateKey::<V4, Public>::from(&key);
    let footer = format!(r#"{{"kid":"{kid}"}}"#);
    let mut builder = Paseto::<V4, Public>::builder();
    builder.set_payload(Payload::from(payload.as_str()));
    builder.set_footer(Footer::from(footer.as_str()));
    builder.try_sign(&private).expect("sign")
}

/// The matrix runs against **the shipped reference policy file**
/// (`config/abac-policy.reference.json`, WPM-G1) — so what the
/// runbook tells a deployment to mount is exactly what is verified:
/// svc/admin everything; `payroll=true` unmasked read; `hr=true`
/// write + masked read; `$sub` self-read unmasked; masked-read
/// fallback for every other authenticated caller.
const REFERENCE_POLICY_FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/config/abac-policy.reference.json"
);

/// One boot: two namesakes in two organizations. Under the reference policy only a token that may write asks at all, and an HR persona in the
/// token itself creates a worker in any organization, so it is told of a namesake in any, with no membership (WPM-T819). That a member is
/// answered from their own organization only is held in `enforcement_org_scope.rs`, under a policy that lets them ask.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
async fn an_hr_persona_is_told_of_a_namesake_in_any_organization() {
    let (keys, kid) = keys_and_kid();
    unsafe {
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH", "1");
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS",
            keys.to_string(),
        );
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE",
            REFERENCE_POLICY_FILE,
        );
    }
    let member = uuid::Uuid::new_v4();
    let bearer = |token: &str| format!("Bearer {token}");
    let as_member = bearer(&sign_as(&kid, &member.to_string(), &[]));
    let as_hr = bearer(&sign_as(&kid, "hr-user", &[("hr", &["true"])]));
    let machine = bearer(&sign_as(&kid, "svc-user", &[("svc", &["true"])]));
    let mine = format!("organization:{}", uuid::Uuid::new_v4());
    let theirs = format!("organization:{}", uuid::Uuid::new_v4());

    request::<App, _, _>(|request, _ctx| async move {
        let mut pids = Vec::new();
        for (org, number) in [(&mine, "DUP-1"), (&theirs, "DUP-2")] {
            let created = request
                .post("/api/workers")
                .add_header("authorization", machine.clone())
                .json(&json!({
                    "person_ref": format!("person:{}", uuid::Uuid::new_v4()),
                    "organization_ref": org, "worker_number": number,
                    "display_name": "Ada Lovelace", "employment_type": "permanent",
                    "department": "engineering", "job_title": "Engineer",
                    "hired_on": "2026-01-05",
                }))
                .await;
            assert_eq!(created.status_code(), 200, "{}", created.text());
            pids.push(created.json::<Value>()["pid"].as_str().unwrap().to_string());
        }
        let granted = request
            .post("/api/organization-memberships")
            .add_header("authorization", machine.clone())
            .json(&json!({
                "person_ref": format!("person:{member}"), "organization_ref": mine,
                "role": "hr_admin", "starts_on": "2026-01-01",
            }))
            .await;
        assert_eq!(granted.status_code(), 200, "{}", granted.text());

        let check_as = |token: &str, org: String| {
            let request = &request;
            let token = token.to_string();
            async move {
                request
                    .post("/api/workers/possible-duplicates")
                    .add_header("authorization", token)
                    .json(&json!({ "display_name": "Ada Lovelace", "organization_ref": org }))
                    .await
            }
        };
        for org in [&mine, &theirs] {
            let refused = check_as(&as_member, org.clone()).await;
            assert_eq!(refused.status_code(), 403, "{}", refused.text());
            let found = check_as(&as_hr, org.clone()).await;
            assert_eq!(found.status_code(), 200, "{}", found.text());
            for pid in &pids {
                assert!(found.text().contains(pid), "{}", found.text());
            }
        }
    })
    .await;
}
