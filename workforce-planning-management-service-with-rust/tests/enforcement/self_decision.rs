//! Nobody decides their own request: a caller who may decide for others is still refused on their own time entry, leave and
//! adjustment request, and someone else may then decide it. Nor do they set their own pay or employment status (WPM-D315).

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

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
async fn nobody_decides_their_own_request() {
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
    let person = uuid::Uuid::new_v4();
    let bearer = |t: String| format!("Bearer {t}");
    // The worker is also an HR officer, so the policy lets them write; only the self rule can refuse.
    let own = bearer(sign_as(&kid, &person.to_string(), &[("hr", &["true"])]));
    let other = bearer(sign_as(&kid, "hr-colleague", &[("hr", &["true"])]));
    let svc = bearer(sign_as(&kid, "svc-user", &[("svc", &["true"])]));

    request::<App, _, _>(|request, _ctx| async move {
        let post = |url: String, token: String, body: Value| {
            let request = &request;
            async move {
                request
                    .post(&url)
                    .add_header("authorization", token)
                    .json(&body)
                    .await
            }
        };
        let org = format!("organization:{}", uuid::Uuid::new_v4());
        let made = post(
            "/api/workers".into(),
            svc.clone(),
            json!({
                "person_ref": format!("person:{person}"), "organization_ref": org,
                "worker_number": "SELF-1", "display_name": "Test Worker",
                "employment_type": "permanent", "department": "engineering",
                "job_title": "Engineer", "hired_on": "2023-01-05",
            }),
        )
        .await;
        assert_eq!(made.status_code(), 200, "{}", made.text());
        let worker = made.json::<Value>()["pid"].as_str().unwrap().to_string();
        post(format!("/api/workers/{worker}/status"), svc.clone(), json!({ "to": "active" }))
            .await
            .assert_status_ok();

        let create = |path: &str, body: Value| {
            let url = format!("/api/workers/{worker}/{path}");
            let (post, svc) = (&post, svc.clone());
            async move {
                let r = post(url, svc, body).await;
                assert_eq!(r.status_code(), 200, "{}", r.text());
                r.json::<Value>()["pid"].as_str().unwrap().to_string()
            }
        };
        let time = create("time-entries", json!({ "worked_on": "2026-07-06", "minutes": 60 })).await;
        let leave = create(
            "leave-requests",
            json!({ "kind": "sick", "start_on": "2099-08-03", "end_on": "2099-08-03" }),
        )
        .await;
        let adjustment = create(
            "adjustment-requests",
            json!({ "category": "quieter_workspace", "barrier": "b", "impact": "i", "adjustment": "a" }),
        )
        .await;

        let decisions = [
            (format!("/api/time-entries/{time}/approve"), json!({})),
            (format!("/api/leave-requests/{leave}/approve"), json!({})),
            (format!("/api/adjustment-requests/{adjustment}/status"), json!({ "to": "agreed" })),
        ];
        for (url, body) in &decisions {
            let r = post(url.clone(), own.clone(), body.clone()).await;
            assert_eq!(r.status_code(), 403, "own decision {url}: {}", r.text());
        }
        for (url, body) in &decisions {
            let r = post(url.clone(), other.clone(), body.clone()).await;
            assert_eq!(r.status_code(), 200, "a colleague's decision {url}: {}", r.text());
        }
        // Marking one's own agreed adjustment as in place is a decision too.
        let url = format!("/api/adjustment-requests/{adjustment}/status");
        let r = post(url.clone(), own.clone(), json!({ "to": "in_place" })).await;
        assert_eq!(r.status_code(), 403, "own in_place: {}", r.text());
        post(url, other.clone(), json!({ "to": "in_place" })).await.assert_status_ok();

        // Nobody sets their own pay or moves their own employment status; a colleague may, and other details stay theirs to write.
        let record = format!("/api/workers/{worker}");
        let put = |token: String, body: Value| {
            let (request, record) = (&request, record.clone());
            async move { request.put(&record).add_header("authorization", token).json(&body).await }
        };
        let pay = json!({ "salary_minor": 9_000_000, "salary_currency": "GBP" });
        let r = put(own.clone(), pay.clone()).await;
        assert_eq!(r.status_code(), 403, "own pay: {}", r.text());
        let r = post(format!("{record}/status"), own.clone(), json!({ "to": "on_leave" })).await;
        assert_eq!(r.status_code(), 403, "own status: {}", r.text());
        put(other.clone(), pay.clone()).await.assert_status_ok();
        post(format!("{record}/status"), other.clone(), json!({ "to": "on_leave" })).await.assert_status_ok();
        // The same figures sent back with another change are no change of pay.
        let mut unchanged = pay;
        unchanged["job_title"] = json!("Senior Engineer");
        put(own.clone(), unchanged).await.assert_status_ok();
    })
    .await;
}
