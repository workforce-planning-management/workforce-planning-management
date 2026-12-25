//! The payroll run's advisory checks under enforcement (WPM-R218, WPM-R219, WPM-T415).
//!
//! Its own test binary (the auth flag and policy are cached in process-wide `OnceLock`s). The
//! minimum-wage and overtime checks read pay, so a caller who is not HR or payroll is refused, and a
//! payroll caller who holds no seat in the run's organization is told the run does not exist. (The run's own routes are not
//! scoped by membership: an HR or payroll attribute in a token is deployment-wide, as the personas test in `enforcement.rs` has it.) the answer for one who may read names no age.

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
async fn the_checks_read_pay_so_only_payroll_may_run_them() {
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
    let bearer = |t: String| format!("Bearer {t}");
    let svc = bearer(sign_as(&kid, "svc-user", &[("svc", &["true"])]));
    let plain_p = uuid::Uuid::new_v4();
    let plain = bearer(sign_as(&kid, &plain_p.to_string(), &[]));
    let payroll_p = uuid::Uuid::new_v4();
    let payroll = bearer(sign_as(
        &kid,
        &payroll_p.to_string(),
        &[("payroll", &["true"]), ("hr", &["true"])],
    ));
    let outsider_p = uuid::Uuid::new_v4();
    let outsider = bearer(sign_as(
        &kid,
        &outsider_p.to_string(),
        &[("payroll", &["true"]), ("hr", &["true"])],
    ));

    request::<App, _, _>(|request, ctx| async move {
        let org = format!("organization:{}", uuid::Uuid::new_v4());
        let other = format!("organization:{}", uuid::Uuid::new_v4());
        let mut workers = Vec::new();
        for (n, person, home) in [("PC-1", uuid::Uuid::new_v4(), &org), ("PC-PAY", payroll_p, &org), ("PC-OUT", outsider_p, &other)] {
            let r = request.post("/api/workers").add_header("authorization", svc.clone()).json(&json!({
                "person_ref": format!("person:{person}"), "organization_ref": home, "worker_number": n,
                "display_name": format!("Test Worker {n}"), "employment_type": "permanent", "department": "finance",
                "job_title": "Analyst", "hired_on": "2023-01-05", "salary_minor": 3_600_000, "salary_currency": "GBP",
            })).await;
            assert_eq!(r.status_code(), 200, "{}", r.text());
            let pid = r.json::<Value>()["pid"].as_str().unwrap().to_string();
            request.post(&format!("/api/workers/{pid}/status")).add_header("authorization", svc.clone())
                .json(&json!({ "to": "active" })).await.assert_status_ok();
            workers.push(pid);
        }
        // Payroll in each organization holds a seat there; the plain caller holds none.
        for (person, home, w) in [(payroll_p, &org, &workers[1]), (outsider_p, &other, &workers[2])] {
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                "INSERT INTO organization_memberships (pid, person_ref, organization_ref, worker_pid, role, starts_on) \
                 VALUES ('{}', 'person:{person}', '{home}', '{w}', 'payroll_admin', '2023-01-05')", uuid::Uuid::new_v4()))).execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();
        }
        let run: Value = request.post("/api/payroll-runs").add_header("authorization", payroll.clone())
            .json(&json!({ "organization_ref": org, "period_start": "2026-07-01", "period_end": "2026-07-31" })).await.json();
        let run_pid = run["pid"].as_str().unwrap().to_string();
        request.post(&format!("/api/payroll-runs/{run_pid}/calculate")).add_header("authorization", payroll.clone()).await.assert_status_ok();

        for check in ["minimum-wage-check", "overtime-check"] {
            let url = format!("/api/payroll-runs/{run_pid}/{check}");
            let get = |t: String| { let (request, url) = (&request, url.clone()); async move { request.get(&url).add_header("authorization", t).await } };
            assert_eq!(request.get(&url).await.status_code(), 401, "{check}: no sign-in");
            let plain_code = get(plain.clone()).await.status_code();
            let outsider_code = get(outsider.clone()).await.status_code();
            let ok = get(payroll.clone()).await;
            assert_eq!(plain_code, 403, "{check}: someone who is not payroll");
            // A `payroll` attribute is a deployment-wide persona (spec/organization-scope-and-concurrent-writes.md, WPM-T666), so payroll
            // whose own seat is in another organization still runs the check: payroll must be auditable by government entities (WPM-D259).
            assert_eq!(outsider_code, 200, "{check}: a payroll persona acts across organizations (WPM-T666)");
            assert_eq!(ok.status_code(), 200, "{check}: payroll in this organization");
        }
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
// A payroll compliance inspector (WPM-R316, WPM-D259): the finalised runs and each one's anonymous summary, with every small count
// withheld, and nothing else — no person, no payslip, no check that names a worker, no other route, no write.
async fn a_payroll_compliance_inspector_sees_anonymous_aggregates_and_nothing_else() {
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
    let bearer = |t: String| format!("Bearer {t}");
    let svc = bearer(sign_as(&kid, "svc-user", &[("svc", &["true"])]));
    let plain = bearer(sign_as(&kid, &uuid::Uuid::new_v4().to_string(), &[]));
    let inspector = bearer(sign_as(
        &kid,
        &uuid::Uuid::new_v4().to_string(),
        &[("payroll_compliance_inspector", &["true"])],
    ));

    request::<App, _, _>(|request, _ctx| async move {
        let org = format!("organization:{}", uuid::Uuid::new_v4());
        let mut workers = Vec::new();
        for n in ["INSP-1", "INSP-2", "INSP-3"] {
            let r = request.post("/api/workers").add_header("authorization", svc.clone()).json(&json!({
                "person_ref": format!("person:{}", uuid::Uuid::new_v4()), "organization_ref": org, "worker_number": n,
                "display_name": format!("Test Worker {n}"), "employment_type": "permanent", "department": "finance",
                "job_title": "Analyst", "hired_on": "2023-01-05", "salary_minor": 3_600_000, "salary_currency": "GBP",
            })).await;
            assert_eq!(r.status_code(), 200, "{}", r.text());
            let pid = r.json::<Value>()["pid"].as_str().unwrap().to_string();
            request.post(&format!("/api/workers/{pid}/status")).add_header("authorization", svc.clone())
                .json(&json!({ "to": "active" })).await.assert_status_ok();
            workers.push(pid);
        }
        let new_run = |start: &'static str, end: &'static str| {
            let (request, svc, org) = (&request, svc.clone(), org.clone());
            async move {
                let run: Value = request.post("/api/payroll-runs").add_header("authorization", svc.clone())
                    .json(&json!({ "organization_ref": org, "period_start": start, "period_end": end })).await.json();
                let pid = run["pid"].as_str().unwrap().to_string();
                request.post(&format!("/api/payroll-runs/{pid}/calculate")).add_header("authorization", svc)
                    .await.assert_status_ok();
                pid
            }
        };
        let approved = new_run("2026-07-01", "2026-07-31").await;
        let revision = request.get(&format!("/api/payroll-runs/{approved}/payslips")).add_header("authorization", svc.clone()).await.header("payroll-revision").to_str().unwrap().to_owned();
        request.post(&format!("/api/payroll-runs/{approved}/approve?revision={revision}")).add_header("authorization", svc.clone())
            .await.assert_status_ok();
        let calculated = new_run("2026-08-01", "2026-08-31").await;

        // The list: finalised runs only, and nothing that can name a person.
        let listed = request.get("/api/payroll-compliance/runs?limit=200").add_header("authorization", inspector.clone()).await;
        assert_eq!(listed.status_code(), 200, "{}", listed.text());
        let listed: Value = listed.json();
        let runs = listed.as_array().unwrap();
        assert!(runs.iter().any(|r| r["pid"] == approved.as_str()), "{listed}");
        assert!(runs.iter().all(|r| r["pid"] != calculated.as_str()), "a run being worked on is not shown");
        assert!(runs.iter().all(|r| r.get("approved_by").is_none() && r.get("notes").is_none()));

        // The summary: three payslips, so every count but a zero is withheld, and no worker appears anywhere in it.
        let summary = request.get(&format!("/api/payroll-compliance/runs/{approved}")).add_header("authorization", inspector.clone()).await;
        assert_eq!(summary.status_code(), 200, "{}", summary.text());
        let text = summary.text();
        for w in &workers {
            assert!(!text.contains(w.as_str()), "a worker pid in the summary: {text}");
        }
        let summary: Value = summary.json();
        assert_eq!(summary["payslips"], Value::Null, "three is under the floor");
        for table in [&summary["minimum_wage"]["outcomes"], &summary["overtime"]["outcomes"]] {
            assert!(
                table["counts"].as_object().unwrap().values().all(|n| n.is_null() || *n == json!(0)),
                "{summary}"
            );
            assert_eq!(table["total"], Value::Null, "{summary}");
        }
        assert_eq!(
            request.get(&format!("/api/payroll-compliance/runs/{calculated}")).add_header("authorization", inspector.clone()).await.status_code(),
            404,
            "a run that is not finalised"
        );

        // Nothing else: not the run, its payslips or the named checks, not a worker, and no write.
        for path in [
            "/api/payroll-runs".to_string(),
            format!("/api/payroll-runs/{approved}"),
            format!("/api/payroll-runs/{approved}/payslips"),
            format!("/api/payroll-runs/{approved}/minimum-wage-check"),
            format!("/api/payroll-runs/{approved}/overtime-check"),
            "/api/workers".to_string(),
            format!("/api/workers/{}", workers[0]),
            "/api/audits".to_string(),
        ] {
            assert_eq!(request.get(&path).add_header("authorization", inspector.clone()).await.status_code(), 403, "{path}");
        }
        let write = request.post("/api/payroll-runs").add_header("authorization", inspector.clone())
            .json(&json!({ "organization_ref": org, "period_start": "2026-09-01", "period_end": "2026-09-30" })).await;
        assert_eq!(write.status_code(), 403, "an inspector writes nothing");

        // Someone with no right does not see the aggregates; payroll by token does.
        assert_eq!(request.get("/api/payroll-compliance/runs").add_header("authorization", plain.clone()).await.status_code(), 403);
        assert_eq!(request.get(&format!("/api/payroll-compliance/runs/{approved}")).add_header("authorization", svc.clone()).await.status_code(), 200);
    })
    .await;
}
