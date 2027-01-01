//! Request tests for what the workforce analysis, the allocation signals, the internal-first check and the capacity records
//! answer (WPM-R100, WPM-R256, WPM-R258, WPM-R259, WPM-R260; WPM-T866–T872).

use axum::http::{HeaderName, HeaderValue};
use serde_json::{Value, json};
use serial_test::serial;
use uuid::Uuid;

use super::{activate, an_org};

/// One worker row, written directly: the figures under test are read from the table.
struct Seed<'a> {
    department: &'a str,
    job_title: &'a str,
    fte_percent: i32,
    salary: Option<(i64, &'a str)>,
    terminated_on: Option<&'a str>,
}

impl Default for Seed<'_> {
    fn default() -> Self {
        Self {
            department: "Nursing",
            job_title: "Analyst",
            fte_percent: 100,
            salary: None,
            terminated_on: None,
        }
    }
}

async fn seed(db: &sqlx::PgPool, org: &str, w: Seed<'_>) -> Uuid {
    let pid = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO workers (pid, person_ref, organization_ref, worker_number, display_name, status, employment_type,
                              fte_percent, department, job_title, salary_minor, salary_currency, hired_on, terminated_on)
         VALUES ($1, $2, $3, $4, 'Worker', 'active', 'permanent', $5, $6, $7, $8, $9, '2026-01-01', $10::date)",
    )
    .bind(pid)
    .bind(format!("person:{}", Uuid::new_v4()))
    .bind(org)
    .bind(format!("AS-{}", pid.simple()))
    .bind(w.fte_percent)
    .bind(w.department)
    .bind(w.job_title)
    .bind(w.salary.map(|s| s.0))
    .bind(w.salary.map(|s| s.1))
    .bind(w.terminated_on)
    .execute(db)
    .await
    .expect("seed worker");
    pid
}

async fn seed_position(
    db: &sqlx::PgPool,
    org: &str,
    cost_centre: &str,
    state: &str,
    holder: Option<Uuid>,
) {
    sqlx::query(
        "INSERT INTO positions (pid, organization_ref, cost_centre, title, budget_fte_percent, funding_kind, state,
                                holder_worker_pid)
         VALUES ($1, $2, $3, 'Analyst', 100, 'core', $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(org)
    .bind(cost_centre)
    .bind(state)
    .bind(holder)
    .execute(db)
    .await
    .expect("seed position");
}

async fn analyse(request: &axa_test::TestServer, body: Value) -> Value {
    let response = request.post("/api/analysis/workforce").json(&body).await;
    assert_eq!(response.status_code(), 200, "{}", response.text());
    response.json()
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn analysis_cost_names_its_currency_and_is_unknown_across_two() {
    crate::requests::request_open(|request, ctx| async move {
        let db = workforce_planning_management::db::pool(&ctx);
        let org = an_org();
        for _ in 0..10 {
            seed(db, &org, Seed { department: "Home", salary: Some((1_200_000, "GBP")), ..Seed::default() }).await;
        }
        let query = json!({ "organization": org, "dimensions": ["organizational_unit"], "measures": ["headcount", "cost"],
                            "cost_basis": "salary" });
        let one = analyse(&request, query.clone()).await;
        assert_eq!(one["currency"], "GBP", "{one}");
        assert_eq!(one["grand_total"]["cost_minor"]["value"], 12_000_000, "{one}");

        for _ in 0..10 {
            seed(db, &org, Seed { department: "Away", salary: Some((3_000_000, "JPY")), ..Seed::default() }).await;
        }
        let two = analyse(&request, query).await;
        assert_eq!(two["currency"], Value::Null, "{two}");
        assert_eq!(two["grand_total"]["cost_minor"]["status"], "unknown", "{two}");
        for cell in two["cells"].as_array().expect("cells") {
            assert_eq!(cell["measures"]["cost_minor"]["status"], "unknown", "{two}");
        }
        // Filtered to one currency's people, the cost is known again.
        let home = analyse(
            &request,
            json!({ "organization": org, "dimensions": ["organizational_unit"], "measures": ["cost"],
                    "cost_basis": "salary", "filters": { "organizational_unit": "Home" } }),
        )
        .await;
        assert_eq!(home["currency"], "GBP", "{home}");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn analysis_vacancy_is_unknown_where_a_post_cannot_be_placed() {
    crate::requests::request_open(|request, ctx| async move {
        let db = workforce_planning_management::db::pool(&ctx);
        let org = an_org();
        let mut first = None;
        for _ in 0..12 {
            let pid = seed(db, &org, Seed { fte_percent: 50, ..Seed::default() }).await;
            first.get_or_insert(pid);
        }
        seed_position(db, &org, "CC1", "open", None).await;
        seed_position(db, &org, "CC2", "filled", first).await;

        let by_unit = analyse(&request, json!({ "organization": org, "dimensions": ["organizational_unit"], "measures": ["vacancy"] })).await;
        for cell in by_unit["cells"].as_array().expect("cells") {
            if cell["key"] == json!(["Nursing"]) {
                assert_eq!(cell["measures"]["vacancy_centi"]["status"], "unknown", "{by_unit}");
            }
        }
        // The part-filled post counts what is not held, as the establishment does.
        assert_eq!(by_unit["grand_total"]["vacancy_centi"]["value"], 150, "{by_unit}");

        let filtered = analyse(
            &request,
            json!({ "organization": org, "dimensions": ["cost_centre"], "measures": ["vacancy"],
                    "filters": { "organizational_unit": "Nursing" } }),
        )
        .await;
        assert_eq!(filtered["grand_total"]["vacancy_centi"]["status"], "unknown", "{filtered}");

        let past = analyse(
            &request,
            json!({ "organization": org, "dimensions": ["cost_centre"], "measures": ["vacancy"], "as_of": "2026-06-01" }),
        )
        .await;
        assert_eq!(past["grand_total"]["vacancy_centi"]["status"], "unknown", "{past}");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn analysis_does_not_count_a_leaver_on_their_first_day_out() {
    crate::requests::request_open(|request, ctx| async move {
        let db = workforce_planning_management::db::pool(&ctx);
        let org = an_org();
        for _ in 0..10 {
            seed(db, &org, Seed::default()).await;
        }
        seed(db, &org, Seed { terminated_on: Some("2026-06-01"), ..Seed::default() }).await;
        let table = analyse(
            &request,
            json!({ "organization": org, "dimensions": ["organizational_unit"], "measures": ["headcount"], "as_of": "2026-06-01" }),
        )
        .await;
        assert_eq!(table["grand_total"]["headcount"]["value"], 10, "{table}");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn analysis_post_grade_cost_needs_the_posts_own_recorded_point() {
    crate::requests::request_open(|request, ctx| async move {
        let db = workforce_planning_management::db::pool(&ctx);
        let org = an_org();
        for _ in 0..10 {
            let pid = seed(db, &org, Seed::default()).await;
            // The holder has a band and step of their own; the assignment carries no grade.
            sqlx::query(
                "INSERT INTO worker_pay_positions (worker_pid, scale_id, band, step, step_since)
                 VALUES ($1, 'national-2026-27', '5', 3, '2026-01-01')",
            )
            .bind(pid)
            .execute(db)
            .await
            .expect("pay position");
        }
        let table = analyse(
            &request,
            json!({ "organization": org, "dimensions": ["organizational_unit"], "measures": ["cost"], "cost_basis": "post_grade" }),
        )
        .await;
        assert_eq!(table["grand_total"]["cost_minor"]["status"], "unknown", "{table}");
    })
    .await;
}

async fn make_pool(request: &axa_test::TestServer, org: &str, name: &str) -> String {
    let pool: Value = request
        .post("/api/skill-pools")
        .json(&json!({ "organization_ref": org, "name": name, "operations_reservation_bp": 0 }))
        .await
        .json();
    pool["pid"].as_str().expect("pool pid").to_string()
}

async fn add_member(request: &axa_test::TestServer, pool: &str, body: Value) {
    request
        .post(&format!("/api/skill-pools/{pool}/members"))
        .json(&body)
        .await
        .assert_status_ok();
}

async fn make_role(request: &axa_test::TestServer, title: &str) -> String {
    let role: Value = request
        .post("/api/role-profiles")
        .json(&json!({ "job_title": title }))
        .await
        .json();
    role["pid"].as_str().expect("role pid").to_string()
}

async fn make_skill(request: &axa_test::TestServer, name: &str) -> String {
    let skill: Value = request
        .post("/api/skills")
        .json(&json!({ "name": name, "category": "technical" }))
        .await
        .json();
    skill["pid"].as_str().expect("skill pid").to_string()
}

/// An active worker with a job title and, optionally, a skill at a level.
async fn person(
    request: &axa_test::TestServer,
    org: &str,
    title: &str,
    fte_percent: i32,
    skill: Option<(&str, i32)>,
) {
    let worker: Value = request
        .post("/api/workers")
        .json(&json!({
            "person_ref": crate::requests::a_person(), "organization_ref": org,
            "worker_number": format!("AS-{}", Uuid::new_v4().simple()), "display_name": "Worker",
            "employment_type": "permanent", "department": "data", "job_title": title,
            "hired_on": "2025-01-01", "fte_percent": fte_percent,
        }))
        .await
        .json();
    let pid = worker["pid"].as_str().expect("worker pid");
    activate!(request, pid).await;
    if let Some((skill, level)) = skill {
        request
            .put(&format!("/api/workers/{pid}/skills"))
            .json(&json!({ "skill_pid": skill, "proficiency": level }))
            .await
            .assert_status_ok();
    }
}

/// An active claim on a pool for a month.
async fn claim(
    request: &axa_test::TestServer,
    org: &str,
    pool: &str,
    source: &str,
    month: &str,
    fte_centi: i64,
) {
    request
        .put("/api/programme-demands")
        .json(&json!({ "programme_ref": source, "pool_pid": pool, "month": month, "fte_centi": fte_centi }))
        .await
        .assert_status_ok();
    request
        .post("/api/capacity/start-decisions")
        .json(&json!({ "organization_ref": org, "programme_ref": source, "decision": "proceed", "reason": "test" }))
        .await
        .assert_status_ok();
}

fn a_source(kind: &str) -> String {
    format!("{kind}:{}", Uuid::new_v4().simple())
}

async fn signals(request: &axa_test::TestServer, org: &str) -> Value {
    request
        .get(&format!(
            "/api/capacity/signals?organization={org}&from=2027-01-01&months=1"
        ))
        .await
        .json()
}

fn cell_of<'a>(signals: &'a Value, pool: &str) -> &'a Value {
    &signals["pools"]
        .as_array()
        .expect("pools")
        .iter()
        .find(|p| p["pool_pid"] == pool)
        .expect("the pool")["cells"][0]
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn reallocation_does_not_move_people_the_receiving_pool_already_counts() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let tag = Uuid::new_v4().simple().to_string();
        let skill = make_skill(&request, &format!("Skill {tag}")).await;
        let title = format!("Data Engineer {tag}");
        let role = make_role(&request, &title).await;
        person(&request, &org, &title, 100, Some((&skill, 4))).await;
        let over = make_pool(&request, &org, &format!("A {tag}")).await;
        let donor = make_pool(&request, &org, &format!("B {tag}")).await;
        add_member(
            &request,
            &over,
            json!({ "skill_pid": skill, "min_proficiency": 3 }),
        )
        .await;
        add_member(&request, &donor, json!({ "role_profile_pid": role })).await;
        claim(
            &request,
            &org,
            &over,
            &a_source("programme"),
            "2027-01-01",
            150,
        )
        .await;
        claim(
            &request,
            &org,
            &donor,
            &a_source("programme"),
            "2027-01-01",
            10,
        )
        .await;

        let found = signals(&request, &org).await;
        assert_eq!(cell_of(&found, &donor)["status"], "slack", "{found}");
        assert_eq!(found["reallocation_suggestions"], json!([]), "{found}");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn slack_leaves_a_critical_floor_in_place_and_needs_a_claim_that_month() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let tag = Uuid::new_v4().simple().to_string();
        let title = format!("Engineer {tag}");
        let role = make_role(&request, &title).await;
        for _ in 0..5 {
            person(&request, &org, &title, 100, None).await;
        }
        let floored = make_pool(&request, &org, &format!("A {tag}")).await;
        let quiet = make_pool(&request, &org, &format!("B {tag}")).await;
        add_member(&request, &floored, json!({ "role_profile_pid": role })).await;
        add_member(&request, &quiet, json!({ "role_profile_pid": role })).await;
        request
            .put("/api/service-floors")
            .json(&json!({ "service_ref": a_source("service"), "pool_pid": floored, "critical": true, "minimum_fte_centi": 400 }))
            .await
            .assert_status_ok();
        claim(&request, &org, &floored, &a_source("programme"), "2027-01-01", 100).await;
        // The quiet pool's only claim ended long ago.
        request
            .put("/api/programme-demands")
            .json(&json!({ "programme_ref": a_source("programme"), "pool_pid": quiet, "month": "2025-01-01",
                           "fte_centi": 100, "status": "closed" }))
            .await
            .assert_status_ok();

        let found = signals(&request, &org).await;
        assert_eq!(cell_of(&found, &floored)["status"], "no_slack", "{found}");
        assert_eq!(cell_of(&found, &quiet)["status"], "unknown", "{found}");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn the_reason_rule_uses_the_organizations_threshold_and_records_it() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let tag = Uuid::new_v4().simple().to_string();
        let title = format!("Engineer {tag}");
        let role = make_role(&request, &title).await;
        person(&request, &org, &title, 100, None).await;
        person(&request, &org, &title, 100, None).await;
        let pool = make_pool(&request, &org, &format!("A {tag}")).await;
        add_member(&request, &pool, json!({ "role_profile_pid": role })).await;
        claim(&request, &org, &pool, &a_source("programme"), "2027-01-01", 50).await;

        let body = json!({ "organization_ref": org, "kind": "partner_request", "pool_pid": pool, "month": "2027-01-01",
                           "requested_fte_centi": 100, "decision": "proceed", "slack_threshold_bp": 1 });
        let refused = request.post("/api/capacity/internal-first/decisions").json(&body).await;
        assert_eq!(refused.status_code(), 422, "{}", refused.text());

        let settings: Value = request
            .put("/api/capacity/settings")
            .json(&json!({ "organization_ref": org, "slack_threshold_bp": 2000 }))
            .await
            .json();
        assert_eq!(settings["slack_threshold_bp"], 2000, "{settings}");
        // 50 of 200 is 25%, not under 20%: no slack, so no reason is needed, and the row says what it was judged by.
        let decided: Value = request.post("/api/capacity/internal-first/decisions").json(&body).await.json();
        assert_eq!(decided["slack_threshold_bp"], 2000, "{decided}");
        let listed: Value = request
            .get(&format!("/api/capacity/internal-first/decisions?organization={org}"))
            .await
            .json();
        assert_eq!(listed[0]["slack_threshold_bp"], 2000, "{listed}");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
#[allow(clippy::too_many_lines)]
async fn internal_first_matches_by_role_counts_a_person_once_and_says_when_it_cannot_tell() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let tag = Uuid::new_v4().simple().to_string();
        let title = format!("Engineer {tag}");
        // A role with no skill requirements at all.
        let role = make_role(&request, &title).await;
        person(&request, &org, &title, 100, None).await;
        let one = make_pool(&request, &org, &format!("A {tag}")).await;
        let two = make_pool(&request, &org, &format!("B {tag}")).await;
        add_member(&request, &one, json!({ "role_profile_pid": role })).await;
        add_member(&request, &two, json!({ "role_profile_pid": role })).await;
        claim(&request, &org, &one, &a_source("programme"), "2027-01-01", 10).await;
        claim(&request, &org, &two, &a_source("programme"), "2027-01-01", 10).await;

        let base = format!(
            "/api/capacity/internal-first?organization={org}&kind=contractor_requisition&requested_fte_centi=100"
        );
        let by_role: Value = request.get(&format!("{base}&month=2027-01-01&role_profile_pid={role}")).await.json();
        // Each pool has 0.90 free, and it is the same one person in both.
        assert_eq!(by_role["check"]["total_matching_slack_centi"], 100, "{by_role}");
        assert_eq!(by_role["check"]["standing"], "slack", "{by_role}");
        assert_eq!(by_role["check"]["reason_required"], true, "{by_role}");

        // A month nothing is recorded for: the check cannot tell, and does not say zero.
        let unknown: Value = request.get(&format!("{base}&month=2027-03-01&role_profile_pid={role}")).await.json();
        assert_eq!(unknown["check"]["standing"], "unknown", "{unknown}");
        assert_eq!(unknown["check"]["total_matching_slack_centi"], Value::Null, "{unknown}");
        let decided: Value = request
            .post("/api/capacity/internal-first/decisions")
            .json(&json!({ "organization_ref": org, "kind": "contractor_requisition", "role_profile_pid": role,
                           "month": "2027-03-01", "requested_fte_centi": 100, "decision": "proceed" }))
            .await
            .json();
        assert_eq!(decided["matched_slack_centi"], Value::Null, "{decided}");

        // A pool of another organization, and a role that does not exist, are refused.
        let elsewhere = make_pool(&request, &an_org(), &format!("C {tag}")).await;
        let foreign = request.get(&format!("{base}&month=2027-01-01&pool_pid={elsewhere}")).await;
        assert_eq!(foreign.status_code(), 422, "{}", foreign.text());
        let nobody = request
            .get(&format!("{base}&month=2027-01-01&role_profile_pid={}", Uuid::new_v4()))
            .await;
        assert_eq!(nobody.status_code(), 422, "{}", nobody.text());
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn a_floor_conflict_is_unknown_while_a_partner_has_not_answered() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let tag = Uuid::new_v4().simple().to_string();
        let title = format!("Engineer {tag}");
        let role = make_role(&request, &title).await;
        person(&request, &org, &title, 100, None).await;
        let pool = make_pool(&request, &org, &format!("A {tag}")).await;
        add_member(&request, &pool, json!({ "role_profile_pid": role })).await;
        request
            .put("/api/service-floors")
            .json(&json!({ "service_ref": a_source("service"), "pool_pid": pool, "critical": true, "minimum_fte_centi": 80 }))
            .await
            .assert_status_ok();
        claim(&request, &org, &pool, &a_source("programme"), "2027-01-01", 120).await;
        // The partner has answered for another month only.
        request
            .put("/api/partner-commitments")
            .json(&json!({ "partner_ref": format!("organization:{}", Uuid::new_v4()), "pool_pid": pool,
                           "month": "2027-02-01", "fte_centi": 100, "status": "committed" }))
            .await
            .assert_status_ok();

        let view: Value = request
            .get(&format!("/api/capacity?organization={org}&from=2027-01-01&months=1"))
            .await
            .json();
        assert_eq!(view["pools"][0]["cells"][0]["floor_unknown"], true, "{view}");
        let found = signals(&request, &org).await;
        let conflict = &found["critical_conflicts"][0];
        assert_eq!(conflict["standing"], "unknown", "{found}");
        assert_eq!(conflict["shortfall_centi"], Value::Null, "{found}");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn a_pools_reservation_is_not_lowered_under_its_service_slices_and_references_are_trimmed() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let tag = Uuid::new_v4().simple().to_string();
        let name = format!("A {tag}");
        let pool: Value = request
            .post("/api/skill-pools")
            .json(&json!({ "organization_ref": org, "name": name, "operations_reservation_bp": 4000 }))
            .await
            .json();
        let pool = pool["pid"].as_str().expect("pool pid").to_string();
        request
            .put(&format!("/api/skill-pools/{pool}/service-reservations"))
            .json(&json!({ "slices": [{ "service_ref": a_source("service"), "reservation_bp": 3000 }] }))
            .await
            .assert_status_ok();
        let lowered = request
            .put(&format!("/api/skill-pools/{pool}"))
            .json(&json!({ "name": name, "operations_reservation_bp": 2000 }))
            .await;
        assert_eq!(lowered.status_code(), 422, "{}", lowered.text());
        request
            .get(&format!("/api/skill-pools/{pool}/service-reservations"))
            .await
            .assert_status_ok();

        let source = a_source("service");
        request
            .put("/api/programme-demands")
            .json(&json!({ "programme_ref": format!("  {source} "), "pool_pid": pool, "month": "2027-01-01", "fte_centi": 10 }))
            .await
            .assert_status_ok();
        let listed: Value = request.get(&format!("/api/programme-demands?pool={pool}")).await.json();
        assert_eq!(listed[0]["programme_ref"], source.as_str(), "{listed}");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn a_typed_actual_names_a_demand_source_and_a_correction_keeps_the_old_figure_in_the_audit() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let tag = Uuid::new_v4().simple().to_string();
        let pool = make_pool(&request, &org, &format!("A {tag}")).await;
        let person_ref = request
            .put("/api/capacity/actuals")
            .json(&json!({ "pool_pid": pool, "source_ref": crate::requests::a_person(), "month": "2027-01-01", "actual_fte_centi": 10 }))
            .await;
        assert_eq!(person_ref.status_code(), 422, "{}", person_ref.text());

        let source = a_source("programme");
        let mut pid = String::new();
        for fte in [250, 90] {
            let written: Value = request
                .put("/api/capacity/actuals")
                .json(&json!({ "pool_pid": pool, "source_ref": source, "month": "2027-01-01", "actual_fte_centi": fte }))
                .await
                .json();
            pid = written["pid"].as_str().expect("pid").to_string();
        }
        let snapshot: Value = sqlx::query_scalar(
            "SELECT snapshot FROM audit_logs WHERE entity = 'pool_actual' AND entity_pid = $1 ORDER BY id DESC LIMIT 1",
        )
        .bind(Uuid::parse_str(&pid).expect("uuid"))
        .fetch_one(workforce_planning_management::db::pool(&ctx))
        .await
        .expect("audit row");
        assert_eq!(snapshot["previous"]["actual_fte_centi"], 250, "{snapshot}");
        assert_eq!(snapshot["actual_fte_centi"], 90, "{snapshot}");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn an_adverse_impact_answer_is_not_kept_for_an_idempotency_key() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let label = format!("cohort_{}", Uuid::new_v4().simple());
        let observations: Vec<Value> = (0..10).map(|i| json!({ "group": label, "favourable": i < 8 })).collect();
        let key = Uuid::new_v4().simple().to_string();
        let response = request
            .post("/api/equality-impact/adverse-impact")
            .add_header(
                HeaderName::from_static("idempotency-key"),
                HeaderValue::from_str(&key).expect("header"),
            )
            .json(&json!({ "score_id": "S1", "organization_ref": org, "declared_groups": [label], "observations": observations }))
            .await;
        assert_eq!(response.status_code(), 200, "{}", response.text());
        assert!(response.text().contains(&label));
        let kept: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM idempotency_keys WHERE position(convert_to($1, 'UTF8') IN response_body) > 0",
        )
        .bind(&label)
        .fetch_one(workforce_planning_management::db::pool(&ctx))
        .await
        .expect("count");
        assert_eq!(kept, 0, "the group label is in a kept response");
    })
    .await;
}
