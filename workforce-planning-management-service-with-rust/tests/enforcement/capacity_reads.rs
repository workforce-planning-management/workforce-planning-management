//! Who reads the workforce analysis, the planned-versus-actual sums and who may say a pool actual came from the portfolio
//! service, under sign-in and the reference policy (WPM-R256, WPM-R260, WPM-R276, WPM-T866–T872).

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

fn enable() -> String {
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
    kid
}

fn bearer(kid: &str, sub: &str, attrs: &[(&str, &[&str])]) -> String {
    format!("Bearer {}", sign_as(kid, sub, attrs))
}

/// A token's holder, placed in the organization as an ordinary member: what they may read there comes from their attributes.
async fn seat(ctx: &axa::AppContext, person: uuid::Uuid, org: &str) {
    sqlx::query(
        "INSERT INTO organization_memberships (pid, person_ref, organization_ref, role, starts_on)
         VALUES ($1, $2, $3, 'member', '2023-01-05')",
    )
    .bind(uuid::Uuid::new_v4())
    .bind(format!("person:{person}"))
    .bind(org)
    .execute(workforce_planning_management::db::pool(ctx))
    .await
    .expect("membership");
}

/// What a budget affords rests on salaries, so a version is shown with it only to a reader of salaries (WPM-R261, WPM-D307).
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn a_budget_constrained_forecast_is_sent_only_to_a_salary_reader() {
    let kid = enable();
    request::<App, _, _>(|request, ctx| async move {
        let org = format!("organization:{}", uuid::Uuid::new_v4());
        let svc = bearer(&kid, "svc", &[("access", &["admin"]), ("svc", &["true"])]);
        let hr_person = uuid::Uuid::new_v4();
        let hr = bearer(&kid, &hr_person.to_string(), &[("hr", &["true"])]);
        let pay_person = uuid::Uuid::new_v4();
        let payroll = bearer(&kid, &pay_person.to_string(), &[("payroll", &["true"])]);
        // An administrator of the organization reads salaries and may write.
        let boss_person = uuid::Uuid::new_v4();
        let boss = bearer(&kid, &boss_person.to_string(), &[("access", &["admin"])]);
        seat(&ctx, boss_person, &org).await;
        seat(&ctx, hr_person, &org).await;
        seat(&ctx, pay_person, &org).await;
        for n in 0..10 {
            a_worker(&request, &svc, &org, &format!("B-{n}"), uuid::Uuid::new_v4()).await;
        }
        let plan: Value = request
            .post("/api/workforce-plans")
            .add_header("authorization", boss.clone())
            .json(&json!({ "name": "Masked", "organization_ref": org, "attrition_bp": 0,
                "horizon_start": "2027-01-01", "horizon_end": "2027-12-31",
                "budget_minor": 30_000_000, "budget_currency": "GBP" }))
            .await
            .json();
        let plan = plan["pid"].as_str().expect("plan pid").to_string();
        request
            .put(&format!("/api/workforce-plans/{plan}/demand-lines"))
            .add_header("authorization", boss.clone())
            .json(&json!({ "department": "engineering", "target_on": "2027-06-30", "target_headcount": 20 }))
            .await
            .assert_status_ok();
        let levers = json!({
            "recruitment_lags": [{ "scope": { "scope": "default" }, "lag_months": 1 }],
            "budget": { "kind": "change_percent", "from_month": "2027-01-01", "delta_bp": -10000 },
        });
        let save = |token: String| {
            let (request, url, levers) = (
                &request,
                format!("/api/workforce-plans/{plan}/levers"),
                levers.clone(),
            );
            async move {
                let response = request
                    .put(&url)
                    .add_header("authorization", token)
                    .json(&levers)
                    .await;
                response.assert_status_ok();
                response.json::<Value>()["forecast_preview"].clone()
            }
        };
        let masked = |snapshot: &Value| {
            assert_eq!(snapshot["total_unmet_centi"], 0, "{snapshot}");
            assert!(snapshot.get("costed").is_none(), "{snapshot}");
            assert!(
                snapshot["levers_not_applied"]
                    .to_string()
                    .contains("which you may not read"),
                "{snapshot}"
            );
        };
        let costed = |snapshot: &Value| {
            assert_eq!(snapshot["total_unmet_centi"], 1000, "{snapshot}");
            assert!(snapshot.get("costed").is_none(), "{snapshot}");
        };
        masked(&save(hr.clone()).await);
        costed(&save(boss.clone()).await);
        // Published by the reader who may not see the salaries, the version still keeps both.
        let published: Value = request
            .post(&format!("/api/workforce-plans/{plan}/versions/publish"))
            .add_header("authorization", hr.clone())
            .await
            .json();
        masked(&published["forecast_snapshot"]);
        for (token, sees) in [(hr, false), (payroll, true), (boss, true)] {
            let versions: Value = request
                .get(&format!("/api/workforce-plans/{plan}/versions"))
                .add_header("authorization", token)
                .await
                .json();
            let snapshot = &versions[0]["forecast_snapshot"];
            if sees { costed(snapshot) } else { masked(snapshot) }
        }
    })
    .await;
}

/// An active worker, made by the service.
async fn a_worker(
    request: &TestServer,
    svc: &str,
    org: &str,
    number: &str,
    person: uuid::Uuid,
) -> String {
    let r = request
        .post("/api/workers")
        .add_header("authorization", svc)
        .json(&json!({
            "person_ref": format!("person:{person}"), "organization_ref": org, "worker_number": number,
            "display_name": "Test Worker", "employment_type": "permanent", "department": "engineering",
            "job_title": "Engineer", "hired_on": "2023-01-05", "salary_minor": 3_000_000, "salary_currency": "GBP",
        }))
        .await;
    r.assert_status_ok();
    let pid = r.json::<Value>()["pid"]
        .as_str()
        .expect("worker pid")
        .to_string();
    request
        .post(&format!("/api/workers/{pid}/status"))
        .add_header("authorization", svc)
        .json(&json!({ "to": "active" }))
        .await
        .assert_status_ok();
    pid
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
async fn payroll_reads_the_workforce_analysis_with_cost_and_hr_without_it() {
    let kid = enable();
    let people = [(); 4].map(|()| uuid::Uuid::new_v4());
    let [svc_person, payroll_person, hr_person, plain_person] = people;
    let svc = bearer(&kid, &svc_person.to_string(), &[("svc", &["true"])]);
    let payroll = bearer(&kid, &payroll_person.to_string(), &[("payroll", &["true"])]);
    let hr = bearer(&kid, &hr_person.to_string(), &[("hr", &["true"])]);
    let plain = bearer(&kid, &plain_person.to_string(), &[]);
    request::<App, _, _>(|request, ctx| async move {
        let org = format!("organization:{}", uuid::Uuid::new_v4());
        for person in people {
            seat(&ctx, person, &org).await;
        }
        for i in 0..10 {
            a_worker(&request, &svc, &org, &format!("WR-{i}"), uuid::Uuid::new_v4()).await;
        }
        let query = json!({ "organization": org, "dimensions": ["organizational_unit"], "measures": ["headcount", "cost"],
                            "cost_basis": "salary" });
        let ask = |token: String| {
            let (request, query) = (&request, query.clone());
            async move { request.post("/api/analysis/workforce").add_header("authorization", token).json(&query).await }
        };
        let paid = ask(payroll.clone()).await;
        assert_eq!(paid.status_code(), 200, "{}", paid.text());
        assert_eq!(paid.json::<Value>()["grand_total"]["cost_minor"]["value"], 30_000_000);
        let hrs = ask(hr.clone()).await;
        assert_eq!(hrs.status_code(), 200, "{}", hrs.text());
        let body: Value = hrs.json();
        assert_eq!(body["grand_total"]["cost_minor"]["status"], "withheld", "{body}");
        assert_eq!(body["currency"], Value::Null, "{body}");
        assert_eq!(ask(plain.clone()).await.status_code(), 403);
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
#[allow(clippy::too_many_lines)]
async fn planned_versus_actual_floors_confirmed_allocations_as_the_summary_does() {
    let kid = enable();
    let people = [(); 3].map(|()| uuid::Uuid::new_v4());
    let [svc_person, hr_person, stranger] = people;
    let svc = bearer(&kid, &svc_person.to_string(), &[("svc", &["true"])]);
    let hr = bearer(&kid, &hr_person.to_string(), &[("hr", &["true"])]);
    let member = bearer(&kid, &stranger.to_string(), &[]);
    request::<App, _, _>(|request, ctx| async move {
        let org = format!("organization:{}", uuid::Uuid::new_v4());
        for person in people {
            seat(&ctx, person, &org).await;
        }
        a_worker(&request, &svc, &org, "PV-0", stranger).await;
        let wpid = a_worker(&request, &svc, &org, "PV-1", uuid::Uuid::new_v4()).await;
        let pool: Value = request
            .post("/api/skill-pools")
            .add_header("authorization", svc.clone())
            .json(&json!({ "organization_ref": org, "name": "Planned", "operations_reservation_bp": 0 }))
            .await
            .json();
        let pool = pool["pid"].as_str().expect("pool pid").to_string();
        request
            .put("/api/capacity/settings")
            .add_header("authorization", svc.clone())
            .json(&json!({ "organization_ref": org, "allocation_tracked": true }))
            .await
            .assert_status_ok();
        let assignments: Value = request
            .get(&format!("/api/workers/{wpid}/assignments"))
            .add_header("authorization", svc.clone())
            .await
            .json();
        let apid = assignments["assignments"][0]["pid"].as_str().expect("assignment pid");
        request
            .post(&format!("/api/workers/{wpid}/allocations"))
            .add_header("authorization", svc.clone())
            .json(&json!({ "assignment_pid": apid, "source_ref": "programme:alpha", "pool_pid": pool,
                           "from_month": "2027-01-01", "to_month": "2027-01-01", "fte_centi": 80, "status": "confirmed" }))
            .await
            .assert_status_ok();
        let url = format!("/api/capacity/planned-vs-actual?organization={org}&from=2027-01-01&months=1");
        let read = |token: String| {
            let (request, url) = (&request, url.clone());
            async move { request.get(&url).add_header("authorization", token).await.json::<Value>() }
        };
        let seen = read(member.clone()).await;
        let month = &seen["series"][0]["months"][0];
        assert_eq!(month["planned_fte_centi"], Value::Null, "{seen}");
        assert_eq!(month["variance_fte_centi"], Value::Null, "{seen}");
        assert_eq!(month["status"], "withheld", "{seen}");
        assert_eq!(seen["series"][0]["cumulative"]["planned_fte_centi"], Value::Null, "{seen}");
        let seen = read(hr.clone()).await;
        assert_eq!(seen["series"][0]["months"][0]["planned_fte_centi"], 80, "{seen}");

        // Who may say a figure came from the portfolio service: the service itself.
        let actual = json!({ "pool_pid": pool, "source_ref": "programme:alpha", "month": "2027-01-01",
                             "actual_fte_centi": 10, "source": "ppm" });
        let typed = request
            .put("/api/capacity/actuals")
            .add_header("authorization", hr.clone())
            .json(&actual)
            .await;
        assert_eq!(typed.status_code(), 403, "{}", typed.text());
        assert!(typed.text().contains("portfolio service"), "{}", typed.text());
        request
            .put("/api/capacity/actuals")
            .add_header("authorization", svc.clone())
            .json(&actual)
            .await
            .assert_status_ok();
    })
    .await;
}
