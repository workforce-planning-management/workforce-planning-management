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
