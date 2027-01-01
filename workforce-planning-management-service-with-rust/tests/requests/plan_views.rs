//! The plan forecast and cost views count the employed workforce in groups (WPM-D95): the answers for a
//! department with every kind of person in it, pinned so that how they are counted can change.

use serde_json::{Value, json};
use serial_test::serial;

use super::an_org;

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
#[allow(clippy::too_many_lines)] // one seeded department, both views
async fn plan_views_count_every_kind_of_person_once() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let tag = uuid::Uuid::new_v4().simple().to_string();
        let dept = format!("ops-{tag}");
        let skill: Value = request
            .post("/api/skills")
            .json(&json!({ "name": format!("Plan-Skill {tag}"), "category": "technical" }))
            .await
            .json();
        let profile: Value = request
            .post("/api/role-profiles")
            .json(&json!({ "job_title": format!("Operator {tag}") }))
            .await
            .json();
        request
            .put(&format!("/api/role-profiles/{}/requirements", profile["pid"].as_str().unwrap()))
            .json(&json!({ "skill_pid": skill["pid"], "min_proficiency": 3, "importance": "critical" }))
            .await
            .assert_status_ok();
        // (type, fte, salary, currency, hired, skill level)
        let people = [
            ("permanent", 100, 3_000_000, "GBP", "2026-01-05", Some(4)),
            ("permanent", 100, 3_200_000, "GBP", "2026-01-05", Some(3)),
            ("permanent", 50, 2_000_000, "GBP", "2026-01-05", Some(2)),
            ("fixed_term", 100, 3_000_000, "GBP", "2026-01-05", Some(5)), // ends 2027-03-31
            ("contractor", 80, 4_000_000, "GBP", "2026-01-05", None), // ends 2027-12-31
            ("permanent", 100, 9_000_000, "USD", "2026-01-05", Some(3)),
            ("permanent", 100, 3_000_000, "GBP", "2026-01-05", Some(5)), // left in June 2026
            ("permanent", 100, 3_000_000, "GBP", "2030-01-01", Some(5)), // not yet started
        ];
        let mut who = Vec::new();
        for (n, (kind, fte, salary, currency, hired, level)) in people.iter().enumerate() {
            let created: Value = request
                .post("/api/workers")
                .json(&json!({
                    "person_ref": super::a_person(), "organization_ref": org,
                    "worker_number": format!("PV-{tag}-{n}"), "display_name": format!("Test Worker PV-{n}"),
                    "employment_type": kind, "fte_percent": fte, "department": dept, "job_title": "Operator",
                    "salary_minor": salary, "salary_currency": currency, "hired_on": hired,
                    "engagement_ends_on": match *kind { "fixed_term" => Some("2027-03-31"), "contractor" => Some("2027-12-31"), _ => None },
                }))
                .await
                .json();
            let pid = created["pid"].as_str().unwrap_or_else(|| panic!("{created}")).to_string();
            super::activate!(&request, &pid).await;
            if let Some(level) = level {
                request
                    .put(&format!("/api/workers/{pid}/skills"))
                    .json(&json!({ "skill_pid": skill["pid"], "proficiency": level }))
                    .await
                    .assert_status_ok();
            }
            who.push(pid);
        }
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "UPDATE workers SET terminated_on = '2026-06-30' WHERE pid = '{}';
             INSERT INTO conversion_plans (pid, worker_pid, intent, target_on, status)
               VALUES (gen_random_uuid(), '{}', 'convert', '2027-01-31', 'proposed');
             INSERT INTO conversion_plans (pid, worker_pid, intent, target_on, status)
               VALUES (gen_random_uuid(), '{}', 'convert', '2027-01-31', 'approved');",
            who[6], who[3], who[4]))).execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();

        let plan: Value = request
            .post("/api/workforce-plans")
            .json(&json!({ "name": format!("Views {tag}"), "organization_ref": org,
                           "horizon_start": "2026-01-01", "horizon_end": "2027-12-31",
                           "attrition_bp": 0, "on_cost_bp": 0 }))
            .await
            .json();
        let pid = plan["pid"].as_str().unwrap();
        request
            .put(&format!("/api/workforce-plans/{pid}/demand-lines"))
            .json(&json!({ "department": dept, "role_profile_pid": profile["pid"],
                           "target_on": "2027-06-30", "target_headcount": 9 }))
            .await
            .assert_status_ok();

        // WPM-T722: the list carries each plan's planned headcount, and on request its lines, so a screen that shows
        // every plan asks once. A plan with no line has no planned headcount: null, never 0.
        request
            .put(&format!("/api/workforce-plans/{pid}/demand-lines"))
            .json(&json!({ "department": format!("other-{tag}"), "target_on": "2027-03-31", "target_headcount": 4 }))
            .await
            .assert_status_ok();
        let empty: Value = request
            .post("/api/workforce-plans")
            .json(&json!({ "name": format!("Empty {tag}"), "organization_ref": org,
                           "horizon_start": "2026-01-01", "horizon_end": "2026-12-31" }))
            .await
            .json();
        let of = |listed: &Value, pid: &str| {
            listed
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["pid"] == pid)
                .unwrap_or_else(|| panic!("{pid} not in {listed}"))
                .clone()
        };
        let listed: Value = request.get(&format!("/api/workforce-plans?organization={org}")).await.json();
        let row = of(&listed, pid);
        assert_eq!((row["demand_lines"].as_i64(), row["target_headcount_total"].as_i64()), (Some(2), Some(13)));
        assert!(row.get("demand_line_items").is_none(), "lines only when asked for");
        let none = of(&listed, empty["pid"].as_str().unwrap());
        assert_eq!(none["demand_lines"], 0);
        assert!(none["target_headcount_total"].is_null(), "no line is no planned headcount, not 0: {none}");
        let with_lines: Value = request
            .get(&format!("/api/workforce-plans?organization={org}&include=demand_lines"))
            .await
            .json();
        let single: Value = request.get(&format!("/api/workforce-plans/{pid}")).await.json();
        let mut expected = single["demand_lines"].as_array().unwrap().clone();
        for line in &mut expected {
            line.as_object_mut().unwrap().remove("objective_pids");
        }
        assert_eq!(expected.len(), 2);
        assert_eq!(of(&with_lines, pid)["demand_line_items"], json!(expected), "the lines the single read gives, in its order");
        assert_eq!(of(&with_lines, empty["pid"].as_str().unwrap())["demand_line_items"], json!([]));
        assert_eq!(
            request.get(&format!("/api/workforce-plans?organization={org}&include=everything")).await.status_code(),
            422
        );
        request
            .delete(&format!("/api/workforce-plans/{pid}/demand-lines/{}", expected[0]["pid"].as_str().unwrap()))
            .await;

        let forecast: Value = request.get(&format!("/api/workforce-plans/{pid}/forecast")).await.json();
        let d = &forecast["departments"][0];
        assert_eq!(d["opening_headcount"], 6, "those who left and those not yet started are not employed");
        assert_eq!(d["projected_supply"], 5, "the fixed-term engagement ends before the date");
        assert_eq!(d["projected_supply_fte"], 4.3);
        assert_eq!(d["headcount_gap"], 4);
        let c = &d["competency_gaps"][0];
        assert_eq!((c["proficient_now"].as_u64(), c["reskill_pool"].as_u64(), c["shortfall"].as_u64()), (Some(4), Some(1), Some(5)));
        assert_eq!(d["conversions"]["agreed"], json!({ "headcount": 1, "fte": 0.8 }));
        assert_eq!(d["conversions"]["hoped"], json!({ "headcount": 1, "fte": 1.0 }));
        assert_eq!(d["contract_fte_now"]["contractor"], json!({ "headcount": 1, "fte": 0.8 }));
        let cost: Value = request.get(&format!("/api/workforce-plans/{pid}/cost")).await.json();
        let g = &cost["groups"][0];
        assert_eq!(g["hires_needed"], 4, "the forecast's own gap: the contract that ends first is not counted as staying");
        assert_eq!(g["unit_cost_source"], "department_average");
        assert_eq!(g["unit_cost_minor"], 3_040_000, "five GBP salaries; the dollar salary is not mixed in");
        assert_eq!(g["annual_cost_minor"], 12_160_000);
    })
    .await;
}

/// WPM-R261, WPM-D212, WPM-T566: copy a base plan into a scenario recording parent lineage,
/// configure levers, publish immutable numbered versions, compare 2 to 4 published versions side
/// by side, and adopt a draft scenario (archiving the previous active plan while keeping its versions).
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
#[allow(clippy::too_many_lines)]
async fn scenario_lineage_levers_immutable_versions_comparison_and_adoption() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        // 1. Create and activate base plan with an objective and a demand line.
        let base: Value = request
            .post("/api/workforce-plans")
            .json(&json!({
                "name": "FY27 Base Plan",
                "organization_ref": org,
                "horizon_start": "2027-01-01",
                "horizon_end": "2027-12-31",
                "attrition_bp": 0,
            }))
            .await
            .json();
        let base_pid = base["pid"].as_str().unwrap().to_string();
        let obj: Value = request
            .post(&format!("/api/workforce-plans/{base_pid}/objectives"))
            .json(&json!({ "title": "Protect clinical capacity" }))
            .await
            .json();
        let obj_pid = obj["pid"].as_str().unwrap().to_string();
        let line: Value = request
            .put(&format!("/api/workforce-plans/{base_pid}/demand-lines"))
            .json(&json!({
                "department": "clinical",
                "target_on": "2027-06-01",
                "target_headcount": 5,
                "basis": "permanent",
            }))
            .await
            .json();
        let line_pid = line["pid"].as_str().unwrap().to_string();
        request
            .put(&format!(
                "/api/workforce-plans/{base_pid}/demand-lines/{line_pid}/objectives"
            ))
            .json(&json!({ "objective_pids": [obj_pid] }))
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/workforce-plans/{base_pid}/status"))
            .json(&json!({ "to": "active" }))
            .await
            .assert_status_ok();

        // Publish v1 of the base plan.
        let v1: Value = request
            .post(&format!("/api/workforce-plans/{base_pid}/versions/publish"))
            .await
            .json();
        assert_eq!(v1["version_number"], 1, "{v1}");
        assert_eq!(v1["state"], "published");
        assert!(v1["published_on"].is_string());
        let v1_pid = v1["pid"].as_str().unwrap().to_string();

        // 2. Copy active plan into a draft scenario; check parent lineage & cloned demand/objectives.
        let copied: Value = request
            .post(&format!("/api/workforce-plans/{base_pid}/copy"))
            .json(&json!({ "name": "Hiring Freeze Scenario" }))
            .await
            .json();
        let scen_pid = copied["pid"].as_str().unwrap().to_string();
        assert_eq!(copied["parent_plan_pid"], base_pid.as_str());
        assert_eq!(copied["parent_version_number"], 1);
        assert_eq!(copied["state"], "draft");

        let scen_detail: Value = request
            .get(&format!("/api/workforce-plans/{scen_pid}"))
            .await
            .json();
        assert_eq!(scen_detail["demand_lines"].as_array().unwrap().len(), 1);
        assert_eq!(scen_detail["objectives"].as_array().unwrap().len(), 1);

        // 3. Configure a hiring freeze lever on the draft scenario and publish v1.
        let lever_res: Value = request
            .put(&format!("/api/workforce-plans/{scen_pid}/levers"))
            .json(&json!({
                "hiring_freezes": [
                    { "scope": { "scope": "all" }, "from_month": "2027-01-01", "until_month": null }
                ],
                "recruitment_lags": [
                    { "scope": { "scope": "default" }, "lag_months": 2 }
                ]
            }))
            .await
            .json();
        assert_eq!(lever_res["version_number"], 1);
        assert_eq!(lever_res["forecast_preview"]["unmet_line_count"], 1, "{lever_res}");

        let sv1: Value = request
            .post(&format!("/api/workforce-plans/{scen_pid}/versions/publish"))
            .await
            .json();
        assert_eq!(sv1["version_number"], 1);
        assert_eq!(sv1["state"], "published");
        assert_eq!(sv1["forecast_snapshot"]["unmet_line_count"], 1);
        let sv1_pid = sv1["pid"].as_str().unwrap().to_string();

        // Editing levers after publish opens a NEW draft v2; v1 stays immutable.
        let v2_draft: Value = request
            .put(&format!("/api/workforce-plans/{scen_pid}/levers"))
            .json(&json!({
                "recruitment_lags": [{ "scope": { "scope": "default" }, "lag_months": 1 }]
            }))
            .await
            .json();
        assert_eq!(v2_draft["version_number"], 2);
        assert_eq!(v2_draft["state"], "draft");

        // Comparing a draft version is refused (422); comparing < 2 versions is refused (422).
        let v2_draft_pid = v2_draft["pid"].as_str().unwrap();
        assert_eq!(
            request
                .get(&format!(
                    "/api/workforce-plans/versions/compare?versions={v1_pid},{v2_draft_pid}"
                ))
                .await
                .status_code(),
            422
        );
        assert_eq!(
            request
                .get(&format!(
                    "/api/workforce-plans/versions/compare?versions={v1_pid}"
                ))
                .await
                .status_code(),
            422
        );

        // 4. Compare two published versions side by side.
        let cmp: Value = request
            .get(&format!(
                "/api/workforce-plans/versions/compare?versions={v1_pid},{sv1_pid}"
            ))
            .await
            .json();
        assert_eq!(cmp["count"], 2, "{cmp}");
        assert_eq!(cmp["versions"][0]["pid"], v1_pid.as_str());
        assert_eq!(cmp["versions"][1]["pid"], sv1_pid.as_str());
        assert!(
            cmp["versions"][1]["levers_applied"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s.as_str().unwrap_or("").starts_with("hiring_freeze:")),
            "{cmp}"
        );

        // 5. List versions on scenario shows v1 published + v2 draft.
        let listed: Value = request
            .get(&format!("/api/workforce-plans/{scen_pid}/versions"))
            .await
            .json();
        assert_eq!(listed.as_array().unwrap().len(), 2);
        assert_eq!(listed[0]["state"], "published");
        assert_eq!(listed[1]["state"], "draft");

        // 6. Adopt the draft scenario: becomes active, archives previous active plan, keeps its versions.
        let adopted: Value = request
            .post(&format!("/api/workforce-plans/{scen_pid}/adopt"))
            .await
            .json();
        assert_eq!(adopted["status"], "active", "{adopted}");
        assert_eq!(adopted["archived_plan_pids"], json!([base_pid]));

        let old_plan: Value = request
            .get(&format!("/api/workforce-plans/{base_pid}"))
            .await
            .json();
        assert_eq!(old_plan["status"], "archived");
        let old_versions: Value = request
            .get(&format!("/api/workforce-plans/{base_pid}/versions"))
            .await
            .json();
        assert_eq!(old_versions.as_array().unwrap().len(), 1);

        // Audit trail recorded scenario copy, lever write, publish, archive-on-adopt, and adopt.
        let audit_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM audit_logs WHERE action IN ('scenario_copied', 'levers_set', 'published', 'archived_on_adopt', 'adopted')",
        )
        .fetch_one(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        assert!(audit_count >= 5, "expected >= 5 audit rows, got {audit_count}");
    })
    .await;
}

/// WPM-R265, WPM-D27, WPM-T572: published scenario versions preserve their forecast
/// snapshot and compare it per unit against later `headcount_snapshots`, reporting
/// `insufficient_history` when fewer than 3 months have snapshots and exact MAE once
/// at least 3 months exist.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn published_version_forecast_accuracy_reports_insufficient_history_then_mae() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();

        // Create a plan with 0% attrition and 3 target months in department "nursing".
        // With 0 employed workers at publish time, projected_supply = 0, projected_supply_fte_centi = 0.
        let plan: Value = request
            .post("/api/workforce-plans")
            .json(&json!({
                "name": "FY27 Accuracy Plan",
                "organization_ref": org,
                "horizon_start": "2027-01-01",
                "horizon_end": "2027-12-31",
                "attrition_bp": 0
            }))
            .await
            .json();
        let plan_pid = plan["pid"].as_str().unwrap().to_string();

        for target_on in ["2027-01-31", "2027-02-28", "2027-03-31"] {
            let line = request
                .put(&format!("/api/workforce-plans/{plan_pid}/demand-lines"))
                .json(&json!({
                    "department": "nursing",
                    "target_on": target_on,
                    "target_headcount": 5
                }))
                .await;
            assert_eq!(line.status_code(), 200);
        }

        // Draft version cannot be evaluated for forecast accuracy (422).
        let draft: Value = request
            .put(&format!("/api/workforce-plans/{plan_pid}/levers"))
            .json(&json!({}))
            .await
            .json();
        let draft_pid = draft["pid"].as_str().unwrap().to_string();
        let draft_acc = request
            .get(&format!("/api/workforce-plans/versions/{draft_pid}/accuracy"))
            .await;
        assert_eq!(draft_acc.status_code(), 422);

        // Publish v1 -> preserves forecast snapshot for all 3 target months.
        let published: Value = request
            .post(&format!("/api/workforce-plans/{plan_pid}/versions/publish"))
            .await
            .json();
        assert_eq!(published["state"], "published");
        let version_pid = published["pid"].as_str().unwrap().to_string();

        // With 2 actual snapshots (< 3 min months), reports `insufficient_history` and null MAE (WPM-D27).
        for (as_of, hc, fte_centi) in [("2027-01-31", 2_i32, 200_i64), ("2027-02-28", 1_i32, 100_i64)]
        {
            sqlx::query(
                "INSERT INTO headcount_snapshots (pid, organization_ref, department, as_of, headcount, fte_percent_total)
                 VALUES ($1, $2, 'nursing', $3::date, $4, $5)",
            )
            .bind(uuid::Uuid::new_v4())
            .bind(&org)
            .bind(as_of)
            .bind(hc)
            .bind(fte_centi)
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        }

        let acc_short: Value = request
            .get(&format!("/api/workforce-plans/versions/{version_pid}/accuracy"))
            .await
            .json();
        assert_eq!(acc_short["min_months_required"], 3, "{acc_short}");
        assert_eq!(acc_short["measured_units"], 0, "{acc_short}");
        assert_eq!(acc_short["insufficient_history_units"], 1, "{acc_short}");
        assert_eq!(acc_short["units"][0]["unit"], "nursing");
        assert_eq!(acc_short["units"][0]["status"], "insufficient_history");
        assert_eq!(acc_short["units"][0]["months_compared"], 2);
        assert!(acc_short["units"][0]["mae_headcount_centi"].is_null());
        assert!(acc_short["units"][0]["mae_fte_centi"].is_null());

        // Add a 3rd snapshot month (hc = 0, fte = 0) -> abs errors = 2, 1, 0 -> MAE = 100 centi (1.00).
        sqlx::query(
            "INSERT INTO headcount_snapshots (pid, organization_ref, department, as_of, headcount, fte_percent_total)
             VALUES ($1, $2, 'nursing', '2027-03-31'::date, 0, 0)",
        )
        .bind(uuid::Uuid::new_v4())
        .bind(&org)
        .execute(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();

        let acc_measured: Value = request
            .get(&format!("/api/workforce-plans/versions/{version_pid}/accuracy"))
            .await
            .json();
        assert_eq!(acc_measured["measured_units"], 1, "{acc_measured}");
        assert_eq!(acc_measured["insufficient_history_units"], 0, "{acc_measured}");
        assert_eq!(acc_measured["units"][0]["status"], "measured");
        assert_eq!(acc_measured["units"][0]["months_compared"], 3);
        assert_eq!(acc_measured["units"][0]["mae_headcount_centi"], 100);
        assert_eq!(acc_measured["units"][0]["mae_fte_centi"], 100);
        assert_eq!(
            acc_measured["units"][0]["comparisons"].as_array().unwrap().len(),
            3
        );
    })
    .await;
}

/// Twelve, ten or one permanent `engineering` workers, as the scenario tests below need them.
async fn staff(request: &axa_test::TestServer, org: &str, count: usize) -> Vec<String> {
    let tag = uuid::Uuid::new_v4().simple().to_string();
    let mut pids = Vec::new();
    for n in 0..count {
        let pid = super::seed_worker!(request, org, format!("SC-{tag}-{n}"), Some(1_200_000)).await;
        super::activate!(request, &pid).await;
        pids.push(pid);
    }
    pids
}

/// A 2027 plan, with any extra fields.
async fn a_plan(request: &axa_test::TestServer, org: &str, extra: Value) -> String {
    let mut body = json!({ "name": "Scenario rules", "organization_ref": org,
        "horizon_start": "2027-01-01", "horizon_end": "2027-12-31" });
    for (key, value) in extra.as_object().unwrap() {
        body[key] = value.clone();
    }
    let response = request.post("/api/workforce-plans").json(&body).await;
    assert_eq!(response.status_code(), 200, "{}", response.text());
    response.json::<Value>()["pid"]
        .as_str()
        .unwrap()
        .to_string()
}

async fn a_role(request: &axa_test::TestServer) -> String {
    let role: Value = request
        .post("/api/role-profiles")
        .json(&json!({ "job_title": format!("Role {}", uuid::Uuid::new_v4().simple()) }))
        .await
        .json();
    role["pid"].as_str().unwrap().to_string()
}

async fn a_line(request: &axa_test::TestServer, plan: &str, extra: Value) {
    let mut body = json!({ "department": "engineering", "target_on": "2027-06-01" });
    for (key, value) in extra.as_object().unwrap() {
        body[key] = value.clone();
    }
    let response = request
        .put(&format!("/api/workforce-plans/{plan}/demand-lines"))
        .json(&body)
        .await;
    assert_eq!(response.status_code(), 200, "{}", response.text());
}

async fn publish(request: &axa_test::TestServer, plan: &str) -> Value {
    let response = request
        .post(&format!("/api/workforce-plans/{plan}/versions/publish"))
        .await;
    assert_eq!(response.status_code(), 200, "{}", response.text());
    response.json()
}

async fn set_levers(request: &axa_test::TestServer, plan: &str, levers: &Value) -> Value {
    let response = request
        .put(&format!("/api/workforce-plans/{plan}/levers"))
        .json(levers)
        .await;
    assert_eq!(response.status_code(), 200, "{}", response.text());
    response.json()
}

fn lag(months: u32) -> Value {
    json!([{ "scope": { "scope": "default" }, "lag_months": months }])
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("an array, not {value}"))
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

/// WPM-R261: the lines of one department and date share its staff; they are not each given all of them.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_department_supply_is_shared_between_its_demand_lines() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        staff(&request, &org, 12).await;
        let plan = a_plan(&request, &org, json!({ "attrition_bp": 0 })).await;
        for heads in [10, 5] {
            let role = a_role(&request).await;
            a_line(
                &request,
                &plan,
                json!({ "role_profile_pid": role, "target_headcount": heads }),
            )
            .await;
        }
        let snapshot = publish(&request, &plan).await["forecast_snapshot"].clone();
        assert_eq!(
            snapshot["total_unmet_centi"], 300,
            "12 people against a demand of 15: {snapshot}"
        );
    })
    .await;
}

/// WPM-R261, WPM-R37: demand stated in FTE is measured against the FTE of the staff.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn demand_in_fte_is_measured_against_fte_supply() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        for pid in staff(&request, &org, 10).await {
            sqlx::query("UPDATE workers SET fte_percent = 50 WHERE pid = $1::uuid")
                .bind(&pid)
                .execute(workforce_planning_management::db::pool(&ctx))
                .await
                .unwrap();
        }
        let plan = a_plan(&request, &org, json!({ "attrition_bp": 0 })).await;
        a_line(
            &request,
            &plan,
            json!({ "target_headcount": 8, "target_fte_percent": 800 }),
        )
        .await;
        let snapshot = publish(&request, &plan).await["forecast_snapshot"].clone();
        assert_eq!(
            snapshot["total_unmet_centi"], 300,
            "5.00 FTE against 8.00 FTE: {snapshot}"
        );
    })
    .await;
}

/// WPM-D27: with no attrition assumption and no history the supply is unknown, and so is what is unmet.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn unknown_supply_stays_unknown_in_versions_and_comparison() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        staff(&request, &org, 10).await;
        let plan = a_plan(&request, &org, json!({})).await;
        a_line(&request, &plan, json!({ "target_headcount": 10 })).await;
        let first = publish(&request, &plan).await;
        let snapshot = &first["forecast_snapshot"];
        assert!(
            snapshot["departments"][0]["projected_supply"].is_null(),
            "precondition: {snapshot}"
        );
        assert!(snapshot["total_unmet_centi"].is_null(), "{snapshot}");
        assert!(snapshot["unmet_line_count"].is_null(), "{snapshot}");

        let known = a_plan(&request, &org, json!({ "attrition_bp": 0 })).await;
        a_line(&request, &known, json!({ "target_headcount": 12 })).await;
        let second = publish(&request, &known).await;
        let compared: Value = request
            .get(&format!(
                "/api/workforce-plans/versions/compare?versions={},{}",
                first["pid"].as_str().unwrap(),
                second["pid"].as_str().unwrap()
            ))
            .await
            .json();
        assert!(
            compared["versions"][0]["total_unmet_centi"].is_null(),
            "{compared}"
        );
        assert!(
            compared["versions"][0]["unmet_centi_delta_vs_first"].is_null(),
            "{compared}"
        );
        assert_eq!(
            compared["versions"][1]["total_unmet_centi"], 200,
            "{compared}"
        );
        assert!(
            compared["versions"][1]["unmet_centi_delta_vs_first"].is_null(),
            "{compared}"
        );
    })
    .await;
}

/// WPM-R261: a lever that cannot change the answer is named as not applied, never as applied.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn levers_that_cannot_act_are_listed_as_not_applied() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        staff(&request, &org, 1).await;
        let plan = a_plan(
            &request,
            &org,
            json!({ "attrition_bp": 0, "budget_minor": 1_000_000, "budget_currency": "GBP" }),
        )
        .await;
        a_line(&request, &plan, json!({ "target_headcount": 11 })).await;
        let saved = set_levers(
            &request,
            &plan,
            &json!({
                "budget": { "kind": "change_percent", "delta_bp": -10000, "from_month": "2027-01-01" },
                "shortages": [{ "scope": { "scope": "pool", "pool_pid": uuid::Uuid::new_v4() },
                    "from_month": "2027-01-01", "loss_fte_centi": 500, "label": "supplier" }],
                "hiring_freezes": [{ "scope": { "scope": "unit", "name": "elsewhere" }, "from_month": "2027-01-01" }],
                "recruitment_lags": lag(1),
            }),
        )
        .await;
        let preview = &saved["forecast_preview"];
        let applied = strings(&preview["levers_applied"]);
        let not_applied = strings(&preview["levers_not_applied"]);
        assert_eq!(applied, vec!["recruitment_lag:default:months:1".to_string()], "{preview}");
        for prefix in ["budget_change_bp:", "shortage:", "hiring_freeze:"] {
            assert!(not_applied.iter().any(|l| l.starts_with(prefix)), "{prefix}: {preview}");
        }

        // A budget change in another currency than the plan's budget is refused, not added to it.
        let refused = request
            .put(&format!("/api/workforce-plans/{plan}/levers"))
            .json(&json!({ "budget": { "kind": "change_amount", "delta_minor": 100, "currency": "USD", "from_month": "2027-01-01" } }))
            .await;
        assert_eq!(refused.status_code(), 422, "{}", refused.text());
    })
    .await;
}

/// WPM-R261: with no recruitment lag set, the answer says that the unmet demand rests on that.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn an_unknown_recruitment_lag_is_stated() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let plan = a_plan(&request, &org, json!({ "attrition_bp": 0 })).await;
        a_line(&request, &plan, json!({ "target_headcount": 2 })).await;
        let snapshot = publish(&request, &plan).await["forecast_snapshot"].clone();
        let stated = strings(&snapshot["levers_not_applied"]);
        assert!(
            stated
                .iter()
                .any(|l| l.starts_with("recruitment_lag:unknown")),
            "{snapshot}"
        );
    })
    .await;
}

/// WPM-D212: a save that arrives while the draft is being published never rewrites the published
/// version, and the database refuses any change to one.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_published_version_is_never_rewritten() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let plan = a_plan(&request, &org, json!({ "attrition_bp": 0 })).await;
        a_line(&request, &plan, json!({ "target_headcount": 5 })).await;
        let draft = set_levers(&request, &plan, &json!({ "recruitment_lags": lag(1) })).await;
        let version = draft["pid"].as_str().unwrap().to_string();
        let pool = workforce_planning_management::db::pool(&ctx);

        let mut tx = pool.begin().await.unwrap();
        sqlx::query("SELECT id FROM workforce_plans WHERE pid = $1::uuid FOR UPDATE")
            .bind(&plan)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query(
            "UPDATE plan_versions SET state = 'published', forecast_snapshot = '{}'::jsonb,
                    published_by = 'a', published_on = CURRENT_DATE, published_at = CURRENT_TIMESTAMP
              WHERE pid = $1::uuid",
        )
        .bind(&version)
        .execute(&mut *tx)
        .await
        .unwrap();
        let url = format!("/api/workforce-plans/{plan}/levers");
        let body = json!({ "recruitment_lags": lag(9) });
        let (_saved, ()) = tokio::join!(async { request.put(&url).json(&body).await }, async {
            super::wait_for_blocked_clients(&mut tx, 1).await;
            tx.commit().await.unwrap();
        });
        let levers: Value =
            sqlx::query_scalar("SELECT levers FROM plan_versions WHERE pid = $1::uuid")
                .bind(&version)
                .fetch_one(pool)
                .await
                .unwrap();
        assert_eq!(levers["recruitment_lags"][0]["lag_months"], 1, "{levers}");

        let direct = sqlx::query("UPDATE plan_versions SET levers = '{}'::jsonb WHERE pid = $1::uuid")
            .bind(&version)
            .execute(pool)
            .await;
        assert!(direct.is_err(), "a published version was changed directly");
    })
    .await;
}

/// WPM-R261: a plan archived while its adoption waits is not brought back.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn adoption_refuses_a_plan_that_changed_meanwhile() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let plan = a_plan(&request, &org, json!({})).await;
        let pool = workforce_planning_management::db::pool(&ctx);
        let mut tx = pool.begin().await.unwrap();
        sqlx::query("UPDATE workforce_plans SET status = 'archived' WHERE pid = $1::uuid")
            .bind(&plan)
            .execute(&mut *tx)
            .await
            .unwrap();
        let url = format!("/api/workforce-plans/{plan}/adopt");
        let (adopted, ()) = tokio::join!(async { request.post(&url).await }, async {
            super::wait_for_blocked_clients(&mut tx, 1).await;
            tx.commit().await.unwrap();
        });
        assert_eq!(adopted.status_code(), 409, "{}", adopted.text());
        let status: String =
            sqlx::query_scalar("SELECT status FROM workforce_plans WHERE pid = $1::uuid")
                .bind(&plan)
                .fetch_one(pool)
                .await
                .unwrap();
        assert_eq!(status, "archived");
    })
    .await;
}

/// WPM-R261: a scenario starts with the base plan's target structure.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_copied_scenario_keeps_the_target_organization() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let plan = a_plan(&request, &org, json!({})).await;
        let set = request
            .put(&format!("/api/workforce-plans/{plan}/target-organization"))
            .json(&json!({ "nodes": [
                { "key": "head", "department": "engineering", "title": "Head", "headcount": 1 },
                { "key": "eng", "parent": "head", "department": "engineering", "title": "Engineer", "headcount": 4 },
            ] }))
            .await;
        assert_eq!(set.status_code(), 200, "{}", set.text());
        let copied: Value = request
            .post(&format!("/api/workforce-plans/{plan}/copy"))
            .json(&json!({ "name": "Copy" }))
            .await
            .json();
        let copy = copied["pid"].as_str().unwrap();
        let base: Value = request
            .get(&format!("/api/workforce-plans/{plan}/target-organization"))
            .await
            .json();
        let got: Value = request
            .get(&format!("/api/workforce-plans/{copy}/target-organization"))
            .await
            .json();
        assert_eq!(got["nodes"], base["nodes"]);
    })
    .await;
}

/// WPM-D212: stored levers that cannot be read are an error, never "no levers".
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn unreadable_stored_levers_are_an_error() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let plan = a_plan(&request, &org, json!({})).await;
        set_levers(&request, &plan, &json!({})).await;
        sqlx::query(
            "UPDATE plan_versions SET levers = '{\"budget\":{\"kind\":\"not_a_lever\"}}'::jsonb
              WHERE plan_pid = $1::uuid",
        )
        .bind(&plan)
        .execute(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        let listed = request
            .get(&format!("/api/workforce-plans/{plan}/versions"))
            .await;
        assert_eq!(listed.status_code(), 500, "{}", listed.text());
    })
    .await;
}

/// WPM-R265: a forecast is scored only against dates and snapshots after it was published.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn accuracy_ignores_dates_that_had_passed_when_published() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let plan = a_plan(
            &request,
            &org,
            json!({ "attrition_bp": 0, "horizon_start": "2026-01-01" }),
        )
        .await;
        let past = ["2026-09-30", "2026-10-31", "2026-11-30"];
        for target_on in past {
            a_line(&request, &plan, json!({ "target_on": target_on, "target_headcount": 1 })).await;
        }
        let version = publish(&request, &plan).await["pid"].as_str().unwrap().to_string();
        for as_of in past {
            sqlx::query(
                "INSERT INTO headcount_snapshots (pid, organization_ref, department, as_of, headcount, fte_percent_total)
                 VALUES (gen_random_uuid(), $1, 'engineering', $2::date, 1, 100)",
            )
            .bind(&org)
            .bind(as_of)
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        }
        let accuracy: Value = request
            .get(&format!("/api/workforce-plans/versions/{version}/accuracy"))
            .await
            .json();
        assert_eq!(accuracy["measured_units"], 0, "{accuracy}");
        for unit in accuracy["units"].as_array().unwrap() {
            assert_eq!(unit["months_compared"], 0, "{accuracy}");
        }
        assert_eq!(accuracy["measures"], "baseline_without_levers", "{accuracy}");
    })
    .await;
}
