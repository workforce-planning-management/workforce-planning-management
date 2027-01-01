//! The pay gap report under enforcement (WPM-R144, WPM-D99).
//!
//! Its own test binary (the auth flag and policy are cached in process-wide `OnceLock`s). Proves who can read and
//! change what: a worker nothing, HR (who reads salaries masked) the categories but not a report made of salaries,
//! payroll and the service the report; that the report names no one and carries no head count; and that no audit
//! entry holds a figure.

use axa_test::prelude::*;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::SigningKey;
use rusty_paseto::core::{Footer, Key, Paseto, PasetoAsymmetricPrivateKey, Payload, Public, V4};
use serde_json::{Value, json};
use serial_test::serial;
use sha2::{Digest, Sha256};
use sqlx::Row;
use workforce_planning_management::absent::AbsentIsEmpty as _;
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

const CATEGORIES: &str = r#"{"sex":["female","male"]}"#;

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement_pay_gap -- --ignored`"]
#[allow(clippy::too_many_lines)] // one scenario read top to bottom
async fn only_those_who_may_read_salaries_get_the_report_and_it_names_no_one() {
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
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_EQUALITY_MONITORING_BASIS",
            "Test deployment: impact assessment PG-2",
        );
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_EQUALITY_CATEGORIES",
            CATEGORIES,
        );
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_EQUALITY_FLOOR", "5");
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_ISSUER",
            "http://localhost:1241",
        );
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY",
            "nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A",
        );
    }
    let bearer = |t: String| format!("Bearer {t}");
    let svc = bearer(sign_as(&kid, "svc-user", &[("svc", &["true"])]));
    let hr_p = uuid::Uuid::new_v4();
    let hr = bearer(sign_as(&kid, &hr_p.to_string(), &[("hr", &["true"])]));
    let payroll_p = uuid::Uuid::new_v4();
    let payroll = bearer(sign_as(
        &kid,
        &payroll_p.to_string(),
        &[("payroll", &["true"])],
    ));
    let worker_p = uuid::Uuid::new_v4();
    let worker = bearer(sign_as(&kid, &worker_p.to_string(), &[]));
    let admin = bearer(sign_as(&kid, "admin-user", &[("access", &["admin"])]));

    request::<App, _, _>(|request, ctx| async move {
        let org = format!("organization:{}", uuid::Uuid::new_v4());
        // Six women on 90,000 and six men on 100,000, all engineers, each with a declared sex.
        let mut pids = Vec::new();
        for i in 0..12 {
            let (sex, salary) = if i < 6 { ("female", 9_000_000) } else { ("male", 10_000_000) };
            let r = request.post("/api/workers").add_header("authorization", svc.clone()).json(&json!({
                "person_ref": format!("person:{}", uuid::Uuid::new_v4()), "organization_ref": org,
                "worker_number": format!("PGE-{i}"), "display_name": format!("Pay Gap Enforcement {i}"),
                "employment_type": "permanent", "department": "engineering", "job_title": "Engineer",
                "salary_minor": salary, "salary_currency": "GBP", "hired_on": "2020-01-05",
            })).await;
            assert_eq!(r.status_code(), 200, "{}", r.text());
            let pid = r.json::<Value>()["pid"].as_str().unwrap().to_string();
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                "INSERT INTO equality_declarations (worker_pid, category, value) VALUES ('{pid}', 'sex', '{sex}')"))).execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();
            pids.push(pid);
        }
        // The HR and payroll callers are workers of the organization too (so the organization is in their scope).
        for (p, n, role) in [(hr_p, "HR", "hr_admin"), (payroll_p, "PAY", "payroll_admin")] {
            let w = request.post("/api/workers").add_header("authorization", svc.clone()).json(&json!({
                "person_ref": format!("person:{p}"), "organization_ref": org, "worker_number": format!("PGE-{n}"),
                "display_name": format!("Pay Gap Enforcement {n}"), "employment_type": "permanent", "department": "people",
                "job_title": "Administrator", "hired_on": "2020-01-05" })).await.json::<Value>()["pid"].as_str().unwrap().to_string();
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                "INSERT INTO organization_memberships (pid, person_ref, organization_ref, worker_pid, role, starts_on) \
                 VALUES ('{}', 'person:{p}', '{org}', '{w}', '{role}', '2020-01-05')", uuid::Uuid::new_v4()))).execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();
        }
        let get = |path: String, t: String| {
            let request = &request;
            async move { request.get(&path).add_header("authorization", t).await }
        };
        let body = json!({ "organization_ref": org, "name": "Engineering",
            "basis": "Same skills, effort, responsibility and working conditions.", "job_titles": ["Engineer"] });

        // ── Categories: HR writes them; a worker cannot, and cannot read them ─────────────
        assert_eq!(request.post("/api/pay-categories").json(&body).await.status_code(), 401, "no token");
        assert_eq!(request.post("/api/pay-categories").add_header("authorization", worker.clone()).json(&body).await.status_code(), 403, "a worker");
        let made = request.post("/api/pay-categories").add_header("authorization", hr.clone()).json(&body).await;
        assert_eq!(made.status_code(), 200, "HR sets the categories: {}", made.text());
        let list = format!("/api/pay-categories?organization={org}");
        assert_eq!(get(list.clone(), worker.clone()).await.status_code(), 403, "a worker does not read them");
        assert_eq!(get(list.clone(), hr.clone()).await.status_code(), 200);
        let pc_pid = made.json::<Value>()["pid"].as_str().unwrap().to_string();
        assert_eq!(request.delete(&format!("/api/pay-categories/{pc_pid}")).add_header("authorization", worker.clone()).await.status_code(), 403);

        // ── The report: only a caller who may read salaries ──────────────────────────────
        let report = format!("/api/pay-transparency/gap-report?organization={org}&currency=GBP");
        assert_eq!(request.get(&report).await.status_code(), 401);
        assert_eq!(get(report.clone(), worker.clone()).await.status_code(), 403, "a worker");
        let masked = get(report.clone(), hr.clone()).await;
        assert_eq!(masked.status_code(), 403, "HR reads salaries masked, so not a report made of them: {}", masked.text());
        assert!(masked.text().contains("payroll read"), "{}", masked.text());
        let csv = format!("/api/pay-transparency/gap-report/csv?organization={org}&currency=GBP");
        assert_eq!(get(csv.clone(), worker.clone()).await.status_code(), 403);
        assert_eq!(get(csv.clone(), hr.clone()).await.status_code(), 403);

        let seen = get(report.clone(), payroll.clone()).await;
        assert_eq!(seen.status_code(), 200, "{}", seen.text());
        let text = seen.text();
        let parsed: Value = serde_json::from_str(&text).unwrap();
        let engineering = &parsed["report"]["categories"][0]["basic"];
        assert_eq!(engineering["status"], "shown");
        assert_eq!(engineering["value"]["gap_bp"], 1_000);
        // The service persona holds no membership in this organization, so it is not in its scope.
        assert_eq!(get(report.clone(), svc.clone()).await.status_code(), 404, "outside the organization's scope");
        let csv_text = get(csv.clone(), payroll.clone()).await.text();

        // ── It names no one, and no head count ──────────────────────────────────────────
        for pid in &pids {
            assert!(!text.contains(pid.as_str()) && !csv_text.contains(pid.as_str()), "a worker pid in the report");
        }
        for banned in ["Pay Gap Enforcement", "PGE-", "display_name", "worker_number", "headcount"] {
            assert!(!text.contains(banned) && !csv_text.contains(banned), "{banned} in the report");
        }

        // ── The audit says that it was read, and holds no figure ────────────────────────
        let rows = sqlx::query("SELECT action, snapshot::text AS snapshot FROM audit_logs WHERE entity IN ('pay_gap_report', 'pay_category') ORDER BY id").fetch_all(workforce_planning_management::db::pool(&ctx))
            .await.unwrap();
        let actions: Vec<String> = rows.iter().map(|r| r.try_get("action").unwrap()).collect();
        for expected in ["pay_category_set", "pay_gap_report_read", "pay_gap_report_exported"] {
            assert!(actions.iter().any(|a| a == expected), "{expected} in {actions:?}");
        }
        for row in &rows {
            let snapshot: Option<String> = row.try_get("snapshot").unwrap();
            let snapshot = snapshot.or_empty();
            for figure in ["9000000", "10000000", "gap_bp", "female", "male"] {
                assert!(!snapshot.contains(figure), "{figure} in an audit snapshot: {snapshot}");
            }
        }

        // ── The joint assessment signal: read like the report, recorded by those who may write ──────
        let signal = format!("/api/pay-transparency/joint-assessment?organization={org}&currency=GBP&reported_on=2020-01-01");
        assert_eq!(request.get(&signal).await.status_code(), 401);
        assert_eq!(get(signal.clone(), worker.clone()).await.status_code(), 403, "a worker");
        assert_eq!(get(signal.clone(), hr.clone()).await.status_code(), 403, "HR reads salaries masked");
        let due: Value = get(signal.clone(), payroll.clone()).await.json();
        assert_eq!(due["categories"][0]["signal"]["status"], "due", "ten percent, reported years ago, nothing recorded");
        let record = json!({ "organization_ref": org, "category": "Engineering", "reported_on": "2020-01-01",
            "justified": true, "justification": "Different grades under the published job evaluation scheme." });
        let records = format!("/api/pay-transparency/assessment-records?organization={org}");
        assert_eq!(request.put("/api/pay-transparency/assessment-records").json(&record).await.status_code(), 401);
        assert_eq!(request.put("/api/pay-transparency/assessment-records").add_header("authorization", worker.clone()).json(&record).await.status_code(), 403, "a worker");
        assert_eq!(request.put("/api/pay-transparency/assessment-records").add_header("authorization", payroll.clone()).json(&record).await.status_code(), 403, "payroll reads, it does not record");
        let put = request.put("/api/pay-transparency/assessment-records").add_header("authorization", hr.clone()).json(&record).await;
        assert_eq!(put.status_code(), 200, "HR records: {}", put.text());
        assert_eq!(get(records.clone(), worker.clone()).await.status_code(), 403, "a worker does not read the records");
        assert_eq!(get(records.clone(), hr.clone()).await.status_code(), 200);
        let after: Value = get(signal.clone(), payroll.clone()).await.json();
        assert_eq!(after["categories"][0]["signal"], json!({ "status": "not_due", "why": "justified" }));
        assert!(!after.to_string().contains("Pay Gap Enforcement"), "no worker named");
        let audits = sqlx::query("SELECT snapshot::text AS snapshot FROM audit_logs WHERE action IN ('pay_assessment_recorded', 'joint_assessment_read')").fetch_all(workforce_planning_management::db::pool(&ctx))
            .await.unwrap();
        assert!(audits.len() >= 2);
        for row in &audits {
            let snapshot: Option<String> = row.try_get("snapshot").unwrap();
            assert!(!snapshot.or_empty().contains("job evaluation"), "the words are not in the audit");
        }

        // ── The human capital report: HR, payroll and the service read it; a worker does not; it names no one ──
        let capital = format!("/api/reports/human-capital?organization={org}");
        assert_eq!(request.get(&capital).await.status_code(), 401);
        assert_eq!(get(capital.clone(), worker.clone()).await.status_code(), 403, "a worker");
        let hc = get(capital.clone(), hr.clone()).await;
        assert_eq!(hc.status_code(), 200, "HR reads it, and it holds no salary: {}", hc.text());
        let hc: Value = hc.json();
        assert!(!hc.to_string().contains("Pay Gap Enforcement"), "no worker named");
        assert!(hc["report"]["figures"].as_array().unwrap().iter().any(|f| f["key"] == "headcount"));

        // ── Pay position analysis: made of salaries, so payroll reads it; HR (masked) and a worker do not ──
        let range = format!("/api/reports/pay-range?organization={org}");
        assert_eq!(request.get(&range).await.status_code(), 401);
        assert_eq!(get(range.clone(), worker.clone()).await.status_code(), 403, "a worker");
        let masked = get(range.clone(), hr.clone()).await;
        assert_eq!(masked.status_code(), 403, "HR reads salaries masked: {}", masked.text());
        assert!(masked.text().contains("payroll read"), "{}", masked.text());
        let placed = get(range.clone(), payroll.clone()).await;
        assert_eq!(placed.status_code(), 200, "payroll reads it: {}", placed.text());
        assert!(!placed.text().contains("Pay Gap Enforcement"), "no worker named");

        // ── Recognised bodies and bargaining units: HR only, and no member or representative anywhere ──
        let bodies = format!("/api/recognised-bodies?organization={org}");
        assert_eq!(request.get(&bodies).await.status_code(), 401);
        assert_eq!(get(bodies.clone(), worker.clone()).await.status_code(), 403, "a worker");
        assert_eq!(get(bodies.clone(), hr.clone()).await.status_code(), 200, "HR");
        let new_body = json!({ "organization_ref": org, "name": "Enforcement Forum", "kind": "staff_forum", "basis": "voluntary_agreement", "recognised_on": "2020-01-01", "contact_role": "Head of Employee Relations" });
        assert_eq!(request.post("/api/recognised-bodies").json(&new_body).await.status_code(), 401);
        assert_eq!(request.post("/api/recognised-bodies").add_header("authorization", worker.clone()).json(&new_body).await.status_code(), 403, "a worker records none");
        let made = request.post("/api/recognised-bodies").add_header("authorization", hr.clone()).json(&new_body).await;
        assert_eq!(made.status_code(), 200, "HR records one: {}", made.text());
        let body_pid = made.json::<Value>()["pid"].as_str().unwrap().to_string();
        let unit = json!({ "name": "Everyone in engineering", "department": "engineering" });
        let units = format!("/api/recognised-bodies/{body_pid}/units");
        assert_eq!(request.post(&units).add_header("authorization", worker.clone()).json(&unit).await.status_code(), 403, "a worker adds no unit");
        assert_eq!(request.post(&units).add_header("authorization", hr.clone()).json(&unit).await.status_code(), 200, "HR adds one");
        assert_eq!(get(units.clone(), worker.clone()).await.status_code(), 403, "a worker reads no coverage");
        let covered = get(units.clone(), hr.clone()).await;
        assert_eq!(covered.status_code(), 200, "HR reads coverage: {}", covered.text());
        assert!(!covered.text().contains("Pay Gap Enforcement"), "no worker named: {}", covered.text());
        // Collective agreements: HR keeps them; HR and payroll read what applies to a worker; a worker reads neither.
        let unit_pid = request.get(&units).add_header("authorization", hr.clone()).await.json::<Value>()["units"][0]["pid"].as_str().unwrap().to_string();
        let agreements = format!("/api/bargaining-units/{unit_pid}/agreements");
        let agreement = json!({ "title": "Enforcement terms", "source": "Test agreement", "effective_from": "2020-01-01" });
        assert_eq!(request.post(&agreements).add_header("authorization", worker.clone()).json(&agreement).await.status_code(), 403, "a worker records none");
        assert_eq!(request.post(&agreements).add_header("authorization", hr.clone()).json(&agreement).await.status_code(), 200, "HR records one");
        assert_eq!(request.get(&agreements).await.status_code(), 401);
        assert_eq!(get(agreements.clone(), worker.clone()).await.status_code(), 403, "a worker");
        assert_eq!(get(agreements.clone(), hr.clone()).await.status_code(), 200, "HR");
        let pack = format!("/api/bargaining-units/{unit_pid}/information-pack");
        assert_eq!(request.get(&pack).await.status_code(), 401);
        assert_eq!(get(pack.clone(), worker.clone()).await.status_code(), 403, "a worker is given no pack");
        let given = get(pack.clone(), hr.clone()).await;
        assert_eq!(given.status_code(), 200, "HR reads it: {}", given.text());
        assert!(!given.text().contains("Pay Gap Enforcement"), "no worker named: {}", given.text());
        let facility = format!("/api/recognised-bodies/{body_pid}/facility-time");
        let period = json!({ "period_start": "2030-01-01", "period_end": "2030-12-31", "minutes": 600 });
        assert_eq!(request.post(&facility).add_header("authorization", worker.clone()).json(&period).await.status_code(), 403, "a worker records none");
        assert_eq!(request.post(&facility).add_header("authorization", hr.clone()).json(&period).await.status_code(), 200, "HR records one");
        assert_eq!(get(facility.clone(), worker.clone()).await.status_code(), 403, "a worker reads none");
        assert_eq!(get(facility.clone(), hr.clone()).await.status_code(), 200, "HR");
        let gates = format!("/api/decision-gates?organization={org}");
        assert_eq!(request.get(&gates).await.status_code(), 401);
        assert_eq!(get(gates.clone(), worker.clone()).await.status_code(), 403, "a worker");
        assert_eq!(get(gates.clone(), hr.clone()).await.status_code(), 200, "HR");
        let new_gate = json!({ "organization_ref": org, "change_kind": "new_monitoring", "body_pid": body_pid });
        assert_eq!(request.post("/api/decision-gates").add_header("authorization", worker.clone()).json(&new_gate).await.status_code(), 403, "a worker sets none");
        assert_eq!(request.post("/api/decision-gates").add_header("authorization", hr.clone()).json(&new_gate).await.status_code(), 200, "HR sets one");
        let check = format!("/api/decision-gates/check?organization={org}&change=new_monitoring");
        assert_eq!(get(check.clone(), worker.clone()).await.status_code(), 403, "a worker");
        assert_eq!(get(check.clone(), hr.clone()).await.status_code(), 200, "HR");
        let of_worker = format!("/api/workers/{}/collective-agreements", pids[0]);
        assert_eq!(request.get(&of_worker).await.status_code(), 401);
        assert_eq!(get(of_worker.clone(), worker.clone()).await.status_code(), 403, "a worker reads no one's, not even their own");
        assert_eq!(get(of_worker.clone(), hr.clone()).await.status_code(), 200, "HR");
        assert_eq!(get(of_worker.clone(), payroll.clone()).await.status_code(), 200, "payroll");


        // ── The consultation register: HR only ──
        let register = format!("/api/consultations?organization={org}");
        assert_eq!(request.get(&register).await.status_code(), 401);
        assert_eq!(get(register.clone(), worker.clone()).await.status_code(), 403, "a worker");
        assert_eq!(get(register.clone(), hr.clone()).await.status_code(), 200, "HR");
        let proposal = json!({ "body_pid": body_pid, "establishment": "Enforcement site", "profile": "great_britain", "establishment_size": 100, "dismissals": 20, "earliest_termination_on": "2030-01-31", "topics": ["redundancy"] });
        assert_eq!(request.post("/api/consultations").add_header("authorization", worker.clone()).json(&proposal).await.status_code(), 403, "a worker opens none");
        let opened = request.post("/api/consultations").add_header("authorization", hr.clone()).json(&proposal).await;
        assert_eq!(opened.status_code(), 200, "HR opens one: {}", opened.text());
        let consult = opened.json::<Value>()["pid"].as_str().unwrap().to_string();
        let timeline = format!("/api/consultations/{consult}/timeline");
        assert_eq!(get(timeline.clone(), worker.clone()).await.status_code(), 403, "a worker reads no timeline");
        assert_eq!(get(timeline.clone(), hr.clone()).await.status_code(), 200, "HR");
        assert_eq!(request.post(&format!("/api/consultations/{consult}/begin")).add_header("authorization", worker.clone()).json(&json!({ "started_on": "2020-01-01" })).await.status_code(), 403);
        assert_eq!(request.post(&format!("/api/consultations/{consult}/close")).add_header("authorization", worker.clone()).json(&json!({ "outcome": "withdrawn", "ended_on": "2020-01-01" })).await.status_code(), 403);

        // ── Equipment: HR keeps the asset list and issues; a worker may not ──
        let assets = format!("/api/assets?organization={org}");
        assert_eq!(request.get(&assets).await.status_code(), 401);
        assert_eq!(get(assets.clone(), worker.clone()).await.status_code(), 403, "a worker");
        assert_eq!(get(assets.clone(), hr.clone()).await.status_code(), 200, "HR");
        let new_asset = json!({ "organization_ref": org, "kind": "laptop", "tag": "ENF-1", "owner_role": "IT" });
        assert_eq!(request.post("/api/assets").add_header("authorization", worker.clone()).json(&new_asset).await.status_code(), 403, "a worker adds none");
        assert_eq!(request.post("/api/assets").add_header("authorization", hr.clone()).json(&new_asset).await.status_code(), 200, "HR adds one");
        let asset = request.post("/api/assets").add_header("authorization", hr.clone()).json(&json!({ "organization_ref": org, "kind": "phone", "tag": "ENF-2", "owner_role": "IT" })).await.json::<Value>()["pid"].as_str().unwrap().to_string();
        assert_eq!(request.post(&format!("/api/assets/{asset}/issue")).add_header("authorization", worker.clone()).json(&json!({ "worker_pid": pids[0] })).await.status_code(), 403, "a worker issues nothing");
        let issue = request.post(&format!("/api/assets/{asset}/issue")).add_header("authorization", hr.clone()).json(&json!({ "worker_pid": pids[0] })).await;
        assert_eq!(issue.status_code(), 200, "HR issues: {}", issue.text());
        let issue = issue.json::<Value>()["pid"].as_str().unwrap().to_string();
        let back = format!("/api/asset-issues/{issue}/return");
        assert_eq!(request.post(&back).json(&json!({ "outcome": "returned" })).await.status_code(), 401);
        assert_eq!(request.post(&back).add_header("authorization", worker.clone()).json(&json!({ "outcome": "returned" })).await.status_code(), 403, "a worker records no return");
        assert_eq!(request.post(&back).add_header("authorization", hr.clone()).json(&json!({ "outcome": "returned" })).await.status_code(), 200, "HR does");

        // ── Policies: HR keeps them; the acknowledgement is the worker's own; the names are HR's ──
        let me = request.post("/api/workers").add_header("authorization", svc.clone()).json(&json!({
            "person_ref": format!("person:{worker_p}"), "organization_ref": org, "worker_number": "PGE-ME",
            "display_name": "Pay Gap Enforcement Me", "employment_type": "permanent", "department": "engineering",
            "job_title": "Engineer", "hired_on": "2020-01-05" })).await.json::<Value>()["pid"].as_str().unwrap().to_string();
        let policy_body = json!({ "organization_ref": org, "name": "Conduct" });
        assert_eq!(request.post("/api/policies").json(&policy_body).await.status_code(), 401);
        assert_eq!(request.post("/api/policies").add_header("authorization", worker.clone()).json(&policy_body).await.status_code(), 403, "a worker adds no policy");
        let policy = request.post("/api/policies").add_header("authorization", hr.clone()).json(&policy_body).await;
        assert_eq!(policy.status_code(), 200, "{}", policy.text());
        for name in ["  ", &"x".repeat(121)] {
            let bad = json!({ "organization_ref": org, "name": name });
            assert_eq!(request.post("/api/policies").add_header("authorization", hr.clone()).json(&bad).await.status_code(), 422, "{name:?}");
        }
        let policy = policy.json::<Value>()["pid"].as_str().unwrap().to_string();
        let rename = format!("/api/policies/{policy}");
        let new_name = json!({ "name": "Code of conduct" });
        assert_eq!(request.patch(&rename).json(&new_name).await.status_code(), 401);
        assert_eq!(request.patch(&rename).add_header("authorization", worker.clone()).json(&new_name).await.status_code(), 403, "a worker renames no policy");
        assert_eq!(request.patch(&rename).add_header("authorization", hr.clone()).json(&new_name).await.status_code(), 200, "HR renames");
        let version = request.post(&format!("/api/policies/{policy}/versions")).add_header("authorization", hr.clone())
            .json(&json!({ "title": "Conduct", "document_ref": "doc:conduct", "effective_on": "2026-01-01", "audience": "all" })).await;
        assert_eq!(version.status_code(), 200, "{}", version.text());
        let version = version.json::<Value>()["pid"].as_str().unwrap().to_string();
        let ack = "/api/me/policy-acknowledgements";
        let ack_body = json!({ "version_pid": version });
        assert_eq!(request.post(ack).json(&ack_body).await.status_code(), 401);
        // It is the caller's own act: HR has no worker record of the audience here, and no route acknowledges for another.
        assert_eq!(request.post(&format!("/api/workers/{me}/policy-acknowledgements")).add_header("authorization", hr.clone()).json(&ack_body).await.status_code(), 404, "there is no route to acknowledge for someone");
        let own = request.post(ack).add_header("authorization", worker.clone()).json(&ack_body).await;
        assert_eq!(own.status_code(), 200, "the worker's own: {}", own.text());
        let again = request.post(ack).add_header("authorization", worker.clone()).json(&ack_body).await;
        assert_eq!(again.json::<Value>()["acknowledged_on"], own.json::<Value>()["acknowledged_on"], "the first day is kept");
        let mine = get("/api/me/policies".to_string(), worker.clone()).await;
        assert_eq!(mine.json::<Value>()["waiting"], 0);
        // A version that is not the newest in force cannot be acknowledged.
        let newer = request.post(&format!("/api/policies/{policy}/versions")).add_header("authorization", hr.clone())
            .json(&json!({ "title": "Conduct", "document_ref": "doc:conduct-2", "effective_on": "2026-02-01", "audience": "all" })).await;
        assert_eq!(newer.status_code(), 200);
        assert_eq!(request.post(ack).add_header("authorization", worker.clone()).json(&ack_body).await.status_code(), 422, "version 1 is superseded");
        assert_eq!(get("/api/me/policies".to_string(), worker.clone()).await.json::<Value>()["waiting"], 1, "version 2 waits");
        let named = format!("/api/policy-versions/{version}/acknowledgements");
        assert_eq!(get(named.clone(), worker.clone()).await.status_code(), 403, "a worker does not read the names");
        let record = get(named.clone(), hr.clone()).await;
        assert_eq!(record.status_code(), 200, "{}", record.text());
        assert!(record.text().contains("PGE-ME"), "HR sees who");
        let counts = format!("/api/workers/{me}/team-policy-counts?version_pid={version}");
        assert_eq!(get(counts.clone(), worker.clone()).await.status_code(), 200, "a manager (here, any worker as themself) reads counts, which are nothing under the floor");
        assert_eq!(get(counts, hr.clone()).await.status_code(), 200);

        // A manager's count of team equipment is for that manager (or HR); no item is named.
        let other = request.post("/api/workers").add_header("authorization", svc.clone()).json(&json!({
            "person_ref": format!("person:{}", uuid::Uuid::new_v4()), "organization_ref": org, "worker_number": "PGE-OTHER",
            "display_name": "Pay Gap Enforcement Other", "employment_type": "permanent", "department": "engineering",
            "job_title": "Engineer", "hired_on": "2020-01-05" })).await.json::<Value>()["pid"].as_str().unwrap().to_string();
        let team_equipment = |who: &str| format!("/api/workers/{who}/team-equipment-count");
        assert_eq!(request.get(&team_equipment(&me)).await.status_code(), 401);
        assert_eq!(get(team_equipment(&me), worker.clone()).await.status_code(), 200, "a manager reads their own");
        assert_eq!(get(team_equipment(&other), worker.clone()).await.status_code(), 403, "not another manager's");
        assert_eq!(get(team_equipment(&other), hr.clone()).await.status_code(), 200, "HR may");

        // ── Credentials: the worker issues from their own verified entry; the issuer key and the list are public ──
        use workforce_planning_management::rules::credential as cred;
        let public = request.get("/api/credentials/issuer").await;
        assert_eq!(public.status_code(), 200, "a verifier needs no account: {}", public.text());
        let public: Value = public.json();
        assert_eq!(public["jwk"]["x"], "11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo");
        assert!(public["jwk"].get("d").is_none(), "the private half never leaves");
        let x: [u8; 32] = base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, public["jwk"]["x"].as_str().unwrap()).unwrap().try_into().unwrap();
        assert_eq!(request.post("/api/me/credentials").json(&json!({ "cpd_entry_pid": uuid::Uuid::new_v4() })).await.status_code(), 401);
        let entry = uuid::Uuid::new_v4();
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "INSERT INTO cpd_entries (pid, worker_pid, entry_date, activity, category, unit, amount_hundredths, source) \
             VALUES ('{entry}', '{me}', '2026-09-01', 'Safeguarding refresher', 'course', 'hours', 600, 'self')"))).execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();
        let issue = |entry: uuid::Uuid| {
            let (request, worker) = (&request, worker.clone());
            async move { request.post("/api/me/credentials").add_header("authorization", worker).json(&json!({ "cpd_entry_pid": entry })).await }
        };
        assert_eq!(issue(entry).await.status_code(), 422, "an unverified entry is not issued");
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("UPDATE cpd_entries SET verified_on = '2026-09-02', verified_by = 'hr' WHERE pid = '{entry}'"))).execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();
        assert_eq!(issue(uuid::Uuid::new_v4()).await.status_code(), 404, "an entry that is not there");
        let issued = issue(entry).await;
        assert_eq!(issued.status_code(), 200, "{}", issued.text());
        let issued: Value = issued.json();
        let payload = cred::verify(&x, issued["credential"].as_str().unwrap()).expect("the credential verifies against the published key");
        assert_eq!(payload["type"][1], "OpenBadgeCredential");
        assert_eq!(payload["credentialSubject"]["achievement"]["name"], "Safeguarding refresher");
        assert!(!payload.to_string().contains("Pay Gap Enforcement"), "no person is named in it");
        assert!(!payload.to_string().contains(&me), "nor is a worker pid");
        assert_eq!(issue(entry).await.status_code(), 422, "one live credential per entry");
        let index = issued["status_index"].as_u64().unwrap() as usize;
        let list: Value = request.get("/api/credentials/status-list").await.json();
        let signed = cred::verify(&x, list["jwt"].as_str().unwrap()).expect("the list verifies too");
        assert_eq!(cred::is_revoked(signed["credentialSubject"]["encodedList"].as_str().unwrap(), index), Ok(false));
        let mine: Value = get("/api/me/credentials".to_string(), worker.clone()).await.json();
        assert!(!mine.to_string().contains(issued["credential"].as_str().unwrap()), "the credential is not kept");
        // A worker cannot revoke through the HR route; HR can; and then the list says so and the entry can be issued again.
        let pid = issued["pid"].as_str().unwrap().to_string();
        assert_eq!(request.post(&format!("/api/credentials/{pid}/revoke")).add_header("authorization", worker.clone()).await.status_code(), 403);
        assert_eq!(request.post(&format!("/api/credentials/{pid}/revoke")).add_header("authorization", hr.clone()).await.status_code(), 200);
        assert_eq!(request.post(&format!("/api/me/credentials/{pid}/revoke")).add_header("authorization", worker.clone()).await.status_code(), 422, "already revoked");
        let list: Value = request.get("/api/credentials/status-list").await.json();
        let signed = cred::verify(&x, list["jwt"].as_str().unwrap()).unwrap();
        assert_eq!(cred::is_revoked(signed["credentialSubject"]["encodedList"].as_str().unwrap(), index), Ok(true));
        let again = issue(entry).await;
        assert_eq!(again.status_code(), 200, "a revoked credential can be replaced");
        assert_ne!(again.json::<Value>()["status_index"], issued["status_index"], "with a place of its own on the list");
        let second = again.json::<Value>()["pid"].as_str().unwrap().to_string();
        assert_eq!(request.post(&format!("/api/me/credentials/{second}/revoke")).add_header("authorization", worker.clone()).await.status_code(), 200, "the worker withdraws their own");

        // ── A credential from an entry that names a skill carries the skill's ESCO and SFIA references ──
        let skill = uuid::Uuid::new_v4();
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("INSERT INTO skills (pid, name, category) VALUES ('{skill}', 'Safeguarding practice', 'technical')"))).execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();
        for (slug, reference, label) in [("esco", "http://data.europa.eu/esco/skill/safeguarding", "safeguard vulnerable people"), ("sfia", "SAFE", "Safeguarding")] {
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!("INSERT INTO skill_external_refs (pid, skill_pid, framework_slug, ref, label) VALUES (gen_random_uuid(), '{skill}', '{slug}', '{reference}', '{label}')"))).execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();
        }
        let tagged = uuid::Uuid::new_v4();
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "INSERT INTO cpd_entries (pid, worker_pid, entry_date, activity, category, unit, amount_hundredths, source, verified_on, verified_by, skill_pid) \
             VALUES ('{tagged}', '{me}', '2026-09-03', 'Safeguarding level 3', 'course', 'hours', 300, 'self', '2026-09-04', 'hr', '{skill}')"))).execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();
        let with_skill = issue(tagged).await;
        assert_eq!(with_skill.status_code(), 200, "{}", with_skill.text());
        let with_skill: Value = with_skill.json();
        let aligned = cred::verify(&x, with_skill["credential"].as_str().unwrap()).unwrap();
        let alignment = aligned["credentialSubject"]["achievement"]["alignment"].as_array().expect("an alignment").clone();
        assert_eq!(alignment.len(), 2);
        assert_eq!((alignment[0]["targetFramework"].as_str(), alignment[0]["targetUrl"].as_str()), (Some("ESCO"), Some("http://data.europa.eu/esco/skill/safeguarding")), "ESCO first, as a link");
        assert_eq!((alignment[1]["targetFramework"].as_str(), alignment[1]["targetCode"].as_str()), (Some("SFIA"), Some("SAFE")));
        assert!(aligned["credentialSubject"]["achievement"].get("alignment").is_some() && payload["credentialSubject"]["achievement"].get("alignment").is_none(), "an entry with no skill has none, not a guess");

        // ── The crosswalk: anyone signed in reads it; HR states it; a worker does not ──
        let mapping = json!({ "from_skill_pid": uuid::Uuid::new_v4(), "to_skill_pid": uuid::Uuid::new_v4(), "confidence": "exact", "basis": "authority", "source": "x" });
        assert_eq!(request.get("/api/skill-mappings").await.status_code(), 401);
        assert_eq!(get("/api/skill-mappings".to_string(), worker.clone()).await.status_code(), 200);
        assert_eq!(request.post("/api/skill-mappings").add_header("authorization", worker.clone()).json(&mapping).await.status_code(), 403, "a worker states no mapping");
        assert_eq!(request.post("/api/skill-mappings").add_header("authorization", hr.clone()).json(&mapping).await.status_code(), 422, "HR may; these skills do not exist");

        // ── The AI register: any signed-in caller reads it; HR records; nobody else ──────────────────
        assert_eq!(request.get("/api/ai-register").await.status_code(), 401);
        assert_eq!(get("/api/ai-register".to_string(), worker.clone()).await.status_code(), 200, "a worker reads how people are scored");
        let entry = json!({ "overseer_role": "Head of Resourcing" });
        assert_eq!(request.put("/api/ai-register/S3").json(&entry).await.status_code(), 401);
        assert_eq!(request.put("/api/ai-register/S3").add_header("authorization", worker.clone()).json(&entry).await.status_code(), 403, "a worker");
        let recorded = request.put("/api/ai-register/S3").add_header("authorization", hr.clone()).json(&entry).await;
        assert_eq!(recorded.status_code(), 200, "HR records: {}", recorded.text());

        // ── MCP: the endpoint needs a token, and a tool is refused exactly as its route is ──────────────
        let tool = |name: &str, arguments: Value| json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } });
        let call = json!(tool("human_capital_report", json!({ "organization": org })));
        let denied = request.post("/mcp").json(&call).await;
        assert_eq!(denied.status_code(), 401, "no token");
        assert_eq!(denied.header("www-authenticate").to_str().unwrap(), "Bearer", "a 401 names its scheme; there is no metadata until it is configured");
        assert_eq!(request.get("/.well-known/oauth-protected-resource").await.status_code(), 404, "not configured: not described");
        // OAuth protected-resource metadata (RFC 9728, WPM-T304): public once configured, and the 401 on /mcp points at it.
        unsafe {
            std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_MCP_RESOURCE", "http://localhost:1241/mcp");
            std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_MCP_AUTHORIZATION_SERVERS", "https://login.example/realms/wpm, https://other.example");
        }
        for path in ["/.well-known/oauth-protected-resource/mcp", "/.well-known/oauth-protected-resource"] {
            let meta = if path.ends_with("/mcp") { request.get("/.well-known/oauth-protected-resource/mcp").await } else { request.get("/.well-known/oauth-protected-resource").await };
            assert_eq!(meta.status_code(), 200, "{path} is public: {}", meta.text());
            let doc: Value = meta.json();
            assert_eq!(doc["resource"], "http://localhost:1241/mcp");
            assert_eq!(doc["authorization_servers"], json!(["https://login.example/realms/wpm", "https://other.example"]));
            assert_eq!(doc["bearer_methods_supported"], json!(["header"]));
        }
        // Audience binding (WPM-R159, WPM-D110): a valid token whose audience is not the resource is refused at /mcp, and still works on the API.
        let wrong_audience = request.post("/mcp").add_header("authorization", hr.clone()).json(&call).await;
        assert_eq!(wrong_audience.status_code(), 401, "a token for \"{AUDIENCE}\" is not for this resource: {}", wrong_audience.text());
        assert!(wrong_audience.text().contains("not issued for this MCP resource"));
        assert!(wrong_audience.header("www-authenticate").to_str().unwrap().starts_with("Bearer resource_metadata="));
        let pointed = request.post("/mcp").json(&call).await;
        assert_eq!(pointed.status_code(), 401);
        assert_eq!(
            pointed.header("www-authenticate").to_str().unwrap(),
            "Bearer resource_metadata=\"http://localhost:1241/.well-known/oauth-protected-resource/mcp\""
        );
        let other = request.get("/api/workers").await;
        assert_eq!(other.status_code(), 401);
        assert_eq!(other.header("www-authenticate").to_str().unwrap(), "Bearer", "an API route's 401 names the scheme without the MCP pointer");
        unsafe {
            std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_MCP_AUTHORIZATION_SERVERS", "http://not-https.example");
        }
        assert_eq!(request.get("/.well-known/oauth-protected-resource").await.status_code(), 500, "unusable settings are an error, not a made-up document");
        unsafe {
            std::env::remove_var("WORKFORCE_PLANNING_MANAGEMENT_MCP_RESOURCE");
            std::env::remove_var("WORKFORCE_PLANNING_MANAGEMENT_MCP_AUTHORIZATION_SERVERS");
        }
        let as_worker: Value = request.post("/mcp").add_header("authorization", worker.clone()).json(&call).await.json();
        assert_eq!(as_worker["result"]["isError"], true, "a worker is refused the report by the API itself");
        assert!(as_worker["result"]["content"][0]["text"].as_str().unwrap().contains("403"), "{as_worker}");
        let as_hr: Value = request.post("/mcp").add_header("authorization", hr.clone()).json(&call).await.json();
        assert_eq!(as_hr["result"]["isError"], false, "HR reads it: {as_hr}");
        assert!(!as_hr.to_string().contains("Pay Gap Enforcement"), "no worker named");
        let salary_free = request.post("/mcp").add_header("authorization", worker.clone()).json(&tool("ai_register", json!({}))).await.json::<Value>();
        assert_eq!(salary_free["result"]["isError"], false, "a worker reads how people are scored");
        // It cannot be steered to a route outside the table.
        let steer = request.post("/mcp").add_header("authorization", worker.clone()).json(&tool("get_workforce_plan", json!({ "pid": "../workers" }))).await.json::<Value>();
        assert_eq!(steer["result"]["isError"], true);

        // ── Webhooks: administrators only, and the secret is a name, not a value ─────────────────────
        let subs = "/api/webhook-subscriptions";
        let new = json!({ "name": "Payroll", "url": "https://hooks.example/wpm", "kinds": ["worker_terminated"], "secret_ref": "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_PAYROLL" });
        assert_eq!(request.get(subs).await.status_code(), 401);
        assert_eq!(get(subs.to_string(), worker.clone()).await.status_code(), 403, "a worker");
        assert_eq!(get(subs.to_string(), hr.clone()).await.status_code(), 403, "HR is not an administrator");
        assert_eq!(request.post(subs).add_header("authorization", hr.clone()).json(&new).await.status_code(), 403, "HR may not subscribe");
        assert_eq!(request.post(subs).add_header("authorization", worker.clone()).json(&new).await.status_code(), 403);
        let made = request.post(subs).add_header("authorization", admin.clone()).json(&new).await;
        assert_eq!(made.status_code(), 200, "an administrator subscribes: {}", made.text());
        let hook: Value = made.json();
        assert_eq!(get(subs.to_string(), admin.clone()).await.status_code(), 200);
        let log = format!("{subs}/{}/deliveries", hook["pid"].as_str().unwrap());
        assert_eq!(get(log.clone(), hr.clone()).await.status_code(), 403);
        assert_eq!(get(log, admin.clone()).await.status_code(), 200);
        assert_eq!(request.delete(&format!("{subs}/{}", hook["pid"].as_str().unwrap())).add_header("authorization", hr.clone()).await.status_code(), 403);
        assert_eq!(request.delete(&format!("{subs}/{}", hook["pid"].as_str().unwrap())).add_header("authorization", admin.clone()).await.status_code(), 200);

        // ── Positions: HR plans and links; a reader sees that a seat is held, not by whom ───────────────
        let seat = json!({ "organization_ref": org, "cost_centre": "CC-9", "title": "Engineer", "budget_fte_percent": 100, "funding_kind": "core" });
        assert_eq!(request.post("/api/positions").json(&seat).await.status_code(), 401);
        assert_eq!(request.post("/api/positions").add_header("authorization", worker.clone()).json(&seat).await.status_code(), 403, "a worker");
        let made = request.post("/api/positions").add_header("authorization", hr.clone()).json(&seat).await;
        assert_eq!(made.status_code(), 200, "HR plans a seat: {}", made.text());
        let seat_pid = made.json::<Value>()["pid"].as_str().unwrap().to_string();
        let someone = sqlx::query(sqlx::AssertSqlSafe(format!("SELECT pid::text AS pid FROM workers WHERE organization_ref = '{org}' LIMIT 1"))).fetch_optional(workforce_planning_management::db::pool(&ctx)).await.unwrap().unwrap();
        let someone: String = someone.try_get("pid").unwrap();
        for step in ["approved"] {
            let moved = request.post(&format!("/api/positions/{seat_pid}/status")).add_header("authorization", hr.clone()).json(&json!({ "to": step })).await;
            assert_eq!(moved.status_code(), 200, "{}", moved.text());
        }
        assert_eq!(request.put(&format!("/api/positions/{seat_pid}/holder")).add_header("authorization", worker.clone()).json(&json!({ "worker_pid": someone })).await.status_code(), 403);
        let linked = request.put(&format!("/api/positions/{seat_pid}/holder")).add_header("authorization", hr.clone()).json(&json!({ "worker_pid": someone })).await;
        assert_eq!(linked.status_code(), 200, "{}", linked.text());
        let listing = format!("/api/positions?organization={org}");
        let as_hr: Value = get(listing.clone(), hr.clone()).await.json();
        assert_eq!(as_hr["positions"][0]["holder_worker_pid"], someone, "HR sees who holds it");
        // Outside the organization the worker sees nothing; as a plain member of it they see the seat and not the holder.
        assert_eq!(get(listing.clone(), worker.clone()).await.status_code(), 404);
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "INSERT INTO organization_memberships (pid, person_ref, organization_ref, role, starts_on) VALUES ('{}', 'person:{worker_p}', '{org}', 'member', '2020-01-01')",
            uuid::Uuid::new_v4()))).execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();
        let as_worker = get(listing.clone(), worker.clone()).await;
        assert_eq!(as_worker.status_code(), 200, "{}", as_worker.text());
        let as_worker: Value = as_worker.json();
        assert!(!as_worker.to_string().contains(&someone), "a reader does not see the holder: {as_worker}");
        assert_eq!(as_worker["positions"][0]["held"], true);
        let est_worker: Value = get(format!("/api/positions/establishment?organization={org}"), worker.clone()).await.json();
        assert_eq!(est_worker["small_group_floor"], 10, "a plain member gets the floor");
        assert_eq!(est_worker["cost_centres"][0]["held"], json!({ "status": "withheld" }), "one seat is under it");
        assert_eq!(est_worker["cost_centres"][0]["budgeted"]["status"], "known");
        let est = format!("/api/positions/establishment?organization={org}");
        let est_hr: Value = get(est.clone(), hr.clone()).await.json();
        assert_eq!(est_hr["small_group_floor"], Value::Null, "HR sees the unfloored figures");

        // ── Take the sex answers away and there is nothing to compare ────────────────────
        sqlx::raw_sql("DELETE FROM equality_declarations").execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();
        let none: Value = get(report.clone(), payroll.clone()).await.json();
        assert_eq!(none["report"]["categories"][0]["basic"], json!({ "status": "unknown", "value": "no_workers" }));
        assert_eq!(none["report"]["exclusions"]["no_sex_declared"], json!({ "status": "exactly", "value": 16 })); // twelve engineers, HR, payroll and the policy and equipment tests' workers
    })
    .await;
}
