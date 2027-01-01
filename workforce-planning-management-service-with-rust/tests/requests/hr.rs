//! The hire journey end-to-end (WPM-R1–R3, WPM-R7) plus the
//! unknown-pid `404` contract and the org-chart cycle refusal.

use serde_json::{Value, json};
use serial_test::serial;

use super::{a_person, a_worker, activate, an_org, seed_worker};

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Requisition → candidate → application → interview → offer → hired
// (creates the worker in-tx) → onboarding gate blocks activation →
// complete/waive → activate → requisition fills.
async fn hire_journey_end_to_end() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        // Requisition: draft → open.
        let requisition: Value = request
            .post("/api/requisitions")
            .json(&json!({
                "organization_ref": org, "department": "engineering",
                "job_title": "Platform Engineer", "headcount": 1,
                "salary_min_minor": 3_000_000, "salary_max_minor": 4_000_000, "salary_currency": "GBP",
            }))
            .await
            .json();
        let req_pid = requisition["pid"].as_str().unwrap().to_string();
        // Cannot fill from draft (state machine).
        let premature = request
            .post(&format!("/api/requisitions/{req_pid}/status"))
            .json(&json!({ "to": "filled" }))
            .await;
        assert_eq!(premature.status_code(), 422);
        for to in ["open", "interviewing"] {
            let response = request
                .post(&format!("/api/requisitions/{req_pid}/status"))
                .json(&json!({ "to": to }))
                .await;
            assert_eq!(response.status_code(), 200, "requisition -> {to}");
        }
        // Candidate + application.
        let candidate: Value = request
            .post("/api/candidates")
            .json(&json!({
                "display_name": "Test Applicant 001",
                "email": "applicant@example.com",
                "source": "referral",
                "person_ref": a_person(),
            }))
            .await
            .json();
        let application: Value = request
            .post(&format!("/api/requisitions/{req_pid}/applications"))
            .json(&json!({ "candidate_pid": candidate["pid"] }))
            .await
            .json();
        let app_pid = application["pid"].as_str().unwrap().to_string();
        // Interview round.
        let interview: Value = request
            .post(&format!("/api/applications/{app_pid}/interviews"))
            .json(&json!({
                "scheduled_at": "2026-07-20T10:00:00Z",
                "interviewer_ref": a_worker(),
            }))
            .await
            .json();
        let outcome = request
            .put(&format!(
                "/api/interviews/{}",
                interview["pid"].as_str().unwrap()
            ))
            .json(&json!({ "outcome": "advance" }))
            .await;
        assert_eq!(outcome.status_code(), 200);
        // Stage machine: cannot jump received → hired.
        let jump = request
            .post(&format!("/api/applications/{app_pid}/stage"))
            .json(&json!({ "to": "hired" }))
            .await;
        assert_eq!(jump.status_code(), 422);
        for to in ["screened", "interviewing", "offer"] {
            let response = request
                .post(&format!("/api/applications/{app_pid}/stage"))
                .json(&json!({ "to": to }))
                .await;
            assert_eq!(response.status_code(), 200, "application -> {to}");
        }
        // Hire: creates the worker (onboarding) in one transaction.
        let hired: Value = request
            .post(&format!("/api/applications/{app_pid}/stage"))
            .json(&json!({
                "to": "hired", "worker_number": "E-9001",
                "salary_minor": 4_000_000, "salary_currency": "GBP",
            }))
            .await
            .json();
        let worker_pid = hired["worker_pid"]
            .as_str()
            .expect("worker created")
            .to_string();
        let worker: Value = request
            .get(&format!("/api/workers/{worker_pid}"))
            .await
            .json();
        assert_eq!(worker["status"], "onboarding");
        assert_eq!(worker["department"], "engineering");
        // Onboarding gate: a pending mandatory item blocks activation.
        let items: Value = request
            .post(&format!("/api/workers/{worker_pid}/onboarding"))
            .json(&json!({ "items": [
                { "name": "Signed contract", "mandatory": true },
                { "name": "Right to work check", "mandatory": true },
                { "name": "Desk preference", "mandatory": false },
            ]}))
            .await
            .json();
        let item_pids: Vec<String> = items["pids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_str().unwrap().to_string())
            .collect();
        let blocked = request
            .post(&format!("/api/workers/{worker_pid}/status"))
            .json(&json!({ "to": "active" }))
            .await;
        assert_eq!(
            blocked.status_code(),
            422,
            "mandatory items block activation"
        );
        // Complete one, waive the other (reason required).
        let no_reason = request
            .post(&format!("/api/onboarding-items/{}/waive", item_pids[1]))
            .json(&json!({ "reason": "  " }))
            .await;
        assert_eq!(no_reason.status_code(), 422);
        request
            .post(&format!("/api/onboarding-items/{}/complete", item_pids[0]))
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/onboarding-items/{}/waive", item_pids[1]))
            .json(&json!({ "reason": "reference on file from agency" }))
            .await
            .assert_status_ok();
        activate!(&request, &worker_pid).await;
        // Requisition can now fill (offer → filled needs the hired count).
        request
            .post(&format!("/api/requisitions/{req_pid}/status"))
            .json(&json!({ "to": "offer" }))
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/requisitions/{req_pid}/status"))
            .json(&json!({ "to": "filled" }))
            .await
            .assert_status_ok();
        // The audit trail recorded the journey.
        let audits: Value = request
            .get(&format!("/api/audits/{worker_pid}"))
            .await
            .json();
        let actions: Vec<&str> = audits
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|a| a["action"].as_str())
            .collect();
        assert!(actions.contains(&"worker_hired"), "actions: {actions:?}");
        assert!(
            actions.contains(&"worker_activated"),
            "actions: {actions:?}"
        );
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Unknown-pid reads are honest 404s (family lesson: a framework's
// not-found error is not a 404 unless the handler says so); malformed pids too. The org-chart
// cycle check refuses a managerial loop, and the worker-number
// uniqueness holds per organization.
async fn contracts_404_cycle_and_uniqueness() {
    crate::requests::request_open(|request, ctx| async move {
        let ghost = uuid::Uuid::new_v4();
        for path in [
            format!("/api/workers/{ghost}"),
            format!("/api/requisitions/{ghost}"),
            format!("/api/payroll-runs/{ghost}"),
            "/api/workers/not-a-uuid".to_string(),
        ] {
            assert_eq!(request.get(&path).await.status_code(), 404, "{path}");
        }
        // Cycle refusal: a -> b -> a.
        let org = an_org();
        let a = seed_worker!(&request, &org, "E-0001", None).await;
        let b = seed_worker!(&request, &org, "E-0002", None).await;
        request
            .put(&format!("/api/workers/{b}"))
            .json(&json!({ "manager_pid": a }))
            .await
            .assert_status_ok();
        let cycle = request
            .put(&format!("/api/workers/{a}"))
            .json(&json!({ "manager_pid": b }))
            .await;
        assert_eq!(cycle.status_code(), 422, "managerial cycle refused");
        // Self-management refused too.
        let self_cycle = request
            .put(&format!("/api/workers/{a}"))
            .json(&json!({ "manager_pid": a }))
            .await;
        assert_eq!(self_cycle.status_code(), 422);
        // The org chart renders a forest with b under a.
        let chart: Value = request
            .get(&format!("/api/org-chart?organization={org}"))
            .await
            .json();
        let roots = chart.as_array().unwrap();
        assert_eq!(roots.len(), 1);
        assert_eq!(roots[0]["reports"].as_array().unwrap().len(), 1);
        // A limit draws the roots first and a person only under a manager who is drawn; the size says how many
        // there are in all.
        let one: Value = request
            .get(&format!("/api/org-chart?organization={org}&limit=1"))
            .await
            .json();
        assert_eq!(one.as_array().unwrap().len(), 1);
        assert_eq!(
            one[0]["reports"].as_array().unwrap().len(),
            0,
            "the report is cut off"
        );
        let size: Value = request
            .get(&format!("/api/org-chart/size?organization={org}"))
            .await
            .json();
        assert_eq!(size["people"], 2);
        // A leaver is not drawn or counted, and the person who reported to them is still in the chart (WPM-T785).
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "UPDATE workers SET status = 'terminated', terminated_on = '2026-02-01' WHERE pid = '{a}'"
        )))
        .execute(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        let after: Value = request
            .get(&format!("/api/org-chart?organization={org}"))
            .await
            .json();
        assert_eq!(after.as_array().unwrap().len(), 1);
        assert_eq!(after[0]["pid"], b.as_str());
        let size: Value = request
            .get(&format!("/api/org-chart/size?organization={org}"))
            .await
            .json();
        assert_eq!(size["people"], 1);
        // Worker-number uniqueness per organization (index): the
        // duplicate insert surfaces as an error, not a silent success.
        let duplicate = request
            .post("/api/workers")
            .json(&json!({
                "person_ref": a_person(), "organization_ref": org,
                "worker_number": "E-0001", "display_name": "Dup",
                "employment_type": "permanent", "department": "engineering",
                "job_title": "Engineer", "hired_on": "2026-01-05",
            }))
            .await;
        assert_ne!(
            duplicate.status_code(),
            200,
            "duplicate worker number refused"
        );
        // Validation contract: bad URN, bad token, bad FTE ⇒ 422.
        let invalid = request
            .post("/api/workers")
            .json(&json!({
                "person_ref": "not-a-urn", "organization_ref": org,
                "worker_number": "E-0003", "display_name": "X",
                "employment_type": "gig", "department": "engineering",
                "job_title": "Engineer", "fte_percent": 250,
                "hired_on": "2026-01-05",
            }))
            .await;
        assert_eq!(invalid.status_code(), 422);
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-T388: `?fields=` returns only the fields asked for, refuses an unknown name, and the list audits a salary read whenever it carries
// a salary, as the single read does, and not when it does not.
async fn worker_list_returns_the_fields_asked_for_and_audits_salary_it_carries() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let department = format!("lean-{}", uuid::Uuid::new_v4().simple());
        let mut pids = Vec::new();
        for n in 1..=2 {
            let created: Value = request
                .post("/api/workers")
                .json(&json!({
                    "person_ref": a_person(), "organization_ref": org,
                    "worker_number": format!("{department}-{n}"), "display_name": format!("Lean Worker {n}"),
                    "employment_type": "permanent", "department": department, "job_title": "Engineer",
                    "salary_minor": 3_000_000, "salary_currency": "GBP", "hired_on": "2026-01-05",
                }))
                .await
                .json();
            pids.push(created["pid"].as_str().unwrap().to_string());
        }
        let salary_reads = |pid: String| {
            let request = &request;
            async move {
                let audits: Value = request.get(&format!("/api/audits/{pid}")).await.json();
                audits.as_array().unwrap().iter().filter(|a| a["action"] == "salary_read").cloned().collect::<Vec<Value>>()
            }
        };

        // WPM-R216 returns exactly the three requested fields and keeps paging unchanged.
        let lean = request.get(&format!("/api/workers?department={department}&fields=pid,department,person_ref")).await;
        assert_eq!(lean.status_code(), 200);
        assert!(lean.headers().get("link").is_none());
        let rows: Value = lean.json();
        let rows = rows.as_array().unwrap();
        assert_eq!(rows.len(), 2);
        for row in rows {
            let mut keys: Vec<&str> = row.as_object().unwrap().keys().map(String::as_str).collect();
            keys.sort_unstable();
            assert_eq!(keys, vec!["department", "person_ref", "pid"], "{row}");
            assert!(row["person_ref"].as_str().unwrap().starts_with("person:"));
        }
        for pid in &pids {
            assert_eq!(salary_reads(pid.clone()).await, Vec::<Value>::new(), "no salary in the answer, no salary read");
        }

        // Asking for the salary is a salary read of every row that carries one, audited with the department and no figure.
        let paid: Value = request.get(&format!("/api/workers?department={department}&fields=pid,salary_minor")).await.json();
        assert!(paid.as_array().unwrap().iter().all(|r| r["salary_minor"] == 3_000_000 && r.as_object().unwrap().len() == 2), "{paid}");
        for pid in &pids {
            let reads = salary_reads(pid.clone()).await;
            assert_eq!(reads.len(), 1, "{reads:?}");
            assert_eq!(reads[0]["snapshot"], json!({ "department": department, "via": "list" }));
            assert!(!reads[0].to_string().contains("3000000"));
        }
        // The whole record (no `fields`) is the list as before, and is a salary read too.
        let whole: Value = request.get(&format!("/api/workers?department={department}")).await.json();
        assert!(whole[0].get("display_name").is_some() && whole[0].get("job_title").is_some(), "{whole}");
        assert_eq!(salary_reads(pids[0].clone()).await.len(), 2);

        // Refusals: an unknown name, an empty list, the internal id; nothing is audited for them.
        for bad in ["pid,nmae", "", "id", "pid,deleted_at", "salary"] {
            let response = request.get(&format!("/api/workers?department={department}&fields={bad}")).await;
            assert_eq!(response.status_code(), 422, "{bad:?}");
        }
        assert_eq!(salary_reads(pids[0].clone()).await.len(), 2);

        // Currency alone is also a salary read. The amount and worker identifiers stay out of this projection.
        let currency: Value = request.get(&format!("/api/workers?department={department}&fields=salary_currency")).await.json();
        assert_eq!(currency, json!([{"salary_currency": "GBP"}, {"salary_currency": "GBP"}]));
        for pid in &pids {
            assert_eq!(salary_reads(pid.clone()).await.len(), 3);
        }
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
#[allow(clippy::too_many_lines)] // one hiring path, read top to bottom
// Each refusal on the way to a hire: a requisition, a candidate, an application, the hire itself, filling, and onboarding.
async fn the_hiring_path_refuses_what_cannot_be() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let requisition = |extra: Value| {
            let mut body = json!({ "organization_ref": org, "department": "engineering", "job_title": "Analyst", "headcount": 1,
                                   "salary_min_minor": 3_000_000, "salary_max_minor": 4_000_000, "salary_currency": "GBP" });
            for (k, v) in extra.as_object().unwrap() {
                body[k] = v.clone();
            }
            body
        };
        assert_eq!(request.post("/api/requisitions").json(&requisition(json!({ "headcount": 0 }))).await.status_code(), 422);
        assert_eq!(
            request.post("/api/requisitions").json(&requisition(json!({ "salary_min_minor": 5_000_000 }))).await.status_code(),
            422
        );
        let draft: Value = request.post("/api/requisitions").json(&requisition(json!({}))).await.json();
        let draft = draft["pid"].as_str().unwrap().to_string();
        let open: Value = request.post("/api/requisitions").json(&requisition(json!({}))).await.json();
        let open = open["pid"].as_str().unwrap().to_string();
        request.post(&format!("/api/requisitions/{open}/status")).json(&json!({ "to": "open" })).await.assert_status_ok();
        let unfilled = request.post(&format!("/api/requisitions/{open}/status")).json(&json!({ "to": "filled" })).await;
        assert_eq!(unfilled.status_code(), 422, "nobody hired yet: {}", unfilled.text());

        // Candidates: an address with no @ is refused; one without a person reference, and one whose consent has lapsed.
        let candidate = |body: Value| {
            let request = &request;
            async move { request.post("/api/candidates").json(&body).await }
        };
        assert_eq!(candidate(json!({ "display_name": "No at", "email": "nowhere", "source": "web" })).await.status_code(), 422);
        let anonymous: Value = candidate(json!({ "display_name": "No person", "email": "np@example.com", "source": "web" })).await.json();
        let lapsed: Value = candidate(json!({ "display_name": "Lapsed", "email": "lapsed@example.com", "source": "web",
                                                "person_ref": a_person(), "consent_until": "2020-01-01" })).await.json();
        let expired: Value = request.get("/api/candidates?expired=true").await.json();
        assert!(expired.to_string().contains(lapsed["pid"].as_str().unwrap()), "{expired}");

        // Applications: not to a draft requisition, and not from a candidate whose consent has lapsed.
        let apply = |requisition: &str, candidate: &Value| {
            let (request, url) = (&request, format!("/api/requisitions/{requisition}/applications"));
            let body = json!({ "candidate_pid": candidate["pid"] });
            async move { request.post(&url).json(&body).await }
        };
        assert_eq!(apply(&draft, &anonymous).await.status_code(), 422, "a draft takes no applications");
        assert_eq!(apply(&open, &lapsed).await.status_code(), 422, "consent has lapsed");

        // A hire needs a person reference and a worker number.
        let application: Value = apply(&open, &anonymous).await.json();
        let stage = format!("/api/applications/{}/stage", application["pid"].as_str().unwrap());
        for to in ["screened", "interviewing", "offer"] {
            request.post(&stage).json(&json!({ "to": to })).await.assert_status_ok();
        }
        assert_eq!(request.post(&stage).json(&json!({ "to": "hired", "worker_number": "H-1" })).await.status_code(), 422);
        assert_eq!(request.post(&stage).json(&json!({ "to": "hired", "person_ref": a_person() })).await.status_code(), 422);

        // Onboarding: an empty list and one over 64 items are refused; an item is finished once.
        let worker = seed_worker!(&request, &org, format!("OB-{}", uuid::Uuid::new_v4().simple()), None).await;
        let onboarding = format!("/api/workers/{worker}/onboarding");
        assert_eq!(request.post(&onboarding).json(&json!({ "items": [] })).await.status_code(), 422);
        let many: Vec<Value> = (0..65).map(|i| json!({ "name": format!("Item {i}"), "mandatory": false })).collect();
        assert_eq!(request.post(&onboarding).json(&json!({ "items": many })).await.status_code(), 422);
        let items: Value = request.post(&onboarding).json(&json!({ "items": [{ "name": "Badge", "mandatory": true }] })).await.json();
        let item = items["pids"][0].as_str().unwrap().to_string();
        request.post(&format!("/api/onboarding-items/{item}/complete")).await.assert_status_ok();
        let again = request.post(&format!("/api/onboarding-items/{item}/complete")).await;
        assert_eq!(again.status_code(), 422, "{}", again.text());
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-T790: when a job last succeeded is kept, never moves back, and is on the metrics page.
async fn a_jobs_last_success_is_kept_and_reported() {
    use workforce_planning_management::scheduler::{last_successes, record_success};
    crate::requests::request_open(|request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let at = |second| jiff::Timestamp::from_second(second).unwrap();
        for second in [1_800_000_000, 1_800_000_060, 1_800_000_030] {
            record_success(pool, "test_job", at(second)).await.unwrap();
        }
        assert_eq!(
            last_successes(pool).await.unwrap()["test_job"],
            at(1_800_000_060)
        );
        let page = request.get("/metrics.prom").await.text();
        assert!(
            page.contains(
                "scheduled_job_last_success_timestamp_seconds{job=\"test_job\"} 1800000060"
            ),
            "{page}"
        );
        sqlx::query("DELETE FROM scheduled_jobs WHERE job = 'test_job'")
            .execute(pool)
            .await
            .unwrap();
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-T786: the gauges are what the database holds at the scrape, and a worker created directly counts as hired.
async fn the_metrics_count_the_workforce_when_read() {
    crate::requests::request_open(|request, ctx| async move {
        let read = |name: &'static str| {
            let request = &request;
            async move {
                let page = request.get("/metrics.prom").await;
                page.assert_status_ok();
                page.text()
                    .lines()
                    .find_map(|line| line.strip_prefix(name)?.trim().parse::<i64>().ok())
                    .unwrap_or_else(|| panic!("{name}"))
            }
        };
        let hired = read("worker_hired_total ").await;
        let active = read("workers_active ").await;
        let hiring = read("requisitions_open ").await;
        let pending = read("leave_pending ").await;
        let org = an_org();
        let worker = seed_worker!(&request, &org, "MT-1", None).await;
        assert_eq!(read("worker_hired_total ").await, hired + 1);
        assert_eq!(read("workers_active ").await, active, "onboarding is not active");
        activate!(&request, &worker).await;
        assert_eq!(read("workers_active ").await, active + 1);
        sqlx::query(
            "INSERT INTO requisitions (pid, organization_ref, department, job_title, headcount, status)
             VALUES (gen_random_uuid(), $1, 'd', 't', 1, 'interviewing'), (gen_random_uuid(), $1, 'd', 't', 1, 'draft')",
        )
        .bind(&org)
        .execute(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        assert_eq!(read("requisitions_open ").await, hiring + 1);
        request
            .post(&format!("/api/workers/{worker}/leave-requests"))
            .json(&json!({ "kind": "unpaid", "start_on": "2027-03-01", "end_on": "2027-03-01" }))
            .await
            .assert_status_ok();
        assert_eq!(read("leave_pending ").await, pending + 1);
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
#[allow(clippy::too_many_lines)] // one requisition, read top to bottom
// WPM-R324: the requisition is judged at the hire (its state, its headcount, two hires at once), a candidate has one live
// application for it, and the worker a hire makes obeys the rules of one created directly.
async fn a_hire_obeys_its_requisition_and_the_worker_rules() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let tag = uuid::Uuid::new_v4().simple().to_string();
        let opening = |headcount: i32| {
            let (request, org) = (&request, org.clone());
            async move {
                let made: Value = request
                    .post("/api/requisitions")
                    .json(&json!({ "organization_ref": org, "department": "engineering", "job_title": "Analyst", "headcount": headcount,
                                   "salary_min_minor": 3_000_000, "salary_max_minor": 4_000_000, "salary_currency": "GBP" }))
                    .await
                    .json();
                let pid = made["pid"].as_str().unwrap().to_string();
                request.post(&format!("/api/requisitions/{pid}/status")).json(&json!({ "to": "open" })).await.assert_status_ok();
                pid
            }
        };
        let candidate = || {
            let request = &request;
            async move {
                let made: Value = request
                    .post("/api/candidates")
                    .json(&json!({ "display_name": "Applicant", "email": "a@example.com", "source": "web", "person_ref": a_person() }))
                    .await
                    .json();
                made["pid"].as_str().unwrap().to_string()
            }
        };
        let apply = |requisition: &str, candidate: &str| {
            let (request, url) = (&request, format!("/api/requisitions/{requisition}/applications"));
            let body = json!({ "candidate_pid": candidate });
            async move { request.post(&url).json(&body).await }
        };
        // Someone with an offer for the requisition: the address that hires them.
        let offered = |requisition: String| {
            let (request, candidate, apply) = (&request, &candidate, &apply);
            async move {
                let application: Value = apply(&requisition, &candidate().await).await.json();
                let stage = format!("/api/applications/{}/stage", application["pid"].as_str().unwrap());
                for to in ["screened", "interviewing", "offer"] {
                    request.post(&stage).json(&json!({ "to": to })).await.assert_status_ok();
                }
                stage
            }
        };
        let hire = |stage: &str, extra: Value| {
            let (request, stage) = (&request, stage.to_string());
            let mut body = json!({ "to": "hired", "worker_number": format!("HR-{}", uuid::Uuid::new_v4().simple()) });
            for (k, v) in extra.as_object().unwrap() {
                body[k] = v.clone();
            }
            async move {
                let answer = request.post(&stage).json(&body).await;
                (answer.status_code().as_u16(), answer.text())
            }
        };

        // One live application for a candidate and requisition: a second is refused, one at the same moment too, and after a withdrawal
        // they may apply again.
        let one = opening(1).await;
        let person = candidate().await;
        let (a, b) = tokio::join!(apply(&one, &person), apply(&one, &person));
        let mut statuses = [a.status_code().as_u16(), b.status_code().as_u16()];
        statuses.sort_unstable();
        assert_eq!(statuses, [200, 422], "{} {}", a.text(), b.text());
        let first: Value = if a.status_code() == 200 { a.json() } else { b.json() };
        request
            .post(&format!("/api/applications/{}/stage", first["pid"].as_str().unwrap()))
            .json(&json!({ "to": "withdrawn" }))
            .await
            .assert_status_ok();
        assert_eq!(apply(&one, &person).await.status_code(), 200);

        // The worker rules hold at the hire, and nothing is stored when they fail.
        let stage = offered(one.clone()).await;
        for (extra, word) in [
            (json!({ "fte_percent": 150 }), "fte_percent"),
            (json!({ "fte_percent": 0 }), "fte_percent"),
            (json!({ "salary_minor": -1, "salary_currency": "GBP" }), "salary_minor"),
            (json!({ "salary_minor": 100 }), "salary_currency"),
            (json!({ "worker_number": " " }), "worker_number"),
        ] {
            let (status, text) = hire(&stage, extra.clone()).await;
            assert_eq!(status, 422, "{extra}: {text}");
            assert!(text.contains(word), "{extra}: {text}");
        }

        // One place: of two hires at once one is made, and a third finds the headcount used.
        let rival = offered(one.clone()).await;
        let late = offered(one.clone()).await;
        let (a, b) = tokio::join!(hire(&stage, json!({})), hire(&rival, json!({})));
        let mut statuses = [a.0, b.0];
        statuses.sort_unstable();
        assert_eq!(statuses, [200, 422], "{a:?} {b:?}");
        let (status, text) = hire(&late, json!({})).await;
        assert_eq!(status, 422, "{text}");
        assert!(text.contains("headcount is used"), "{text}");

        // A cancelled requisition hires nobody, and takes no application.
        let cancelled = opening(1).await;
        let stage = offered(cancelled.clone()).await;
        request.post(&format!("/api/requisitions/{cancelled}/status")).json(&json!({ "to": "cancelled" })).await.assert_status_ok();
        let (status, text) = hire(&stage, json!({})).await;
        assert_eq!(status, 422, "{text}");
        assert!(text.contains("not hiring"), "{text}");
        assert_eq!(apply(&cancelled, &candidate().await).await.status_code(), 422);

        // A change obeys them too: a salary with no currency is refused, and with one on record it keeps it.
        let worker = seed_worker!(&request, &org, format!("HR-{tag}"), None).await;
        let change = |body: Value| {
            let (request, url) = (&request, format!("/api/workers/{worker}"));
            async move { request.put(&url).json(&body).await.status_code().as_u16() }
        };
        for (body, expected) in [
            (json!({ "salary_minor": 3_000_000 }), 422),
            (json!({ "job_title": " " }), 422),
            (json!({ "fte_percent": 101 }), 422),
            (json!({ "salary_minor": 3_000_000, "salary_currency": "GBP" }), 200),
            (json!({ "salary_minor": 3_100_000 }), 200),
        ] {
            assert_eq!(change(body.clone()).await, expected, "{body}");
        }
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
#[allow(clippy::too_many_lines)] // one worker record, read top to bottom
// The worker record's refusals on hire and on restating, a retirement and a leave, and the benefit plan refusals.
async fn the_worker_record_refuses_what_cannot_be() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let tag = uuid::Uuid::new_v4().simple().to_string();
        let long = "x".repeat(500);
        let hire = |extra: Value| {
            let mut body = json!({ "person_ref": a_person(), "organization_ref": org, "worker_number": format!("WR-{tag}"),
                                   "display_name": "Record", "employment_type": "permanent", "department": "engineering",
                                   "job_title": "Engineer", "hired_on": "2026-01-05" });
            for (k, v) in extra.as_object().unwrap() {
                body[k] = v.clone();
            }
            body
        };
        for (extra, why) in [
            (json!({ "location": long }), "location too long"),
            (json!({ "salary_minor": -1, "salary_currency": "GBP" }), "negative salary"),
            (json!({ "salary_minor": 100 }), "salary with no currency"),
        ] {
            assert_eq!(request.post("/api/workers").json(&hire(extra)).await.status_code(), 422, "{why}");
        }

        // Restating: a blank name, a share outside 1 to 100, a long location and a negative salary are refused; a location
        // is set and the manager cleared.
        let worker = seed_worker!(&request, &org, format!("WR-{tag}-A"), None).await;
        let url = format!("/api/workers/{worker}");
        for (body, why) in [
            (json!({ "display_name": " " }), "blank name"),
            (json!({ "fte_percent": 0 }), "no share"),
            (json!({ "location": long }), "long location"),
            (json!({ "salary_minor": -5 }), "negative salary"),
        ] {
            assert_eq!(request.put(&url).json(&body).await.status_code(), 422, "{why}");
        }
        let set: Value = request.put(&url).json(&json!({ "location": "Cardiff", "clear_manager": true })).await.json();
        assert_eq!(set["location"], "Cardiff", "{set}");

        // Status: on leave and back, then offboarding into retirement.
        activate!(&request, &worker).await;
        for to in ["on_leave", "active", "offboarding", "retired"] {
            let r = request.post(&format!("{url}/status")).json(&json!({ "to": to })).await;
            assert_eq!(r.status_code(), 200, "{to}: {}", r.text());
        }

        // Benefits: a negative cost is refused; an enrolment ending before it starts, and a second one, are refused.
        let plan = |worker_cost: i64| {
            json!({ "name": format!("Plan {tag}"), "kind": "health", "provider": "Insurer",
                    "worker_cost_minor": worker_cost, "employer_cost_minor": 100, "currency": "GBP" })
        };
        assert_eq!(request.post("/api/benefit-plans").json(&plan(-1)).await.status_code(), 422);
        let made: Value = request.post("/api/benefit-plans").json(&plan(50)).await.json();
        let member = seed_worker!(&request, &org, format!("WR-{tag}-B"), None).await;
        let enroll = format!("/api/workers/{member}/benefit-enrollments");
        let reversed = json!({ "plan_pid": made["pid"], "starts_on": "2026-06-01", "ends_on": "2026-01-01" });
        assert_eq!(request.post(&enroll).json(&reversed).await.status_code(), 422);
        let good = json!({ "plan_pid": made["pid"], "starts_on": "2026-06-01" });
        let first = request.post(&enroll).json(&good).await;
        assert_eq!(first.status_code(), 200, "{}", first.text());
        assert_eq!(request.post(&enroll).json(&good).await.status_code(), 422, "already enrolled");
    })
    .await;
}

/// WPM-R292, WPM-D234, WPM-D235, WPM-T650: append-only requisition status history, optional stages
/// (`proposed`, `funded`, `evaluating`), `funded` post-funding requirement, stage durations, and
/// pipeline measures with the cancelled opposite beside funded time.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
#[allow(clippy::too_many_lines)]
async fn requisition_status_history_tracks_moves_and_pipeline_measures() {
    unsafe {
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_REQUISITION_OPTIONAL_STAGES",
            "true",
        );
    }
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let make_req = |title: &str| {
            let request = &request;
            let org = org.clone();
            let title = title.to_string();
            async move {
                let res: Value = request
                    .post("/api/requisitions")
                    .json(&json!({
                        "organization_ref": org,
                        "department": "engineering",
                        "job_title": title,
                        "headcount": 2,
                        "salary_min_minor": 4_000_000,
                        "salary_max_minor": 5_000_000,
                        "salary_currency": "GBP",
                    }))
                    .await
                    .json();
                res["pid"].as_str().unwrap().to_string()
            }
        };

        let r1 = make_req("Lead Engineer").await;
        // With optional stages on, jumping draft -> open is refused naming the current stage.
        let jump = request
            .post(&format!("/api/requisitions/{r1}/status"))
            .json(&json!({ "to": "open" }))
            .await;
        assert_eq!(jump.status_code(), 422);
        assert!(jump.text().contains("draft"));

        // draft -> proposed -> draft (return needs a reason) -> proposed -> funded (needs confirmer with no post) -> open.
        request
            .post(&format!("/api/requisitions/{r1}/status"))
            .json(&json!({ "to": "proposed", "role": "hiring_manager", "decide_by": "2027-01-15" }))
            .await
            .assert_status_ok();
        assert_eq!(
            request
                .post(&format!("/api/requisitions/{r1}/status"))
                .json(&json!({ "to": "draft" }))
                .await
                .status_code(),
            422,
            "return requires a closed-list reason when optional stages are on"
        );
        request
            .post(&format!("/api/requisitions/{r1}/status"))
            .json(&json!({ "to": "draft", "role": "finance_panel", "reason": "scope_change" }))
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/requisitions/{r1}/status"))
            .json(&json!({ "to": "proposed", "role": "hiring_manager" }))
            .await
            .assert_status_ok();
        assert_eq!(
            request
                .post(&format!("/api/requisitions/{r1}/status"))
                .json(&json!({ "to": "funded" }))
                .await
                .status_code(),
            422,
            "unlinked requisition needs funding_confirmed_by"
        );
        request
            .post(&format!("/api/requisitions/{r1}/status"))
            .json(&json!({ "to": "funded", "role": "finance", "funding_confirmed_by": "Finance Director" }))
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/requisitions/{r1}/status"))
            .json(&json!({ "to": "open", "role": "recruiter" }))
            .await
            .assert_status_ok();

        // Append-only trigger refuses updates and deletes on requisition_status_moves.
        let pool = workforce_planning_management::db::pool(&ctx);
        let update_refused = sqlx::query("UPDATE requisition_status_moves SET to_state = 'open' WHERE requisition_pid = $1")
            .bind(uuid::Uuid::parse_str(&r1).unwrap())
            .execute(pool)
            .await;
        assert!(update_refused.is_err(), "history table must be append-only");

        let history: Value = request.get(&format!("/api/requisitions/{r1}/history")).await.json();
        assert_eq!(history["moves"].as_array().unwrap().len(), 6);
        assert_eq!(history["timing"]["unit"], "calendar_days");
        assert!(history["timing"]["total_calendar_days"].is_number());

        // Second requisition: proposed -> funded -> cancelled (opposite beside funded time, WPM-D235).
        let r2 = make_req("Staff Analyst").await;
        request
            .post(&format!("/api/requisitions/{r2}/status"))
            .json(&json!({ "to": "proposed" }))
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/requisitions/{r2}/status"))
            .json(&json!({ "to": "funded", "funding_confirmed_by": "CFO" }))
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/requisitions/{r2}/status"))
            .json(&json!({ "to": "cancelled", "reason": "budget_change" }))
            .await
            .assert_status_ok();

        let metrics: Value = request
            .get(&format!("/api/requisitions/pipeline-metrics?organization={org}"))
            .await
            .json();
        assert_eq!(metrics["unit"], "calendar_days");
        assert_eq!(metrics["funded_unfilled_by_stage"]["open"]["requisitions"], 1);
        assert_eq!(metrics["funded_unfilled_by_stage"]["open"]["headcount"], 2);
        assert_eq!(metrics["returns_by_stage"]["proposed"]["scope_change"], 1);
        assert_eq!(metrics["cancelled"], 1);
        assert_eq!(metrics["cancelled_from_funded"], 1);
    })
    .await;
    unsafe {
        std::env::remove_var("WORKFORCE_PLANNING_MANAGEMENT_REQUISITION_OPTIONAL_STAGES");
    }
}

/// A stored row's surrogate `id` and its `deleted_at` are the database's own business: no answer carries either (WPM-T252).
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
#[allow(clippy::too_many_lines)] // one seeded record of each kind, then every read of them
async fn no_answer_carries_a_rows_internal_id_or_deletion_mark() {
    fn internal_keys(value: &Value, at: &str, found: &mut Vec<String>) {
        match value {
            Value::Object(fields) => {
                for (key, inner) in fields {
                    if key == "deleted_at" || (key == "id" && inner.is_i64()) {
                        found.push(format!("{at}.{key}"));
                    }
                    internal_keys(inner, &format!("{at}.{key}"), found);
                }
            }
            Value::Array(items) => items
                .iter()
                .for_each(|inner| internal_keys(inner, at, found)),
            _ => {}
        }
    }
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "ID-1", None).await;
        activate!(&request, &worker).await;
        let other = seed_worker!(&request, &org, "ID-2", None).await;
        activate!(&request, &other).await;
        let made = |path: String, body: Value| {
            let request = &request;
            async move {
                let answer = request.post(&path).json(&body).await;
                assert_eq!(answer.status_code(), 200, "{path}: {}", answer.text());
                answer.json::<Value>()
            }
        };
        let cycle = made("/api/review-cycles".into(), json!({ "name": "Ids", "period_start": "2026-01-01", "period_end": "2026-12-31" })).await;
        let review = made(format!("/api/review-cycles/{}/reviews", cycle["pid"].as_str().unwrap()), json!({ "worker_pid": worker, "reviewer_ref": format!("worker:{other}") })).await;
        let review = review["pid"].as_str().unwrap().to_string();
        made(format!("/api/reviews/{review}/feedback"), json!({ "author_ref": format!("worker:{other}"), "content": "Clear notes." })).await;
        made(format!("/api/reviews/{review}/goals"), json!({ "title": "Ship", "weight_percent": 100 })).await;
        made("/api/benefit-plans".into(), json!({ "name": format!("Ids {worker}"), "kind": "health", "provider": "Insurer", "worker_cost_minor": 1, "employer_cost_minor": 1, "currency": "GBP" })).await;
        made("/api/succession-plans".into(), json!({ "role_title": "Lead", "department": "engineering", "criticality": 5, "incumbent_pid": worker })).await;
        made(format!("/api/workers/{worker}/onboarding"), json!({ "items": [{ "name": "Badge" }] })).await;
        let mentorship = made("/api/mentorships".into(), json!({ "mentor_pid": other, "mentee_pid": worker, "focus": "Ids" })).await;
        let instrument = made("/api/assessment-instruments".into(), json!({ "name": format!("Ids {worker}"), "category": "cognitive", "scales": [] })).await;
        let sitting = made("/api/assessments".into(), json!({ "instrument_pid": instrument["pid"], "subject_kind": "worker", "subject_pid": worker })).await;

        let mut found = Vec::new();
        for path in [
            "/api/workers".to_string(),
            format!("/api/workers/{worker}"),
            format!("/api/workers/{worker}/reviews"),
            format!("/api/reviews/{review}"),
            "/api/benefit-plans".to_string(),
            "/api/succession-plans/gaps".to_string(),
            format!("/api/workers/{worker}/onboarding"),
            format!("/api/mentorships/{}", mentorship["pid"].as_str().unwrap()),
            format!("/api/assessments/{}", sitting["pid"].as_str().unwrap()),
            format!("/api/workers/{worker}/assessment-profile"),
        ] {
            let answer = request.get(&path).await;
            assert_eq!(answer.status_code(), 200, "{path}: {}", answer.text());
            internal_keys(&answer.json::<Value>(), &path, &mut found);
        }
        let updated = request.put(&format!("/api/workers/{worker}")).json(&json!({ "job_title": "Engineer II" })).await;
        internal_keys(&updated.json::<Value>(), "PUT worker", &mut found);
        let moved = made(format!("/api/workers/{worker}/status"), json!({ "to": "on_leave" })).await;
        internal_keys(&moved, "status", &mut found);
        found.sort();
        found.dedup();
        assert!(found.is_empty(), "{found:#?}");
    })
    .await;
}
