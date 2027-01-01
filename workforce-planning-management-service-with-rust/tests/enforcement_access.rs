//! Every read whose rule is in its controller, asked by somebody who may not see the person it is about (WPM-T804).
//!
//! The access table of the domain crate (`access::READS`) says who reads each route. For most of them the middleware refuses the
//! rest; where it says `ControllerDecides` nothing but the handler does. Here each of those is asked three times: by somebody who may
//! read it, by a colleague in the same organization, and by an employee of another organization. A route added without a line in
//! `TABLE` fails the test, and so does an answer that shows the person to a colleague without a reason in the table.
//!
//! `#[ignore]`d: it needs PostgreSQL. `cargo test --test enforcement_access -- --ignored`.

use axa_test::prelude::*;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::SigningKey;
use rusty_paseto::core::{Footer, Key, Paseto, PasetoAsymmetricPrivateKey, Payload, Public, V4};
use serde_json::{Value, json};
use serial_test::serial;
use sha2::{Digest, Sha256};
use workforce_planning_management::app::App;
use workforce_planning_management_domain::access::{Audience, READS};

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

fn enforce(keys: &Value) {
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
}

/// A worker made by the service.
macro_rules! worker {
    ($request:expr, $svc:expr, $org:expr, $person:expr, $number:expr, $manager:expr) => {{
        let manager: Option<&String> = $manager;
        let made = $request
            .post("/api/workers")
            .add_header("authorization", $svc.clone())
            .json(&json!({
                "person_ref": format!("person:{}", $person), "organization_ref": $org, "worker_number": $number,
                "display_name": $number, "employment_type": "permanent", "department": "engineering",
                "job_title": "Engineer", "hired_on": "2026-01-05", "manager_pid": manager,
            }))
            .await;
        assert_eq!(made.status_code(), 200, "{}", made.text());
        made.json::<Value>()["pid"].as_str().unwrap().to_string()
    }};
}

async fn join(ctx: &axa::AppContext, person: uuid::Uuid, org: &str, worker: &str, role: &str) {
    sqlx::query(
        "INSERT INTO organization_memberships (pid, person_ref, organization_ref, worker_pid, role, starts_on)
         VALUES (gen_random_uuid(), $1, $2, $3::uuid, $4, '2026-01-05')",
    )
    .bind(format!("person:{person}"))
    .bind(org)
    .bind(worker)
    .bind(role)
    .execute(workforce_planning_management::db::pool(ctx))
    .await
    .unwrap();
}

/// Who is asked first, to show that the route has something to say.
#[derive(Clone, Copy)]
enum Reader {
    /// HR of the person's organization.
    Hr,
    /// Payroll, seated in the person's organization.
    Payroll,
    /// The person.
    Own,
    /// Their line manager.
    Boss,
    /// Occupational health.
    Health,
    /// An administrator.
    Admin,
}
use Reader::{Admin, Boss, Health, Hr, Own, Payroll};

/// What one route answers.
struct Row {
    route: &'static str,
    reader: Reader,
    /// Whether the reader's answer names the person or holds their data. False for a count, and for a list that is empty here.
    shows: bool,
    /// The status a colleague gets.
    colleague: u16,
    /// The status an employee of another organization gets. They are never shown the person.
    stranger: u16,
    /// Why a colleague is shown the person; empty when they are not.
    why: &'static str,
}

const fn row(
    route: &'static str,
    reader: Reader,
    shows: bool,
    colleague: u16,
    stranger: u16,
    why: &'static str,
) -> Row {
    Row {
        route,
        reader,
        shows,
        colleague,
        stranger,
        why,
    }
}

const TABLE: &[Row] = &[
    row("allocations", Hr, true, 403, 404, ""),
    row("allocations/summary", Hr, false, 200, 404, ""),
    row("announcements", Hr, false, 200, 200, ""),
    row("announcements/{}", Hr, false, 200, 404, ""),
    row("appraisals/{}", Hr, true, 403, 403, ""),
    row("appraisals/{}/report", Hr, true, 403, 404, ""),
    row("assessments/{}", Hr, true, 403, 404, ""),
    row("development-plans/{}/cost", Hr, true, 403, 403, ""),
    row("development-plans/{}/viability", Hr, false, 403, 403, ""),
    row("expense-claims", Hr, true, 200, 200, ""),
    // Groups and totals only; salaries are read, so a colleague and a stranger are refused (WPM-R264).
    row(
        "financial-planning/cost-export",
        Payroll,
        false,
        403,
        404,
        "",
    ),
    row("expense-claims/{}", Hr, true, 404, 404, ""),
    row("flexible-working", Hr, true, 200, 200, ""),
    row(
        "groups/{}/members",
        Hr,
        true,
        200,
        404,
        "A group is open to its organization: name, job title and role, as in the directory",
    ),
    row("groups/{}/skills", Hr, false, 200, 404, ""),
    row("health-requirements", Hr, false, 200, 200, ""),
    row("health-requirements/clearance", Hr, true, 200, 200, ""),
    row("health-requirements/compliance", Hr, false, 403, 403, ""),
    row("health-requirements/records", Health, false, 403, 403, ""),
    row("contact-details/search", Hr, true, 403, 404, ""),
    row("me/contact-details", Own, true, 200, 200, ""),
    row("me/countries", Own, false, 200, 200, ""),
    row("me/equality-monitoring", Own, false, 200, 200, ""),
    row("me/emergency-contacts", Own, true, 200, 200, ""),
    row("me/flexible-working", Own, true, 200, 200, ""),
    row("me/pay-information-requests", Own, false, 200, 200, ""),
    row("me/payslips", Own, false, 200, 200, ""),
    row("me/course-requests", Own, false, 200, 200, ""),
    row("me/team-course-requests", Boss, true, 200, 200, ""),
    row("me/team-goals", Boss, true, 200, 200, ""),
    row("me/padrs", Own, true, 200, 200, ""),
    row("me/padrs/{}", Own, true, 404, 404, ""),
    row("me/policies", Own, true, 200, 200, ""),
    row("me/qualifications", Own, true, 200, 200, ""),
    row("me/health-requirements", Own, false, 200, 200, ""),
    row("me/resignation", Own, false, 200, 200, ""),
    row("me/time-off", Own, false, 200, 200, ""),
    row(
        "movements",
        Hr,
        true,
        200,
        200,
        "Colleagues see who joins, moves and leaves; reason and notes are HR's (WPM-D178)",
    ),
    row(
        "movements/{}",
        Hr,
        true,
        200,
        404,
        "As the list of movements (WPM-D178)",
    ),
    row(
        "movements/{}/handover",
        Hr,
        true,
        200,
        404,
        "The handover is worked by the team (WPM-D178)",
    ),
    row("movements/{}/separation-record", Hr, true, 403, 403, ""),
    row("separation-records/export", Hr, false, 403, 403, ""),
    row("injury-records", Hr, true, 403, 403, ""),
    row("injury-records/rollup", Hr, false, 403, 404, ""),
    row("movements/{}/handover/actions", Hr, false, 200, 404, ""),
    row("organization-confederations", Hr, false, 200, 403, ""),
    row("organization-memberships", Hr, true, 403, 403, ""),
    row("positions", Hr, true, 200, 404, ""),
    row("positions/critical-continuity", Hr, false, 200, 404, ""),
    row("positions/establishment", Hr, false, 200, 404, ""),
    row("positions/temporary-cover-summary", Hr, false, 200, 404, ""),
    row("positions/vacancy-age", Hr, false, 200, 404, ""),
    row("positions/{}/temporary-covers", Hr, false, 200, 404, ""),
    row("concern-routes", Hr, false, 200, 404, ""),
    row("pulse-surveys/results", Hr, false, 200, 200, ""),
    row("pulse-surveys/{}/results", Hr, false, 200, 200, ""),
    row("me/credentials", Own, false, 200, 200, ""),
    row("workers/{}/policies", Hr, true, 403, 404, ""),
    row("workers/{}/team-policy-counts", Hr, false, 403, 404, ""),
    row("workers/{}/equipment", Hr, true, 403, 404, ""),
    row("workers/{}/allocations", Hr, true, 403, 404, ""),
    row("workers/{}/assignments", Hr, true, 403, 404, ""),
    row("workers/{}/mandatory-learning", Hr, true, 403, 404, ""),
    row("workers/{}/team-mandatory-learning", Hr, true, 403, 404, ""),
    row("workers/{}/team-qualifications", Hr, true, 403, 404, ""),
    row("qualifications/unverified", Hr, true, 403, 404, ""),
    row("qualifications/rollup", Hr, false, 403, 404, ""),
    row("coverage-evidence", Hr, false, 403, 404, ""),
    row("learning-requirements", Hr, false, 200, 404, ""),
    row("learning-requirements/rollup", Hr, false, 403, 404, ""),
    row("workers/{}/qualifications", Hr, true, 403, 404, ""),
    row("workers/{}/team-equipment-count", Hr, true, 403, 403, ""),
    row("reviews/{}/individual-goals", Hr, true, 403, 403, ""),
    row("wellbeing/uptake", Hr, false, 403, 403, ""),
    row(
        "workers",
        Hr,
        true,
        200,
        200,
        "The directory: names and jobs, with pay masked",
    ),
    row("workers/{}/appraisal-requests", Hr, false, 403, 403, ""),
    row("workers/{}/appraisals", Hr, false, 403, 403, ""),
    row("workers/{}/aspirations", Boss, true, 200, 404, ""),
    row(
        "workers/{}/downline-aspirations",
        Boss,
        true,
        200,
        404,
        "Directory names, and only aspirations shared with everyone",
    ),
    row("workers/{}/emergency-contacts", Hr, true, 403, 404, ""),
    row("workers/{}/engagement", Hr, false, 403, 404, ""),
    row(
        "workers/{}/engagement/status-assessments",
        Hr,
        false,
        403,
        404,
        "",
    ),
    row("workers/{}/expense-claims", Hr, true, 403, 403, ""),
    row("workers/{}/goals", Hr, true, 403, 403, ""),
    row("workers/{}/job-level", Hr, false, 403, 404, ""),
    row(
        "workers/{}/movements",
        Hr,
        true,
        200,
        404,
        "As the list of movements (WPM-D178)",
    ),
    row("workers/{}/pay-position", Hr, false, 403, 404, ""),
    row(
        "financial-planning/cost-export",
        Payroll,
        false,
        403,
        404,
        "",
    ),
    row("webhook-subscriptions", Admin, false, 403, 403, ""),
    row(
        "webhook-subscriptions/{}/deliveries",
        Admin,
        false,
        403,
        403,
        "",
    ),
    row("workers/{}/subject-access", Hr, true, 403, 404, ""),
];

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
async fn every_route_left_to_its_controller_answers_as_the_table_says() {
    let (keys, kid) = keys_and_kid();
    enforce(&keys);
    unsafe {
        // More reads than the limit allows a caller in one minute, and a health need cannot be kept without its lawful basis.
        for (name, value) in [
            ("RATE_LIMIT_PER_MINUTE", "0"),
            ("RATE_LIMIT_SENSITIVE_PER_MINUTE", "0"),
            ("HEALTH_REQUIREMENTS_BASIS", "Test deployment: OH-1"),
        ] {
            std::env::set_var(format!("WORKFORCE_PLANNING_MANAGEMENT_{name}"), value);
        }
    }
    let bearer =
        |sub: &str, attrs: &[(&str, &[&str])]| format!("Bearer {}", sign_as(&kid, sub, attrs));
    let [
        person,
        boss,
        colleague,
        stranger,
        rater_a,
        rater_b,
        hr_person,
    ] = std::array::from_fn(|_| uuid::Uuid::new_v4());
    let svc = bearer("svc-user", &[("svc", &["true"])]);
    let as_ = |p: uuid::Uuid| bearer(&p.to_string(), &[]);
    let admin = bearer("admin-user", &[("access", &["admin"]), ("svc", &["true"])]);
    let health = bearer(
        &uuid::Uuid::new_v4().to_string(),
        &[("occupational_health", &["true"])],
    );
    let hr = bearer(&hr_person.to_string(), &[("hr", &["true"])]);
    // The same seat as HR, with the attribute that reads salaries.
    let payroll = bearer(&hr_person.to_string(), &[("payroll", &["true"])]);
    let (org, elsewhere) = (
        format!("organization:{}", uuid::Uuid::new_v4()),
        format!("organization:{}", uuid::Uuid::new_v4()),
    );
    let tag = uuid::Uuid::new_v4().simple().to_string()[..8].to_string();
    let mark = format!("MARK{tag}");
    let shared = format!("SHARED{tag}");
    request::<App, _, _>(|request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let w_boss = worker!(request, svc, org, boss, "CD-B", None);
        let w = worker!(request, svc, org, person, format!("{mark}-W"), Some(&w_boss));
        let w_col = worker!(request, svc, org, colleague, "CD-C", None);
        let w_str = worker!(request, svc, elsewhere, stranger, "CD-S", None);
        let r_a = worker!(request, svc, org, rater_a, "CD-RA", None);
        let r_b = worker!(request, svc, org, rater_b, "CD-RB", None);
        let w_hr = worker!(request, svc, org, hr_person, "CD-H", None);
        join(&ctx, hr_person, &org, &w_hr, "hr_admin").await;
        for (p, o, k) in [(person, &org, &w), (boss, &org, &w_boss), (colleague, &org, &w_col), (stranger, &elsewhere, &w_str)] {
            join(&ctx, p, o, k, "member").await;
        }
        for k in [&w, &w_boss, &w_col, &w_str] {
            request.post(&format!("/api/workers/{k}/status")).add_header("authorization", svc.clone()).json(&json!({ "to": "active" })).await;
        }
        let me = as_(person);
        let send = |method: &'static str, path: String, token: String, body: Value| {
            let request = &request;
            async move {
                let call = if method == "PUT" { request.put(&path) } else { request.post(&path) };
                let r = call.add_header("authorization", token).json(&body).await;
                let (code, text) = (r.status_code().as_u16(), r.text());
                assert_eq!(code, 200, "{method} {path}: {text}");
                serde_json::from_str::<Value>(&text).unwrap_or(Value::Null)
            }
        };
        let pid = |v: &Value| v["pid"].as_str().unwrap_or("00000000-0000-4000-8000-000000000000").to_string();
        let s = || hr.clone();
        let announcement = send("POST", "/api/announcements".into(), s(), json!({ "organization_ref": org, "title": format!("{shared} news"), "body": "Details.", "publish_on": "2026-02-01" })).await;
        let appraisal = send("POST", format!("/api/workers/{w}/appraisals"), s(), json!({ "competencies": ["communication"] })).await;
        for (r, g) in [(&w_boss, "manager"), (&r_a, "peer"), (&r_b, "peer")] {
            send("POST", format!("/api/appraisals/{}/nominations", pid(&appraisal)), s(), json!({ "rater_pid": r, "group": g })).await;
        }
        let instrument = send("POST", "/api/assessment-instruments".into(), s(), json!({ "name": format!("{shared} instrument"), "category": "personality", "scales": ["work_style"] })).await;
        let assessment = send("POST", "/api/assessments".into(), s(), json!({ "instrument_pid": pid(&instrument), "subject_kind": "worker", "subject_pid": w, "administered_by": mark })).await;
        let skill = send("POST", "/api/skills".into(), s(), json!({ "name": format!("{shared} skill"), "category": "technical" })).await;
        send("PUT", format!("/api/workers/{w}/skills"), s(), json!({ "skill_pid": pid(&skill), "proficiency": 2, "target": 4 })).await;
        let plan = send("POST", format!("/api/workers/{w}/development-plans"), s(), json!({ "kind": "upskill", "items": [{ "skill_pid": pid(&skill), "current_level": 1, "target_level": 2, "method": "course", "course_ref": format!("{shared}-1") }] })).await;
        let claim = send("POST", "/api/me/expense-claims".into(), me.clone(), json!({ "title": format!("{mark} travel"), "currency": "GBP" })).await;
        send("POST", format!("/api/me/expense-claims/{}/items", pid(&claim)), me.clone(), json!({ "incurred_on": "2026-03-02", "category": "travel", "amount_minor": 1000 })).await;
        send("POST", format!("/api/me/expense-claims/{}/submit", pid(&claim)), me.clone(), json!({})).await;
        send("POST", "/api/me/flexible-working".into(), me.clone(), json!({ "kind": "hours", "proposed_start": "2027-06-01", "proposed_fte_percent": 60, "effect_on_team": mark, "how_to_manage": "x" })).await;
        let group = send("POST", "/api/groups".into(), s(), json!({ "organization_ref": org, "name": format!("{shared} guild"), "kind": "practice" })).await;
        send("POST", format!("/api/groups/{}/members", pid(&group)), s(), json!({ "worker_pid": w, "role": "member" })).await;
        let movement = send("POST", format!("/api/workers/{w}/movements"), s(), json!({ "kind": "leaver", "effective_on": "2027-06-01", "reason": "resignation", "notes": mark })).await;
        send("POST", "/api/organization-memberships".into(), s(), json!({ "person_ref": format!("person:{}", rater_a), "organization_ref": org, "role": "member", "starts_on": "2026-01-01" })).await;
        let post_ = send("POST", "/api/positions".into(), s(), json!({ "organization_ref": org, "cost_centre": shared, "title": "Engineer", "budget_fte_percent": 100, "funding_kind": "core" })).await;
        send("POST", format!("/api/positions/{}/status", pid(&post_)), s(), json!({ "to": "approved" })).await;
        send("PUT", format!("/api/positions/{}/holder", pid(&post_)), s(), json!({ "worker_pid": w })).await;
        let survey = send("POST", "/api/pulse-surveys".into(), s(), json!({ "name": format!("{shared} survey"), "question": "How are you?" })).await;
        let policy = send("POST", "/api/policies".into(), s(), json!({ "organization_ref": org, "name": format!("{shared} policy") })).await;
        let version = send("POST", format!("/api/policies/{}/versions", pid(&policy)), s(), json!({ "title": format!("{shared} v1"), "document_ref": "doc:1", "effective_on": "2026-01-01", "audience": "all" })).await;
        let assignment: uuid::Uuid = sqlx::query_scalar("SELECT pid FROM assignments WHERE worker_pid = $1::uuid ORDER BY id LIMIT 1").bind(&w).fetch_one(pool).await.unwrap();
        let asset = send("POST", "/api/assets".into(), s(), json!({ "organization_ref": org, "kind": "phone", "tag": mark, "owner_role": "IT" })).await;
        send("POST", format!("/api/assets/{}/issue", pid(&asset)), s(), json!({ "worker_pid": w })).await;
        send("POST", format!("/api/workers/{w}/allocations"), s(), json!({ "assignment_pid": assignment, "source_ref": format!("project:{}", uuid::Uuid::new_v4()), "from_month": "2027-01-01", "to_month": "2027-02-01", "fte_centi": 50 })).await;
        send("POST", "/api/health-requirements".into(), s(), json!({ "name": format!("{shared} hepatitis") })).await;
        send("PUT", format!("/api/workers/{w}/job-level"), s(), json!({ "framework": "google-levels", "level": "L4" })).await;
        send("POST", "/api/learning-requirements".into(), s(), json!({ "organization": org, "subject": format!("{shared} fire"), "basis": "statutory", "source": "Order 2005", "refresher_months": 12 })).await;
        send("POST", format!("/api/workers/{w}/qualifications"), s(), json!({ "kind": "licence", "title": format!("{mark} forklift") })).await;
        send("POST", "/api/coverage-evidence".into(), s(), json!({ "organization": org, "jurisdiction": "XA", "kind": "private_insurance", "insurer": shared, "policy_reference": "P" })).await;
        send("POST", "/api/injury-records".into(), s(), json!({ "organization": org, "jurisdiction": "US-CA", "kind": "accident", "worker_pid": w, "occurred_at": "2026-03-04T09:00:00Z", "learned_at": "2026-03-04T10:30:00Z", "class": "absence", "absence_days": 4, "statutory_record_ref": format!("doc:{mark}"), "keep_until": "2032-01-01" })).await;
        send("POST", "/api/me/goals".into(), me.clone(), json!({ "title": format!("{mark} goal"), "period_start": "2026-01-01", "period_end": "2026-12-31" })).await;
        send("POST", format!("/api/workers/{w}/aspirations"), s(), json!({ "kind": "skill", "skill_pid": pid(&skill), "target_level": 4, "horizon": "within_1y", "note": mark, "visibility": "manager" })).await;
        send("POST", "/api/me/emergency-contacts".into(), me.clone(), json!({ "name": mark, "relationship": "friend", "phone": "01632 960001" })).await;
        send("PUT", "/api/me/contact-details".into(), me.clone(), json!({ "personal_email": format!("{}@example.com", mark.to_lowercase()), "address_line1": mark, "phone_mobile": "01632 960001" })).await;
        let hook = send("POST", "/api/webhook-subscriptions".into(), admin.clone(), json!({ "name": shared, "url": "https://hooks.example.com/x", "kinds": ["worker_terminated"], "secret_ref": "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_TEST" })).await;
        send("POST", format!("/api/skills/{}/courses", pid(&skill)), s(), json!({ "course_ref": format!("course:{shared}"), "title": format!("{shared} course"), "hours": 8, "fee_minor": 1000, "fee_currency": "GBP" })).await;
        send("POST", "/api/me/course-requests".into(), me.clone(), json!({ "course_ref": format!("course:{shared}") })).await;
        send("POST", "/api/me/pay-information-requests".into(), me.clone(), json!({})).await;
        let padr = send("POST", format!("/api/me/reports/{w}/padrs"), as_(boss), json!({ "period_start": "2026-01-01", "period_end": "2026-12-31" })).await;
        let cycle = send("POST", "/api/review-cycles".into(), s(), json!({ "name": format!("{shared} cycle"), "period_start": "2026-01-01", "period_end": "2026-12-31" })).await;
        let review = send("POST", format!("/api/review-cycles/{}/reviews", pid(&cycle)), s(), json!({ "worker_pid": w, "reviewer_ref": format!("worker:{w_boss}") })).await;
        sqlx::query("UPDATE appraisals SET status = 'shared' WHERE pid = $1::uuid").bind(pid(&appraisal)).execute(pool).await.unwrap();
        let mut wrong = Vec::new();
        for (route, audience) in READS {
            if *audience != Audience::ControllerDecides {
                continue;
            }
            let Some(row) = TABLE.iter().find(|row| row.route == *route) else {
                wrong.push(format!("{route}: not in the table"));
                continue;
            };
            let id = match route.split('/').next().unwrap() {
                "announcements" => pid(&announcement), "appraisals" => pid(&appraisal), "assessments" => pid(&assessment),
                "development-plans" => pid(&plan), "expense-claims" => pid(&claim), "groups" => pid(&group), "movements" => pid(&movement),
                "pulse-surveys" => pid(&survey), "reviews" => pid(&review), "me" => pid(&padr), "webhook-subscriptions" => pid(&hook),
                "positions" => pid(&post_),
                _ if *route == "workers/{}/downline-aspirations" => w_boss.clone(),
                _ => w.clone(),
            };
            let query = match *route {
                "organization-memberships" => format!("person_ref=person:{person}"),
                "organization-confederations" => format!("child_organization_ref={org}"),
                "health-requirements/records" => format!("worker={w}"),
                "contact-details/search" => format!("organization={org}&phone=01632960001"), // private-identifiers: ok a number Ofcom keeps for fiction
                _ => format!("organization={org}&currency=GBP&year=2026&from=2026-01-01&to=2026-12-31&version_pid={}", pid(&version)),
            };
            let url = format!("/api/{}?{query}", route.replace("{}", &id));
            let ask = |token: String| {
                let (request, url, mark, w, person) = (&request, &url, &mark, &w, person.to_string());
                async move {
                    let answer = request.get(url).add_header("authorization", token).await;
                    let text = answer.text();
                    let shown = text.to_lowercase().contains(&mark.to_lowercase()) || text.contains(w.as_str()) || text.contains(&person);
                    // A row's surrogate `id` and `deleted_at` are never in an answer (WPM-T252). Not held to it: the audit log, whose `id`
                    // is its position, and a subject access export, which is every row as stored.
                    let stored = url.contains("/audits") || url.contains("/subject-access");
                    let bare = text.contains("\"deleted_at\":") || text.split("\"id\":").skip(1).any(|v| v.starts_with(|c: char| c.is_ascii_digit()));
                    assert!(stored || !bare, "{url} answers with a bare stored row: {text}");
                    (answer.status_code().as_u16(), shown)
                }
            };
            let reader = match row.reader { Hr => hr.clone(), Payroll => payroll.clone(), Own => me.clone(), Boss => as_(boss), Health => health.clone(), Admin => admin.clone() };
            let got = [ask(reader).await, ask(as_(colleague)).await, ask(as_(stranger)).await];
            let expected = [(200, row.shows), (row.colleague, !row.why.is_empty()), (row.stranger, false)];
            println!("GOT {route} {got:?}");
            if got != expected {
                wrong.push(format!("{route}: reader, colleague and stranger got {got:?}, the table says {expected:?}"));
            }
        }
        for row in TABLE {
            if !READS.contains(&(row.route, Audience::ControllerDecides)) {
                wrong.push(format!("{}: in the table and not in the service", row.route));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    })
    .await;
}
