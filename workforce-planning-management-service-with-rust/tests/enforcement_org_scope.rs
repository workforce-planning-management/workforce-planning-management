//! A write into an organization needs it in the caller's scope; a persona by attribute and the person themselves are
//! outside that rule (WPM-R302, WPM-D242). Its own process, under a policy that allows every signed-in caller, so the
//! scope rule is the only thing that answers.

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

fn init_scope_env() -> (Value, String) {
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
    (keys, kid)
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
async fn a_create_outside_the_callers_scope_is_not_found_and_an_operator_or_the_person_is_outside_that_rule()
 {
    let (_keys, kid) = init_scope_env();
    let (member_p, subject_p) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
    let as_member = bearer(sign_as(&kid, &member_p.to_string(), &[]));
    let as_subject = bearer(sign_as(&kid, &subject_p.to_string(), &[]));
    let svc = bearer(sign_as(&kid, "svc-scope", &[("svc", &["true"])]));

    request::<App, _, _>(|request, ctx| async move {
        let (mine, theirs) = (
            format!("organization:{}", uuid::Uuid::new_v4()),
            format!("organization:{}", uuid::Uuid::new_v4()),
        );
        member(&ctx, &member_p.to_string(), &mine, "member").await;
        let create = |org: String, person: String, number: &'static str, token: String| {
            let request = &request;
            async move {
                request
                    .post("/api/workers")
                    .add_header("authorization", token)
                    .json(&json!({
                        "person_ref": format!("person:{person}"), "organization_ref": org,
                        "worker_number": number, "display_name": "Scope Test",
                        "employment_type": "permanent", "department": "engineering",
                        "job_title": "Engineer", "hired_on": "2020-01-05",
                    }))
                    .await
            }
        };
        // A caller with a membership only may not create into an organization outside their scope: `404`, as for a read.
        let outside = create(
            theirs.clone(),
            subject_p.to_string(),
            "SC-0",
            as_member.clone(),
        )
        .await;
        assert_eq!(outside.status_code(), 404, "{}", outside.text());
        let inside = create(
            mine.clone(),
            subject_p.to_string(),
            "SC-2",
            as_member.clone(),
        )
        .await;
        assert_eq!(inside.status_code(), 200, "{}", inside.text());
        // An operator is outside organization scope, so the same write by it is not refused for scope.
        let made = create(theirs.clone(), subject_p.to_string(), "SC-1", svc.clone()).await;
        assert_eq!(made.status_code(), 200, "{}", made.text());
        let worker = made.json::<Value>()["pid"].as_str().unwrap().to_string();
        // The person reads their own record with no membership anywhere.
        let own = request
            .get(&format!("/api/workers/{worker}"))
            .add_header("authorization", as_subject.clone())
            .await;
        assert_eq!(own.status_code(), 200, "{}", own.text());
        // A caller with a membership in another organization only does not read that worker's record: the need-to-know
        // guard answers first (403), so the scope rule behind it is not what this shows.
        let other = request
            .get(&format!("/api/workers/{worker}"))
            .add_header("authorization", as_member.clone())
            .await;
        assert!(
            matches!(other.status_code().as_u16(), 403 | 404),
            "a member of another organization may not read: {}",
            other.status_code()
        );
        // A status change and an update of a record in another organization are `404` for them, and in their own they
        // reach the rule that decides (not `404`).
        let inside_pid = inside.json::<Value>()["pid"].as_str().unwrap().to_string();
        for (target, expect_not_found) in [(&worker, true), (&inside_pid, false)] {
            let change = request
                .post(&format!("/api/workers/{target}/status"))
                .add_header("authorization", as_member.clone())
                .json(&json!({ "to": "active" }))
                .await;
            assert_eq!(
                change.status_code() == 404,
                expect_not_found,
                "status change on {target}: {} {}",
                change.status_code(),
                change.text()
            );
            let update = request
                .put(&format!("/api/workers/{target}"))
                .add_header("authorization", as_member.clone())
                .json(&json!({ "job_title": "Lead" }))
                .await;
            assert_eq!(
                update.status_code() == 404,
                expect_not_found,
                "update of {target}: {} {}",
                update.status_code(),
                update.text()
            );
        }
        // An applicant's export is for a caller whose scope holds an organization they applied to; an operator is not scoped.
        let tag = uuid::Uuid::new_v4().simple().to_string();
        let candidate: Value = request
            .post("/api/candidates")
            .add_header("authorization", svc.clone())
            .json(&json!({ "display_name": "Scope Applicant", "email": format!("a-{tag}@example.com"), "source": "referral" }))
            .await
            .json();
        let candidate = candidate["pid"].as_str().unwrap().to_string();
        let requisition = uuid::Uuid::new_v4();
        for query in [
            format!("INSERT INTO requisitions (pid, organization_ref, job_title, department, status, basis, opened_on, headcount) VALUES ('{requisition}', '{theirs}', 'Engineer', 'engineering', 'open', 'permanent', '2026-01-01', 1)"),
            format!("INSERT INTO applications (pid, requisition_pid, candidate_pid, stage) VALUES (gen_random_uuid(), '{requisition}', '{candidate}', 'screened')"),
        ] {
            sqlx::raw_sql(sqlx::AssertSqlSafe(query))
                .execute(workforce_planning_management::db::pool(&ctx))
                .await
                .unwrap();
        }
        let export = format!("/api/candidates/{candidate}/subject-access");
        let outside = request.get(&export).add_header("authorization", as_member.clone()).await;
        assert_eq!(outside.status_code(), 403, "{}", outside.text());
        member(&ctx, &member_p.to_string(), &theirs, "member").await;
        // The scope is the caller's memberships at the time of the request, so it now includes the organization applied to
        // (the rule then reaches the unmasked-read check, which a plain member fails).
        let inside = request.get(&export).add_header("authorization", as_member.clone()).await;
        assert!(
            !inside.text().contains("outside your organization scope"),
            "in scope: {}",
            inside.text()
        );
        let operator = request.get(&export).add_header("authorization", svc.clone()).await;
        assert_eq!(operator.status_code(), 200, "{}", operator.text());
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement_org_scope -- --ignored`"]
async fn payroll_runs_share_one_organization_boundary() {
    let (_keys, kid) = init_scope_env();
    let (reader_p, writer_p) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
    let as_reader = bearer(sign_as(&kid, &reader_p.to_string(), &[]));
    let as_writer = bearer(sign_as(&kid, &writer_p.to_string(), &[]));
    let svc = bearer(sign_as(&kid, "svc-payroll-scope", &[("svc", &["true"])]));

    request::<App, _, _>(|request, ctx| async move {
        let (parent_a, child_a, org_b) = (
            format!("organization:{}", uuid::Uuid::new_v4()),
            format!("organization:{}", uuid::Uuid::new_v4()),
            format!("organization:{}", uuid::Uuid::new_v4()),
        );
        request
            .post("/api/organization-confederations")
            .add_header("authorization", svc.clone())
            .json(&json!({
                "parent_organization_ref": parent_a,
                "child_organization_ref": child_a,
                "starts_on": "2020-01-01",
            }))
            .await
            .assert_status_ok();
        // Both authorized reader and authorized writer hold membership only on `parent_a`,
        // inheriting `child_a` while having no scope on unrelated `org_b`.
        member(&ctx, &reader_p.to_string(), &parent_a, "payroll_admin").await;
        member(&ctx, &writer_p.to_string(), &parent_a, "payroll_admin").await;

        for (org, num) in [(&child_a, "PR-IN"), (&org_b, "PR-OUT")] {
            let w: Value = request
                .post("/api/workers")
                .add_header("authorization", svc.clone())
                .json(&json!({
                    "person_ref": format!("person:{}", uuid::Uuid::new_v4()),
                    "organization_ref": org,
                    "worker_number": num,
                    "display_name": num,
                    "employment_type": "permanent",
                    "department": "engineering",
                    "job_title": "Engineer",
                    "salary_minor": 3_600_000,
                    "salary_currency": "GBP",
                    "hired_on": "2020-01-05",
                }))
                .await
                .json();
            let w_pid = w["pid"].as_str().unwrap();
            request
                .post(&format!("/api/workers/{w_pid}/status"))
                .add_header("authorization", svc.clone())
                .json(&json!({ "to": "active" }))
                .await
                .assert_status_ok();
        }

        let in_run: Value = request
            .post("/api/payroll-runs")
            .add_header("authorization", as_writer.clone())
            .json(&json!({ "organization_ref": child_a, "period_start": "2026-07-01", "period_end": "2026-07-31" }))
            .await
            .json();
        let in_pid = in_run["pid"].as_str().unwrap().to_string();
        request
            .post(&format!("/api/payroll-runs/{in_pid}/calculate"))
            .add_header("authorization", as_writer.clone())
            .await
            .assert_status_ok();

        let out_run: Value = request
            .post("/api/payroll-runs")
            .add_header("authorization", svc.clone())
            .json(&json!({ "organization_ref": org_b, "period_start": "2026-07-01", "period_end": "2026-07-31" }))
            .await
            .json();
        let out_pid = out_run["pid"].as_str().unwrap().to_string();

        // List and detail agree for reader and writer.
        for caller in [&as_reader, &as_writer] {
            let listed: Value = request
                .get("/api/payroll-runs")
                .add_header("authorization", caller.clone())
                .await
                .json();
            let pids: Vec<&str> = listed
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|r| r["pid"].as_str())
                .collect();
            assert!(pids.contains(&in_pid.as_str()), "inherited run in list");
            assert!(!pids.contains(&out_pid.as_str()), "out-of-scope run absent from list");

            assert_eq!(
                request
                    .get(&format!("/api/payroll-runs/{in_pid}"))
                    .add_header("authorization", caller.clone())
                    .await
                    .status_code(),
                200
            );
            for path in [
                format!("/api/payroll-runs/{out_pid}"),
                format!("/api/payroll-runs/{out_pid}/payslips"),
                format!("/api/payroll-runs/{out_pid}/exceptions"),
                format!("/api/payroll-runs/{out_pid}/minimum-wage-check"),
                format!("/api/payroll-runs/{out_pid}/overtime-check"),
            ] {
                assert_eq!(
                    request
                        .get(&path)
                        .add_header("authorization", caller.clone())
                        .await
                        .status_code(),
                    404,
                    "out-of-scope read {path} must be 404"
                );
            }
            for path in [
                format!("/api/payroll-runs/{in_pid}/payslips"),
                format!("/api/payroll-runs/{in_pid}/minimum-wage-check"),
                format!("/api/payroll-runs/{in_pid}/overtime-check"),
            ] {
                assert_eq!(
                    request
                        .get(&path)
                        .add_header("authorization", caller.clone())
                        .await
                        .status_code(),
                    200,
                    "inherited read {path} must be 200"
                );
            }
        }

        // Service persona sees and checks both runs without needing memberships.
        let svc_listed: Value = request
            .get("/api/payroll-runs")
            .add_header("authorization", svc.clone())
            .await
            .json();
        let svc_pids: Vec<&str> = svc_listed
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|r| r["pid"].as_str())
            .collect();
        assert!(svc_pids.contains(&in_pid.as_str()) && svc_pids.contains(&out_pid.as_str()));
        assert_eq!(
            request
                .get(&format!("/api/payroll-runs/{out_pid}/minimum-wage-check"))
                .add_header("authorization", svc.clone())
                .await
                .status_code(),
            200
        );

        // Snapshot counts before refused out-of-scope writes.
        let pool = workforce_planning_management::db::pool(&ctx);
        let run_count_before: i64 = sqlx::query_scalar("SELECT count(*) FROM payroll_runs")
            .fetch_one(pool)
            .await
            .unwrap();
        let slip_count_before: i64 = sqlx::query_scalar("SELECT count(*) FROM payslips")
            .fetch_one(pool)
            .await
            .unwrap();
        let audit_count_before: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_logs")
            .fetch_one(pool)
            .await
            .unwrap();
        let events_before: Vec<u64> = workforce_planning_management::streaming::recent(500)
            .into_iter()
            .filter(|e| e.pid == out_pid)
            .map(|e| e.seq)
            .collect();

        let refused_create = request
            .post("/api/payroll-runs")
            .add_header("authorization", as_writer.clone())
            .json(&json!({ "organization_ref": org_b, "period_start": "2026-08-01", "period_end": "2026-08-31" }))
            .await;
        assert_eq!(refused_create.status_code(), 404);

        for action in ["calculate", "approve", "reopen", "pay"] {
            let refused = request
                .post(&format!("/api/payroll-runs/{out_pid}/{action}"))
                .add_header("authorization", as_writer.clone())
                .await;
            assert_eq!(refused.status_code(), 404, "refused {action} on out_pid");
        }

        // Refused writes left run, payslips, audit entries, and streamed events completely untouched.
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM payroll_runs")
                .fetch_one(pool)
                .await
                .unwrap(),
            run_count_before
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM payslips")
                .fetch_one(pool)
                .await
                .unwrap(),
            slip_count_before
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM audit_logs")
                .fetch_one(pool)
                .await
                .unwrap(),
            audit_count_before
        );
        let events_after: Vec<u64> = workforce_planning_management::streaming::recent(500)
            .into_iter()
            .filter(|e| e.pid == out_pid)
            .map(|e| e.seq)
            .collect();
        assert_eq!(events_after, events_before);

        // Authorized writer in scope can approve.
        let revision = request.get(&format!("/api/payroll-runs/{in_pid}/payslips")).add_header("authorization", svc.clone()).await.header("payroll-revision").to_str().unwrap().to_owned();
        request
            .post(&format!("/api/payroll-runs/{in_pid}/approve?revision={revision}"))
            .add_header("authorization", as_writer.clone())
            .await
            .assert_status_ok();
    })
    .await;
}

/// A manager change by a caller scoped to one organization needs one database connection at a time (WPM-R304): with every
/// other connection taken it still answers, in scope and out.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement_org_scope -- --ignored`"]
async fn a_manager_change_needs_one_connection() {
    let (_keys, kid) = init_scope_env();
    let caller = uuid::Uuid::new_v4();
    let as_caller = bearer(sign_as(&kid, &caller.to_string(), &[]));
    let svc = bearer(sign_as(&kid, "svc-scope", &[("svc", &["true"])]));
    request::<App, _, _>(|request, ctx| async move {
        let (mine, theirs) = (
            format!("organization:{}", uuid::Uuid::new_v4()),
            format!("organization:{}", uuid::Uuid::new_v4()),
        );
        member(&ctx, &caller.to_string(), &mine, "member").await;
        let mut made = Vec::new();
        for (org, number) in [(&mine, "MC-W"), (&mine, "MC-M"), (&theirs, "MC-O")] {
            let worker = request
                .post("/api/workers")
                .add_header("authorization", svc.clone())
                .json(&json!({
                    "person_ref": format!("person:{}", uuid::Uuid::new_v4()), "organization_ref": org,
                    "worker_number": number, "display_name": number, "employment_type": "permanent",
                    "department": "engineering", "job_title": "Engineer", "hired_on": "2020-01-05",
                }))
                .await;
            assert_eq!(worker.status_code(), 200, "{}", worker.text());
            made.push(worker.json::<Value>()["pid"].as_str().unwrap().to_string());
        }
        let pool = workforce_planning_management::db::pool(&ctx);
        let mut taken = Vec::new();
        for _ in 1..pool.options().get_max_connections() {
            taken.push(pool.acquire().await.unwrap());
        }
        for (manager, expected) in [(&made[1], 200), (&made[2], 404)] {
            let changed = request
                .put(&format!("/api/workers/{}", made[0]))
                .add_header("authorization", as_caller.clone())
                .json(&json!({ "manager_pid": manager }))
                .await;
            assert_eq!(changed.status_code(), expected, "{}", changed.text());
        }
        drop(taken);
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement_org_scope -- --ignored`"]
async fn a_page_of_expiring_training_is_full_for_a_caller_who_sees_one_organization() {
    let (_keys, kid) = init_scope_env();
    let reader = uuid::Uuid::new_v4();
    let token = bearer(sign_as(&kid, &reader.to_string(), &[]));
    request::<App, _, _>(|request, ctx| async move {
        let (mine, theirs) = (
            format!("organization:{}", uuid::Uuid::new_v4()),
            format!("organization:{}", uuid::Uuid::new_v4()),
        );
        member(&ctx, &reader.to_string(), &mine, "hr_admin").await;
        // Two certificates in the other organization lapse before the one in the caller's.
        for (n, org, days) in [(1_i32, &theirs, 1_i32), (2, &theirs, 2), (3, &mine, 3)] {
            let worker = uuid::Uuid::new_v4();
            for query in [
                format!("INSERT INTO workers (pid, person_ref, organization_ref, worker_number, display_name, status, employment_type, department, job_title, fte_percent, hired_on) VALUES ('{worker}', 'person:{}', '{org}', 'EX-{n}', 'Test', 'active', 'permanent', 'engineering', 'Engineer', 100, '2020-01-01')", uuid::Uuid::new_v4()),
                format!("INSERT INTO training_enrollments (pid, worker_pid, course_ref, status, completed_on, certificate_expires_on) VALUES (gen_random_uuid(), '{worker}', 'course:{}', 'completed', '2026-01-01', CURRENT_DATE + {days})", uuid::Uuid::new_v4()),
            ] {
                sqlx::raw_sql(sqlx::AssertSqlSafe(query))
                    .execute(workforce_planning_management::db::pool(&ctx))
                    .await
                    .unwrap();
            }
        }
        let page = request
            .get("/api/training/expiring?limit=1")
            .add_header("authorization", token.clone())
            .await;
        assert_eq!(page.status_code(), 200, "{}", page.text());
        assert!(
            !page.headers().contains_key("link"),
            "nothing more that the caller may see"
        );
        let body: Value = page.json();
        assert_eq!(body["expiring"].as_array().unwrap().len(), 1, "{body}");
    })
    .await;
}

/// One organization's part of what the lists below hold: a worker with a skill below target who holds a key role, and an applicant.
/// Both are in the shared talent pipeline and both have sat the shared instrument.
struct Side {
    worker: uuid::Uuid,
    person: uuid::Uuid,
    candidate: uuid::Uuid,
    /// A sitting for one application, and one that names no application.
    sittings: [uuid::Uuid; 2],
}

async fn side(ctx: &axa::AppContext, org: &str, shared: &str, pipeline: uuid::Uuid) -> Side {
    let new = uuid::Uuid::new_v4;
    let (worker, person, candidate) = (new(), new(), new());
    let (requisition, application, sittings) = (new(), new(), [new(), new()]);
    let mark = worker.simple().to_string();
    let subject_shared = format!("'{shared}'");
    for query in [
        format!(
            "INSERT INTO workers (pid, person_ref, organization_ref, worker_number, display_name, status, employment_type, department, job_title, fte_percent, hired_on) VALUES ('{worker}', 'person:{person}', '{org}', '{mark}', 'Test', 'active', 'permanent', 'engineering', 'Engineer', 100, '2020-01-01')"
        ),
        format!(
            "INSERT INTO worker_skills (pid, worker_pid, skill_pid, proficiency, target) VALUES (gen_random_uuid(), '{worker}', {subject_shared}, 1, 4)"
        ),
        format!(
            "INSERT INTO succession_plans (pid, role_title, department, criticality, incumbent_pid) VALUES (gen_random_uuid(), 'Lead', 'engineering', 5, '{worker}')"
        ),
        format!(
            "INSERT INTO mobility_interests (pid, worker_pid, role_profile_pid) VALUES (gen_random_uuid(), '{worker}', {subject_shared})"
        ),
        format!(
            "INSERT INTO candidates (pid, display_name, email, source) VALUES ('{candidate}', 'Applicant', '{mark}@example.com', 'referral')"
        ),
        format!(
            "INSERT INTO requisitions (pid, organization_ref, job_title, department, status, basis, opened_on, headcount) VALUES ('{requisition}', '{org}', 'Engineer', 'engineering', 'open', 'permanent', '2026-01-01', 1)"
        ),
        format!(
            "INSERT INTO applications (pid, requisition_pid, candidate_pid, stage) VALUES ('{application}', '{requisition}', '{candidate}', 'screened')"
        ),
        format!(
            "INSERT INTO assessments (pid, instrument_pid, subject_kind, subject_pid, application_pid) VALUES ('{}', {subject_shared}, 'candidate', '{candidate}', '{application}'), ('{}', {subject_shared}, 'candidate', '{candidate}', NULL)",
            sittings[0], sittings[1]
        ),
        format!(
            "INSERT INTO pipeline_members (pid, pipeline_pid, subject_kind, subject_pid) VALUES (gen_random_uuid(), '{pipeline}', 'worker', '{worker}'), (gen_random_uuid(), '{pipeline}', 'candidate', '{candidate}')"
        ),
        format!(
            "INSERT INTO organization_memberships (pid, person_ref, organization_ref, role, starts_on) VALUES (gen_random_uuid(), 'person:{shared}', '{org}', 'member', '2023-01-05')"
        ),
    ] {
        sqlx::raw_sql(sqlx::AssertSqlSafe(query))
            .execute(workforce_planning_management::db::pool(ctx))
            .await
            .unwrap();
    }
    Side {
        worker,
        person,
        candidate,
        sittings,
    }
}

/// The lists that hold every organization's people show a reader the people of their own (WPM-R302): the talent pipeline, the critical
/// roles with nobody ready, the skill gaps, and somebody's memberships. One record of another organization's applicant is not found.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement_org_scope -- --ignored`"]
async fn a_list_across_organizations_shows_a_reader_their_own() {
    let (_keys, kid) = init_scope_env();
    let reader = uuid::Uuid::new_v4();
    let token = bearer(sign_as(&kid, &reader.to_string(), &[]));
    request::<App, _, _>(|request, ctx| async move {
        let (mine, theirs) = (
            format!("organization:{}", uuid::Uuid::new_v4()),
            format!("organization:{}", uuid::Uuid::new_v4()),
        );
        member(&ctx, &reader.to_string(), &mine, "hr_admin").await;
        // One id for the skill, the instrument and a person who belongs to both organizations.
        let (shared, pipeline) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
        for query in [
            format!("INSERT INTO skills (pid, name, category) VALUES ('{shared}', '{shared}', 'technical')"),
            format!("INSERT INTO assessment_instruments (pid, name, category) VALUES ('{shared}', '{shared}', 'cognitive')"),
            format!("INSERT INTO talent_pipelines (pid, name, purpose) VALUES ('{pipeline}', '{shared}', 'leadership')"),
        ] {
            sqlx::raw_sql(sqlx::AssertSqlSafe(query))
                .execute(workforce_planning_management::db::pool(&ctx))
                .await
                .unwrap();
        }
        let inside = side(&ctx, &mine, &shared.to_string(), pipeline).await;
        let outside = side(&ctx, &theirs, &shared.to_string(), pipeline).await;

        let get = |path: String| {
            let request = &request;
            let token = token.clone();
            async move { request.get(&path).add_header("authorization", token).await }
        };
        let body = |path: &'static str| {
            let answer = get(path.replace("{pipeline}", &pipeline.to_string()));
            async move {
                let answer = answer.await;
                assert_eq!(answer.status_code(), 200, "{path}: {}", answer.text());
                answer.json::<Value>()
            }
        };
        let pids = |rows: &Value, name: &str| -> std::collections::BTreeSet<String> {
            rows.as_array().unwrap().iter().map(|row| row[name].as_str().unwrap().to_string()).collect()
        };
        let set = |pids: &[uuid::Uuid]| pids.iter().map(ToString::to_string).collect();

        let answer = body("/api/talent-pipelines/{pipeline}").await;
        assert_eq!(pids(&answer["members"], "subject_pid"), set(&[inside.worker, inside.candidate]));
        let answer = body("/api/succession-plans/gaps").await;
        assert_eq!(pids(&answer["gaps"], "incumbent_pid"), set(&[inside.worker]));
        let answer = body("/api/learning/skills-matrix").await;
        assert_eq!(pids(&answer["gaps"], "worker_pid"), set(&[inside.worker]));
        assert_eq!(answer["matrix"][0]["workers"], 1, "the counts too: {answer}");

        let memberships = get(format!("/api/organization-memberships?person_ref=person:{shared}")).await;
        assert_eq!(memberships.status_code(), 200, "{}", memberships.text());
        assert_eq!(
            pids(&memberships.json(), "organization_ref"),
            std::collections::BTreeSet::from([mine.clone()])
        );

        // A count that names nobody is still of the reader's own people.
        let answer = body("/api/mobility/interest-summary").await;
        assert_eq!(answer["targets"].as_array().unwrap().len(), 1, "{answer}");
        assert_eq!(answer["targets"][0]["interested"], 1, "{answer}");

        // A record's change history, and all that is held on an applicant.
        for (side, expected) in [(&inside, 200), (&outside, 403)] {
            for path in [
                format!("/api/audits/{}", side.worker),
                format!("/api/candidates/{}/subject-access", side.candidate),
            ] {
                let answer = get(path.clone()).await;
                assert_eq!(answer.status_code(), expected, "{path}: {}", answer.text());
                assert_eq!(
                    answer.text().contains("outside your organization scope"),
                    expected == 403,
                    "the organization is what decides: {path}"
                );
            }
        }

        // A sitting is in scope by the application it was for, or by any application of the person who sat it.
        for (side, expected) in [(&inside, 200), (&outside, 404)] {
            for path in [
                format!("/api/assessments/{}", side.sittings[0]),
                format!("/api/assessments/{}", side.sittings[1]),
                format!("/api/candidates/{}/assessment-profile", side.candidate),
            ] {
                let answer = get(path.clone()).await;
                assert_eq!(answer.status_code(), expected, "{path}: {}", answer.text());
            }
        }

        // Confederation is read for an organization of the reader's own.
        for (org, expected) in [(&mine, 200), (&theirs, 403)] {
            for side in ["parent", "child"] {
                let answer = get(format!("/api/organization-confederations?{side}_organization_ref={org}")).await;
                assert_eq!(answer.status_code(), expected, "{side} {org}: {}", answer.text());
            }
        }

        // Somebody with no HR role reads their own memberships and nobody else's.
        let plain = bearer(sign_as(&kid, &inside.person.to_string(), &[]));
        for (person, expected) in [(inside.person, 200), (shared, 403)] {
            let answer = request
                .get(&format!("/api/organization-memberships?person_ref=person:{person}"))
                .add_header("authorization", plain.clone())
                .await;
            assert_eq!(answer.status_code(), expected, "{}", answer.text());
        }
    })
    .await;
}

/// What the lists below read besides [`side`]: a certificate about to end, a workstation problem, a place on a learning path, a headcount
/// snapshot and a group, for a contractor whose end date nobody has recorded.
async fn more_of(ctx: &axa::AppContext, org: &str, worker: uuid::Uuid, shared: uuid::Uuid) {
    let assessment = uuid::Uuid::new_v4();
    for query in [
        format!("UPDATE workers SET employment_type = 'contractor' WHERE pid = '{worker}'"),
        format!(
            "INSERT INTO training_enrollments (pid, worker_pid, course_ref, status, completed_on, certificate_expires_on) VALUES (gen_random_uuid(), '{worker}', 'course:{shared}', 'completed', CURRENT_DATE - 300, CURRENT_DATE + 7)"
        ),
        format!(
            "INSERT INTO ergonomic_assessments (pid, worker_pid, workstation, status) VALUES ('{assessment}', '{worker}', 'Desk', 'open')"
        ),
        format!(
            "INSERT INTO ergonomic_items (pid, assessment_pid, name, item_key, ok) VALUES (gen_random_uuid(), '{assessment}', 'Chair', 'chair', false)"
        ),
        format!(
            "INSERT INTO path_enrollments (pid, path_pid, worker_pid) VALUES (gen_random_uuid(), '{shared}', '{worker}')"
        ),
        format!(
            "INSERT INTO headcount_snapshots (pid, organization_ref, department, as_of, headcount, fte_percent_total) VALUES (gen_random_uuid(), '{org}', 'engineering', '2026-01-31', 1, 100)"
        ),
        format!(
            "INSERT INTO groups (pid, organization_ref, scope, name, kind) VALUES (gen_random_uuid(), '{org}', 'organization', '{org}', 'team')"
        ),
    ] {
        sqlx::raw_sql(sqlx::AssertSqlSafe(query.clone()))
            .execute(workforce_planning_management::db::pool(ctx))
            .await
            .unwrap_or_else(|e| panic!("{query}: {e}"));
    }
}

/// An HR, payroll, service or administrator persona opens one record in any organization, so a list of those records shows it every
/// organization's, with no membership at all (WPM-T819). HR by membership still sees its own organization only, in each of the same
/// lists; so does occupational health, which the owner's decision does not name; and a list whose single record is read by membership
/// alone (a group) stays as narrow as the record.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement_org_scope -- --ignored`"]
async fn a_list_shows_every_organization_to_a_persona_who_may_open_each_record() {
    let (_keys, kid) = init_scope_env();
    unsafe {
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_HEALTH_REQUIREMENTS_BASIS",
            "a basis for the test",
        );
    }
    let reader = uuid::Uuid::new_v4();
    let as_member = bearer(sign_as(&kid, &reader.to_string(), &[]));
    let persona = |attr: &str, value: &str| {
        bearer(sign_as(
            &kid,
            &uuid::Uuid::new_v4().to_string(),
            &[(attr, &[value])],
        ))
    };
    let personas = [
        ("hr", persona("hr", "true")),
        ("payroll", persona("payroll", "true")),
        ("service", persona("svc", "true")),
        ("administrator", persona("access", "admin")),
    ];
    let occupational_health = persona("occupational_health", "true");
    request::<App, _, _>(|request, ctx| async move {
        let (mine, theirs) = (
            format!("organization:{}", uuid::Uuid::new_v4()),
            format!("organization:{}", uuid::Uuid::new_v4()),
        );
        member(&ctx, &reader.to_string(), &mine, "hr_admin").await;
        let (shared, pipeline) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
        for query in [
            format!("INSERT INTO skills (pid, name, category) VALUES ('{shared}', '{shared}', 'technical')"),
            format!("INSERT INTO assessment_instruments (pid, name, category) VALUES ('{shared}', '{shared}', 'cognitive')"),
            format!("INSERT INTO talent_pipelines (pid, name, purpose) VALUES ('{pipeline}', '{shared}', 'leadership')"),
            format!("INSERT INTO learning_paths (pid, name) VALUES ('{shared}', '{shared}')"),
            format!("INSERT INTO health_requirements (pid, name) VALUES ('{shared}', 'Hearing test')"),
        ] {
            sqlx::raw_sql(sqlx::AssertSqlSafe(query))
                .execute(workforce_planning_management::db::pool(&ctx))
                .await
                .unwrap();
        }
        let inside = side(&ctx, &mine, &shared.to_string(), pipeline).await;
        let outside = side(&ctx, &theirs, &shared.to_string(), pipeline).await;
        more_of(&ctx, &mine, inside.worker, shared).await;
        more_of(&ctx, &theirs, outside.worker, shared).await;

        let get = |path: &str, token: &str| {
            let answer = request.get(path).add_header("authorization", token.to_string());
            let path = path.to_string();
            async move {
                let answer = answer.await;
                assert_eq!(answer.status_code(), 200, "{path}: {}", answer.text());
                answer.text()
            }
        };
        let workers = (inside.worker.to_string(), outside.worker.to_string());
        let candidates = (inside.candidate.to_string(), outside.candidate.to_string());
        let organizations = (mine.clone(), theirs.clone());
        // Each list, and what names a side in it.
        let lists = [
            ("/api/workers".to_string(), &workers),
            ("/api/directory".to_string(), &workers),
            ("/api/requisitions".to_string(), &organizations),
            ("/api/candidates".to_string(), &candidates),
            ("/api/training/expiring?within_days=30".to_string(), &workers),
            ("/api/succession-plans".to_string(), &workers),
            ("/api/succession-plans/gaps".to_string(), &workers),
            ("/api/ergonomics/issues".to_string(), &workers),
            (format!("/api/talent-pipelines/{pipeline}"), &workers),
            (format!("/api/learning-paths/{shared}/progress"), &workers),
            ("/api/learning/skills-matrix".to_string(), &workers),
            ("/api/engagements/missing-end-date".to_string(), &workers),
            ("/api/health-requirements/clearance".to_string(), &workers),
            ("/api/workforce-intelligence/headcount-history".to_string(), &organizations),
        ];
        // Each count over people, and where it is in the answer.
        let counts = [
            ("/api/mobility/interest-summary", "/targets/0/interested"),
            ("/api/workforce/working-time", "/workers_checked"),
            ("/api/workforce-intelligence/skill-gaps", "/workers_considered"),
            ("/api/workforce-intelligence/training-demand", "/workers_considered"),
        ];
        let count = |text: &str, pointer: &str| {
            serde_json::from_str::<Value>(text).unwrap().pointer(pointer).and_then(Value::as_u64)
        };
        let chart = format!("/api/org-chart?organization={theirs}");
        let size = format!("/api/org-chart/size?organization={theirs}");
        let above = format!("/api/workers/{}/upline", outside.worker);

        for (path, (own, other)) in &lists {
            let text = get(path, &as_member).await;
            assert!(text.contains(own.as_str()), "a member's own, {path}: {text}");
            assert!(!text.contains(other.as_str()), "not another's, {path}: {text}");
            for (who, token) in &personas {
                let text = get(path, token).await;
                assert!(text.contains(own.as_str()), "{who}, {path}: {text}");
                assert!(text.contains(other.as_str()), "{who}, {path}: {text}");
            }
        }
        for (path, pointer) in counts {
            assert_eq!(count(&get(path, &as_member).await, pointer), Some(1), "a member, {path}");
            for (who, token) in &personas {
                assert_eq!(count(&get(path, token).await, pointer), Some(2), "{who}, {path}");
            }
        }
        assert!(!get(&chart, &as_member).await.contains(&workers.1));
        assert_eq!(count(&get(&size, &as_member).await, "/people"), Some(0));
        let refused = request.get(&above).add_header("authorization", as_member.clone()).await;
        assert!([403, 404].contains(&refused.status_code().as_u16()), "{}", refused.text());

        let check_in = |token: &str, org: &str| {
            request
                .post("/api/workers/possible-duplicates")
                .add_header("authorization", token.to_string())
                .json(&json!({ "display_name": "Test", "organization_ref": org }))
        };
        let check = |token: &str| check_in(token, &theirs);
        assert_eq!(check(&as_member).await.status_code(), 403);
        let found = check_in(&as_member, &mine).await;
        assert_eq!(found.status_code(), 200, "{}", found.text());
        assert!(found.text().contains(&workers.0), "{}", found.text());
        assert!(!found.text().contains(&workers.1), "a member's own organizations only: {}", found.text());
        for (who, token) in &personas {
            assert!(get(&chart, token).await.contains(&workers.1), "{who}");
            assert_eq!(count(&get(&size, token).await, "/people"), Some(1), "{who}");
            get(&above, token).await;
            let found = check(token).await;
            assert_eq!(found.status_code(), 200, "{who}: {}", found.text());
            assert!(found.text().contains(&workers.1), "{who}: {}", found.text());
            // A group is read by the members of its organization, one at a time and in the list.
            assert!(!get("/api/groups", token).await.contains(theirs.as_str()), "{who}");
        }
        assert!(!get("/api/workers", &occupational_health).await.contains(&workers.1));

        // Compliance withholds a group below the floor, so the other organization gets a department large enough to show.
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "INSERT INTO workers (pid, person_ref, organization_ref, worker_number, display_name, status, employment_type, department, job_title, fte_percent, hired_on) SELECT gen_random_uuid(), 'person:' || gen_random_uuid(), '{theirs}', 'F' || n, 'Test', 'active', 'permanent', 'finance', 'Clerk', 100, '2020-01-01' FROM generate_series(1, 12) n"
        )))
        .execute(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        for (who, token) in &personas {
            let text = get("/api/health-requirements/compliance", token).await;
            assert!(text.contains("finance"), "{who}: {text}");
        }
    })
    .await;
}
