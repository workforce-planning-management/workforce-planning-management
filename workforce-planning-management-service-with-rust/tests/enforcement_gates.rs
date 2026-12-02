//! The deployment-wide gates: the retention report and sweep, the audit and event streams, and wellbeing uptake
//! (WPM-R302, WPM-D242). Its own process, under a policy that allows every signed-in caller, so the gate in the
//! controller is the only thing that answers.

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

async fn member(ctx: &axa::AppContext, person: &str, org: &str, role: &str) {
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "INSERT INTO organization_memberships (pid, person_ref, organization_ref, role, starts_on) \
             VALUES ('{}', 'person:{person}', '{org}', '{role}', '2023-01-05')",
        uuid::Uuid::new_v4()
    )))
    .execute(workforce_planning_management::db::pool(ctx))
    .await
    .unwrap();
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement_gates -- --ignored`"]
async fn deployment_wide_gates_admit_a_persona_and_refuse_a_member() {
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
    }
    let (member_p, hr_admin_p) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
    let as_member = bearer(sign_as(&kid, &member_p.to_string(), &[]));
    let as_hr_admin = bearer(sign_as(&kid, &hr_admin_p.to_string(), &[]));
    let svc = bearer(sign_as(&kid, "svc-gates", &[("svc", &["true"])]));
    let hr = bearer(sign_as(&kid, "hr-gates", &[("hr", &["true"])]));

    request::<App, _, _>(|request, ctx| async move {
        let org = format!("organization:{}", uuid::Uuid::new_v4());
        member(&ctx, &member_p.to_string(), &org, "member").await;
        member(&ctx, &hr_admin_p.to_string(), &org, "hr_admin").await;
        let get = |url: &'static str, token: String| {
            let request = &request;
            async move {
                request
                    .get(url)
                    .add_header("authorization", token)
                    .await
                    .status_code()
                    .as_u16()
            }
        };
        // Retention report, audit streams and the event stream: a persona by attribute reads; a member does not.
        for url in [
            "/api/retention",
            "/api/audits/recent",
            "/api/audits/verify",
            "/api/audits/export",
            "/api/events/recent",
        ] {
            assert_eq!(
                get(url, svc.clone()).await,
                200,
                "a service token reads {url}"
            );
            assert_eq!(
                get(url, as_member.clone()).await,
                403,
                "a member is refused {url}"
            );
            // An HR admin by membership passes the audience guard, so the controller's own gate is what refuses them.
            assert_eq!(
                get(url, as_hr_admin.clone()).await,
                403,
                "an HR admin by membership is refused {url}"
            );
        }
        // The approver's leave list (WPM-R306): privileged callers read it, a plain member does not.
        assert_eq!(get("/api/leave-requests", svc.clone()).await, 200);
        assert_eq!(get("/api/leave-requests", as_hr_admin.clone()).await, 200);
        assert_eq!(get("/api/leave-requests", as_member.clone()).await, 403);
        // The retention sweep is destructive and global: refused for a member, run for an operator.
        let sweep = |token: String| {
            let request = &request;
            async move {
                request
                    .post("/api/retention/sweep")
                    .add_header("authorization", token)
                    .await
                    .status_code()
                    .as_u16()
            }
        };
        assert_eq!(
            sweep(as_member.clone()).await,
            403,
            "a member may not sweep"
        );
        assert_eq!(
            sweep(as_hr_admin.clone()).await,
            403,
            "an HR admin by membership may not sweep"
        );
        assert_eq!(sweep(svc.clone()).await, 200, "an operator may sweep");
        // Wellbeing uptake is HR's: an HR persona and an HR admin by membership read it; a plain member does not.
        assert_eq!(get("/api/wellbeing/uptake", hr.clone()).await, 200);
        assert_eq!(get("/api/wellbeing/uptake", as_hr_admin.clone()).await, 200);
        assert_eq!(get("/api/wellbeing/uptake", as_member.clone()).await, 403);
        // Pulse results are k-floored aggregates, but still need a sign-in: an anonymous caller is refused before the
        // survey is looked up; a signed-in member passes the gate (an unknown survey is then a 404).
        let none = "/api/pulse-surveys/00000000-0000-0000-0000-000000000000/results";
        let anonymous = request.get(none).await.status_code().as_u16();
        assert_eq!(
            anonymous, 401,
            "an anonymous caller is refused pulse results"
        );
        assert_eq!(get(none, as_member.clone()).await, 404);
    })
    .await;
}
