//! What of the concern directory is public under enforcement (WPM-R298, WPM-T875).
//!
//! Its own test binary: sign-in, the policy and the public-directory setting are read once per process. With the setting on, anyone
//! may read an organization's active routes and nothing else; counts, inactive routes and every change still need a signed-in
//! caller in scope.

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

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement_concern_routes -- --ignored`"]
async fn only_the_active_directory_is_public() {
    let (keys, kid) = keys_and_kid();
    unsafe {
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH", "1");
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS",
            keys.to_string(),
        );
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_CONCERN_ROUTES_PUBLIC",
            "true",
        );
        std::env::remove_var("WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY");
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE",
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/config/abac-policy.reference.json"
            ),
        );
    }
    let outsider = uuid::Uuid::new_v4();
    let token = format!("Bearer {}", sign_as(&kid, &outsider.to_string(), &[]));

    request::<App, _, _>(|request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let org = format!("organization:{}", uuid::Uuid::new_v4());
        let other = format!("organization:{}", uuid::Uuid::new_v4());
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "INSERT INTO organization_memberships (pid, person_ref, organization_ref, role, starts_on) \
             VALUES (gen_random_uuid(), 'person:{outsider}', '{other}', 'hr_admin', '2023-01-05')"
        )))
        .execute(pool)
        .await
        .unwrap();
        for (name, active) in [("Guardian", true), ("Closed line", false)] {
            sqlx::query(
                "INSERT INTO concern_routes (pid, organization_ref, name, purpose, confidentiality, received_by, \
                 expected_reply_business_days, contact_channel, active) \
                 VALUES (gen_random_uuid(), $1, $2, 'Raising a concern', 'confidential', 'A guardian', 5, \
                 'https://speakup.example.org', $3)",
            )
            .bind(&org)
            .bind(name)
            .bind(active)
            .execute(pool)
            .await
            .unwrap();
        }
        let directory = format!("/api/concern-routes?organization={org}");
        for who in [None, Some(&token)] {
            let mut get = request.get(&directory);
            if let Some(token) = who {
                get = get.add_header("authorization", token.clone());
            }
            let answer = get.await;
            assert_eq!(answer.status_code(), 200, "{}", answer.text());
            let body: Value = answer.json();
            let routes = body["routes"].as_array().unwrap();
            assert_eq!(routes.len(), 1, "{body}");
            assert_eq!(routes[0]["name"], "Guardian");
            assert!(routes[0].get("quarterly_counts").is_none());
        }
        for more in ["&quarter=2026-Q4", "&include_inactive=true"] {
            let url = format!("{directory}{more}");
            assert_eq!(request.get(&url).await.status_code(), 401, "{more}");
            assert_eq!(
                request.get(&url).add_header("authorization", token.clone()).await.status_code(),
                404,
                "{more}: outside the caller's organization"
            );
        }
        assert_eq!(
            request.get(&directory).add_header("authorization", "Bearer nonsense").await.status_code(),
            401,
            "a token that is presented is still checked"
        );
        assert_eq!(request.post("/api/concern-routes").json(&json!({})).await.status_code(), 401);
        assert_eq!(request.get("/api/workers").await.status_code(), 401);
    })
    .await;
}
