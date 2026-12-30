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
