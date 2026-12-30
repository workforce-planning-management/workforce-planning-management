//! Financial planning exchange (`WPM-R264`, `WPM-T571`):
//! - Budget envelope import refuses unknown or closed cost centres line by line.
//! - Cost export by cost centre, financial code (`WPM-R164`), month, and published scenario
//!   version in JSON and CSV, masked under the small-group floor, and audited on every export.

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

        // 6. Export as JSON for 2 months tied to published scenario version v1.
        let json_url = format!(
            "/api/financial-planning/cost-export?organization={org}&from=2027-01-01&months=2&currency=GBP&scenario_version_pid={version_pid}&format=json"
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
        assert_eq!(cc100_jan["financial_code"], "CC100");
        assert_eq!(cc100_jan["scenario_version"], 1);
        assert_eq!(cc100_jan["headcount"], 10);
        assert_eq!(cc100_jan["annual_cost_minor"], 39_600_000);
        assert_eq!(cc100_jan["monthly_cost_minor"], 3_300_000);
        assert_eq!(cc100_jan["budget_envelope_minor"], 3_500_000);
        assert_eq!(cc100_jan["variance_minor"], 200_000);

        // CC_SMALL (2 workers < floor 10): masked — withheld=true and all figures null!
        let small_jan = rows
            .iter()
            .find(|r| r["cost_centre"] == "CC_SMALL" && r["month"] == "2027-01-01")
            .unwrap();
        assert_eq!(small_jan["withheld"], true);
        assert!(small_jan["headcount"].is_null());
        assert!(small_jan["monthly_cost_minor"].is_null());
        assert!(small_jan["annual_cost_minor"].is_null());
        assert!(small_jan["variance_minor"].is_null());

        // 7. Export as CSV and verify headers, unmasked CC100 row, and masked CC_SMALL row.
        let csv_url = format!(
            "/api/financial-planning/cost-export?organization={org}&from=2027-01-01&months=1&currency=GBP&scenario_version_pid={version_pid}&format=csv"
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
            csv_text.contains("CC100,CC100,2027-01-01,1,GBP,false,10,3300000,39600000,3500000,200000"),
            "{csv_text}"
        );
        assert!(
            csv_text.contains("CC_SMALL,CC_SMALL,2027-01-01,1,GBP,true,,,,,"),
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
