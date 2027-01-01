//! An erasure leaves nothing that is about the person only (WPM-D22): ratings, feedback, plans, skills, enrolments, placements
//! and assessments go, the employee number goes with the name, and a membership recorded by person alone goes too. The same
//! holds after a restore, and for people erased by an earlier release.

use serde_json::json;
use serial_test::serial;
use uuid::Uuid;
use workforce_planning_management::controllers::privacy::replay_erasures;
use workforce_planning_management::db;

use super::{activate, an_org, seed_worker};

const COMPLETE_SQL: &str =
    include_str!("../../migrations/20261223000149_erased_people_complete.sql");

/// Everything here is about `w` only, and says "private words" wherever a table holds text.
fn footprint(w: &str) -> String {
    let (review, plan, assessment) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let id = Uuid::new_v4;
    format!(
        "INSERT INTO reviews (pid, cycle_pid, worker_pid, reviewer_ref, status, rating, content)
              VALUES ('{review}', '{}', '{w}', 'worker:{}', 'draft', 2, 'private words');
         INSERT INTO goals (pid, review_pid, title, weight_percent, status)
              VALUES ('{}', '{review}', 'private words', 50, 'open');
         INSERT INTO feedback_entries (pid, review_pid, author_ref, content)
              VALUES ('{}', '{review}', 'worker:{}', 'private words');
         INSERT INTO development_plans (pid, worker_pid, kind, rationale) VALUES ('{plan}', '{w}', 'growth', 'private words');
         INSERT INTO worker_skills (pid, worker_pid, skill_pid, proficiency) VALUES ('{}', '{w}', '{}', 3);
         INSERT INTO training_enrollments (pid, worker_pid, course_ref, status) VALUES ('{}', '{w}', 'course:{}', 'enrolled');
         INSERT INTO pipeline_members (pid, pipeline_pid, subject_kind, subject_pid) VALUES ('{}', '{}', 'worker', '{w}');
         INSERT INTO assessments (pid, instrument_pid, subject_kind, subject_pid, notes)
              VALUES ('{assessment}', '{}', 'worker', '{w}', 'private words');
         INSERT INTO assessment_results (pid, assessment_pid, scale, narrative) VALUES ('{}', '{assessment}', 'x', 'private words');",
        id(), id(), id(), id(), id(), id(), id(), id(), id(), id(), id(), id(), id(),
    )
}

/// How many rows of the footprint are left, wherever they are.
async fn left(ctx: &axa::AppContext, w: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT (SELECT count(*) FROM reviews WHERE worker_pid = '{w}')
              + (SELECT count(*) FROM goals WHERE title = 'private words')
              + (SELECT count(*) FROM feedback_entries WHERE content = 'private words')
              + (SELECT count(*) FROM development_plans WHERE worker_pid = '{w}')
              + (SELECT count(*) FROM worker_skills WHERE worker_pid = '{w}')
              + (SELECT count(*) FROM training_enrollments WHERE worker_pid = '{w}')
              + (SELECT count(*) FROM pipeline_members WHERE subject_pid = '{w}')
              + (SELECT count(*) FROM assessments WHERE subject_pid = '{w}')
              + (SELECT count(*) FROM assessment_results WHERE narrative = 'private words')"
    )))
    .fetch_one(db::pool(ctx))
    .await
    .unwrap()
}

async fn run(ctx: &axa::AppContext, sql: &str) {
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(db::pool(ctx))
        .await
        .unwrap();
}

async fn text(ctx: &axa::AppContext, sql: String) -> Option<String> {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_optional(db::pool(ctx))
        .await
        .unwrap()
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn an_erasure_leaves_nothing_about_the_person_now_after_a_restore_or_from_before() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let w = seed_worker!(&request, &org, "EC-1", None).await;
        let colleague = seed_worker!(&request, &org, "EC-2", None).await;
        activate!(&request, &w).await;
        run(&ctx, &footprint(&w)).await;
        assert_eq!(left(&ctx, &w).await, 9, "one row in each table");
        let person = text(&ctx, format!("SELECT person_ref FROM workers WHERE pid = '{w}'")).await.unwrap();

        // Feedback they gave a colleague, and memberships recorded without a worker: here, and in another organization.
        let (theirs, given) = (Uuid::new_v4(), Uuid::new_v4());
        let elsewhere = an_org();
        run(&ctx, &format!(
            "INSERT INTO reviews (pid, cycle_pid, worker_pid, reviewer_ref, status, content)
                  VALUES ('{theirs}', '{}', '{colleague}', 'worker:{w}', 'shared', 'about the colleague');
             INSERT INTO feedback_entries (pid, review_pid, author_ref, content) VALUES ('{given}', '{theirs}', 'worker:{w}', 'their words');
             INSERT INTO organization_memberships (pid, person_ref, organization_ref, role, starts_on)
                  VALUES ('{}', '{person}', '{org}', 'hr_admin', '2026-01-05'), ('{}', '{person}', '{elsewhere}', 'member', '2026-01-05');",
            Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()
        )).await;

        for to in ["offboarding", "terminated"] {
            request.post(&format!("/api/workers/{w}/status")).json(&json!({ "to": to })).await.assert_status_ok();
        }
        request.post(&format!("/api/workers/{w}/erase")).await.assert_status_ok();

        assert_eq!(left(&ctx, &w).await, 0, "nothing about them is left");
        assert_eq!(text(&ctx, format!("SELECT worker_number FROM workers WHERE pid = '{w}'")).await.as_deref(), Some("[erased]"));
        assert_eq!(
            text(&ctx, format!("SELECT content || ' ' || author_ref FROM feedback_entries WHERE pid = '{given}'")).await.as_deref(),
            Some("[erased] worker:00000000-0000-0000-0000-000000000000"),
            "what they wrote stays in the colleague's record without the words or the author"
        );
        assert_eq!(text(&ctx, format!("SELECT content FROM reviews WHERE pid = '{theirs}'")).await.as_deref(), Some("about the colleague"));
        assert_eq!(
            text(&ctx, format!("SELECT string_agg(organization_ref, ',') FROM organization_memberships WHERE person_ref = '{person}'")).await,
            Some(elsewhere),
            "the membership here is gone; another organization's is not this erasure's to remove"
        );

        // A restore brings the rows and the number back; the replay removes them again.
        run(&ctx, &footprint(&w)).await;
        run(&ctx, &format!("UPDATE workers SET worker_number = 'EC-1', person_ref = '{person}', deleted_at = NULL WHERE pid = '{w}'")).await;
        run(&ctx, &format!("INSERT INTO organization_memberships (pid, person_ref, organization_ref, role, starts_on) VALUES ('{}', '{person}', '{org}', 'member', '2026-01-05')", Uuid::new_v4())).await;
        assert_eq!(replay_erasures(db::pool(&ctx), None).await.unwrap().reapplied, 1);
        assert_eq!(left(&ctx, &w).await, 0, "gone again after the replay");
        assert_eq!(text(&ctx, format!("SELECT worker_number FROM workers WHERE pid = '{w}'")).await.as_deref(), Some("[erased]"));
        assert_eq!(text(&ctx, format!("SELECT role FROM organization_memberships WHERE person_ref = '{person}' AND organization_ref = '{org}'")).await, None);

        // Someone an earlier release erased: the migration does the rest for them, and touches no one else.
        run(&ctx, &footprint(&w)).await;
        run(&ctx, &format!("UPDATE workers SET worker_number = 'EC-1' WHERE pid = '{w}'")).await;
        run(&ctx, COMPLETE_SQL).await;
        assert_eq!(left(&ctx, &w).await, 0, "gone after the migration");
        assert_eq!(text(&ctx, format!("SELECT worker_number FROM workers WHERE pid = '{w}'")).await.as_deref(), Some("[erased]"));
        assert_eq!(text(&ctx, format!("SELECT worker_number FROM workers WHERE pid = '{colleague}'")).await.as_deref(), Some("EC-2"));
        assert_eq!(text(&ctx, format!("SELECT content FROM reviews WHERE pid = '{theirs}'")).await.as_deref(), Some("about the colleague"));
    })
    .await;
}

/// A person rehired into the same organization keeps the membership when the earlier record is erased.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn erasing_an_earlier_record_keeps_a_rehired_persons_membership() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let old = seed_worker!(&request, &org, "EC-3", None).await;
        let new = seed_worker!(&request, &org, "EC-4", None).await;
        activate!(&request, &old).await;
        for to in ["offboarding", "terminated"] {
            request.post(&format!("/api/workers/{old}/status")).json(&json!({ "to": to })).await.assert_status_ok();
        }
        run(&ctx, &format!(
            "UPDATE workers SET person_ref = (SELECT person_ref FROM workers WHERE pid = '{old}') WHERE pid = '{new}';
             INSERT INTO organization_memberships (pid, person_ref, organization_ref, role, starts_on)
                  SELECT gen_random_uuid(), person_ref, organization_ref, 'member', '2026-01-05' FROM workers WHERE pid = '{new}'"
        )).await;
        request.post(&format!("/api/workers/{old}/erase")).await.assert_status_ok();
        let kept: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM organization_memberships WHERE person_ref = (SELECT person_ref FROM workers WHERE pid = '{new}')"
        )))
        .fetch_one(db::pool(&ctx))
        .await
        .unwrap();
        assert_eq!(kept, 1);
    })
    .await;
}

/// A record deleted before it was erased can still be erased on request, and the sweep erases what is left about the person
/// before it removes a deleted worker past the horizon (WPM-D294).
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_deleted_worker_can_still_be_erased_and_the_sweep_erases_before_it_removes() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let asked = seed_worker!(&request, &org, "DEL-1", None).await;
        activate!(&request, &asked).await;
        run(&ctx, &footprint(&asked)).await;
        request
            .delete(&format!("/api/workers/{asked}"))
            .await
            .assert_status_ok();
        request
            .get(&format!("/api/workers/{asked}/subject-access"))
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/workers/{asked}/erase"))
            .await
            .assert_status_ok();
        assert_eq!(
            left(&ctx, &asked).await,
            0,
            "erased on request after the delete"
        );
        assert_eq!(
            text(
                &ctx,
                format!("SELECT display_name FROM workers WHERE pid = '{asked}'")
            )
            .await
            .as_deref(),
            Some("[erased]")
        );

        // Made after the first is gone: the counts below are over the whole tables.
        let swept = seed_worker!(&request, &org, "DEL-2", None).await;
        activate!(&request, &swept).await;
        run(&ctx, &footprint(&swept)).await;
        request
            .delete(&format!("/api/workers/{swept}"))
            .await
            .assert_status_ok();
        run(
            &ctx,
            &format!(
                "UPDATE workers SET deleted_at = now() - interval '9000 days' WHERE pid = '{swept}'"
            ),
        )
        .await;
        request
            .post("/api/retention/sweep")
            .await
            .assert_status_ok();
        assert_eq!(
            text(
                &ctx,
                format!("SELECT display_name FROM workers WHERE pid = '{swept}'")
            )
            .await,
            None,
            "the row is gone"
        );
        assert_eq!(
            left(&ctx, &swept).await,
            0,
            "and nothing about them stays behind"
        );
        assert_eq!(
            text(
                &ctx,
                format!("SELECT worker_pid::text FROM erasure_ledger WHERE worker_pid = '{swept}'")
            )
            .await,
            Some(swept),
            "a restore erases them again"
        );
    })
    .await;
}

const LINKS_SQL: &str = include_str!("../../migrations/20261231000169_erasure_links.sql");

/// How many notifications hold this name in their text, and how many of those do not say whose name it is.
async fn named(ctx: &axa::AppContext, name: &str, pid: &str) -> (i64, i64) {
    let row: (i64, i64) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT count(*), count(*) FILTER (WHERE COALESCE(data->>'worker_pid', '') <> '{pid}'
                                             AND COALESCE(data->>'also_worker_pid', '') <> '{pid}')
           FROM notifications WHERE body LIKE '%{name}%'"
    )))
    .fetch_one(db::pool(ctx))
    .await
    .unwrap();
    row
}

/// A notification that names another person goes when that person is erased (WPM-D295), whoever it was sent to.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
#[allow(clippy::too_many_lines)] // one team, every message that names one of them
async fn an_erasure_takes_the_persons_name_out_of_other_peoples_notifications() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let tag = Uuid::new_v4().simple().to_string();
        let mut pids = Vec::new();
        for n in ["L", "S", "R", "M"] {
            let pid = seed_worker!(&request, &org, format!("NT-{tag}-{n}"), None).await;
            activate!(&request, &pid).await;
            pids.push(pid);
        }
        let (l, s, r, m) = (pids[0].clone(), pids[1].clone(), pids[2].clone(), pids[3].clone());
        let name = |n: &str| format!("Test Worker NT-{tag}-{n}");
        request.put(&format!("/api/workers/{r}")).json(&json!({ "manager_pid": l })).await.assert_status_ok();

        // A 360 view about L: the raters are asked, by name.
        let appraisal: serde_json::Value = request
            .post(&format!("/api/workers/{l}/appraisals"))
            .json(&json!({ "competencies": ["delivery"] }))
            .await
            .json();
        let appraisal = appraisal["pid"].as_str().unwrap().to_string();
        for (rater, group) in [(&m, "manager"), (&s, "peer"), (&r, "peer")] {
            request
                .post(&format!("/api/appraisals/{appraisal}/nominations"))
                .json(&json!({ "rater_pid": rater, "group": group }))
                .await
                .assert_status_ok();
        }
        request.post(&format!("/api/appraisals/{appraisal}/status")).json(&json!({ "to": "collecting" })).await.assert_status_ok();

        // L asks S to take a turn (S is told L's name) and S declines (L is told S's name).
        let today = workforce_planning_management::dates::today();
        let day = |n: i64| (today + workforce_planning_management::dates::days(n)).to_string();
        let rota: serde_json::Value = request
            .post("/api/rotas")
            .json(&json!({ "organization_ref": org, "name": format!("Turn {tag}"), "period_days": 7,
                           "starts_on": today.to_string(), "members": [l, s, r] }))
            .await
            .json();
        let asked: serde_json::Value = request
            .post(&format!("/api/rotas/{}/swap-requests", rota["pid"].as_str().unwrap()))
            .json(&json!({ "requester_pid": l, "taker_pid": s, "starts_on": day(0), "ends_on": day(6) }))
            .await
            .json();
        request
            .post(&format!("/api/rota-swap-requests/{}/decline", asked["pid"].as_str().unwrap()))
            .await
            .assert_status_ok();

        // L leaves and hands their report R to S, who is told both names.
        let movement: serde_json::Value = request
            .post(&format!("/api/workers/{l}/movements"))
            .json(&json!({ "kind": "leaver", "effective_on": day(14), "reason": "resignation" }))
            .await
            .json();
        request
            .post(&format!("/api/movements/{}/handover", movement["pid"].as_str().unwrap()))
            .json(&json!({ "kind": "direct_report", "subject_pid": r, "to_worker_pid": s }))
            .await
            .assert_status_ok();

        for (who, pid) in [(name("S"), &s), (name("R"), &r)] {
            let (all, unlinked) = named(&ctx, &who, pid).await;
            assert!(all >= 1, "{who} is named somewhere");
            // The handover names two people: the leaver under one key and the report under the other.
            assert_eq!(unlinked, 0, "{who}");
        }
        let (all, unlinked) = named(&ctx, &name("L"), &l).await;
        assert!(all >= 5, "three raters, the swap and the handover: {all}");
        assert_eq!(unlinked, 0);

        for (pid, who) in [(&r, name("R")), (&s, name("S")), (&l, name("L"))] {
            run(&ctx, &format!("UPDATE workers SET status = 'terminated' WHERE pid = '{pid}'")).await;
            request.post(&format!("/api/workers/{pid}/erase")).await.assert_status_ok();
            assert_eq!(named(&ctx, &who, pid).await.0, 0, "{who} is still named after erasure");
        }

        // Messages written before the pid was recorded are linked by the migration, and go for people already erased.
        let gone = seed_worker!(&request, &org, format!("NT-{tag}-G"), None).await;
        let here = seed_worker!(&request, &org, format!("NT-{tag}-H"), None).await;
        let (old_gone, old_here, movement_gone, movement_here) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        run(&ctx, &format!(
            "INSERT INTO appraisals (pid, worker_pid, competencies, status) VALUES ('{old_gone}', '{gone}', '[]', 'collecting'), ('{old_here}', '{here}', '[]', 'collecting');
             INSERT INTO movements (pid, worker_pid, kind, effective_on, status) VALUES ('{movement_gone}', '{gone}', 'leaver', '2026-01-05', 'open'), ('{movement_here}', '{here}', 'leaver', '2026-01-05', 'open');
             INSERT INTO notifications (pid, worker_pid, kind, body, data) VALUES
               (gen_random_uuid(), '{m}', 'handover_received', 'old {tag} has handed over to you: Third Person.', jsonb_build_object('movement_pid', '{movement_here}', 'kind', 'backup'));
             INSERT INTO erasure_ledger (worker_pid) VALUES ('{gone}');
             INSERT INTO notifications (pid, worker_pid, kind, body, data) VALUES
               (gen_random_uuid(), '{m}', 'appraisal_request', 'old {tag} gone', jsonb_build_object('appraisal_pid', '{old_gone}')),
               (gen_random_uuid(), '{m}', 'appraisal_request', 'old {tag} here', jsonb_build_object('appraisal_pid', '{old_here}')),
               (gen_random_uuid(), '{m}', 'handover_received', 'old {tag} handover', jsonb_build_object('movement_pid', '{movement_gone}')),
               (gen_random_uuid(), '{m}', 'swap_requested', 'old {tag} swap', jsonb_build_object('swap_request_pid', gen_random_uuid()::text))"
        )).await;
        run(&ctx, LINKS_SQL).await;
        assert_eq!(
            text(&ctx, format!("SELECT string_agg(body || '|' || (data->>'worker_pid'), ',' ORDER BY body) FROM notifications WHERE body LIKE 'old {tag}%'")).await,
            Some(format!("old {tag} has handed over to you: see the handover record.|{here},old {tag} here|{here}"))
        );
    })
    .await;
}

/// An erased worker's own application goes with them: the name, e-mail and person reference, and the notes (WPM-D296).
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn erasing_a_worker_erases_their_applicant_record() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let person_ref = crate::requests::a_person();
        let requisition: serde_json::Value = request
            .post("/api/requisitions")
            .json(&json!({ "organization_ref": org, "department": "engineering", "job_title": "Engineer", "headcount": 1,
                           "salary_min_minor": 3_000_000, "salary_max_minor": 4_000_000, "salary_currency": "GBP" }))
            .await
            .json();
        let requisition = requisition["pid"].as_str().unwrap().to_string();
        for to in ["open", "interviewing"] {
            request.post(&format!("/api/requisitions/{requisition}/status")).json(&json!({ "to": to })).await.assert_status_ok();
        }
        let email = format!("{}@example.com", Uuid::new_v4().simple());
        let candidate: serde_json::Value = request
            .post("/api/candidates")
            .json(&json!({ "display_name": "Hired Applicant", "email": email, "source": "referral" }))
            .await
            .json();
        let candidate = candidate["pid"].as_str().unwrap().to_string();
        let application: serde_json::Value = request
            .post(&format!("/api/requisitions/{requisition}/applications"))
            .json(&json!({ "candidate_pid": candidate, "notes": "private words" }))
            .await
            .json();
        let application = application["pid"].as_str().unwrap().to_string();
        run(&ctx, &format!(
            "INSERT INTO interviews (pid, application_pid, scheduled_at, interviewer_ref, outcome, notes)
                  VALUES (gen_random_uuid(), '{application}', now(), 'worker:{}', 'advance', 'private words')",
            Uuid::new_v4()
        )).await;
        let mut hired = serde_json::Value::Null;
        for to in ["screened", "interviewing", "offer", "hired"] {
            let answer = request
                .post(&format!("/api/applications/{application}/stage"))
                .json(&json!({ "to": to, "person_ref": person_ref, "worker_number": format!("HA-{}", Uuid::new_v4().simple()) }))
                .await;
            answer.assert_status_ok();
            hired = answer.json();
        }
        let worker = hired["worker_pid"].as_str().unwrap().to_string();
        let record = format!("SELECT display_name || '|' || email || '|' || COALESCE(person_ref, '-') FROM candidates WHERE pid = '{candidate}'");
        assert_eq!(text(&ctx, record.clone()).await, Some(format!("Hired Applicant|{email}|{person_ref}")), "the hire is linked");
        run(&ctx, &format!("UPDATE candidates SET person_ref = NULL WHERE pid = '{candidate}'")).await;
        run(&ctx, LINKS_SQL).await;
        assert_eq!(text(&ctx, record.clone()).await, Some(format!("Hired Applicant|{email}|{person_ref}")), "linked from the audit entry");

        // While the same person has another live record the applicant record is that one's too.
        let other = seed_worker!(&request, &an_org(), "HA-2", None).await;
        run(&ctx, &format!("UPDATE workers SET person_ref = '{person_ref}' WHERE pid = '{other}'; UPDATE workers SET status = 'terminated' WHERE pid = '{worker}'")).await;
        request.post(&format!("/api/workers/{worker}/erase")).await.assert_status_ok();
        assert_eq!(text(&ctx, record.clone()).await, Some(format!("Hired Applicant|{email}|{person_ref}")));

        run(&ctx, &format!("UPDATE workers SET status = 'terminated' WHERE pid = '{other}'")).await;
        // The erased record kept no person reference; the last one erased takes the applicant record.
        request.post(&format!("/api/workers/{other}/erase")).await.assert_status_ok();
        assert_eq!(text(&ctx, record).await.as_deref(), Some("[erased]|[erased]|-"));
        assert_eq!(
            text(&ctx, format!(
                "SELECT count(*)::text FROM applications a LEFT JOIN interviews i ON i.application_pid = a.pid
                  WHERE a.pid = '{application}' AND (a.notes IS NOT NULL OR i.notes IS NOT NULL)"
            )).await.as_deref(),
            Some("0")
        );
    })
    .await;
}

/// The links migration on seeded rows: what it links, what it edits, what it deletes, and what it leaves exactly as it was.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
#[allow(clippy::too_many_lines)] // one set of seeded rows, read back whole
async fn the_links_migration_changes_only_what_it_names() {
    crate::requests::request_open(|_request, ctx| async move {
        let new = Uuid::new_v4;
        let (requester, taker, live, gone, other) = (new(), new(), new(), new(), new());
        let (swap, movement, appraisal, vacancy) = (new(), new(), new(), new());
        let org = an_org();
        for (pid, person, deleted) in [
            (requester, new(), "NULL"),
            (taker, new(), "NULL"),
            (live, new(), "NULL"),
            (gone, new(), "now()"),
            (other, new(), "NULL"),
        ] {
            run(&ctx, &format!(
                "INSERT INTO workers (pid, person_ref, organization_ref, worker_number, display_name, status, employment_type, department, job_title, fte_percent, hired_on, deleted_at)
                 VALUES ('{pid}', 'person:{person}', '{org}', '{pid}', 'W', 'active', 'permanent', 'eng', 'Engineer', 100, '2020-01-01', {deleted})"
            )).await;
        }
        run(&ctx, &format!(
            "INSERT INTO rota_swap_requests (pid, rota_pid, requester_pid, taker_pid, starts_on, ends_on) VALUES ('{swap}', gen_random_uuid(), '{requester}', '{taker}', '2026-01-05', '2026-01-11');
             INSERT INTO movements (pid, worker_pid, kind, effective_on, status) VALUES ('{movement}', '{requester}', 'leaver', '2026-01-05', 'open');
             INSERT INTO appraisals (pid, worker_pid, competencies, status) VALUES ('{appraisal}', '{live}', '[]', 'collecting');
             INSERT INTO erasure_ledger (worker_pid) VALUES ('{gone}')"
        )).await;
        // (what the row is, recipient, kind, body, data)
        let seed = [
            ("swap asked", taker, "swap_requested", "a", format!("{{\"swap_request_pid\":\"{swap}\"}}")),
            ("swap answered", requester, "swap_decided", "b", format!("{{\"swap_request_pid\":\"{swap}\"}}")),
            ("handover of work", other, "handover_received", "Ann has handed over to you: Rota.", format!("{{\"movement_pid\":\"{movement}\",\"kind\":\"rota_membership\"}}")),
            ("handover of a person", other, "handover_received", "Ann has handed over to you: Bob.", format!("{{\"movement_pid\":\"{movement}\",\"kind\":\"direct_report\"}}")),
            ("360 request", other, "appraisal_request", "c", format!("{{\"appraisal_pid\":\"{appraisal}\"}}")),
            ("already linked", other, "appraisal_request", "d", format!("{{\"appraisal_pid\":\"{}\",\"worker_pid\":\"{live}\"}}", new())),
            ("unlinkable", other, "swap_decided", "e", "{}".to_string()),
            ("about someone erased", other, "resignation_logged", "f", format!("{{\"worker_pid\":\"{gone}\"}}")),
            ("also about someone erased", other, "handover_received", "g", format!("{{\"worker_pid\":\"{live}\",\"also_worker_pid\":\"{gone}\"}}")),
            ("another kind, no subject", other, "rota_added", "Ann has handed over to you: Bob.", "{\"rota_pid\":\"x\"}".to_string()),
        ];
        for (what, to, kind, body, data) in &seed {
            run(&ctx, &format!(
                "INSERT INTO notifications (pid, worker_pid, kind, body, data) VALUES (gen_random_uuid(), '{to}', '{kind}', '{body}', '{data}'::jsonb || '{{\"seed\":\"{what}\"}}'::jsonb)"
            )).await;
        }
        // Applicant records: hired and still here, hired and erased, and never hired.
        let mut candidates = Vec::new();
        for hired in [Some(live), Some(gone), None] {
            let (candidate, application) = (new(), new());
            candidates.push(candidate);
            run(&ctx, &format!(
                "INSERT INTO candidates (pid, display_name, email, source) VALUES ('{candidate}', 'Applicant', '{candidate}@example.com', 'referral');
                 INSERT INTO applications (pid, requisition_pid, candidate_pid, stage, notes) VALUES ('{application}', '{vacancy}', '{candidate}', 'hired', 'kept words')"
            )).await;
            if let Some(worker) = hired {
                run(&ctx, &format!(
                    "INSERT INTO audit_logs (entity, entity_pid, action, snapshot) VALUES ('worker', '{worker}', 'worker_hired', jsonb_build_object('application_pid', '{application}'))"
                )).await;
            }
        }

        // Twice: a second run changes nothing more.
        for pass in [1, 2] {
            run(&ctx, LINKS_SQL).await;
            let left: Vec<(String, String, Option<String>, Option<String>)> = sqlx::query_as(
                "SELECT data->>'seed', body, data->>'worker_pid', data->>'also_worker_pid'
                   FROM notifications WHERE worker_pid = ANY($1) AND data ? 'seed' ORDER BY 1",
            )
            .bind(vec![requester, taker, other])
            .fetch_all(db::pool(&ctx))
            .await
            .unwrap();
            let row = |what: &str, body: &str, about: Option<Uuid>| {
                (what.to_string(), body.to_string(), about.map(|p| p.to_string()), None)
            };
            assert_eq!(
                left,
                vec![
                    row("360 request", "c", Some(live)),
                    row("already linked", "d", Some(live)),
                    row("another kind, no subject", "Ann has handed over to you: Bob.", None),
                    row("handover of a person", "Ann has handed over to you: see the handover record.", Some(requester)),
                    row("handover of work", "Ann has handed over to you: Rota.", Some(requester)),
                    row("swap answered", "b", Some(taker)),
                    row("swap asked", "a", Some(requester)),
                ],
                "pass {pass}"
            );
            let records: Vec<(String, bool, bool)> = sqlx::query_as(
                "SELECT c.display_name, c.person_ref IS NOT DISTINCT FROM w.person_ref AND c.person_ref IS NOT NULL, c.deleted_at IS NOT NULL
                   FROM candidates c
                   LEFT JOIN applications a ON a.candidate_pid = c.pid
                   LEFT JOIN audit_logs h ON h.action = 'worker_hired' AND h.snapshot->>'application_pid' = a.pid::text
                   LEFT JOIN workers w ON w.pid = h.entity_pid
                  WHERE c.pid = ANY($1) ORDER BY array_position($1, c.pid)",
            )
            .bind(&candidates)
            .fetch_all(db::pool(&ctx))
            .await
            .unwrap();
            assert_eq!(
                records,
                vec![
                    ("Applicant".to_string(), true, false),
                    ("[erased]".to_string(), false, true),
                    ("Applicant".to_string(), false, false),
                ],
                "pass {pass}"
            );
            assert_eq!(
                text(&ctx, format!("SELECT count(*)::text FROM applications WHERE requisition_pid = '{vacancy}' AND notes = 'kept words'")).await.as_deref(),
                Some("3"),
                "notes are left to the retention sweep"
            );
        }
    })
    .await;
}
