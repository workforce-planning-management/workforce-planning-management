//! What the two mobile apps are told, and what they send (WPM-R280, WPM-T794). The files under `tests/contracts/mobile/` are read here and by both apps'
//! own tests, so an answer that changes its shape fails here, and an app that cannot read it fails there.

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

/// The shipped reference policy.
const REFERENCE_POLICY_FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/config/abac-policy.reference.json"
);

/// One of the files both apps read.
macro_rules! contract {
    ($name:literal) => {
        serde_json::from_str::<Value>(include_str!(concat!("../contracts/mobile/", $name)))
            .expect($name)
    };
}

/// The answer is the file's. The answer is in the message, ready to be read and, if the change is meant, copied.
fn same(name: &str, answer: &Value, file: &Value) {
    assert_eq!(
        answer,
        file,
        "tests/contracts/mobile/{name} is not what the service answers, which is:\n{}",
        serde_json::to_string_pretty(answer).unwrap()
    );
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
async fn the_service_answers_what_both_apps_read() {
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
    let me = format!("Bearer {}", sign_as(&kid, &person.to_string(), &[]));
    let svc = format!(
        "Bearer {}",
        sign_as(&kid, "svc-user", &[("svc", &["true"])])
    );

    request::<App, _, _>(|request, ctx| async move {
        let hired = request
            .post("/api/workers")
            .add_header("authorization", svc)
            .json(&json!({
                "person_ref": format!("person:{person}"),
                "organization_ref": format!("organization:{}", uuid::Uuid::new_v4()),
                "worker_number": "MOB-1", "display_name": "Test Worker",
                "employment_type": "permanent", "department": "engineering",
                "job_title": "Engineer", "hired_on": "2023-01-05",
            }))
            .await;
        assert_eq!(hired.status_code(), 200, "{}", hired.text());
        let worker: uuid::Uuid = hired.json::<Value>()["pid"].as_str().unwrap().parse().unwrap();
        let pool = workforce_planning_management::db::pool(&ctx);
        sqlx::query(
            "INSERT INTO leave_entitlements (pid, worker_pid, kind, year, entitled_days, used_days)
             VALUES (gen_random_uuid(), $1, 'annual', 2025, 25, 5)",
        )
        .bind(worker)
        .execute(pool)
        .await
        .unwrap();
        for (kind, start, end, days, status, reason) in [
            ("annual", "2024-08-05", "2024-08-09", 5, "approved", None),
            ("annual", "2025-08-04", "2025-08-08", 5, "approved", Some("Family visit")),
            ("sick", "2025-09-15", "2025-09-16", 2, "approved", Some("never shown")),
            ("unpaid", "2025-10-06", "2025-10-07", 2, "approved", None),
            ("annual", "2025-12-22", "2025-12-24", 3, "requested", None),
        ] {
            sqlx::query(
                "INSERT INTO leave_requests (pid, worker_pid, kind, start_on, end_on, days, status, negative_balance, reason)
                 VALUES (gen_random_uuid(), $1, $2, $3::date, $4::date, $5, $6, false, $7)",
            )
            .bind(worker)
            .bind(kind)
            .bind(start)
            .bind(end)
            .bind(days)
            .bind(status)
            .bind(reason)
            .execute(pool)
            .await
            .unwrap();
        }

        // A pid is new at every run: it has to be one, and then it is the file's.
        let new_pid = |answer: &mut Value, file: &Value| {
            let pid = answer["pid"].as_str().and_then(|pid| pid.parse::<uuid::Uuid>().ok());
            assert!(pid.is_some(), "{answer} has no pid");
            answer["pid"] = file["pid"].clone();
        };
        let file = contract!("time-off.json");
        let mut time_off: Value = request
            .get("/api/me/time-off?year=2025")
            .add_header("authorization", me.clone())
            .await
            .json();
        let today = workforce_planning_management::dates::today().to_string();
        assert_eq!(time_off["as_of"], json!(today));
        time_off["as_of"] = file["as_of"].clone();
        let requests = time_off["requests"].as_array_mut().unwrap();
        for (answer, file) in requests.iter_mut().zip(file["requests"].as_array().unwrap()) {
            new_pid(answer, file);
        }
        same("time-off.json", &time_off, &file);

        let ask = |body: Value| {
            let (request, me) = (&request, me.clone());
            async move {
                request
                    .post("/api/me/leave-requests")
                    .add_header("authorization", me)
                    .add_header("accepts-version", "1.0")
                    .json(&body)
                    .await
            }
        };
        let body = contract!("leave-request.json");
        let asked = ask(body.clone()).await;
        assert_eq!(asked.status_code(), 200, "{}", asked.text());
        let mut asked: Value = asked.json();
        let file = contract!("leave-requested.json");
        new_pid(&mut asked, &file);
        same("leave-requested.json", &asked, &file);

        let mut backwards = body;
        backwards["end_on"] = json!("2025-11-01");
        let refused = ask(backwards).await;
        assert_eq!(refused.status_code(), 422);
        same("refused.json", &refused.json::<Value>(), &contract!("refused.json"));
    })
    .await;
}
