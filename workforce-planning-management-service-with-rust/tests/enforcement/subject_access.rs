//! Who may read a worker's subject-access export under enforcement (WPM-R303, WPM-D243): in full the worker and an
//! unmasked HR caller; masked, HR alone and an HR admin by membership; not payroll alone, not a stranger.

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
const REFERENCE_POLICY_FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/config/abac-policy.reference.json"
);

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
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
async fn the_export_is_full_for_the_subject_and_unmasked_hr_and_masked_for_hr_alone() {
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
    let (subject_p, stranger_p, hr_admin_p) = (
        uuid::Uuid::new_v4(),
        uuid::Uuid::new_v4(),
        uuid::Uuid::new_v4(),
    );
    let as_subject = bearer(sign_as(&kid, &subject_p.to_string(), &[]));
    let as_stranger = bearer(sign_as(&kid, &stranger_p.to_string(), &[]));
    let as_hr_admin = bearer(sign_as(&kid, &hr_admin_p.to_string(), &[]));
    let as_hr = bearer(sign_as(&kid, "hr-export", &[("hr", &["true"])]));
    let as_payroll = bearer(sign_as(&kid, "pay-export", &[("payroll", &["true"])]));
    let as_hr_payroll = bearer(sign_as(
        &kid,
        "hr-pay-export",
        &[("hr", &["true"]), ("payroll", &["true"])],
    ));
    let as_admin = bearer(sign_as(&kid, "admin-export", &[("access", &["admin"])]));
    let svc = bearer(sign_as(&kid, "svc-export", &[("svc", &["true"])]));

    request::<App, _, _>(|request, ctx| async move {
        let org = format!("organization:{}", uuid::Uuid::new_v4());
        member(&ctx, &hr_admin_p.to_string(), &org, "hr_admin").await;
        let made = request
            .post("/api/workers")
            .add_header("authorization", svc.clone())
            .json(&json!({
                "person_ref": format!("person:{subject_p}"), "organization_ref": org,
                "worker_number": "EX-1", "display_name": "Export Subject",
                "employment_type": "permanent", "department": "engineering",
                "job_title": "Engineer", "hired_on": "2020-01-05",
                "salary_minor": 5_000_000, "salary_currency": "GBP",
            }))
            .await;
        assert_eq!(made.status_code(), 200, "{}", made.text());
        let worker = made.json::<Value>()["pid"].as_str().unwrap().to_string();
        let url = format!("/api/workers/{worker}/subject-access");
        // A review not shared yet, one that is, and a scored assessment.
        for status in ["draft", "shared"] {
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                "WITH r AS (INSERT INTO reviews (pid, cycle_pid, worker_pid, reviewer_ref, status) VALUES (gen_random_uuid(), gen_random_uuid(), '{worker}', 'worker:{stranger_p}', '{status}') RETURNING pid),
                      g AS (INSERT INTO goals (pid, review_pid, title, weight_percent, status) SELECT gen_random_uuid(), pid, '{status}', 100, 'open' FROM r)
                 INSERT INTO feedback_entries (pid, review_pid, author_ref, content) SELECT gen_random_uuid(), pid, 'worker:{stranger_p}', '{status}' FROM r"
            )))
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        }
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "WITH a AS (INSERT INTO assessments (pid, instrument_pid, subject_kind, subject_pid) VALUES (gen_random_uuid(), gen_random_uuid(), 'worker', '{worker}') RETURNING pid)
             INSERT INTO assessment_results (pid, assessment_pid, scale, raw_score, band, narrative) SELECT gen_random_uuid(), pid, 'judgement_test', 7, 'high', 'words' FROM a"
        )))
        .execute(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        let said = |body: &Value, part: &str, field: &str| -> Vec<String> {
            let mut all: Vec<String> = body[part]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r[field].as_str().unwrap().to_string())
                .collect();
            all.sort();
            all
        };
        let read = |token: String| {
            let (request, url) = (&request, url.clone());
            async move {
                let r = request.get(&url).add_header("authorization", token).await;
                (r.status_code().as_u16(), r.text())
            }
        };
        for (who, token) in [
            ("the worker", &as_subject),
            ("a service token", &svc),
            ("an administrator", &as_admin),
            ("a caller who is both HR and payroll", &as_hr_payroll),
        ] {
            let (code, text) = read(token.clone()).await;
            assert_eq!(code, 200, "{who} may read the export: {text}");
            let body: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(
                body["worker"]["salary_minor"], 5_000_000,
                "{who} sees the salary"
            );
            assert!(body.get("masked").is_none(), "{who} gets the full export");
            assert_eq!(body["assessment_results"][0]["narrative"], "words", "{who}");
            // The person's own copy leaves out what a review not shared yet says (WPM-R10), and says so.
            let own = who == "the worker";
            let expected = if own { vec!["shared"] } else { vec!["draft", "shared"] };
            assert_eq!(said(&body, "review_goals", "title"), expected, "{who}");
            assert_eq!(said(&body, "review_feedback", "content"), expected, "{who}");
            assert_eq!(
                body["exclusions"].to_string().contains("not shared yet"),
                own,
                "{who}"
            );
        }
        // HR alone, and an HR admin by membership, get a masked export: the money is withheld, the rest is disclosed.
        for (who, token) in [
            ("an HR persona alone", &as_hr),
            ("an HR admin by membership", &as_hr_admin),
        ] {
            let (code, text) = read(token.clone()).await;
            assert_eq!(code, 200, "{who} may read a masked export: {text}");
            let body: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(body["masked"], true, "{who}");
            assert!(
                body["worker"]["salary_minor"].is_null(),
                "{who} must not see the salary"
            );
            assert_eq!(
                body["worker"]["job_title"], "Engineer",
                "{who} still sees the employment facts"
            );
            let result = &body["assessment_results"][0];
            assert_eq!(result["band"], "high", "{who}: the band stays");
            assert!(result["raw_score"].is_null() && result["narrative"].is_null(), "{who}: the score does not");
            for section in ["payslips", "pay_position", "expense_claims"] {
                assert!(body[section].is_string(), "{who}: {section} is withheld");
            }
        }
        // Payroll alone is not HR, and a stranger is neither the worker nor HR.
        for (who, token) in [
            ("a payroll-only caller", &as_payroll),
            ("a stranger", &as_stranger),
        ] {
            let (code, _) = read(token.clone()).await;
            assert!(
                matches!(code, 403 | 404),
                "{who} may not read the export: {code}"
            );
        }
    })
    .await;
}
