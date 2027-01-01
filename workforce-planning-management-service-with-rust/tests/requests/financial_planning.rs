//! Financial planning exchange (`WPM-R264`, `WPM-T571`):
//! - Budget envelope import refuses unknown or closed cost centres line by line.
//! - Cost export of the current run rate by cost centre, staff group and month, with each cost
//!   centre's budget once, in JSON and CSV, masked under the small-group floor, and audited.

use serde_json::{Value, json};
use serial_test::serial;

use super::{activate, an_org, seed_worker};

/// WPM-R264, WPM-R164, WPM-T571: budget envelope import validation (line-by-line refusal
/// for unknown/closed cost centres), persistence, and masked + audited JSON/CSV cost export.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn financial_planning_budget_import_and_masked_audited_cost_export() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();

        // 1. Register three cost centres: CC100 (open), CC_SMALL (open), and CC_OLD (closed).
        for (code, name) in [
            ("CC100", "Nursing Core"),
            ("CC_SMALL", "Specialist Unit"),
            ("CC_OLD", "Legacy Ward"),
        ] {
            let res = request
                .post("/api/cost-centres")
                .json(&json!({
                    "organization_ref": org,
                    "code": code,
                    "name": name,
                    "valid_from": "2025-01-01"
                }))
                .await;
            assert_eq!(res.status_code(), 200, "{}", res.text());
            if code == "CC_OLD" {
                let cc_pid = res.json::<Value>()["pid"].as_str().unwrap().to_string();
                let close = request
                    .post(&format!("/api/cost-centres/{cc_pid}/close"))
                    .json(&json!({ "valid_to": "2026-12-31" }))
                    .await;
                assert_eq!(close.status_code(), 200, "{}", close.text());
            }
        }

        // 2. Budget import with an unknown cost centre AND a closed cost centre is refused
        //    line by line with 422 and inserts zero rows.
        let bad_import = request
            .post("/api/financial-planning/budget-envelopes/import")
            .json(&json!({
                "organization_ref": org,
                "lines": [
                    {
                        "cost_centre": "CC100",
                        "month": "2027-01-01",
                        "amount_minor": 3_500_000,
                        "currency": "GBP",
                        "source": "FY27 Budget Pack",
                        "effective_on": "2027-01-01"
                    },
                    {
                        "cost_centre": "CC_UNKNOWN",
                        "month": "2027-01-01",
                        "amount_minor": 1_000_000,
                        "currency": "GBP",
                        "source": "FY27 Budget Pack",
                        "effective_on": "2027-01-01"
                    },
                    {
                        "cost_centre": "CC_OLD",
                        "month": "2027-01-01",
                        "amount_minor": 2_000_000,
                        "currency": "GBP",
                        "source": "FY27 Budget Pack",
                        "effective_on": "2027-01-01"
                    }
                ]
            }))
            .await;
        assert_eq!(bad_import.status_code(), 422, "{}", bad_import.text());
        let bad_body: Value = bad_import.json();
        let line_errors = bad_body["line_errors"].as_array().unwrap();
        assert_eq!(line_errors.len(), 2, "{bad_body}");
        assert_eq!(line_errors[0]["line"], 2);
        assert_eq!(line_errors[0]["cost_centre"], "CC_UNKNOWN");
        assert_eq!(line_errors[1]["line"], 3);
        assert_eq!(line_errors[1]["cost_centre"], "CC_OLD");

        // Confirm zero rows were imported from the refused batch.
        let empty_list: Value = request
            .get(&format!(
                "/api/financial-planning/budget-envelopes?organization={org}"
            ))
            .await
            .json();
        assert_eq!(empty_list["envelopes"].as_array().unwrap().len(), 0);

        // 3. Import valid budget envelopes for CC100 across two months.
        let ok_import = request
            .post("/api/financial-planning/budget-envelopes/import")
            .json(&json!({
                "organization_ref": org,
                "lines": [
                    {
                        "cost_centre": "CC100",
                        "month": "2027-01-01",
                        "amount_minor": 3_500_000,
                        "currency": "GBP",
                        "source": "FY27 Finance Pack v1",
                        "effective_on": "2027-01-01"
                    },
                    {
                        "cost_centre": "CC100",
                        "month": "2027-02-01",
                        "amount_minor": 3_600_000,
                        "currency": "GBP",
                        "source": "FY27 Finance Pack v1",
                        "effective_on": "2027-01-01"
                    }
                ]
            }))
            .await;
        assert_eq!(ok_import.status_code(), 200, "{}", ok_import.text());
        assert_eq!(ok_import.json::<Value>()["imported"], 2);

        let listed: Value = request
            .get(&format!(
                "/api/financial-planning/budget-envelopes?organization={org}&cost_centre=CC100"
            ))
            .await
            .json();
        assert_eq!(listed["envelopes"].as_array().unwrap().len(), 2);

        // 4. Create a plan with 10% employer on-cost (1000 bp) and publish v1.
        let plan: Value = request
            .post("/api/workforce-plans")
            .json(&json!({
                "name": "FY27 Cost Plan",
                "organization_ref": org,
                "horizon_start": "2027-01-01",
                "horizon_end": "2027-12-31",
                "on_cost_bp": 1000
            }))
            .await
            .json();
        let plan_pid = plan["pid"].as_str().unwrap().to_string();
        let pub_v1: Value = request
            .post(&format!("/api/workforce-plans/{plan_pid}/versions/publish"))
            .await
            .json();
        let version_pid = pub_v1["pid"].as_str().unwrap().to_string();

        // 5. Seed 10 employed workers in CC100 (above floor=10) and 2 in CC_SMALL (below floor=10),
        //    each earning 3_600_000 GBP/yr.
        // A scenario version's cost is not forecast, so asking for one is refused.
        let versioned = request
            .get(&format!(
                "/api/financial-planning/cost-export?organization={org}&scenario_version_pid={version_pid}"
            ))
            .await;
        assert_eq!(versioned.status_code(), 422, "{}", versioned.text());

        let pool = workforce_planning_management::db::pool(&ctx);
        for i in 0..10 {
            let w = seed_worker!(&request, &org, format!("FP-BIG-{i}"), Some(3_600_000)).await;
            activate!(&request, &w).await;
            sqlx::query("UPDATE assignments SET cost_centre = 'CC100' WHERE worker_pid = $1::uuid")
                .bind(&w)
                .execute(pool)
                .await
                .unwrap();
        }
        for i in 0..2 {
            let w = seed_worker!(&request, &org, format!("FP-SM-{i}"), Some(3_600_000)).await;
            activate!(&request, &w).await;
            sqlx::query(
                "UPDATE assignments SET cost_centre = 'CC_SMALL' WHERE worker_pid = $1::uuid",
            )
            .bind(&w)
            .execute(pool)
            .await
            .unwrap();
        }

        // 6. Export the current run rate for 2 months, with 10% on-cost.
        let json_url = format!(
            "/api/financial-planning/cost-export?organization={org}&from=2027-01-01&months=2&currency=GBP&on_cost_bp=1000&format=json"
        );
        let export_json: Value = request.get(&json_url).await.json();
        let rows = export_json["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 4, "{export_json}");

        // CC100 in 2027-01-01: 10 workers * 3_600_000 * 1.10 = 39_600_000/yr = 3_300_000/mo.
        // Budget envelope = 3_500_000 -> variance = +200_000.
        let cc100_jan = rows
            .iter()
            .find(|r| r["cost_centre"] == "CC100" && r["month"] == "2027-01-01")
            .unwrap();
        assert_eq!(cc100_jan["withheld"], false);
        assert!(cc100_jan["financial_code"].is_null(), "no coding structure: {export_json}");
        assert_eq!(cc100_jan["headcount"], 10);
        assert_eq!(cc100_jan["annual_cost_minor"], 39_600_000);
        assert_eq!(cc100_jan["monthly_cost_minor"], 3_300_000);
        let budgets = export_json["budgets"].as_array().unwrap();
        assert_eq!(budgets.len(), 2, "{export_json}");
        assert_eq!(budgets[0]["budget_envelope_minor"], 3_500_000);
        assert_eq!(budgets[0]["variance_minor"], 200_000);

        // CC_SMALL (2 workers < floor 10): masked — withheld=true and all figures null!
        let small_jan = rows
            .iter()
            .find(|r| r["cost_centre"] == "CC_SMALL" && r["month"] == "2027-01-01")
            .unwrap();
        assert_eq!(small_jan["withheld"], true);
        assert!(small_jan["headcount"].is_null());
        assert!(small_jan["monthly_cost_minor"].is_null());
        assert!(small_jan["annual_cost_minor"].is_null());

        // 7. Export as CSV and verify headers, unmasked CC100 row, and masked CC_SMALL row.
        let csv_url = format!(
            "/api/financial-planning/cost-export?organization={org}&from=2027-01-01&months=1&currency=GBP&on_cost_bp=1000&format=csv"
        );
        let csv_res = request.get(&csv_url).await;
        assert_eq!(csv_res.status_code(), 200);
        assert!(
            csv_res
                .header("content-type")
                .to_str()
                .unwrap()
                .starts_with("text/csv")
        );
        let csv_text = csv_res.text();
        assert!(
            csv_text.contains("cost,CC100,,,2027-01-01,GBP,false,10,3300000,39600000,,,1000")
                && csv_text.contains("budget,CC100,,,2027-01-01,GBP,false,,3300000,,3500000,200000,1000"),
            "{csv_text}"
        );
        assert!(
            csv_text.contains("cost,CC_SMALL,,,2027-01-01,GBP,true,,,,,,1000"),
            "{csv_text}"
        );

        // 8. Verify audit trail recorded import + both exports (JSON & CSV), with NO salary amounts.
        let audit_export_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM audit_logs WHERE entity = 'financial_cost_export' AND action = 'exported'",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        assert!(
            audit_export_count >= 2,
            "expected >= 2 audited cost exports, got {audit_export_count}"
        );
        let leaked_salary: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM audit_logs
              WHERE entity = 'financial_cost_export'
                AND (snapshot::text LIKE '%39600000%' OR snapshot::text LIKE '%3300000%')",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(leaked_salary, 0, "audit snapshot must never hold salary figures");

        let audit_import_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM audit_logs WHERE entity = 'budget_envelope_import' AND action = 'imported'",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        assert!(
            audit_import_count >= 1,
            "expected >= 1 audited budget import, got {audit_import_count}"
        );
    })
    .await;
}

async fn a_cost_centre(request: &axa_test::TestServer, org: &str, code: &str) {
    let response = request
        .post("/api/cost-centres")
        .json(&json!({ "organization_ref": org, "code": code, "name": code, "valid_from": "2025-01-01" }))
        .await;
    assert_eq!(response.status_code(), 200, "{}", response.text());
}

async fn import(
    request: &axa_test::TestServer,
    org: &str,
    centre: &str,
    amount: i64,
    effective_on: &str,
) -> (u16, Value) {
    let response = request
        .post("/api/financial-planning/budget-envelopes/import")
        .json(&json!({ "organization_ref": org, "lines": [{
            "cost_centre": centre, "month": "2027-01-01", "amount_minor": amount, "currency": "GBP",
            "source": format!("pack {effective_on}"), "effective_on": effective_on }] }))
        .await;
    (response.status_code().as_u16(), response.json())
}

/// WPM-R264: a cost centre has one budget and one variance a month, however many staff groups it
/// has; a budget with nobody against it is shown; who is left out of the cost is counted.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn cost_export_states_each_budget_once_and_counts_who_is_left_out() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        a_cost_centre(&request, &org, "CC1").await;
        a_cost_centre(&request, &org, "CC2").await;
        assert_eq!(import(&request, &org, "CC1", 1_000_000, "2027-01-01").await.0, 200);
        assert_eq!(import(&request, &org, "CC2", 500_000, "2027-01-01").await.0, 200);
        let pool = workforce_planning_management::db::pool(&ctx);
        for (group, pay) in [("nursing", 840_000_i64), ("admin", 600_000_i64)] {
            for i in 0..10 {
                let w = seed_worker!(&request, &org, format!("CE-{group}-{i}"), Some(pay)).await;
                activate!(&request, &w).await;
                sqlx::query("UPDATE assignments SET cost_centre = 'CC1', staff_group = $2 WHERE worker_pid = $1::uuid")
                    .bind(&w)
                    .bind(group)
                    .execute(pool)
                    .await
                    .unwrap();
            }
        }
        let url = format!(
            "/api/financial-planning/cost-export?organization={org}&from=2027-01-01&months=1&currency=GBP&on_cost_bp=0"
        );
        let export: Value = request.get(&url).await.json();
        let rows = export["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2, "{export}");
        assert!(rows.iter().all(|r| r["financial_code"].is_null()), "{export}");
        let groups: Vec<&str> = rows.iter().filter_map(|r| r["staff_group"].as_str()).collect();
        assert_eq!(groups, ["admin", "nursing"], "{export}");
        let budgets = export["budgets"].as_array().unwrap();
        assert_eq!(budgets.len(), 2, "{export}");
        assert_eq!(budgets[0]["cost_centre"], "CC1");
        assert_eq!(budgets[0]["monthly_cost_minor"], 1_200_000, "{export}");
        assert_eq!(budgets[0]["variance_minor"], -200_000, "{export}");
        assert_eq!(budgets[1]["cost_centre"], "CC2");
        assert_eq!(budgets[1]["monthly_cost_minor"], 0, "{export}");
        assert_eq!(budgets[1]["variance_minor"], 500_000, "{export}");
        assert_eq!(export["excluded_no_salary"], 0);
        assert_eq!(export["excluded_other_currency"], 0);

        // One person in the centre with no salary: counted, and the centre's cost is not known.
        let w = seed_worker!(&request, &org, "CE-none".to_string(), None).await;
        activate!(&request, &w).await;
        sqlx::query("UPDATE assignments SET cost_centre = 'CC1' WHERE worker_pid = $1::uuid")
            .bind(&w)
            .execute(pool)
            .await
            .unwrap();
        let export: Value = request.get(&url).await.json();
        assert_eq!(export["excluded_no_salary"], 1, "{export}");
        assert!(export["budgets"][0]["monthly_cost_minor"].is_null(), "{export}");
        assert!(export["budgets"][0]["variance_minor"].is_null(), "{export}");
        assert_eq!(export["budgets"][0]["budget_envelope_minor"], 1_000_000, "{export}");
    })
    .await;
}

/// WPM-R264: an older budget figure does not replace a newer one, and a replaced figure stays
/// on the audit trail.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_budget_reimport_keeps_the_newest_figure_and_records_the_replaced_one() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        a_cost_centre(&request, &org, "CC1").await;
        assert_eq!(
            import(&request, &org, "CC1", 111, "2027-01-01").await.0,
            200
        );
        assert_eq!(
            import(&request, &org, "CC1", 222, "2027-02-01").await.0,
            200
        );
        let older = import(&request, &org, "CC1", 333, "2027-01-15").await;
        assert_eq!(older.0, 422, "{}", older.1);
        assert_eq!(older.1["line_errors"][0]["line"], 1);
        let listed: Value = request
            .get(&format!(
                "/api/financial-planning/budget-envelopes?organization={org}"
            ))
            .await
            .json();
        assert_eq!(listed["envelopes"][0]["amount_minor"], 222, "{listed}");
        let replaced: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM audit_logs
              WHERE entity = 'budget_envelope_import' AND snapshot->>'organization_ref' = $1
                AND snapshot->'replaced'->0->>'amount_minor' = '111'",
        )
        .bind(&org)
        .fetch_one(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        assert_eq!(replaced, 1, "the replaced figure is not recorded");
    })
    .await;
}
