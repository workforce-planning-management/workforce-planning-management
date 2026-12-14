//! A deployment pinned to its organizations (WPM-R268, WPM-D215, WPM-T578). Its own process: the pin is read once, at
//! start, like the sign-in setting. Under a policy that allows every signed-in caller, so the pin is the only thing
//! that refuses.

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

fn keys_and_kid() -> (Value, String) {
    let public = SigningKey::from_bytes(&SEED).verifying_key().to_bytes();
    let kid = URL_SAFE_NO_PAD.encode(Sha256::digest(public));
    let keys = json!({
        "keys": [{ "kty": "OKP", "crv": "Ed25519", "use": "sig",
                   "kid": kid, "x": URL_SAFE_NO_PAD.encode(public) }]
    });
    (keys, kid)
}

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
        "sub": sub, "email": "person@example.com", "name": "Test Person",
        "iss": ISSUER, "aud": AUDIENCE, "exp": iat + 3_600, "iat": iat,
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

fn bearer(token: String) -> String {
    format!("Bearer {token}")
}

const SERVED: &str = "organization:0c4f1e2a-0000-4000-8000-0000000000a1";
const ALSO_SERVED: &str = "organization:0c4f1e2a-0000-4000-8000-0000000000a2";
const ANOTHER: &str = "organization:0c4f1e2a-0000-4000-8000-0000000000ff";

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement_tenant_pin -- --ignored`"]
#[allow(clippy::too_many_lines)] // one story read top to bottom
async fn a_pinned_deployment_refuses_whatever_names_another_organization() {
    let (keys, kid) = keys_and_kid();
    unsafe {
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH", "1");
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS",
            keys.to_string(),
        );
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY",
            r#"{"rules":[{"effect":"allow","actions":["read","write","delete","destructive"],"when":{}}]}"#,
        );
        std::env::remove_var("WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE");
        // Upper case on purpose: a UUID is written in either.
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_ORGANIZATION_ALLOWLIST",
            format!("{SERVED}, {}", ALSO_SERVED.to_ascii_uppercase()),
        );
    }
    let svc = bearer(sign_as(&kid, "svc-pin", &[("svc", &["true"])]));
    let ours = bearer(sign_as(
        &kid,
        "svc-ours",
        &[
            ("svc", &["true"]),
            ("organization_ref", &[SERVED, ALSO_SERVED]),
        ],
    ));
    let theirs = bearer(sign_as(
        &kid,
        "svc-theirs",
        &[("svc", &["true"]), ("organization_ref", &[ANOTHER])],
    ));
    let mixed = bearer(sign_as(
        &kid,
        "svc-mixed",
        &[("svc", &["true"]), ("organization_ref", &[SERVED, ANOTHER])],
    ));

    // The start itself is part of the test: the harness boots a pinned service over an emptied database.
    request::<App, _, _>(|request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let worker = |org: &'static str, number: &'static str| {
            json!({
                "person_ref": format!("person:{}", uuid::Uuid::new_v4()), "organization_ref": org,
                "worker_number": number, "display_name": format!("Test Worker {number}"),
                "employment_type": "permanent", "department": "engineering",
                "job_title": "Engineer", "hired_on": "2026-01-05",
            })
        };
        let post = |path: &'static str, token: String, body: Value| {
            let request = &request;
            async move { request.post(path).add_header("authorization", token).json(&body).await }
        };
        let get = |path: String, token: String| {
            let request = &request;
            async move { request.get(&path).add_header("authorization", token).await }
        };
        let refused = |answer: &axum_test::TestResponse, what: &str| {
            assert_eq!(answer.status_code(), 403, "{what}: {}", answer.text());
            let text = answer.text();
            assert!(text.contains("pinned"), "{what}: {text}");
            assert!(!text.contains("0c4f1e2a"), "{what}: the refusal names no organization: {text}");
        };

        // ── A write into a served organization works, in either case of the reference. ──
        let made = post("/api/workers", svc.clone(), worker(SERVED, "TP-1")).await;
        assert_eq!(made.status_code(), 200, "{}", made.text());
        let pid = made.json::<Value>()["pid"].as_str().unwrap().to_string();
        assert_eq!(post("/api/workers", ours.clone(), worker(ALSO_SERVED, "TP-2")).await.status_code(), 200);

        // ── A write that names another organization is refused, and stores nothing. ──
        refused(&post("/api/workers", svc.clone(), worker(ANOTHER, "TP-3")).await, "a body field");
        let mut free_text = worker(SERVED, "TP-4");
        free_text["organization_ref"] = json!("acme");
        refused(&post("/api/workers", svc.clone(), free_text).await, "a reference that is not one");
        let mut mention = worker(SERVED, "TP-5");
        mention["job_title"] = json!(format!("on loan from {ANOTHER}"));
        refused(&post("/api/workers", svc.clone(), mention).await, "a mention in another field");
        let not_json = request
            .post("/api/workers")
            .add_header("authorization", svc.clone())
            .add_header("content-type", "text/csv")
            .text(format!("worker_number,organization_ref\nTP-6,{ANOTHER}\n"))
            .await;
        refused(&not_json, "a body that is not JSON");
        let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM workers WHERE worker_number LIKE 'TP-%'")
            .fetch_one(pool)
            .await
            .unwrap();
        assert_eq!(stored, 2, "only the two served writes were stored");

        // ── A path or a query that names another is refused, however it is encoded; a served one is not. ──
        assert_eq!(get(format!("/api/workers?organization={SERVED}"), svc.clone()).await.status_code(), 200);
        assert_eq!(
            get(format!("/api/workers?organization={}", SERVED.replace(':', "%3A")), svc.clone()).await.status_code(),
            200
        );
        refused(&get(format!("/api/workers?organization={ANOTHER}"), svc.clone()).await, "a query");
        refused(
            &get(format!("/api/workers?organization={}", ANOTHER.replace(':', "%3A")), svc.clone()).await,
            "an encoded query",
        );
        refused(&get(format!("/api/organizations/{ANOTHER}/settings"), svc.clone()).await, "a path");
        // What names no organization is untouched.
        assert_eq!(get(format!("/api/workers/{pid}"), svc.clone()).await.status_code(), 200);
        assert_eq!(request.get("/_health/live").await.status_code(), 200);

        // ── A token that states another organization is refused whatever it asks, even beside a served one. ──
        assert_eq!(get(format!("/api/workers/{pid}"), ours.clone()).await.status_code(), 200);
        refused(&get(format!("/api/workers/{pid}"), theirs.clone()).await, "a token of another organization");
        refused(&get("/api/workers".to_string(), mixed.clone()).await, "a token of a served and another organization");
        refused(&post("/api/workers", theirs.clone(), worker(SERVED, "TP-7")).await, "a write under such a token");
        // The pin does not open anything: no token is still 401.
        assert_eq!(request.get("/api/workers").await.status_code(), 401);

        // ── The check the start runs: this database is clean, and one row of another organization is found, in any
        //    table that holds an organization, removed rows included. ──
        let pin = workforce_planning_management::tenant_pin::from_env().unwrap().expect("the pin is set");
        assert!(workforce_planning_management::tenant_pin::check_database(pool, &pin).await.is_ok());
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "INSERT INTO organization_memberships (pid, person_ref, organization_ref, role, starts_on) \
             VALUES ('{}', 'person:{}', '{ANOTHER}', 'member', '2026-01-05')",
            uuid::Uuid::new_v4(),
            uuid::Uuid::new_v4()
        )))
        .execute(pool)
        .await
        .unwrap();
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "UPDATE workers SET organization_ref = '{}', deleted_at = now() WHERE pid = '{pid}'",
            ANOTHER.to_ascii_uppercase().replace("ORGANIZATION", "organization")
        )))
        .execute(pool)
        .await
        .unwrap();
        let found = workforce_planning_management::tenant_pin::foreign_rows(pool, &pin).await.unwrap();
        assert_eq!(
            found,
            vec![("organization_memberships.organization_ref".to_string(), 1), ("workers.organization_ref".to_string(), 1)]
        );
        let stop = workforce_planning_management::tenant_pin::check_database(pool, &pin).await.unwrap_err();
        assert!(stop.contains("WORKFORCE_PLANNING_MANAGEMENT_ORGANIZATION_ALLOWLIST"), "{stop}");
        assert!(stop.contains("workers.organization_ref") && stop.contains("does not start"), "{stop}");
        assert!(!stop.to_ascii_lowercase().contains("0c4f1e2a"), "the refusal names no organization: {stop}");
        // A wider list that serves it is clean again.
        let wider = workforce_planning_management::rules::tenant_pin::parse(Some(&format!("{SERVED},{ALSO_SERVED},{ANOTHER}")))
            .unwrap()
            .unwrap();
        assert!(workforce_planning_management::tenant_pin::check_database(pool, &wider).await.is_ok());
    })
    .await;
}
