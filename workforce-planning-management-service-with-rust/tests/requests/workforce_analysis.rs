//! Live PostgreSQL request tests for combined-dimension workforce analysis (`POST /api/analysis/workforce`, WPM-R256, WPM-D209, WPM-T568).

use serde_json::{Value, json};
use serial_test::serial;
use uuid::Uuid;

use super::an_org;

async fn seed_worker(
    pool: &sqlx::PgPool,
    org: &str,
    idx: usize,
    department: &str,
    employment_type: &str,
    fte_percent: i32,
    salary_minor: i64,
) {
    let pid = Uuid::new_v4();
    let person_ref = format!("person:{}", Uuid::new_v4());
    let worker_number = format!("WA-{idx:04}-{}", Uuid::new_v4().simple());
    sqlx::query(
        "INSERT INTO workers (pid, person_ref, organization_ref, worker_number, display_name,
                              status, employment_type, fte_percent, department, job_title,
                              salary_minor, salary_currency, hired_on)
         VALUES ($1, $2, $3, $4, $5, 'active', $6, $7, $8, 'Analyst', $9, 'GBP', '2026-01-01')",
    )
    .bind(pid)
    .bind(person_ref)
    .bind(org)
    .bind(worker_number)
    .bind(format!("Worker {idx}"))
    .bind(employment_type)
    .bind(fte_percent)
    .bind(department)
    .bind(salary_minor)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn combined_dimension_analysis_suppresses_by_complement_and_audits_without_cells() {
    crate::requests::request_open(|srv, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let org = an_org();

        // 12 permanent Nursing, 11 permanent Finance, 15 permanent Operations,
        // 3 contractor Nursing (< floor 10 -> primary suppression), 12 contractor Finance.
        // Fixed-point 2D complementary suppression hides the 2x2 rectangle
        // (Nursing/Finance x permanent/contractor) while leaving Operations/permanent (15) visible.
        for i in 0..12 {
            seed_worker(pool, &org, i, "Nursing", "permanent", 100, 3_500_000).await;
        }
        for i in 12..23 {
            seed_worker(pool, &org, i, "Finance", "permanent", 100, 4_000_000).await;
        }
        for i in 23..26 {
            seed_worker(pool, &org, i, "Nursing", "contractor", 50, 5_000_000).await;
        }
        for i in 26..38 {
            seed_worker(pool, &org, i, "Finance", "contractor", 100, 4_500_000).await;
        }
        for i in 38..53 {
            seed_worker(pool, &org, i, "Operations", "permanent", 100, 3_000_000).await;
        }

        // Valid 2D analysis with headcount, fte, and cost (salary basis).
        let res = srv
            .post("/api/analysis/workforce")
            .json(&json!({
                "organization": org,
                "dimensions": ["organizational_unit", "engagement_basis"],
                "measures": ["headcount", "fte", "cost"],
                "cost_basis": "salary",
                "as_of": "2026-06-01"
            }))
            .await;
        assert_eq!(res.status_code(), 200, "{}", res.text());
        let body: Value = res.json();
        assert_eq!(body["organization"], org);
        assert_eq!(body["cost_basis"], "salary");
        assert_eq!(body["salary_visible"], true);
        assert_eq!(body["min_group"], 10);

        let cells = body["cells"].as_array().unwrap();
        let find_cell = |unit: &str, basis: &str| {
            cells
                .iter()
                .find(|c| c["key"] == json!([unit, basis]))
                .unwrap()
        };

        // Contractor Nursing (count 3 < 10) is withheld.
        let small = find_cell("Nursing", "contractor");
        assert_eq!(small["suppressed"], true);
        assert_eq!(small["measures"]["headcount"]["status"], "withheld");
        assert_eq!(small["measures"]["cost_minor"]["status"], "withheld");

        // Permanent Nursing (12) must ALSO be withheld by complementary suppression, or Nursing row total would leak 3.
        let nursing_perm = find_cell("Nursing", "permanent");
        assert_eq!(nursing_perm["suppressed"], true);

        // Operations permanent (15) stays shown because permanent column already has 2 suppressed cells.
        let ops_perm = find_cell("Operations", "permanent");
        assert_eq!(ops_perm["suppressed"], false);
        assert_eq!(ops_perm["measures"]["headcount"]["value"], 15);
        assert_eq!(ops_perm["measures"]["cost_minor"]["value"], 45_000_000);

        // Audit row records dimensions & filter keys, never cell counts or worker names.
        let audit_meta: Value = sqlx::query_scalar(
            "SELECT snapshot FROM audit_logs
              WHERE action = 'workforce_analysis_read'
                AND snapshot->>'organization' = $1
              ORDER BY id DESC LIMIT 1",
        )
        .bind(&org)
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(
            audit_meta["dimensions"],
            json!(["organizational_unit", "engagement_basis"])
        );
        assert!(audit_meta.get("cells").is_none());

        // Invalid requests: >3 dimensions, min_group < 10, cost without cost_basis -> 422.
        for bad in [
            json!({
                "organization": org,
                "dimensions": ["role", "job_title", "band", "cost_centre"],
                "measures": ["headcount"]
            }),
            json!({
                "organization": org,
                "dimensions": ["organizational_unit"],
                "measures": ["headcount"],
                "min_group": 5
            }),
            json!({
                "organization": org,
                "dimensions": ["organizational_unit"],
                "measures": ["cost"]
            }),
        ] {
            let r = srv.post("/api/analysis/workforce").json(&bad).await;
            assert_eq!(r.status_code(), 422, "expected 422 for {bad}");
        }
    })
    .await;
}
