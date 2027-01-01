//! Subject rights & retention (WPM-R30 / WPM-D22): the subject-access
//! export gathers and names its exclusions, erasure anonymises without
//! touching payroll rows and is refused on open employment, and the
//! retention report/sweep honour the floored horizon.

use serde_json::{Value, json};
use serial_test::serial;

use super::{activate, an_org, seed_worker};
use sqlx::Row;

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn exact_minor_units_survive_create_read_edit_and_export() {
    crate::requests::request_open(|request, _ctx| async move {
        const MAX: i64 = workforce_planning_management::rules::currency::MAX_EXACT_MINOR;
        let org = an_org();
        for currency in ["JPY", "EUR", "KWD", "CLF"] {
            let created: Value = request
                .post("/api/workers")
                .json(&json!({
                    "person_ref": crate::requests::a_person(),
                    "organization_ref": org,
                    "worker_number": format!("EXACT-{currency}"),
                    "display_name": format!("Exact {currency}"),
                    "employment_type": "permanent",
                    "department": "finance",
                    "job_title": "Boundary tester",
                    "salary_minor": MAX - 1,
                    "salary_currency": currency,
                    "hired_on": "2026-01-05"
                }))
                .await
                .json();
            let pid = created["pid"].as_str().unwrap();
            let read: Value = request.get(&format!("/api/workers/{pid}")).await.json();
            assert_eq!(read["salary_minor"], MAX - 1, "create/read {currency}");

            request
                .put(&format!("/api/workers/{pid}"))
                .json(&json!({ "salary_minor": MAX, "salary_currency": currency }))
                .await
                .assert_status_ok();
            let edited: Value = request.get(&format!("/api/workers/{pid}")).await.json();
            assert_eq!(edited["salary_minor"], MAX, "edit/read {currency}");

            let export: Value = request
                .get(&format!("/api/workers/{pid}/subject-access"))
                .await
                .json();
            assert_eq!(export["worker"]["salary_minor"], MAX, "export {currency}");
        }

        let refused = request
            .post("/api/workers")
            .json(&json!({
                "person_ref": crate::requests::a_person(),
                "organization_ref": org,
                "worker_number": "EXACT-OVER",
                "display_name": "Unsafe amount",
                "employment_type": "permanent",
                "department": "finance",
                "job_title": "Boundary tester",
                "salary_minor": MAX + 1,
                "salary_currency": "JPY",
                "hired_on": "2026-01-05"
            }))
            .await;
        assert_eq!(refused.status_code(), 422);

        // The same boundary on a query string and inside a list, and a body too large to read is refused, not passed on.
        let in_query = request
            .get(&format!("/api/expense-claims?amount_minor={}", MAX + 1))
            .await;
        assert_eq!(in_query.status_code(), 422, "{}", in_query.text());
        assert!(
            in_query.text().contains("amount_minor"),
            "{}",
            in_query.text()
        );
        let in_list = request
            .post("/api/learning-budgets")
            .json(&json!({ "lines": [{ "budget_minor": MAX + 1 }] }))
            .await;
        assert_eq!(in_list.status_code(), 422, "{}", in_list.text());
        assert!(
            in_list.text().contains("budget_minor"),
            "{}",
            in_list.text()
        );
        let huge = request
            .post("/api/workers")
            .json(&json!({ "display_name": "x".repeat(2 * 1024 * 1024 + 1) }))
            .await;
        assert_eq!(huge.status_code(), 413, "{}", huge.text());
        assert_eq!(
            huge.json::<Value>()["detail"],
            "request body too large",
            "refused at the money boundary, before any handler"
        );
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
#[allow(clippy::too_many_lines)] // one seeded life, the whole rights surface
async fn subject_rights_round_trip() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "SR-1", Some(3_600_000)).await;
        activate!(&request, &worker).await;

        // Give the worker a footprint: time (with a note), leave,
        // and a wellbeing acknowledgement.
        request
            .post(&format!("/api/workers/{worker}/time-entries"))
            .json(&json!({ "worked_on": "2026-07-20", "minutes": 480,
                           "notes": "client visit in Leeds" }))
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/workers/{worker}/leave-entitlements"))
            .json(&json!({ "kind": "annual", "year": 2026, "entitled_days": 25 }))
            .await
            .assert_status_ok();
        let rule: Value = request
            .post("/api/wellbeing-entitlements")
            .json(&json!({ "name": "SR flu", "description": "x" }))
            .await
            .json();
        request
            .post(&format!("/api/workers/{worker}/wellbeing-acknowledgements"))
            .json(&json!({ "entitlement_pid": rule["pid"], "response": "done" }))
            .await
            .assert_status_ok();

        sqlx::query("INSERT INTO payroll_exceptions (run_pid, worker_pid, plan, currency) VALUES (gen_random_uuid(), $1, 'SR benefit', 'EUR')")
            .bind(uuid::Uuid::parse_str(&worker).unwrap())
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        // ── Subject access: the footprint is present, exclusions named,
        // and the export is audited.
        let export: Value = request
            .get(&format!("/api/workers/{worker}/subject-access"))
            .await
            .json();
        assert_eq!(export["worker"]["worker_number"], "SR-1");
        assert_eq!(export["payroll_exceptions"][0]["plan"], "SR benefit");
        assert_eq!(export["time_entries"][0]["notes"], "client visit in Leeds");
        assert_eq!(export["leave_entitlements"][0]["entitled_days"], 25);
        assert_eq!(export["wellbeing_acknowledgements"][0]["response"], "done");
        let exclusions = serde_json::to_string(&export["exclusions"]).unwrap();
        assert!(exclusions.contains("pulse"), "structural exclusion named");
        assert!(
            exclusions.contains("identity services"),
            "upstream duty named"
        );
        let audits: Value = request.get("/api/audits/recent").await.json();
        assert!(
            serde_json::to_string(&audits)
                .unwrap()
                .contains("subject_access_exported")
        );

        // The identity provider's link for the worker is held, and erasure removes it.
        {
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                    "INSERT INTO scim_pushes (pid, worker_pid, scim_id) VALUES (gen_random_uuid(), '{worker}', 'idp-1')"
                ))).execute(workforce_planning_management::db::pool(&ctx))
                .await
                .unwrap();
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                    "WITH s AS (INSERT INTO webhook_subscriptions (pid, name, url, kinds, secret_ref) VALUES (gen_random_uuid(), 'x', 'https://hooks.example/x', ARRAY['worker_terminated'], 'WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_X') RETURNING pid)
                     INSERT INTO webhook_deliveries (pid, subscription_pid, event_id, kind, subject, occurred_at) SELECT gen_random_uuid(), pid, gen_random_uuid(), 'worker_terminated', 'worker:{worker}', now() FROM s"
                ))).execute(workforce_planning_management::db::pool(&ctx))
                .await
                .unwrap();
        }

        {
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                    "INSERT INTO positions (pid, organization_ref, cost_centre, title, budget_fte_percent, funding_kind, state, holder_worker_pid) \
                     SELECT gen_random_uuid(), organization_ref, 'CC-ERASE', 'Seat', 100, 'core', 'filled', pid FROM workers WHERE pid = '{worker}'"
                ))).execute(workforce_planning_management::db::pool(&ctx))
                .await
                .unwrap();
        }

        // ── Erasure is refused while employment is open.
        assert_eq!(
            request
                .post(&format!("/api/workers/{worker}/erase"))
                .await
                .status_code(),
            422,
            "an active employment is the lawful basis"
        );
        // Terminate (via offboarding — the lifecycle's path), then erase.
        for to in ["offboarding", "terminated"] {
            request
                .post(&format!("/api/workers/{worker}/status"))
                .json(&json!({ "to": to }))
                .await
                .assert_status_ok();
        }
        let erased: Value = request
            .post(&format!("/api/workers/{worker}/erase"))
            .await
            .json();
        assert_eq!(erased["erased"], worker.as_str());
        {
            let left = sqlx::query(sqlx::AssertSqlSafe(format!("SELECT count(*) AS n FROM scim_pushes WHERE worker_pid = '{worker}'"))).fetch_optional(workforce_planning_management::db::pool(&ctx))
                .await
                .unwrap()
                .unwrap();
            let n: i64 = left.try_get("n").unwrap();
            assert_eq!(n, 0, "erasure removes the identity provider link");
            let queued = sqlx::query(sqlx::AssertSqlSafe(format!("SELECT count(*) AS n FROM webhook_deliveries WHERE subject = 'worker:{worker}'"))).fetch_optional(workforce_planning_management::db::pool(&ctx))
                .await
                .unwrap()
                .unwrap();
            let n: i64 = queued.try_get("n").unwrap();
            assert_eq!(n, 0, "erasure removes the webhook deliveries that name the worker");
            let seat = sqlx::query("SELECT count(*) AS seats, count(holder_worker_pid) AS held FROM positions WHERE cost_centre = 'CC-ERASE'").fetch_optional(workforce_planning_management::db::pool(&ctx))
                .await
                .unwrap()
                .unwrap();
            assert_eq!(seat.try_get::<i64, _>("seats").unwrap(), 1, "the seat outlives the person (WPM-D104)");
            assert_eq!(seat.try_get::<i64, _>("held").unwrap(), 0, "only the link is cut");
        }
        // The worker is gone from reads (soft-deleted) …
        assert_eq!(
            request
                .get(&format!("/api/workers/{worker}"))
                .await
                .status_code(),
            404
        );
        // … their acknowledgements are deleted, and the audit snapshot
        // carries the counts.
        let audits: Value = request.get("/api/audits/recent").await.json();
        let erase_row = audits
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["action"] == "erased")
            .expect("erasure audited")
            .clone();
        assert_eq!(erase_row["snapshot"]["acknowledgements_deleted"], 1);
        assert_eq!(erase_row["snapshot"]["notes_scrubbed"], 1);
        assert_eq!(erase_row["snapshot"]["payroll_exceptions_deleted"], 1);

        // ── Retention: the report is readable; a fresh soft-delete is
        // inside the horizon, so nothing is listed or swept.
        let report: Value = request.get("/api/retention").await.json();
        for (kind, days) in report["horizons"].as_object().unwrap() {
            assert!(days.as_i64().unwrap() >= 30, "{kind}: floored horizon");
        }
        assert_eq!(report["horizons"].as_object().unwrap().len(), 8);
        assert!(
            report["soft_deleted_past_horizon"]
                .as_object()
                .unwrap()
                .is_empty(),
            "fresh soft-deletes are inside the horizon"
        );
        let sweep: Value = request.post("/api/retention/sweep").await.json();
        assert_eq!(sweep["rows_deleted"], 0, "nothing past the horizon yet");
        assert_eq!(sweep["candidates_scrubbed"], 0);
        let audits: Value = request.get("/api/audits/recent").await.json();
        assert!(
            serde_json::to_string(&audits)
                .unwrap()
                .contains("retention_swept")
        );
    })
    .await;
}

/// What hangs off a person's records is exported with them (WPM-T784): a plan with its steps, a review with its goals and feedback,
/// an assessment with its results. What is left out is named.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn the_parts_of_a_persons_records_are_exported_with_them() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "SR-2", None).await;
        let colleague = seed_worker!(&request, &org, "SR-3", None).await;
        for (who, other) in [(&worker, &colleague), (&colleague, &worker)] {
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                "WITH r AS (INSERT INTO reviews (pid, cycle_pid, worker_pid, reviewer_ref, status) VALUES (gen_random_uuid(), gen_random_uuid(), '{who}', 'worker:{other}', 'shared') RETURNING pid),
                      g AS (INSERT INTO goals (pid, review_pid, title, weight_percent, status) SELECT gen_random_uuid(), pid, 'goal of {who}', 100, 'open' FROM r)
                 INSERT INTO feedback_entries (pid, review_pid, author_ref, content) SELECT gen_random_uuid(), pid, 'worker:{other}', 'about {who}' FROM r;
                 WITH p AS (INSERT INTO development_plans (pid, worker_pid, kind) VALUES (gen_random_uuid(), '{who}', 'upskilling') RETURNING pid)
                 INSERT INTO development_plan_items (pid, plan_pid, skill_pid, current_level, target_level, method) SELECT gen_random_uuid(), pid, gen_random_uuid(), 1, 3, 'method of {who}' FROM p;
                 WITH i AS (INSERT INTO injury_records (pid, organization_ref, jurisdiction, kind, worker_pid, occurred_at, class) VALUES (gen_random_uuid(), '{org}', 'GB', 'accident', '{who}', now(), 'no_injury') RETURNING pid)
                 INSERT INTO injury_reports (pid, record_pid, recipient, reference) SELECT gen_random_uuid(), pid, 'insurer', 'report of {who}' FROM i;
                 WITH e AS (INSERT INTO ergonomic_assessments (pid, worker_pid, workstation) VALUES (gen_random_uuid(), '{who}', 'home') RETURNING pid)
                 INSERT INTO ergonomic_items (pid, assessment_pid, name, note) SELECT gen_random_uuid(), pid, 'chair', 'chair of {who}' FROM e;
                 WITH a AS (INSERT INTO assessments (pid, instrument_pid, subject_kind, subject_pid) VALUES (gen_random_uuid(), gen_random_uuid(), 'worker', '{who}') RETURNING pid)
                 INSERT INTO assessment_results (pid, assessment_pid, scale, narrative) SELECT gen_random_uuid(), pid, 'judgement_test', 'result of {who}' FROM a;"
            )))
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        }
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "WITH m AS (INSERT INTO mentorships (pid, mentor_pid, mentee_pid, focus, status) VALUES (gen_random_uuid(), '{colleague}', '{worker}', 'x', 'active') RETURNING pid)
             INSERT INTO mentorship_sessions (pid, mentorship_pid, held_on, notes) SELECT gen_random_uuid(), pid, '2026-10-01', 'we met' FROM m;
             INSERT INTO mentorships (pid, mentor_pid, mentee_pid, focus) VALUES ('00000000-0000-4000-8000-000000000001', '{colleague}', '{colleague}', 'x');
             INSERT INTO mentorship_sessions (pid, mentorship_pid, held_on, notes) VALUES (gen_random_uuid(), '00000000-0000-4000-8000-000000000001', '2026-10-02', 'not theirs');"
        )))
        .execute(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();

        let export: Value = request
            .get(&format!("/api/workers/{worker}/subject-access"))
            .await
            .json();
        for (part, field, says) in [
            ("review_goals", "title", format!("goal of {worker}")),
            ("review_feedback", "content", format!("about {worker}")),
            ("review_feedback_given", "content", format!("about {colleague}")),
            ("development_plan_items", "method", format!("method of {worker}")),
            ("injury_reports", "reference", format!("report of {worker}")),
            ("ergonomic_items", "note", format!("chair of {worker}")),
            ("assessment_results", "narrative", format!("result of {worker}")),
            ("mentorship_sessions", "notes", "we met".to_string()),
        ] {
            let rows = export[part].as_array().unwrap_or_else(|| panic!("{part} is in the export"));
            assert_eq!(rows.len(), 1, "{part}: this person's row and no one else's");
            assert_eq!(rows[0][field], says, "{part}");
        }
        let exclusions = export["exclusions"].to_string();
        assert!(exclusions.contains("succession"), "what is left out is named");
        assert!(exclusions.contains("audit trail"));

        // Erasure takes the words and the judgements about them that hang off what stays.
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "INSERT INTO succession_plans (pid, role_title, department, criticality, incumbent_pid, risk_of_loss, vacancy_expected_on) VALUES (gen_random_uuid(), 'Head', 'engineering', 3, '{worker}', 'high', '2027-01-01')"
        )))
        .execute(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        activate!(&request, &worker).await;
        for to in ["offboarding", "terminated"] {
            request
                .post(&format!("/api/workers/{worker}/status"))
                .json(&json!({ "to": to }))
                .await
                .assert_status_ok();
        }
        request
            .post(&format!("/api/workers/{worker}/erase"))
            .await
            .assert_status_ok();
        let left: (Option<String>, Option<String>, Option<uuid::Uuid>) = sqlx::query_as(
            "SELECT (SELECT focus FROM mentorships WHERE mentee_pid = p.incumbent_pid), risk_of_loss, incumbent_pid FROM succession_plans p",
        )
        .fetch_one(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        assert_eq!(left.0.as_deref(), Some("[erased]"));
        assert_eq!(left.1, None, "how likely they were to leave goes with them");
        assert!(left.2.is_some(), "the role's plan stays");
    })
    .await;
}

/// The retention report counts, and the sweep deletes, rows past a horizon in every soft-deleting table
/// (WPM-R142): each has an index on `deleted_at` that holds only the deleted rows, so neither scans the table.
#[tokio::test]
#[serial_test::serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn every_soft_deleting_table_has_a_deleted_at_index() {
    crate::requests::request_open(|_request, ctx| async move {
        let rows = sqlx::query(
            "SELECT tablename FROM pg_indexes WHERE schemaname = current_schema()
                   AND indexdef LIKE '%(deleted_at) WHERE (deleted_at IS NOT NULL)%'",
        )
        .fetch_all(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        let indexed: std::collections::BTreeSet<String> = rows
            .iter()
            .map(|r| r.try_get::<String, _>("tablename").unwrap())
            .collect();
        for table in workforce_planning_management::rules::privacy::SOFT_DELETED_TABLES {
            assert!(
                indexed.contains(*table),
                "{table} has no partial index on deleted_at; add it to a migration"
            );
        }
    })
    .await;
}

/// WPM-T353: an applicant has a subject-access export of their own (the record, applications, interviews with the interviewers'
/// notes, assessments and results, and no one else's), and the retention sweep takes an appraisal's invitations and answers with it.
#[tokio::test]
#[serial_test::serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn an_applicant_can_be_given_their_data_and_a_swept_appraisal_leaves_no_invitations() {
    crate::requests::request_open(|request, ctx| async move {
        let tag = uuid::Uuid::new_v4().simple().to_string();
        let candidate = |n: &str| json!({ "display_name": format!("Test Applicant {n}"), "email": format!("{n}-{tag}@example.com"), "source": "referral" });
        let mine: Value = request.post("/api/candidates").json(&candidate("a")).await.json();
        let other: Value = request.post("/api/candidates").json(&candidate("b")).await.json();
        let (mine, other) = (mine["pid"].as_str().unwrap().to_string(), other["pid"].as_str().unwrap().to_string());
        let sql = |q: String| {
            let db = workforce_planning_management::db::pool(&ctx).clone();
            async move { sqlx::raw_sql(sqlx::AssertSqlSafe(&*q)).execute(&db).await.unwrap() }
        };
        for (cand, note) in [(&mine, "strong on systems"), (&other, "another applicants note")] {
            let (app, requisition) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
            sql(format!("INSERT INTO applications (pid, requisition_pid, candidate_pid, stage) VALUES ('{app}', '{requisition}', '{cand}', 'screened')")).await;
            sql(format!("INSERT INTO interviews (pid, application_pid, scheduled_at, interviewer_ref, outcome, notes) VALUES (gen_random_uuid(), '{app}', now(), 'person:00000000-0000-0000-0000-000000000001', 'pending', '{note}')")).await;
        }
        let export: Value = request.get(&format!("/api/candidates/{mine}/subject-access")).await.json();
        assert_eq!(export["candidate"][0]["pid"], mine.as_str());
        assert_eq!(export["applications"].as_array().unwrap().len(), 1);
        let text = export.to_string();
        assert!(text.contains("strong on systems"), "the interviewer's note about them is theirs");
        assert!(!text.contains("another applicants note") && !text.contains(&other), "no other applicant appears");
        assert!(export["exclusions"].as_array().unwrap().len() >= 2);
        assert_eq!(request.get(&format!("/api/candidates/{}/subject-access", uuid::Uuid::new_v4())).await.status_code(), 404);
        let audits: Value = request.get("/api/audits/recent").await.json();
        assert!(audits.to_string().contains("subject_access_exported"));

        // A soft-deleted appraisal past its horizon is swept with its invitations and answers.
        let (appraisal, nomination) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
        let (subject, rater) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
        sql(format!("INSERT INTO appraisals (pid, worker_pid, competencies, status, deleted_at) VALUES ('{appraisal}', '{subject}', '[]', 'closed', now() - interval '9000 days')")).await;
        sql(format!("INSERT INTO appraisal_nominations (pid, appraisal_pid, rater_pid, rater_group) VALUES ('{nomination}', '{appraisal}', '{rater}', 'peer')")).await;
        sql(format!("INSERT INTO appraisal_responses (pid, appraisal_pid, nomination_pid, rater_group, scores, comment) VALUES (gen_random_uuid(), '{appraisal}', '{nomination}', 'peer', '{{}}', 'text')")).await;
        let live = uuid::Uuid::new_v4();
        sql(format!("INSERT INTO appraisal_nominations (pid, appraisal_pid, rater_pid, rater_group) VALUES (gen_random_uuid(), '{live}', '{rater}', 'peer')")).await;
        let sweep: Value = request.post("/api/retention/sweep").await.json();
        assert_eq!(sweep["deleted"]["appraisal_nominations"], 1);
        assert_eq!(sweep["deleted"]["appraisal_responses"], 1);
        for (table, left) in [("appraisal_nominations", 1), ("appraisal_responses", 0)] {
            let row = sqlx::query(sqlx::AssertSqlSafe(format!("SELECT count(*) AS n FROM {table} WHERE appraisal_pid IN ('{appraisal}', '{live}')"))).fetch_optional(workforce_planning_management::db::pool(&ctx)).await.unwrap().unwrap();
            assert_eq!(row.try_get::<i64, _>("n").unwrap(), left, "{table}");
        }
    })
    .await;
}

/// What is written about an applicant goes when their record is swept: the notes on their applications and interviews and
/// their assessments, also for records swept earlier. A record with no consent date ends a recruitment horizon after its
/// last change, unless an application is still open (WPM-D297).
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_swept_applicant_leaves_no_words_behind() {
    crate::requests::request_open(|request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let run = |q: String| async move {
            sqlx::raw_sql(sqlx::AssertSqlSafe(q.clone()))
                .execute(pool)
                .await
                .unwrap_or_else(|e| panic!("{q}: {e}"));
        };
        let new = uuid::Uuid::new_v4;
        let instrument = new();
        run(format!("INSERT INTO assessment_instruments (pid, name, category) VALUES ('{instrument}', '{instrument}', 'cognitive')")).await;
        // (candidate, its row or none, stage)
        let expired = (new(), Some("now(), CURRENT_DATE - 9000"), "rejected");
        let swept = (new(), None, "rejected");
        let undated = (new(), Some("now() - interval '9000 days', NULL"), "rejected");
        let waiting = (new(), Some("now() - interval '9000 days', NULL"), "screened");
        let recent = (new(), Some("now(), NULL"), "rejected");
        let mut applications = std::collections::BTreeMap::new();
        for (candidate, row, stage) in [expired, swept, undated, waiting, recent] {
            let (application, sitting) = (new(), new());
            applications.insert(candidate, application);
            if let Some(dates) = row {
                run(format!(
                    "INSERT INTO candidates (pid, display_name, email, source, updated_at, consent_until) VALUES ('{candidate}', 'Applicant', '{candidate}@example.com', 'referral', {dates})"
                ))
                .await;
            }
            let age = if stage == "screened" || row.is_some_and(|r| r.starts_with("now() -")) { "now() - interval '9000 days'" } else { "now()" };
            run(format!(
                "INSERT INTO applications (pid, requisition_pid, candidate_pid, stage, notes, updated_at) VALUES ('{application}', gen_random_uuid(), '{candidate}', '{stage}', 'private words', {age});
                 INSERT INTO interviews (pid, application_pid, scheduled_at, interviewer_ref, outcome, notes) VALUES (gen_random_uuid(), '{application}', now(), 'worker:{instrument}', 'reject', 'private words');
                 INSERT INTO assessments (pid, instrument_pid, subject_kind, subject_pid, application_pid, notes) VALUES ('{sitting}', '{instrument}', 'candidate', '{candidate}', '{application}', 'private words');
                 INSERT INTO assessment_results (pid, assessment_pid, scale, narrative) VALUES (gen_random_uuid(), '{sitting}', 'x', 'private words')"
            ))
            .await;
        }
        let words = |candidate: uuid::Uuid| {
            let application = applications[&candidate];
            async move {
                sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(format!(
                    "SELECT (SELECT count(*) FROM applications WHERE pid = '{application}' AND notes IS NOT NULL)
                          + (SELECT count(*) FROM interviews WHERE application_pid = '{application}' AND notes IS NOT NULL)
                          + (SELECT count(*) FROM assessments WHERE subject_pid = '{candidate}')
                          + (SELECT count(*) FROM assessment_results r JOIN assessments a ON a.pid = r.assessment_pid WHERE a.subject_pid = '{candidate}')"
                )))
                .fetch_one(pool)
                .await
                .unwrap()
            }
        };
        request.post("/api/retention/sweep").await.assert_status_ok();
        for (what, candidate) in [("expired", expired.0), ("already swept", swept.0), ("no consent date, long ago", undated.0)] {
            assert_eq!(words(candidate).await, 0, "{what}");
        }
        for (what, candidate) in [("an open application", waiting.0), ("a recent record", recent.0)] {
            assert_eq!(words(candidate).await, 4, "{what}");
        }
        let names: Vec<String> = sqlx::query_scalar("SELECT display_name FROM candidates WHERE pid = ANY($1) ORDER BY display_name")
            .bind(vec![expired.0, undated.0, waiting.0, recent.0])
            .fetch_all(pool)
            .await
            .unwrap();
        assert_eq!(names, ["Applicant", "Applicant", "[erased]", "[erased]"]);
    })
    .await;
}
