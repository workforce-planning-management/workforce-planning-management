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

/// One organization's people and the records about them that a write names.
struct Records {
    worker: uuid::Uuid,
    colleague: uuid::Uuid,
    review: uuid::Uuid,
    training: uuid::Uuid,
    succession: uuid::Uuid,
    successor: uuid::Uuid,
    placement: uuid::Uuid,
    appraisal: uuid::Uuid,
    assignment: uuid::Uuid,
}

async fn records_of(
    ctx: &axa::AppContext,
    org: &str,
    cycle: uuid::Uuid,
    programme: uuid::Uuid,
) -> Records {
    let pool = workforce_planning_management::db::pool(ctx);
    let run = |query: String| async move {
        sqlx::raw_sql(sqlx::AssertSqlSafe(query.clone()))
            .execute(pool)
            .await
            .unwrap_or_else(|e| panic!("{query}: {e}"));
    };
    let [
        worker,
        colleague,
        review,
        training,
        succession,
        successor,
        placement,
        appraisal,
        shift,
        assignment,
    ] = std::array::from_fn(|_| uuid::Uuid::new_v4());
    for pid in [worker, colleague] {
        run(format!(
            "INSERT INTO workers (pid, person_ref, organization_ref, worker_number, display_name, status, employment_type, department, job_title, fte_percent, hired_on) VALUES ('{pid}', 'person:{pid}', '{org}', '{pid}', 'Scoped', 'active', 'permanent', 'engineering', 'Engineer', 100, '2020-01-05')"
        ))
        .await;
    }
    run(format!(
        "INSERT INTO reviews (pid, cycle_pid, kind, worker_pid, reviewer_ref, status) VALUES ('{review}', '{cycle}', 'performance', '{worker}', 'worker:{colleague}', 'draft');
         INSERT INTO training_enrollments (pid, worker_pid, course_ref, status) VALUES ('{training}', '{worker}', 'course:{training}', 'enrolled');
         INSERT INTO succession_plans (pid, role_title, department, criticality, incumbent_pid) VALUES ('{succession}', 'Lead', 'engineering', 3, '{worker}');
         INSERT INTO succession_candidates (pid, plan_pid, worker_pid, readiness, rank) VALUES ('{successor}', '{succession}', '{colleague}', 'ready_now', 1);
         INSERT INTO program_placements (pid, program_pid, worker_pid, started_on, status, off_the_job_hours, outcome) VALUES ('{placement}', '{programme}', '{worker}', '2026-01-05', 'active', 0, 'pending');
         INSERT INTO appraisals (pid, worker_pid, competencies, status) VALUES ('{appraisal}', '{worker}', '[\"teamwork\"]', 'draft');
         INSERT INTO shifts (pid, department, starts_at, ends_at, required_headcount) VALUES ('{shift}', 'scope-{org}', '2027-03-01T09:00:00Z', '2027-03-01T17:00:00Z', 1);
         INSERT INTO shift_assignments (pid, shift_pid, worker_pid) VALUES ('{assignment}', '{shift}', '{worker}')"
    ))
    .await;
    Records {
        worker,
        colleague,
        review,
        training,
        succession,
        successor,
        placement,
        appraisal,
        assignment,
    }
}

/// Every write of development, talent, adjustment, appraisal and rota records about a named person needs that person's
/// organization in the caller's scope (WPM-R302), and the rota names no assignee outside it.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement_org_scope -- --ignored`"]
#[allow(clippy::too_many_lines)] // one table of writes, tried in one organization and then in the caller's own
async fn a_write_about_a_person_of_another_organization_is_not_found() {
    let (_keys, kid) = init_scope_env();
    let member_p = uuid::Uuid::new_v4();
    let as_member = bearer(sign_as(&kid, &member_p.to_string(), &[]));
    let svc = bearer(sign_as(&kid, "svc-writes", &[("svc", &["true"])]));
    request::<App, _, _>(|request, ctx| async move {
        let (mine, theirs) = (
            format!("organization:{}", uuid::Uuid::new_v4()),
            format!("organization:{}", uuid::Uuid::new_v4()),
        );
        member(&ctx, &member_p.to_string(), &mine, "member").await;
        let made = |path: &'static str, body: Value| {
            let request = &request;
            let svc = svc.clone();
            async move {
                let answer = request.post(path).add_header("authorization", svc).json(&body).await;
                assert_eq!(answer.status_code(), 200, "{path}: {}", answer.text());
                uuid::Uuid::parse_str(answer.json::<Value>()["pid"].as_str().unwrap()).unwrap()
            }
        };
        let cycle = made(
            "/api/review-cycles",
            json!({ "name": uuid::Uuid::new_v4(), "period_start": "2026-01-01", "period_end": "2026-12-31" }),
        )
        .await;
        let programme = made(
            "/api/early-career-programs",
            json!({ "name": uuid::Uuid::new_v4(), "kind": "internship", "duration_months": 6 }),
        )
        .await;
        let pipeline = made(
            "/api/talent-pipelines",
            json!({ "name": uuid::Uuid::new_v4(), "purpose": "succession", "target_job_title": "Lead", "target_department": "engineering" }),
        )
        .await;
        let own = records_of(&ctx, &mine, cycle, programme).await;
        let other = records_of(&ctx, &theirs, cycle, programme).await;

        let writes = |r: &Records| -> Vec<(&'static str, String, Value)> {
            let worker = r.worker;
            vec![
                ("POST", format!("/api/review-cycles/{cycle}/reviews"), json!({ "worker_pid": worker, "reviewer_ref": format!("worker:{}", r.colleague) })),
                ("POST", format!("/api/reviews/{}/feedback", r.review), json!({ "author_ref": format!("worker:{}", r.colleague), "content": "Clear notes." })),
                ("POST", format!("/api/workers/{worker}/training-enrollments"), json!({ "course_ref": format!("course:{}", uuid::Uuid::new_v4()) })),
                ("PUT", format!("/api/training-enrollments/{}", r.training), json!({ "status": "in_progress" })),
                ("POST", "/api/succession-plans".to_string(), json!({ "role_title": "Deputy", "department": "engineering", "criticality": 2, "incumbent_pid": worker })),
                ("POST", format!("/api/succession-plans/{}/candidates", r.succession), json!({ "worker_pid": own.worker, "readiness": "ready_now" })),
                ("PUT", format!("/api/succession-candidates/{}", r.successor), json!({ "rank": 2 })),
                ("POST", format!("/api/workers/{worker}/development-plans"), json!({ "kind": "upskill", "items": [] })),
                ("POST", format!("/api/talent-pipelines/{pipeline}/members"), json!({ "subject_kind": "worker", "subject_pid": worker })),
                ("POST", format!("/api/early-career-programs/{programme}/placements"), json!({ "worker_pid": worker, "started_on": "2027-01-04" })),
                ("POST", format!("/api/early-career-programs/{programme}/placements"), json!({ "worker_pid": own.colleague, "supervisor_pid": worker, "started_on": "2027-02-01" })),
                ("POST", format!("/api/program-placements/{}/hours", r.placement), json!({ "hours": 2 })),
                ("POST", format!("/api/program-placements/{}/status", r.placement), json!({ "to": "completed" })),
                ("POST", format!("/api/workers/{worker}/adjustment-requests"), json!({ "category": "equipment", "barrier": "Glare", "impact": "Slow reading", "adjustment": "A screen filter" })),
                ("POST", format!("/api/workers/{worker}/appraisals"), json!({ "competencies": ["teamwork"] })),
                ("POST", format!("/api/appraisals/{}/nominations", r.appraisal), json!({ "rater_pid": r.colleague, "group": "peer" })),
                ("POST", format!("/api/appraisals/{}/status", r.appraisal), json!({ "to": "cancelled" })),
                ("DELETE", format!("/api/shift-assignments/{}", r.assignment), Value::Null),
            ]
        };
        let send = |method: &'static str, path: String, body: Value| {
            let request = &request;
            let token = as_member.clone();
            async move {
                let call = match method {
                    "PUT" => request.put(&path),
                    "DELETE" => request.delete(&path),
                    _ => request.post(&path),
                }
                .add_header("authorization", token);
                if body.is_null() { call.await } else { call.json(&body).await }
            }
        };

        let rota = |token: String, org: String| {
            let request = &request;
            async move {
                let answer = request
                    .get(&format!("/api/shifts?department=scope-{org}"))
                    .add_header("authorization", token)
                    .await;
                assert_eq!(answer.status_code(), 200, "{}", answer.text());
                answer.json::<Value>()
            }
        };
        let seen = rota(as_member.clone(), theirs.clone()).await;
        assert_eq!(seen[0]["assignments"], json!([]), "{seen}");
        assert_eq!(seen[0]["cover"], rota(svc.clone(), theirs.clone()).await[0]["cover"], "the count stays: {seen}");
        let seen = rota(as_member.clone(), mine.clone()).await;
        assert_eq!(seen[0]["assignments"].as_array().unwrap().len(), 1, "{seen}");

        for (method, path, body) in writes(&other) {
            let answer = send(method, path.clone(), body).await;
            assert_eq!(answer.status_code(), 404, "{method} {path}: {}", answer.text());
        }
        // The same writes about the caller's own organization are not refused for scope, so the table is a true one.
        for (method, path, body) in writes(&own) {
            let answer = send(method, path.clone(), body).await;
            // An appraisal with no raters yet has no next step: the domain's refusal, which follows the scope check.
            let expected = if path.starts_with("/api/appraisals/") && path.ends_with("/status") { 422 } else { 200 };
            assert_eq!(answer.status_code(), expected, "{method} {path}: {}", answer.text());
        }
    })
    .await;
}

/// Wellbeing uptake counts the reader's own organizations, and says nothing about fewer than five people (WPM-R25, WPM-R302).
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement_org_scope -- --ignored`"]
async fn uptake_counts_the_readers_organizations_and_withholds_a_small_group() {
    let (_keys, kid) = init_scope_env();
    let reader = uuid::Uuid::new_v4();
    let as_reader = bearer(sign_as(&kid, &reader.to_string(), &[]));
    let svc = bearer(sign_as(&kid, "svc-uptake", &[("svc", &["true"])]));
    request::<App, _, _>(|request, ctx| async move {
        let (mine, theirs) = (
            format!("organization:{}", uuid::Uuid::new_v4()),
            format!("organization:{}", uuid::Uuid::new_v4()),
        );
        member(&ctx, &reader.to_string(), &mine, "hr_admin").await;
        member(&ctx, &reader.to_string(), &theirs, "member").await;
        let rule = || {
            let request = &request;
            let svc = svc.clone();
            async move {
                let answer = request
                    .post("/api/wellbeing-entitlements")
                    .add_header("authorization", svc)
                    .json(&json!({ "name": uuid::Uuid::new_v4(), "description": "Signpost" }))
                    .await;
                assert_eq!(answer.status_code(), 200, "{}", answer.text());
                answer.json::<Value>()["pid"].as_str().unwrap().to_string()
            }
        };
        let (wide, narrow) = (rule().await, rule().await);
        for (rule, org, response, people) in [
            (&wide, &mine, "booked", 5),
            (&wide, &theirs, "declined", 2),
            (&narrow, &mine, "done", 2),
        ] {
            for _ in 0..people {
                let pid = uuid::Uuid::new_v4();
                sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                    "INSERT INTO workers (pid, person_ref, organization_ref, worker_number, display_name, status, employment_type, department, job_title, fte_percent, hired_on) VALUES ('{pid}', 'person:{pid}', '{org}', '{pid}', 'Uptake', 'active', 'permanent', 'engineering', 'Engineer', 100, '2020-01-05');
                     INSERT INTO entitlement_acknowledgements (pid, entitlement_pid, worker_pid, response, responded_on) VALUES (gen_random_uuid(), '{rule}', '{pid}', '{response}', '2026-12-01')"
                )))
                .execute(workforce_planning_management::db::pool(&ctx))
                .await
                .unwrap();
            }
        }
        let read = |token: String| {
            let request = &request;
            async move {
                let answer = request.get("/api/wellbeing/uptake").add_header("authorization", token).await;
                assert_eq!(answer.status_code(), 200, "{}", answer.text());
                answer.json::<Value>()
            }
        };
        let row = |view: &Value, rule: &str| {
            view["entitlements"].as_array().unwrap().iter().find(|r| r["entitlement_pid"] == rule).cloned().unwrap()
        };
        let view = read(as_reader.clone()).await;
        let seen = row(&view, &wide);
        assert_eq!(seen["by_response"]["booked"], 5, "{seen}");
        assert_eq!(seen["by_response"]["declined"], 0, "{seen}");
        assert_eq!(seen["uptake_rate"]["denominator"], 5, "{seen}");
        assert_eq!(seen["suppressed"], false, "{seen}");
        let seen = row(&view, &narrow);
        assert_eq!(seen["suppressed"], true, "{seen}");
        for field in ["by_response", "uptake_rate", "enrolment_conversion"] {
            assert!(seen[field].is_null(), "{field}: {seen}");
        }
        assert_eq!(view["floor"], 5);
        let seen = row(&read(svc.clone()).await, &wide);
        assert_eq!(seen["by_response"]["declined"], 2, "{seen}");
        assert_eq!(seen["uptake_rate"]["denominator"], 7, "{seen}");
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

        // A plain membership elsewhere shows nothing more of the person there (WPM-R302).
        let both = uuid::Uuid::new_v4();
        member(&ctx, &both.to_string(), &mine, "hr_admin").await;
        member(&ctx, &both.to_string(), &theirs, "member").await;
        let seen = request
            .get(&format!("/api/organization-memberships?person_ref=person:{shared}"))
            .add_header("authorization", bearer(sign_as(&kid, &both.to_string(), &[])))
            .await;
        assert_eq!(seen.status_code(), 200, "{}", seen.text());
        assert_eq!(
            pids(&seen.json(), "organization_ref"),
            std::collections::BTreeSet::from([mine.clone()])
        );

        // Nor on a read that the HR role alone opens: the plain membership is not a duty in that organization.
        for (side, expected) in [(&inside, 200), (&outside, 403)] {
            for path in [
                format!("/api/audits/{}", side.worker),
                format!("/api/candidates/{}/subject-access", side.candidate),
            ] {
                let answer = request
                    .get(&path)
                    .add_header("authorization", bearer(sign_as(&kid, &both.to_string(), &[])))
                    .await;
                assert_eq!(answer.status_code(), expected, "HR of one, member of the other, {path}: {}", answer.text());
            }
        }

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

/// What the workforce-intelligence views count, and what a sitting list and the payroll runs show, stop at the caller's
/// organizations (WPM-R302): a member sees the figures of their own, may name one of them, and is answered `404` for another;
/// a service token names either.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement_org_scope -- --ignored`"]
#[allow(clippy::too_many_lines)] // one pair of organizations read by every view
async fn a_view_counts_the_organizations_the_caller_sees() {
    let (_keys, kid) = init_scope_env();
    let reader = uuid::Uuid::new_v4();
    let token = bearer(sign_as(&kid, &reader.to_string(), &[]));
    let svc = bearer(sign_as(&kid, "svc-views", &[("svc", &["true"])]));
    let health = bearer(sign_as(
        &kid,
        &uuid::Uuid::new_v4().to_string(),
        &[("occupational_health", &["true"])],
    ));
    request::<App, _, _>(|request, ctx| async move {
        let (mine, theirs) = (
            format!("organization:{}", uuid::Uuid::new_v4()),
            format!("organization:{}", uuid::Uuid::new_v4()),
        );
        member(&ctx, &reader.to_string(), &mine, "hr_admin").await;
        let (shared, pipeline) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
        let pool = workforce_planning_management::db::pool(&ctx);
        let run = |query: String| async move {
            sqlx::raw_sql(sqlx::AssertSqlSafe(query.clone()))
                .execute(pool)
                .await
                .unwrap_or_else(|e| panic!("{query}: {e}"));
        };
        for query in [
            format!("INSERT INTO skills (pid, name, category) VALUES ('{shared}', '{shared}', 'technical')"),
            format!("INSERT INTO assessment_instruments (pid, name, category) VALUES ('{shared}', '{shared}', 'cognitive')"),
            format!("INSERT INTO talent_pipelines (pid, name, purpose) VALUES ('{pipeline}', '{shared}', 'leadership')"),
        ] {
            run(query).await;
        }
        let inside = side(&ctx, &mine, &shared.to_string(), pipeline).await;
        let outside = side(&ctx, &theirs, &shared.to_string(), pipeline).await;
        // The other organization is larger: two people report to its one, it has filled a vacancy, and it has a plan and a sitting.
        let other = outside.worker;
        for n in 0..2 {
            run(format!(
                "INSERT INTO workers (pid, person_ref, organization_ref, worker_number, display_name, status, employment_type, department, job_title, fte_percent, hired_on, manager_pid) VALUES (gen_random_uuid(), 'person:' || gen_random_uuid(), '{theirs}', '{}-{n}', 'Report', 'active', 'permanent', 'finance', 'Clerk', 100, CURRENT_DATE - 10, '{other}')",
                other.simple()
            ))
            .await;
        }
        for query in [
            format!("INSERT INTO requisitions (pid, organization_ref, job_title, department, status, basis, opened_on, filled_on, headcount) VALUES (gen_random_uuid(), '{theirs}', 'Clerk', 'finance', 'filled', 'permanent', CURRENT_DATE - 40, CURRENT_DATE - 10, 1)"),
            format!("INSERT INTO development_plans (pid, worker_pid, kind, status) VALUES (gen_random_uuid(), '{other}', 'growth', 'active')"),
            format!("INSERT INTO assessments (pid, instrument_pid, subject_kind, subject_pid, status) VALUES (gen_random_uuid(), '{shared}', 'worker', '{other}', 'completed')"),
        ] {
            run(query).await;
        }

        let ask = |path: String, token: String| {
            let request = &request;
            async move { request.get(&path).add_header("authorization", token).await }
        };
        let body = |path: String, token: String| {
            let answer = ask(path.clone(), token);
            async move {
                let answer = answer.await;
                assert_eq!(answer.status_code(), 200, "{path}: {}", answer.text());
                answer.json::<Value>()
            }
        };
        let view = |name: &str| format!("/api/workforce-intelligence/{name}");
        let incumbents = |gaps: &Value| -> Vec<String> {
            gaps.as_array().unwrap().iter().map(|g| g["incumbent_pid"].as_str().unwrap().to_string()).collect()
        };

        // The member sees their own organization's figures, asked for by name or not.
        for path in [view("metrics"), view(&format!("metrics?organization={mine}"))] {
            let metrics = body(path, token.clone()).await;
            assert_eq!(metrics["headcount"]["closing"], 1, "{metrics}");
            assert_eq!(metrics["starters"], 0, "{metrics}");
            assert!(metrics["span_of_control"].is_null(), "{metrics}");
            assert!(metrics["time_to_fill"].is_null(), "{metrics}");
        }
        let overview = body(view("overview"), token.clone()).await;
        assert_eq!(overview["headcount"], 1, "{overview}");
        assert_eq!(overview["fte_percent_total"], 100, "{overview}");
        assert_eq!(overview["by_department"], json!({ "engineering": 1 }), "{overview}");
        assert_eq!(overview["spans_of_control"], json!([]), "{overview}");
        let capability = body(view("capability"), token.clone()).await;
        assert_eq!(capability["headcount"], 1, "{capability}");
        assert_eq!(capability["people_with_a_declared_gap"], 1, "{capability}");
        assert_eq!(capability["development_plans_by_kind"], json!({}), "{capability}");
        assert!(
            capability["assessment_coverage"].as_array().unwrap().iter().all(|c| c["workers_assessed"] == 0),
            "{capability}"
        );
        let analysis = body(view("capability-analysis"), token.clone()).await;
        assert_eq!(analysis["headcount"], 1, "{analysis}");
        let succession = body(view("succession"), token.clone()).await;
        assert_eq!(succession["plans"], 1, "{succession}");
        assert!(!succession.to_string().contains(&other.to_string()), "{succession}");
        let pipelines = body(view("pipelines"), token.clone()).await;
        assert_eq!(pipelines["live_across_pipelines"], 2, "{pipelines}");
        for path in ["/api/succession-plans/gaps".to_string(), format!("/api/succession-plans/gaps?organization={mine}")] {
            let answer = body(path, token.clone()).await;
            assert_eq!(incumbents(&answer["gaps"]), vec![inside.worker.to_string()], "{answer}");
        }

        // Another organization is not found, for a member and for occupational health.
        for path in [
            view(&format!("metrics?organization={theirs}")),
            view(&format!("insights?organization={theirs}")),
        ] {
            assert_eq!(ask(path.clone(), token.clone()).await.status_code(), 404, "{path}");
            assert_eq!(ask(path.clone(), health.clone()).await.status_code(), 404, "{path}");
        }
        let gaps = format!("/api/succession-plans/gaps?organization={theirs}");
        assert_eq!(ask(gaps, token.clone()).await.status_code(), 404);

        // A service token names either organization and is given that one alone.
        let metrics = body(view(&format!("metrics?organization={theirs}")), svc.clone()).await;
        assert_eq!(metrics["headcount"]["closing"], 3, "{metrics}");
        assert_eq!(metrics["starters"], 2, "{metrics}");
        assert_eq!(metrics["span_of_control"]["max"], 2, "{metrics}");
        assert_eq!(metrics["time_to_fill"]["requisitions"], 1, "{metrics}");
        let answer = body(format!("/api/succession-plans/gaps?organization={theirs}"), svc.clone()).await;
        assert_eq!(incumbents(&answer["gaps"]), vec![other.to_string()], "{answer}");
    })
    .await;
}

/// The sittings of an application are read within its vacancy's organization, and payroll runs across organizations by the
/// four personas only: occupational health sees those of its memberships (WPM-R302).
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement_org_scope -- --ignored`"]
async fn an_applications_sittings_and_a_payroll_run_stay_in_their_organization() {
    let (_keys, kid) = init_scope_env();
    let reader = uuid::Uuid::new_v4();
    let token = bearer(sign_as(&kid, &reader.to_string(), &[]));
    let svc = bearer(sign_as(&kid, "svc-sittings", &[("svc", &["true"])]));
    // Occupational health who is also HR of one organization.
    let health_p = uuid::Uuid::new_v4();
    let health = bearer(sign_as(
        &kid,
        &health_p.to_string(),
        &[("occupational_health", &["true"])],
    ));
    request::<App, _, _>(|request, ctx| async move {
        let (mine, theirs) = (
            format!("organization:{}", uuid::Uuid::new_v4()),
            format!("organization:{}", uuid::Uuid::new_v4()),
        );
        member(&ctx, &reader.to_string(), &mine, "hr_admin").await;
        member(&ctx, &health_p.to_string(), &mine, "hr_admin").await;
        let (shared, pipeline) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
        let pool = workforce_planning_management::db::pool(&ctx);
        for query in [
            format!("INSERT INTO skills (pid, name, category) VALUES ('{shared}', '{shared}', 'technical')"),
            format!("INSERT INTO assessment_instruments (pid, name, category) VALUES ('{shared}', '{shared}', 'cognitive')"),
            format!("INSERT INTO talent_pipelines (pid, name, purpose) VALUES ('{pipeline}', '{shared}', 'leadership')"),
        ] {
            sqlx::raw_sql(sqlx::AssertSqlSafe(query)).execute(pool).await.unwrap();
        }
        let inside = side(&ctx, &mine, &shared.to_string(), pipeline).await;
        let outside = side(&ctx, &theirs, &shared.to_string(), pipeline).await;
        let ask = |path: String, token: String| {
            let request = &request;
            async move { request.get(&path).add_header("authorization", token).await }
        };
        let body = |path: String, token: String| {
            let answer = ask(path.clone(), token);
            async move {
                let answer = answer.await;
                assert_eq!(answer.status_code(), 200, "{path}: {}", answer.text());
                answer.json::<Value>()
            }
        };

        // The sittings of an application are read within its vacancy's organization.
        let application = |candidate: uuid::Uuid| async move {
            sqlx::query_scalar::<_, uuid::Uuid>("SELECT pid FROM applications WHERE candidate_pid = $1")
                .bind(candidate)
                .fetch_one(pool)
                .await
                .unwrap()
        };
        let own = format!("/api/applications/{}/assessments", application(inside.candidate).await);
        let others = format!("/api/applications/{}/assessments", application(outside.candidate).await);
        body(own, token.clone()).await;
        assert_eq!(ask(others.clone(), token.clone()).await.status_code(), 404);
        body(others, svc.clone()).await;

        // Payroll runs: occupational health is not one of the personas who act across organizations.
        let created = request
            .post("/api/payroll-runs")
            .add_header("authorization", svc.clone())
            .json(&json!({ "organization_ref": theirs, "period_start": "2026-07-01", "period_end": "2026-07-31" }))
            .await;
        assert_eq!(created.status_code(), 200, "{}", created.text());
        let run_pid = created.json::<Value>()["pid"].as_str().expect("a run").to_string();
        let listed = body("/api/payroll-runs".to_string(), health.clone()).await;
        assert!(!listed.to_string().contains(&theirs), "{listed}");
        assert_eq!(ask(format!("/api/payroll-runs/{run_pid}"), health.clone()).await.status_code(), 404);
        body(format!("/api/payroll-runs/{run_pid}"), svc.clone()).await;
    })
    .await;
}

/// The mentorship overview is for HR and stops at the caller's organizations (WPM-R302), and the assessment analytics count
/// the sittings of those organizations only, with a scale's bands shown from five people on it (WPM-D293).
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement_org_scope -- --ignored`"]
#[allow(clippy::too_many_lines)] // one pair of organizations read by both views
async fn the_mentorship_overview_and_the_band_distribution_stay_in_the_callers_organizations() {
    let (_keys, kid) = init_scope_env();
    let (hr, plain) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
    let as_hr = bearer(sign_as(&kid, &hr.to_string(), &[]));
    let as_plain = bearer(sign_as(&kid, &plain.to_string(), &[]));
    let as_stranger = bearer(sign_as(&kid, &uuid::Uuid::new_v4().to_string(), &[]));
    let svc = bearer(sign_as(&kid, "svc-overview", &[("svc", &["true"])]));
    request::<App, _, _>(|request, ctx| async move {
        let (mine, theirs) = (
            format!("organization:{}", uuid::Uuid::new_v4()),
            format!("organization:{}", uuid::Uuid::new_v4()),
        );
        member(&ctx, &hr.to_string(), &mine, "hr_admin").await;
        member(&ctx, &plain.to_string(), &mine, "member").await;
        let pool = workforce_planning_management::db::pool(&ctx);
        let run = |query: String| async move {
            sqlx::raw_sql(sqlx::AssertSqlSafe(query.clone()))
                .execute(pool)
                .await
                .unwrap_or_else(|e| panic!("{query}: {e}"));
        };
        let person = |org: String, name: String| async move {
            let pid = uuid::Uuid::new_v4();
            run(format!(
                "INSERT INTO workers (pid, person_ref, organization_ref, worker_number, display_name, status, employment_type, department, job_title, fte_percent, hired_on) VALUES ('{pid}', 'person:{pid}', '{org}', '{pid}', '{name}', 'active', 'permanent', 'engineering', 'Engineer', 100, '2020-01-01')"
            ))
            .await;
            pid
        };
        for (org, tag) in [(&mine, "Near"), (&theirs, "Far")] {
            let mentor = person(org.clone(), format!("{tag} Mentor {org}")).await;
            let mentee = person(org.clone(), format!("{tag} Mentee {org}")).await;
            person(org.clone(), format!("{tag} Unpaired {org}")).await;
            run(format!(
                "INSERT INTO mentorships (pid, mentor_pid, mentee_pid, focus, status) VALUES (gen_random_uuid(), '{mentor}', '{mentee}', 'growth', 'active')"
            ))
            .await;
        }
        let ask = |path: &'static str, token: String| {
            let request = &request;
            async move { request.get(path).add_header("authorization", token).await }
        };

        let overview = "/api/learning/mentorship-overview?unmatched_limit=1000";
        for refused in [&as_plain, &as_stranger] {
            assert_eq!(ask(overview, refused.clone()).await.status_code(), 403);
        }
        let seen: Value = ask(overview, as_hr.clone()).await.json();
        assert_eq!(seen["active_pairings"], 1, "{seen}");
        assert_eq!(seen["unmatched_total"], 1, "{seen}");
        assert!(seen.to_string().contains("Near Mentor"), "{seen}");
        assert!(!seen.to_string().contains("Far "), "{seen}");
        let all: Value = ask(overview, svc.clone()).await.json();
        assert!(all.to_string().contains(&format!("Near Mentor {mine}")), "{all}");
        assert!(all.to_string().contains(&format!("Far Mentor {theirs}")), "{all}");

        // Four people of mine and five of theirs have a band on one scale.
        let instrument = uuid::Uuid::new_v4();
        let scale = format!("scale_{}", instrument.simple());
        run(format!(
            "INSERT INTO assessment_instruments (pid, name, category) VALUES ('{instrument}', '{instrument}', 'cognitive')"
        ))
        .await;
        let sit = |subject: uuid::Uuid, kind: &'static str, application: String, band: &'static str| {
            let scale = scale.clone();
            async move {
                let sitting = uuid::Uuid::new_v4();
                run(format!(
                    "INSERT INTO assessments (pid, instrument_pid, subject_kind, subject_pid, application_pid, status) VALUES ('{sitting}', '{instrument}', '{kind}', '{subject}', {application}, 'completed');
                     INSERT INTO assessment_results (pid, assessment_pid, scale, band) VALUES (gen_random_uuid(), '{sitting}', '{scale}', '{band}')"
                ))
                .await;
            }
        };
        for n in 0..4 {
            let pid = person(mine.clone(), format!("Near Sitter {n}")).await;
            sit(pid, "worker", "NULL".to_string(), "high").await;
        }
        for n in 0..5 {
            let pid = person(theirs.clone(), format!("Far Sitter {n}")).await;
            sit(pid, "worker", "NULL".to_string(), "low").await;
        }
        let analytics = "/api/assessments/analytics";
        for token in [&as_hr, &as_plain] {
            let seen: Value = ask(analytics, token.clone()).await.json();
            assert!(seen["band_distribution"].get(&scale).is_none(), "four people: {seen}");
            assert!(
                seen["withheld_scales"].as_array().unwrap().iter().any(|s| s == scale.as_str()),
                "{seen}"
            );
            assert_eq!(seen["categories"][0]["total"], 4, "their sittings are not counted: {seen}");
        }
        let none: Value = ask(analytics, as_stranger.clone()).await.json();
        assert_eq!(none["categories"], json!([]), "{none}");
        assert_eq!(none["withheld_scales"], json!([]), "{none}");

        // The fifth is an applicant to a vacancy of mine.
        let (requisition, application, candidate) =
            (uuid::Uuid::new_v4(), uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
        run(format!(
            "INSERT INTO requisitions (pid, organization_ref, job_title, department, status, basis, opened_on, headcount) VALUES ('{requisition}', '{mine}', 'Engineer', 'engineering', 'open', 'permanent', '2026-01-01', 1);
             INSERT INTO candidates (pid, display_name, email, source) VALUES ('{candidate}', 'Applicant', '{candidate}@example.com', 'referral');
             INSERT INTO applications (pid, requisition_pid, candidate_pid, stage) VALUES ('{application}', '{requisition}', '{candidate}', 'screened')"
        ))
        .await;
        sit(candidate, "candidate", format!("'{application}'"), "high").await;
        let seen: Value = ask(analytics, as_hr.clone()).await.json();
        assert_eq!(seen["band_distribution"][&scale], json!({ "high": 5 }), "{seen}");
        assert_eq!(seen["small_group_floor"], 5, "{seen}");
        let all: Value = ask(analytics, svc.clone()).await.json();
        assert_eq!(all["band_distribution"][&scale], json!({ "high": 5, "low": 5 }), "{all}");
    })
    .await;
}
