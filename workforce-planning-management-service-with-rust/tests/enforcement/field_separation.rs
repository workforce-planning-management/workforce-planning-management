//! Field separation under enforcement (WPM-R114, WPM-R267, WPM-T586): who learns that leave is sickness leave, who
//! reads pay, and what no one can read because no field holds it.
//!
//! One named check per row of the claim in `spec/supplier-assurance.md` ("Field-level separation of sickness,
//! disciplinary, and pay"), against the shipped reference policy:
//!
//! | Caller | Sickness leave | Pay |
//! | --- | --- | --- |
//! | the worker | their own, kind and dates | their salary and payslips |
//! | line manager | **that it is sickness leave**, its dates and status; never why | nothing: salary withheld, payslips refused |
//! | colleague | only "not available" on a rota | nothing |
//! | HR | kind and dates; never why | salary and payslip amounts withheld |
//! | payroll | kind and dates; never why | salary and payslips |
//! | support (a supplier's engineer; no such role exists) | refused | refused |
//!
//! "Never why" is not a rule about readers: a sickness request cannot carry a reason (WPM-D73) and no column holds a
//! diagnosis or a disciplinary matter, which the last check reads from the database's own catalogue.

use axa_test::prelude::*;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::SigningKey;
use rusty_paseto::core::{Footer, Key, Paseto, PasetoAsymmetricPrivateKey, Payload, Public, V4};
use serde_json::{Value, json};
use serial_test::serial;
use sha2::{Digest, Sha256};
use sqlx::Row;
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

/// The fields a leave request may show. A new one (above all, one that says why) must change this list on purpose.
const LEAVE_FIELDS: &[&str] = &[
    "created_at",
    "updated_at",
    "id",
    "pid",
    "worker_pid",
    "kind",
    "start_on",
    "end_on",
    "days",
    "status",
    "negative_balance",
    "reason",
    "decided_by",
    "decided_at",
    "deleted_at",
];

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
#[allow(clippy::too_many_lines)] // one matrix read top to bottom
async fn sickness_and_pay_are_separated_by_who_asks() {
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
    let [worker_p, mgr_p, colleague_p, support_p] = [(); 4].map(|()| uuid::Uuid::new_v4());
    let bearer = |t: String| format!("Bearer {t}");
    let as_person = |p: uuid::Uuid| bearer(sign_as(&kid, &p.to_string(), &[]));
    let svc = bearer(sign_as(&kid, "svc-user", &[("svc", &["true"])]));
    let hr = bearer(sign_as(&kid, "hr-user", &[("hr", &["true"])]));
    let payroll = bearer(sign_as(&kid, "payroll-user", &[("payroll", &["true"])]));
    // A supplier's support engineer. The policy has no support role (WPM-R267 is not built), so whatever a token calls
    // itself, it is a signed-in person with no place in the organization.
    let support = bearer(sign_as(
        &kid,
        &support_p.to_string(),
        &[("support", &["true"]), ("role", &["support"])],
    ));

    request::<App, _, _>(|request, ctx| async move {
        let org = format!("organization:{}", uuid::Uuid::new_v4());
        let make = |person: uuid::Uuid, number: &'static str, manager: Option<String>| {
            let (request, t, org) = (&request, svc.clone(), org.clone());
            async move {
                let mut body = json!({
                    "person_ref": format!("person:{person}"), "organization_ref": org,
                    "worker_number": number, "display_name": format!("Test Worker {number}"),
                    "employment_type": "permanent", "department": "engineering",
                    "job_title": "Engineer", "hired_on": "2026-01-05",
                    "salary_minor": 3_600_000, "salary_currency": "GBP",
                });
                if let Some(m) = manager {
                    body["manager_pid"] = json!(m);
                }
                let r = request.post("/api/workers").add_header("authorization", t).json(&body).await;
                assert_eq!(r.status_code(), 200, "{number}");
                r.json::<Value>()["pid"].as_str().unwrap().to_string()
            }
        };
        let w_mgr = make(mgr_p, "FS-M", None).await;
        let w = make(worker_p, "FS-W", Some(w_mgr.clone())).await;
        let w_col = make(colleague_p, "FS-C", None).await;
        for (person, wp) in [(worker_p, &w), (mgr_p, &w_mgr), (colleague_p, &w_col)] {
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                "INSERT INTO organization_memberships (pid, person_ref, organization_ref, worker_pid, role, starts_on) \
                 VALUES ('{}', 'person:{person}', '{org}', '{wp}', 'member', '2026-01-05')",
                uuid::Uuid::new_v4()
            )))
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        }
        let post = |path: String, token: String, body: Value| {
            let request = &request;
            async move { request.post(&path).add_header("authorization", token).json(&body).await }
        };
        let get = |path: String, token: String| {
            let request = &request;
            async move { request.get(&path).add_header("authorization", token).await }
        };
        let ok = |path: String, body: Value| {
            let (post, t) = (&post, svc.clone());
            async move {
                let r = post(path.clone(), t, body).await;
                assert_eq!(r.status_code(), 200, "{path}: {}", r.text());
                r.json::<Value>()
            }
        };
        ok(format!("/api/workers/{w}/status"), json!({ "to": "active" })).await;
        ok(format!("/api/workers/{w}/leave-entitlements"), json!({ "kind": "sick", "year": 2026, "entitled_days": 30 })).await;

        // ── No one can record why: a sickness request with a reason is refused, whoever writes it (WPM-D73). ──
        for (name, token) in [("service", &svc), ("HR", &hr)] {
            let refused = post(
                format!("/api/workers/{w}/leave-requests"),
                token.clone(),
                json!({ "kind": "sick", "start_on": "2026-07-06", "end_on": "2026-07-10", "reason": "a condition" }),
            )
            .await;
            assert_eq!(refused.status_code(), 422, "{name}: {}", refused.text());
        }
        // The rota first: the worker is on a duty, and then falls sick.
        let department = format!("fs-{}", uuid::Uuid::new_v4().simple());
        let shift = ok(
            "/api/shifts".into(),
            json!({ "department": department, "starts_at": "2026-07-08T09:00:00Z", "ends_at": "2026-07-08T17:00:00Z", "required_headcount": 1 }),
        )
        .await["pid"]
            .as_str()
            .unwrap()
            .to_string();
        ok(format!("/api/shifts/{shift}/assignments"), json!({ "worker_pid": w })).await;
        let sick = ok(
            format!("/api/workers/{w}/leave-requests"),
            json!({ "kind": "sick", "start_on": "2026-07-06", "end_on": "2026-07-10" }),
        )
        .await["pid"]
            .as_str()
            .unwrap()
            .to_string();
        ok(format!("/api/leave-requests/{sick}/approve"), json!({})).await;

        // ── Sickness leave: who learns that it is sickness. ──
        let leave = format!("/api/workers/{w}/leave-requests");
        for (name, token, may) in [
            ("the worker", as_person(worker_p), true),
            ("line manager", as_person(mgr_p), true),
            ("colleague", as_person(colleague_p), false),
            ("HR", hr.clone(), true),
            ("payroll", payroll.clone(), true),
            ("support", support.clone(), false),
        ] {
            let answer = get(leave.clone(), token).await;
            if !may {
                assert_eq!(answer.status_code(), 403, "{name} may not read a colleague's leave");
                assert!(!answer.text().contains("sick"), "{name}: the refusal says nothing of the leave");
                continue;
            }
            assert_eq!(answer.status_code(), 200, "{name}");
            let rows: Value = answer.json();
            let row = &rows.as_array().unwrap()[0];
            // What a reader learns: that it is sickness leave, when, and its status. Documented for the line manager,
            // who manages the absence (spec/supplier-assurance.md). Never why: there is nothing to show.
            assert_eq!(row["kind"], "sick", "{name}");
            assert!(row["reason"].is_null(), "{name}: {row}");
            for field in row.as_object().unwrap().keys() {
                assert!(LEAVE_FIELDS.contains(&field.as_str()), "{name} is shown a field this test does not know: {field}");
            }
        }

        // ── Each read of another person's leave is in the audit trail: who, which view and how many, never the kind.
        //    The worker's own read and the refused reads leave nothing. ──
        let trail = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT actor, snapshot::text AS snapshot FROM audit_logs WHERE entity_pid = '{w}' AND action = 'leave_read' ORDER BY id"
        )))
        .fetch_all(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        let actors: Vec<Option<String>> = trail.iter().map(|row| row.get::<Option<String>, _>("actor")).collect();
        assert_eq!(
            actors,
            [Some(mgr_p.to_string()), Some("hr-user".to_string()), Some("payroll-user".to_string())],
            "one entry per other reader"
        );
        for row in &trail {
            let snapshot: String = row.get("snapshot");
            assert!(snapshot.contains("requests") && !snapshot.contains("sick") && !snapshot.contains("2026-07"), "{snapshot}");
        }
        // The balances say how many sickness days were used, so reading them is recorded the same way.
        assert_eq!(get(format!("/api/workers/{w}/leave-entitlements"), as_person(mgr_p)).await.status_code(), 200);
        assert_eq!(get(format!("/api/workers/{w}/leave-entitlements"), as_person(worker_p)).await.status_code(), 200);
        // The approver's list names many people, so its entry names none.
        assert_eq!(get("/api/leave-requests?status=approved".to_string(), hr.clone()).await.status_code(), 200);
        let count = |action: &'static str, view: &'static str| {
            let pool = workforce_planning_management::db::pool(&ctx);
            async move {
                sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(format!(
                    "SELECT count(*) FROM audit_logs WHERE action = '{action}' AND snapshot::text LIKE '%{view}%'"
                )))
                .fetch_one(pool)
                .await
                .unwrap()
            }
        };
        assert_eq!(count("leave_read", "balances").await, 1, "the manager's read of the balances, not the worker's own");
        assert_eq!(count("leave_list_read", "approved").await, 1);

        // ── The other high-tier records: another person's read leaves one entry that holds no content; the person's own,
        //    a refused one and an empty one leave nothing (WPM-T758). ──
        let contacts = format!("/api/workers/{w}/emergency-contacts");
        let level = format!("/api/workers/{w}/job-level");
        let pay = format!("/api/workers/{w}/pay-position");
        for path in [&contacts, &level, &pay] {
            assert_eq!(get(path.clone(), hr.clone()).await.status_code(), 200, "{path}: nothing recorded yet");
        }
        ok(contacts.clone(), json!({ "name": "Zed Contact", "relationship": "Partner", "phone": "+44 7700 900123" })).await;
        let framework: Value = get("/api/job-levels".into(), svc.clone()).await.json();
        let code = framework[0]["levels"][0].clone();
        let framework = framework[0]["id"].as_str().unwrap().to_string();
        let put = request
            .put(&level)
            .add_header("authorization", svc.clone())
            .json(&json!({ "framework": framework, "level": code }))
            .await;
        assert_eq!(put.status_code(), 200, "{}", put.text());
        let put = request
            .put(&pay)
            .add_header("authorization", svc.clone())
            .json(&json!({ "scale": "national-2026-27", "band": "6", "step": 1 }))
            .await;
        assert_eq!(put.status_code(), 200, "{}", put.text());
        // A post is seen only by callers with a place in its organization.
        for person in ["svc-user", "hr-user"] {
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                "INSERT INTO organization_memberships (pid, person_ref, organization_ref, role, starts_on) \
                 VALUES ('{}', 'person:{person}', '{org}', 'member', '2026-01-05')",
                uuid::Uuid::new_v4()
            )))
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        }
        let seat = ok("/api/positions".into(), json!({
            "organization_ref": org, "cost_centre": "FS-1", "title": "Engineer", "budget_fte_percent": 100, "funding_kind": "core",
        })).await["pid"].as_str().unwrap().to_string();
        let holders = format!("/api/positions/{seat}/holders");
        assert_eq!(get(holders.clone(), hr.clone()).await.status_code(), 200, "nobody has held it yet");
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "INSERT INTO position_holders (position_pid, organization_ref, worker_pid, started_on, start_known) \
             VALUES ('{seat}', '{org}', '{w}', '2026-01-05', true)"
        )))
        .execute(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        for (path, action, entity) in [
            (&contacts, "emergency_contacts_read", &w),
            (&level, "job_level_read", &w),
            (&pay, "pay_position_read", &w),
            (&holders, "position_holders_read", &seat),
        ] {
            assert_eq!(get(path.clone(), hr.clone()).await.status_code(), 200, "{path}");
            assert_ne!(get(path.clone(), as_person(colleague_p)).await.status_code(), 200, "{path}: a colleague");
            if [&level, &pay].contains(&path) {
                // Theirs to see, and under the reference policy not theirs to change (WPM-T759).
                let own = get(path.clone(), as_person(worker_p)).await;
                assert_eq!(own.status_code(), 200, "{path}: their own: {}", own.text());
                assert_eq!(own.json::<Value>()["may_change"], false, "{path}");
            }
            if action == "emergency_contacts_read" {
                let own = get("/api/me/emergency-contacts".into(), as_person(worker_p)).await;
                assert!(own.status_code() == 200 && own.text().contains("Zed Contact"), "their own: {}", own.text());
            }
            let trail = sqlx::query(sqlx::AssertSqlSafe(format!(
                "SELECT actor, coalesce(snapshot::text, '') AS snapshot FROM audit_logs WHERE entity_pid = '{entity}' AND action = '{action}'"
            )))
            .fetch_all(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
            assert_eq!(trail.len(), 1, "{action}: HR's read alone");
            assert_eq!(trail[0].get::<Option<String>, _>("actor").as_deref(), Some("hr-user"), "{action}");
            let snapshot: String = trail[0].get("snapshot");
            for word in ["Zed", "Partner", "7700", framework.as_str(), "national", w.as_str()] {
                assert!(!snapshot.contains(word), "{action} holds content: {snapshot}");
            }
        }

        // ── Those who plan around the absence learn only "not available". ──
        let rota = get(format!("/api/shifts?department={department}&date=2026-07-08"), as_person(colleague_p)).await;
        assert_eq!(rota.status_code(), 200);
        let text = rota.text();
        assert!(text.contains("\"available\":false"), "{text}");
        assert!(!text.contains("sick") && !text.contains("2026-07-06") && !text.contains("2026-07-10"), "{text}");
        let second = ok(
            "/api/shifts".into(),
            json!({ "department": department, "starts_at": "2026-07-09T09:00:00Z", "ends_at": "2026-07-09T17:00:00Z", "required_headcount": 1 }),
        )
        .await["pid"]
            .as_str()
            .unwrap()
            .to_string();
        let refused = post(format!("/api/shifts/{second}/assignments"), hr.clone(), json!({ "worker_pid": w })).await;
        assert_eq!(refused.status_code(), 422);
        assert!(refused.text().contains("unavailable") && !refused.text().contains("sick"), "{}", refused.text());

        // ── Pay: the salary on the record. ──
        let record = format!("/api/workers/{w}");
        for (name, token, sees) in [
            ("the worker", as_person(worker_p), Some(true)),
            ("line manager", as_person(mgr_p), Some(false)),
            ("colleague", as_person(colleague_p), Some(false)),
            ("HR", hr.clone(), Some(false)),
            ("payroll", payroll.clone(), Some(true)),
            ("support", support.clone(), None),
        ] {
            let answer = get(record.clone(), token).await;
            let Some(sees) = sees else {
                assert_eq!(answer.status_code(), 403, "{name} reads no record");
                continue;
            };
            assert_eq!(answer.status_code(), 200, "{name}");
            let seen: Value = answer.json();
            if sees {
                assert_eq!(seen["salary_minor"], 3_600_000, "{name} reads the salary");
            } else {
                // Withheld is null, never zero.
                assert!(seen["salary_minor"].is_null() && seen["salary_currency"].is_null(), "{name}: {seen}");
            }
        }

        // ── Pay: the payslips. ──
        let run = ok(
            "/api/payroll-runs".into(),
            json!({ "organization_ref": org, "period_start": "2026-07-01", "period_end": "2026-07-31" }),
        )
        .await["pid"]
            .as_str()
            .unwrap()
            .to_string();
        ok(format!("/api/payroll-runs/{run}/calculate"), json!({})).await;
        let slips = format!("/api/workers/{w}/payslips");
        for (name, token, sees) in [
            ("the worker", as_person(worker_p), Some(true)),
            ("line manager", as_person(mgr_p), None),
            ("colleague", as_person(colleague_p), None),
            ("HR", hr.clone(), Some(false)),
            ("payroll", payroll.clone(), Some(true)),
            ("support", support.clone(), None),
        ] {
            let answer = get(slips.clone(), token).await;
            let Some(sees) = sees else {
                assert_eq!(answer.status_code(), 403, "{name} reads no payslip");
                continue;
            };
            assert_eq!(answer.status_code(), 200, "{name}");
            let listed: Value = answer.json();
            let slip = &listed.as_array().unwrap()[0];
            if sees {
                assert!(slip["gross_minor"].as_i64().unwrap() > 0, "{name}: {slip}");
            } else {
                assert_eq!(slip["withheld"], true, "{name}: {slip}");
                for field in workforce_planning_management::auth::WITHHELD_PAYSLIP_FIELDS {
                    assert!(slip[field].is_null(), "{name} {field}: {slip}");
                }
            }
        }

        // ── Support: with no grant there is nothing about a person to read. A refusal is 403, or 404 where the
        //    controller does not say whether the record exists; either way it carries none of the record. ──
        for path in [
            format!("/api/workers/{w}/leave-entitlements"),
            format!("/api/workers/{w}/adjustment-requests"),
            format!("/api/workers/{w}/subject-access"),
            format!("/api/payroll-runs/{run}/payslips"),
            "/api/leave-requests".to_string(),
            "/api/candidates".to_string(),
        ] {
            let answer = get(path.clone(), support.clone()).await;
            let status = answer.status_code().as_u16();
            assert!(matches!(status, 403 | 404), "support: {path}: {status}");
            let text = answer.text();
            assert!(
                !text.contains("FS-W") && !text.contains("sick") && !text.contains("3600000"),
                "support: {path}: {text}"
            );
        }
        assert_eq!(
            post(format!("/api/workers/{w}/leave-requests"), support.clone(), json!({ "kind": "annual", "start_on": "2026-08-03", "end_on": "2026-08-04" }))
                .await
                .status_code(),
            403,
            "support writes nothing"
        );

        // ── What no one reads because nothing holds it: no table or column for a diagnosis, a condition or a
        //    disciplinary matter (WPM-D24, WPM-D73). Read from the database's own catalogue. ──
        let held: Vec<String> = sqlx::query_scalar(
            "SELECT table_name || '.' || column_name FROM information_schema.columns
              WHERE table_schema = current_schema()
                AND (column_name ~* '(diagnos|disciplin|illness|symptom|medical|sickness_reason|absence_reason)'
                     OR table_name ~* '(diagnos|disciplin|illness|symptom|medical)')
              ORDER BY 1",
        )
        .fetch_all(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        assert!(held.is_empty(), "a place to hold what must not be stored: {held:?}");
    })
    .await;
}
