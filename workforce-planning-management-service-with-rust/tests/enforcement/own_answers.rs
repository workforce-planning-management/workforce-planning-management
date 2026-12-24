//! What a plain employee answers, asks for and claims for themselves, under the shipped reference policy, which lets only HR write
//! (WPM-R318, WPM-D264, WPM-D269, WPM-T761, WPM-T783): each has a route under `/api/me`, touches the caller's own record and no one
//! else's, and a person with several records says which one is meant.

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

/// How many rows of `table` belong to this worker.
async fn rows(ctx: &axa::AppContext, table: &str, column: &str, worker: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT count(*) FROM {table} WHERE {column} = '{worker}'"
    )))
    .fetch_one(workforce_planning_management::db::pool(ctx))
    .await
    .unwrap()
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
#[allow(clippy::too_many_lines)] // one scenario read top to bottom
async fn an_employee_answers_asks_and_claims_for_themselves_only() {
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
    let [p_me, p_other, p_none, p_hr] = [(); 4].map(|()| uuid::Uuid::new_v4());
    let bearer =
        |sub: &str, attrs: &[(&str, &[&str])]| format!("Bearer {}", sign_as(&kid, sub, attrs));
    let me = bearer(&p_me.to_string(), &[]);
    let other = bearer(&p_other.to_string(), &[]);
    let nobody = bearer(&p_none.to_string(), &[]);
    let hr = bearer(&p_hr.to_string(), &[("hr", &["true"])]);
    let svc = bearer("svc-user", &[("svc", &["true"])]);

    request::<App, _, _>(|request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let [org_a, org_b] = [(); 2].map(|()| format!("organization:{}", uuid::Uuid::new_v4()));
        let send = |path: String, token: String, body: Value| {
            let request = &request;
            async move {
                let r = request.post(&path).add_header("authorization", token).json(&body).await;
                (r.status_code().as_u16(), r.text())
            }
        };
        let ok = |path: String, body: Value| {
            let (send, svc) = (&send, svc.clone());
            async move {
                let (code, text) = send(path.clone(), svc, body).await;
                assert_eq!(code, 200, "{path}: {text}");
                serde_json::from_str::<Value>(&text).unwrap()
            }
        };
        let worker = |person: uuid::Uuid, org: String, number: &'static str| {
            let ok = &ok;
            async move {
                let made = ok("/api/workers".into(), json!({
                    "person_ref": format!("person:{person}"), "organization_ref": org, "worker_number": number,
                    "display_name": number, "employment_type": "permanent", "department": number,
                    "job_title": "Engineer", "hired_on": "2026-01-05",
                })).await;
                let pid = made["pid"].as_str().unwrap().to_string();
                ok(format!("/api/workers/{pid}/status"), json!({ "to": "active" })).await;
                sqlx::query("INSERT INTO organization_memberships (pid, person_ref, organization_ref, worker_pid, role, starts_on)
                             VALUES (gen_random_uuid(), $1, $2, $3::uuid, 'member', '2026-01-05')")
                    .bind(format!("person:{person}")).bind(&org).bind(&pid).execute(pool).await.unwrap();
                pid
            }
        };
        // The caller has two records; without a choice the earliest is meant.
        let first = worker(p_me, org_a.clone(), "OA-1").await;
        let second = worker(p_me, org_b.clone(), "OA-2").await;
        let theirs = worker(p_other, org_a.clone(), "OA-3").await;

        // What HR sets up.
        let survey = ok("/api/pulse-surveys".into(), json!({ "name": "OA", "question": "How are you?" })).await;
        let survey = survey["pid"].as_str().unwrap().to_string();
        let entitlement = ok("/api/wellbeing-entitlements".into(), json!({ "name": "OA eye test", "description": "Every two years" })).await;
        let role = ok("/api/role-profiles".into(), json!({ "job_title": "OA role" })).await;
        let [announcement, announcement_b] = [(); 2].map(|()| uuid::Uuid::new_v4().to_string());
        for (pid, org) in [(&announcement, &org_a), (&announcement_b, &org_b)] {
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                "INSERT INTO announcements (pid, organization_ref, title, body, pinned, publish_on, links)
                 VALUES ('{pid}', '{org}', 'OA', 'text', false, '2026-01-05', '[]')"
            ))).execute(pool).await.unwrap();
        }
        let mut requisitions = Vec::new();
        for org in [&org_a, &org_b] {
            let pid = uuid::Uuid::new_v4().to_string();
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                "INSERT INTO requisitions (pid, organization_ref, job_title, department, status, basis, opened_on, headcount)
                 VALUES ('{pid}', '{org}', 'Lead', 'engineering', 'open', 'permanent', '2026-01-01', 1)"
            ))).execute(pool).await.unwrap();
            requisitions.push(pid);
        }
        let appraisal = uuid::Uuid::new_v4();
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "INSERT INTO appraisals (pid, worker_pid, competencies, status) VALUES ('{appraisal}', '{theirs}', '[\"teamwork\"]', 'collecting');
             INSERT INTO appraisal_nominations (pid, appraisal_pid, rater_pid, rater_group) VALUES (gen_random_uuid(), '{appraisal}', '{first}', 'peer')"
        ))).execute(pool).await.unwrap();

        for url in [
            "/api/me/wellbeing-acknowledgements",
            "/api/me/adjustment-requests",
            "/api/me/mobility-interests",
            "/api/me/expense-claims",
        ] {
            let anonymous = request.post(url).json(&json!({})).await;
            assert_eq!(anonymous.status_code(), 401, "{url} with no token");
        }

        // Every one: refused without a token (401), without a record of one's own (404), and by HR's route (403); then done.
        let adjustment = json!({ "category": "equipment", "barrier": "b", "impact": "i", "adjustment": "a" });
        let answer = json!({ "scores": { "teamwork": 4 } });
        let entitled = json!({ "entitlement_pid": entitlement["pid"], "response": "done" });
        let claim = json!({ "title": "Train", "currency": "GBP" });
        let mut with_worker = answer.clone();
        with_worker["rater_pid"] = json!(first);
        for (own, hr, body, hr_body) in [
            (format!("pulse-surveys/{survey}/responses"), format!("pulse-surveys/{survey}/responses"), json!({ "score": 4 }), json!({ "score": 4, "worker_pid": first })),
            ("wellbeing-acknowledgements".into(), format!("workers/{first}/wellbeing-acknowledgements"), entitled.clone(), entitled.clone()),
            (format!("appraisals/{appraisal}/responses"), format!("appraisals/{appraisal}/responses"), answer.clone(), with_worker),
            ("adjustment-requests".into(), format!("workers/{first}/adjustment-requests"), adjustment.clone(), adjustment.clone()),
            ("mobility-interests".into(), format!("workers/{first}/mobility-interests"), json!({ "role_profile_pid": role["pid"] }), json!({ "role_profile_pid": role["pid"] })),
            (format!("announcements/{announcement}/read"), format!("announcements/{announcement}/read"), Value::Null, json!({ "worker_pid": first })),
            ("expense-claims".into(), format!("workers/{first}/expense-claims"), claim.clone(), claim.clone()),
        ] {
            let anonymous = request.post(&["/api/me/", &own].concat()).json(&body).await;
            assert_eq!(anonymous.status_code(), 401, "{own} with no token");
            assert_eq!(send(["/api/me/", &own].concat(), nobody.clone(), body.clone()).await.0, 404, "{own} with no record");
            assert_eq!(send(["/api/", &hr].concat(), me.clone(), hr_body).await.0, 403, "{hr} stays HR's");
            let (code, text) = send(["/api/me/", &own].concat(), me.clone(), body).await;
            assert_eq!(code, 200, "{own}: {text}");
        }
        for (table, column) in [
            ("entitlement_acknowledgements", "worker_pid"), ("adjustment_requests", "worker_pid"), ("mobility_interests", "worker_pid"),
            ("announcement_reads", "worker_pid"), ("expense_claims", "worker_pid"),
        ] {
            assert_eq!(rows(&ctx, table, column, &first).await, 1, "{table}");
            assert_eq!(rows(&ctx, table, column, &second).await, 0, "{table}: the other record is untouched");
        }
        let on_behalf: bool = sqlx::query_scalar("SELECT on_behalf FROM expense_claims").fetch_one(pool).await.unwrap();
        assert!(!on_behalf);
        // They read what they have read; a colleague may not.
        let reads = |token: String| {
            let (request, first) = (&request, first.clone());
            async move { request.get(&format!("/api/workers/{first}/announcement-reads")).add_header("authorization", token).await }
        };
        assert_eq!(reads(me.clone()).await.json::<Value>(), json!([announcement]));
        assert_eq!(reads(other.clone()).await.status_code(), 403);

        // A screen asks what will work before it offers it.
        // The service account writes anything and is no member of this organization, so HR's own steps would refuse it.
        sqlx::query("INSERT INTO organization_memberships (pid, person_ref, organization_ref, role, starts_on)
                     VALUES (gen_random_uuid(), $1, $2, 'member', '2026-01-05')")
            .bind(format!("person:{p_hr}")).bind(&org_a).execute(pool).await.unwrap();
        for (who, token, write, manage) in [
            ("the employee", me.clone(), false, false), ("the service", svc.clone(), true, false), ("HR", hr.clone(), true, true),
        ] {
            let r = request.get(&format!("/api/workers/{first}/access")).add_header("authorization", token).await;
            assert_eq!(r.status_code(), 200, "{who}: {}", r.text());
            assert_eq!(r.json::<Value>(), json!({ "write": write, "manage": manage }), "{who}");
        }

        // The first read is kept, and a second changes nothing.
        let again = request
            .post(&format!("/api/me/announcements/{announcement}/read"))
            .add_header("authorization", me.clone())
            .await;
        assert_eq!(again.status_code(), 200, "{}", again.text());
        assert_eq!(rows(&ctx, "announcement_reads", "worker_pid", &first).await, 1);

        // ── Which record ────────────────────────────────────────────────────────────────
        let named = |path: &str, worker: &str| ["/api/me/", path, "?worker=", worker].concat();
        assert_eq!(send(named("adjustment-requests", &second), me.clone(), adjustment.clone()).await.0, 200);
        assert_eq!(rows(&ctx, "adjustment_requests", "worker_pid", &second).await, 1);
        assert_eq!(send(named("adjustment-requests", &theirs), me.clone(), adjustment.clone()).await.0, 404, "not their own record");
        assert_eq!(send(named("adjustment-requests", "nonsense"), me.clone(), adjustment).await.0, 422);
        assert_eq!(rows(&ctx, "adjustment_requests", "worker_pid", &theirs).await, 0);
        // The older routes take it too (WPM-R318), and so do the reads.
        let backup = json!({ "backup_pid": theirs });
        let (code, text) = send(named("qualifications", &second), me.clone(), json!({ "kind": "academic", "title": "OA degree" })).await;
        assert_eq!(code, 200, "{text}");
        assert_eq!(rows(&ctx, "qualifications", "worker_pid", &second).await, 1);
        let held = |url: String| { let (request, me) = (&request, me.clone()); async move { request.get(&url).add_header("authorization", me).await.text() } };
        assert!(held(named("qualifications", &second)).await.contains("OA degree"));
        assert!(!held("/api/me/qualifications".into()).await.contains("OA degree"));
        assert_eq!(send(named("backups", &theirs), me.clone(), backup).await.0, 404);
        // A post of the second organization is read by the record there, not by the first.
        assert_eq!(send(format!("/api/me/announcements/{announcement_b}/read"), me.clone(), Value::Null).await.0, 404);
        assert_eq!(send(named(&format!("announcements/{announcement_b}/read"), &second), me.clone(), Value::Null).await.0, 200);

        // ── Pulse: no author, by this route either ──────────────────────────────────────
        assert_eq!(send(named(&format!("pulse-surveys/{survey}/responses"), &second), me.clone(), json!({ "score": 3 })).await.0, 422, "never in the address");
        assert_eq!(send(format!("/api/me/pulse-surveys/{survey}/responses"), me.clone(), json!({ "score": 3, "worker_pid": theirs })).await.0, 404);
        let key = format!("own-pulse-{}", uuid::Uuid::new_v4());
        for replayed in [false, true] {
            let r = request.post(&format!("/api/me/pulse-surveys/{survey}/responses")).add_header("authorization", me.clone())
                .add_header("idempotency-key", key.clone()).json(&json!({ "score": 3, "worker_pid": second })).await;
            assert_eq!(r.status_code(), 200, "{}", r.text());
            assert_eq!(r.headers().contains_key("idempotent-replayed"), replayed);
        }
        let departments: Vec<String> = sqlx::query_scalar("SELECT department FROM pulse_responses ORDER BY id").fetch_all(pool).await.unwrap();
        assert_eq!(departments, ["OA-1", "OA-2"], "the record named decides the department");
        let actor: String = sqlx::query_scalar("SELECT actor FROM idempotency_keys WHERE idem_key = $1").bind(&key).fetch_one(pool).await.unwrap();
        assert_eq!(actor, "author-not-kept");
        let named_in_trail: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE entity = 'pulse_response' AND actor IS NOT NULL")
            .fetch_one(pool).await.unwrap();
        assert_eq!(named_in_trail, 0);

        // ── A 360 answer is given once, by a nominated rater ────────────────────────────
        let twice = request
            .post(&format!("/api/me/appraisals/{appraisal}/responses"))
            .add_header("authorization", me.clone())
            .json(&answer)
            .await;
        assert_eq!(twice.status_code(), 422, "{}", twice.text());
        assert_eq!(send(format!("/api/me/appraisals/{appraisal}/responses"), other.clone(), answer).await.0, 422, "not nominated");

        // ── Interest: only a requisition of the record's own organization ───────────────
        let [open_here, open_there] = [&requisitions[0], &requisitions[1]].map(|r| json!({ "requisition_pid": r }));
        assert_eq!(send("/api/me/mobility-interests".into(), me.clone(), open_there).await.0, 404);
        let (code, text) = send("/api/me/mobility-interests".into(), me.clone(), open_here).await;
        assert_eq!(code, 200, "{text}");
        let interest = serde_json::from_str::<Value>(&text).unwrap()["pid"].as_str().unwrap().to_string();

        assert_eq!(request.delete(&format!("/api/me/mobility-interests/{interest}")).add_header("authorization", other.clone()).await.status_code().as_u16(), 404);
        assert_eq!(request.delete(&format!("/api/me/mobility-interests/{interest}")).add_header("authorization", me.clone()).await.status_code().as_u16(), 200);

        // ── An expense claim from start to submission; nobody else's ─────────────────────
        let (_, text) = send(named("expense-claims", &second), me.clone(), claim).await;
        let claim: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(claim["worker_pid"], second.as_str());
        let claim = claim["pid"].as_str().unwrap().to_string();
        let item = json!({ "incurred_on": "2026-03-02", "category": "travel", "amount_minor": 1250 });
        assert_eq!(send(format!("/api/me/expense-claims/{claim}/items"), other.clone(), item.clone()).await.0, 404);
        // The row says whose it is, so no record need be named for it.
        let mut items = Vec::new();
        for _ in 0..2 {
            let (code, text) = send(format!("/api/me/expense-claims/{claim}/items"), me.clone(), item.clone()).await;
            assert_eq!(code, 200, "{text}");
            items.push(serde_json::from_str::<Value>(&text).unwrap()["pid"].as_str().unwrap().to_string());
        }
        assert_eq!(request.delete(&format!("/api/me/expense-items/{}", items[0])).add_header("authorization", other.clone()).await.status_code().as_u16(), 404);
        assert_eq!(request.delete(&format!("/api/me/expense-items/{}", items[0])).add_header("authorization", me.clone()).await.status_code().as_u16(), 200);
        for (step, status) in [("submit", "submitted"), ("withdraw", "draft"), ("cancel", "cancelled")] {
            let path = format!("/api/me/expense-claims/{claim}/{step}");
            assert_eq!(send(path.clone(), other.clone(), Value::Null).await.0, 404, "{step} by someone else");
            let (code, text) = send(path, me.clone(), Value::Null).await;
            assert_eq!(code, 200, "{step}: {text}");
            assert_eq!(serde_json::from_str::<Value>(&text).unwrap()["status"], status);
        }
        // ── A row of the second record, with no record named ────────────────────────────
        let [run, slip, plan] = [(); 3].map(|()| uuid::Uuid::new_v4().to_string());
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "INSERT INTO payroll_runs (pid, organization_ref, period_start, period_end, status)
             VALUES ('{run}', '{org_b}', '2026-02-01', '2026-02-28', 'paid');
             INSERT INTO payslips (pid, run_pid, worker_pid, currency, gross_minor, deductions, net_minor)
             VALUES ('{slip}', '{run}', '{second}', 'GBP', 1000, '[]', 1000);
             INSERT INTO development_plans (pid, worker_pid, kind) VALUES ('{plan}', '{second}', 'growth');
             INSERT INTO skill_courses (pid, skill_pid, course_ref, title, hours)
             VALUES (gen_random_uuid(), gen_random_uuid(), 'course:oa', 'OA course', 1)"
        ))).execute(pool).await.unwrap();
        let benefit = json!({ "year": 1, "amount_minor": 100, "currency": "GBP", "source": "me" });
        for (path, body) in [
            (format!("payslips/{slip}/query"), json!({ "comment": "why?" })),
            (format!("development-plans/{plan}/benefits"), benefit),
        ] {
            let path = ["/api/me/", &path].concat();
            assert_eq!(send(path.clone(), other.clone(), body.clone()).await.0, 404, "{path} by someone else");
            assert_eq!(send(path.clone(), nobody.clone(), body.clone()).await.0, 404, "{path} with no record");
            let (code, text) = send(path.clone(), me.clone(), body).await;
            assert_eq!(code, 200, "{path}: {text}");
        }
        assert_eq!(rows(&ctx, "payslip_queries", "worker_pid", &second).await, 1);
        let benefit: uuid::Uuid = sqlx::query_scalar("SELECT pid FROM development_plan_benefits WHERE deleted_at IS NULL").fetch_one(pool).await.unwrap();
        for (who, token, code) in [("someone else", other.clone(), 404), ("the person", me.clone(), 200)] {
            let r = request.delete(&format!("/api/me/development-plan-benefits/{benefit}")).add_header("authorization", token).await;
            assert_eq!(r.status_code().as_u16(), code, "{who}: {}", r.text());
        }
        let (code, text) = send(named("course-requests", &second), me.clone(), json!({ "course_ref": "course:oa" })).await;
        assert_eq!(code, 200, "{text}");
        assert_eq!(rows(&ctx, "course_requests", "worker_pid", &second).await, 1);
        let asked = serde_json::from_str::<Value>(&text).unwrap()["started"]["pid"].as_str().unwrap().to_string();
        let path = format!("/api/me/course-requests/{asked}/withdraw");
        assert_eq!(send(path.clone(), other.clone(), Value::Null).await.0, 404);
        let (code, text) = send(path, me.clone(), Value::Null).await;
        assert_eq!(code, 200, "{text}");
        // What is read by the person's own address, whatever their memberships (WPM-T820): the engagement, the team they manage,
        // and the aspirations behind their own gaps and plan, which their colleague does not see.
        sqlx::query("DELETE FROM organization_memberships WHERE worker_pid = $1::uuid").bind(&first).execute(pool).await.unwrap();
        let skill = ok("/api/skills".into(), json!({ "name": "OA rising", "category": "technical" })).await["pid"].as_str().unwrap().to_string();
        ok(format!("/api/workers/{first}/aspirations"),
           json!({ "kind": "skill", "skill_pid": skill, "target_level": 3, "horizon": "within_1y", "status": "in_progress", "visibility": "private" })).await;
        let read = |path: String, token: String| {
            let request = &request;
            async move {
                let r = request.get(&path).add_header("authorization", token).await;
                (r.status_code().as_u16(), r.text())
            }
        };
        for path in ["engagement", "team-qualifications"] {
            let path = format!("/api/workers/{first}/{path}");
            let (code, text) = read(path.clone(), me.clone()).await;
            assert_eq!(code, 200, "{path}: {text}");
            let (code, _) = read(path.clone(), other.clone()).await;
            assert!(matches!(code, 403 | 404), "{path} by someone else: {code}");
        }
        for path in ["skill-gaps", "training-plan"] {
            let path = format!("/api/workers/{first}/{path}");
            let (code, text) = read(path.clone(), me.clone()).await;
            assert_eq!(code, 200, "{path}: {text}");
            assert!(text.contains(&skill), "{path} leaves out the person's own aspiration: {text}");
            assert!(!read(path.clone(), other.clone()).await.1.contains(&skill), "{path} shows a private aspiration to someone else");
        }
        // Deciding stays with the manager and HR: there is no such route here.
        assert!(matches!(send(format!("/api/me/expense-claims/{claim}/approve"), me.clone(), Value::Null).await.0, 403..=405));
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
/// WPM-T827: the lists that are "the person's own and HR's" are read by the person, not refused because HR alone may change them. A
/// colleague and the line manager are still refused.
async fn a_person_reads_their_own_lists() {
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
    let people = [(); 4].map(|()| uuid::Uuid::new_v4());
    let bearer =
        |sub: &str, attrs: &[(&str, &[&str])]| format!("Bearer {}", sign_as(&kid, sub, attrs));
    let svc = bearer("svc-user", &[("svc", &["true"])]);
    let tokens = people.map(|p| bearer(&p.to_string(), &[]));

    request::<App, _, _>(|request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let [org, elsewhere] = [(); 2].map(|()| format!("organization:{}", uuid::Uuid::new_v4()));
        let mut pids: Vec<String> = Vec::new();
        // The manager, the person, a colleague, and somebody in another organization.
        for (n, person) in people.iter().enumerate() {
            let org = if n == 3 { &elsewhere } else { &org };
            let manager = if n == 1 { pids.first() } else { None };
            let made = request
                .post("/api/workers")
                .add_header("authorization", svc.clone())
                .json(&json!({
                    "person_ref": format!("person:{person}"), "organization_ref": org, "worker_number": format!("OL-{n}"),
                    "display_name": format!("OL {n}"), "employment_type": "permanent", "department": "engineering",
                    "job_title": "Engineer", "hired_on": "2026-01-05", "manager_pid": manager,
                }))
                .await;
            assert_eq!(made.status_code(), 200, "{}", made.text());
            let pid = made.json::<Value>()["pid"].as_str().unwrap().to_string();
            sqlx::query(
                "INSERT INTO organization_memberships (pid, person_ref, organization_ref, worker_pid, role, starts_on)
                 VALUES (gen_random_uuid(), $1, $2, $3::uuid, 'member', '2026-01-05')",
            )
            .bind(format!("person:{person}"))
            .bind(org)
            .bind(&pid)
            .execute(pool)
            .await
            .unwrap();
            pids.push(pid);
        }
        let mine = &pids[1];
        for list in ["policies", "qualifications", "assignments", "equipment", "mandatory-learning"] {
            let url = format!("/api/workers/{mine}/{list}");
            for (who, token, expected) in [
                ("the manager", &tokens[0], 403),
                ("the person", &tokens[1], 200),
                ("a colleague", &tokens[2], 403),
                ("a stranger", &tokens[3], 404),
                ("the service", &svc, 200),
            ] {
                let read = request.get(&url).add_header("authorization", token.clone()).await;
                assert_eq!(read.status_code(), expected, "{list}, {who}: {}", read.text());
            }
        }
    })
    .await;
}
