//! Payroll derivation (WPM-R13, WPM-R14): draft → calculate →
//! approve → paid with reconciled payslips, the approved-run
//! immutability, and the benchmark comparison flags.

use serde_json::{Value, json};
use serial_test::serial;
use workforce_planning_management::rules::payroll as rules;

use super::{activate, an_org, seed_worker};
use sqlx::Row;

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Two salaried workers (one with a pension enrolment and approved
// overtime) get reconciled payslips; approve freezes the run.
async fn payroll_run_derives_reconciled_payslips() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let plain = seed_worker!(&request, &org, "E-2001", Some(3_600_000)).await;
        let enrolled = seed_worker!(&request, &org, "E-2002", Some(4_800_000)).await;
        activate!(&request, &plain).await;
        activate!(&request, &enrolled).await;
        // A pension plan + enrolment for the second worker.
        // WPM-R9: benefits administration (benefit plans and worker enrollments).
        let plan: Value = request
            .post("/api/benefit-plans")
            .json(&json!({
                "name": "Pension 5%", "kind": "pension", "provider": "Demo Provider",
                "worker_cost_minor": 15_000, "employer_cost_minor": 30_000,
                "currency": "GBP",
            }))
            .await
            .json();
        request
            .post(&format!("/api/workers/{enrolled}/benefit-enrollments"))
            .json(&json!({ "plan_pid": plan["pid"], "starts_on": "2026-01-01" }))
            .await
            .assert_status_ok();
        // Approved overtime inside the period: a full extra contracted
        // day (450 regular + 450 more = 450 overtime minutes).
        let entry: Value = request
            .post(&format!("/api/workers/{enrolled}/time-entries"))
            .json(&json!({ "worked_on": "2026-07-06", "minutes": 900 }))
            .await
            .json();
        request
            .post(&format!(
                "/api/time-entries/{}/approve",
                entry["pid"].as_str().unwrap()
            ))
            .await
            .assert_status_ok();
        // Unapproved time must NOT count: another 900-minute day left
        // in `recorded`.
        request
            .post(&format!("/api/workers/{enrolled}/time-entries"))
            .json(&json!({ "worked_on": "2026-07-07", "minutes": 900 }))
            .await
            .assert_status_ok();
        // Draft run over July.
        let run: Value = request
            .post("/api/payroll-runs")
            .json(&json!({
                "organization_ref": org,
                "period_start": "2026-07-01", "period_end": "2026-07-31",
            }))
            .await
            .json();
        let run_pid = run["pid"].as_str().unwrap().to_string();
        // Approve from draft is an illegal transition.
        let premature = request
            .post(&format!("/api/payroll-runs/{run_pid}/approve"))
            .await;
        assert_eq!(premature.status_code(), 422);
        // Calculate.
        let calculated: Value = request
            .post(&format!("/api/payroll-runs/{run_pid}/calculate"))
            .await
            .json();
        assert_eq!(calculated["payslips"], 2);
        // The answer says whose figures the tax line used (WPM-T383).
        assert_eq!(calculated["tax_stub"]["source"], "example");
        assert_eq!(calculated["tax_stub"]["currency"], "GBP");
        assert_eq!(
            calculated["tax_stub"]["allowance_minor"],
            rules::TAX_FREE_MINOR
        );
        assert_eq!(calculated["tax_stub"]["contracted_day_minutes"], 450);
        let payslips: Value = request
            .get(&format!("/api/payroll-runs/{run_pid}/payslips"))
            .await
            .json();
        let payslips = payslips.as_array().unwrap();
        assert_eq!(payslips.len(), 2);
        for slip in payslips {
            let gross = slip["gross_minor"].as_i64().unwrap();
            let net = slip["net_minor"].as_i64().unwrap();
            let deductions: i64 = slip["deductions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| d["amount_minor"].as_i64().unwrap())
                .try_fold(0_i64, i64::checked_add)
                .unwrap();
            assert_eq!(net, gross - deductions, "payslip reconciles");
        }
        // The enrolled worker's slip: base 400000 + overtime
        // (450 min × 400000 / 9750) + pension deduction present.
        let enrolled_slip = payslips
            .iter()
            .find(|s| s["worker_pid"].as_str() == Some(enrolled.as_str()))
            .unwrap();
        let expected_base = 400_000;
        let expected_overtime =
            rules::overtime_pay_minor(expected_base, 450, rules::MONTH_MINUTES).unwrap();
        assert_eq!(
            enrolled_slip["gross_minor"].as_i64().unwrap(),
            expected_base + expected_overtime,
            "only approved overtime feeds the gross"
        );
        assert!(
            enrolled_slip["deductions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| d["label"] == "Pension 5%"),
            "benefit worker-cost is a deduction line"
        );
        // Approve → immutable (no recalculate, no reopen); then paid.
        let revision = request
            .get(&format!("/api/payroll-runs/{run_pid}/payslips"))
            .await
            .header("payroll-revision")
            .to_str()
            .unwrap()
            .to_owned();
        request
            .post(&format!(
                "/api/payroll-runs/{run_pid}/approve?revision={revision}"
            ))
            .await
            .assert_status_ok();
        assert_eq!(
            request
                .post(&format!("/api/payroll-runs/{run_pid}/calculate"))
                .await
                .status_code(),
            422,
            "approved runs are immutable"
        );
        assert_eq!(
            request
                .post(&format!("/api/payroll-runs/{run_pid}/reopen"))
                .await
                .status_code(),
            422
        );
        request
            .post(&format!("/api/payroll-runs/{run_pid}/pay"))
            .await
            .assert_status_ok();
        // Self-service payslips list for the worker.
        let mine: Value = request
            .get(&format!("/api/workers/{enrolled}/payslips"))
            .await
            .json();
        assert_eq!(mine.as_array().unwrap().len(), 1);
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Benchmarks: band validation, and the comparison flags workers
// below/within/above without echoing salary amounts.
async fn benchmark_comparison_flags() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let low = seed_worker!(&request, &org, "E-3001", Some(2_000_000)).await;
        let high = seed_worker!(&request, &org, "E-3002", Some(9_900_000)).await;
        let bad_band = request
            .post("/api/benchmarks")
            .json(&json!({
                "job_title": "Engineer", "currency": "GBP",
                "min_minor": 500, "median_minor": 400, "max_minor": 600,
                "source": "survey", "as_of": "2026-04-01",
            }))
            .await;
        assert_eq!(bad_band.status_code(), 422, "min<=median<=max enforced");
        request
            .post("/api/benchmarks")
            .json(&json!({
                "job_title": "Engineer", "currency": "GBP",
                "min_minor": 3_000_000, "median_minor": 3_800_000, "max_minor": 4_600_000,
                "source": "survey", "as_of": "2026-04-01",
            }))
            .await
            .assert_status_ok();
        let comparison: Value = request
            .get(&format!("/api/benchmarks/comparison?organization={org}"))
            .await
            .json();
        let rows = comparison["rows"].as_array().unwrap();
        let flag_of = |pid: &str| {
            rows.iter()
                .find(|r| r["worker_pid"].as_str() == Some(pid))
                .and_then(|r| r["flag"].as_str().map(ToString::to_string))
        };
        assert_eq!(flag_of(&low).as_deref(), Some("below_min"));
        assert_eq!(flag_of(&high).as_deref(), Some("above_max"));
        // No salary amounts in the comparison payload.
        assert!(
            !comparison.to_string().contains("salary_minor"),
            "comparison echoes flags, not amounts"
        );
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A contractor is paid against an invoice, not through payroll (WPM-D58): with a rate recorded in
// the salary field they still get no payslip, while a permanent and a fixed-term worker do.
async fn a_contractor_gets_no_payslip() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let mut pids = Vec::new();
        for (number, kind, ends_on) in [
            ("E-3001", "permanent", None),
            ("E-3002", "fixed_term", Some("2027-12-31")),
            ("E-3003", "contractor", Some("2027-12-31")),
        ] {
            let created: Value = request
                .post("/api/workers")
                .json(&json!({
                    "person_ref": crate::requests::a_person(),
                    "organization_ref": org,
                    "worker_number": number,
                    "display_name": format!("Test Worker {number}"),
                    "employment_type": kind,
                    "department": "engineering",
                    "job_title": "Engineer",
                    "salary_minor": 3_600_000,
                    "salary_currency": "GBP",
                    "hired_on": "2026-01-05",
                    "engagement_ends_on": ends_on,
                }))
                .await
                .json();
            let pid = created["pid"].as_str().expect("worker pid").to_string();
            activate!(&request, &pid).await;
            pids.push(pid);
        }
        let run: Value = request
            .post("/api/payroll-runs")
            .json(&json!({
                "organization_ref": org,
                "period_start": "2026-07-01", "period_end": "2026-07-31",
            }))
            .await
            .json();
        let run_pid = run["pid"].as_str().unwrap().to_string();
        let calculated: Value = request
            .post(&format!("/api/payroll-runs/{run_pid}/calculate"))
            .await
            .json();
        assert_eq!(
            calculated["payslips"], 2,
            "the contractor is not paid through payroll"
        );
        let slips: Value = request
            .get(&format!("/api/payroll-runs/{run_pid}/payslips"))
            .await
            .json();
        let paid: Vec<&str> = slips
            .as_array()
            .unwrap()
            .iter()
            .map(|slip| slip["worker_pid"].as_str().unwrap())
            .collect();
        assert!(paid.contains(&pids[0].as_str()), "permanent is paid");
        assert!(paid.contains(&pids[1].as_str()), "fixed-term is paid");
        assert!(!paid.contains(&pids[2].as_str()), "contractor is not");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-T383: the stub is written for one currency. A run that would pay a worker in another
// currency is refused, names the worker and both currencies, and stays a draft with no payslip.
async fn the_payroll_stub_refuses_a_currency_it_was_not_written_for() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let pounds = seed_worker!(&request, &org, "E-2101", Some(3_600_000)).await;
        activate!(&request, &pounds).await;
        let yen: Value = request
            .post("/api/workers")
            .json(&json!({
                "person_ref": crate::requests::a_person(),
                "organization_ref": org,
                "worker_number": "E-2102",
                "display_name": "Test Worker E-2102",
                "employment_type": "permanent",
                "department": "engineering",
                "job_title": "Engineer",
                "salary_minor": 6_000_000,
                "salary_currency": "JPY",
                "hired_on": "2026-01-05",
            }))
            .await
            .json();
        let yen = yen["pid"].as_str().unwrap().to_string();
        activate!(&request, &yen).await;
        let run: Value = request
            .post("/api/payroll-runs")
            .json(&json!({
                "organization_ref": org,
                "period_start": "2026-07-01", "period_end": "2026-07-31",
            }))
            .await
            .json();
        let run_pid = run["pid"].as_str().unwrap().to_string();
        let refused = request
            .post(&format!("/api/payroll-runs/{run_pid}/calculate"))
            .await;
        assert_eq!(refused.status_code(), 422);
        let text = refused.text();
        assert!(
            text.contains("E-2102") && text.contains("GBP") && text.contains("JPY"),
            "{text}"
        );
        let after: Value = request
            .get(&format!("/api/payroll-runs/{run_pid}"))
            .await
            .json();
        assert_eq!(after["status"], "draft", "a refused run is not calculated");
        let payslips: Value = request
            .get(&format!("/api/payroll-runs/{run_pid}/payslips"))
            .await
            .json();
        assert_eq!(
            payslips.as_array().unwrap().len(),
            0,
            "no payslip is written"
        );
    })
    .await;
}

/// A deployer's yen stub for the length of a test, removed again however it ends (WPM-T401). The
/// settings are read on every calculation, and these tests run one at a time.
struct YenStub;

const YEN_STUB: [(&str, &str); 5] = [
    ("WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_CURRENCY", "JPY"),
    (
        "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_ALLOWANCE_MINOR",
        "100000",
    ),
    (
        "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_RATE_PERCENT",
        "10",
    ),
    (
        "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_MONTH_MINUTES",
        "9600",
    ),
    (
        "WORKFORCE_PLANNING_MANAGEMENT_CONTRACTED_DAY_MINUTES",
        "480",
    ),
];

impl YenStub {
    fn new() -> Self {
        for (name, value) in YEN_STUB {
            unsafe { std::env::set_var(name, value) };
        }
        Self
    }
}

impl Drop for YenStub {
    fn drop(&mut self) {
        for (name, _) in YEN_STUB {
            unsafe { std::env::remove_var(name) };
        }
    }
}

/// Open and calculate a July run for `org`: the run, the status code and the body.
async fn calculate_july(request: &axa_test::TestServer, org: &str) -> (String, u16, String) {
    let run: Value = request
        .post("/api/payroll-runs")
        .json(&json!({
            "organization_ref": org,
            "period_start": "2026-07-01", "period_end": "2026-07-31",
        }))
        .await
        .json();
    let run_pid = run["pid"].as_str().unwrap().to_string();
    let response = request
        .post(&format!("/api/payroll-runs/{run_pid}/calculate"))
        .await;
    (run_pid, response.status_code().as_u16(), response.text())
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-T401: a deployer's stub in another currency (yen, exponent 0) calculates, the answer says it is
// the deployer's, and a run that would pay someone in pounds under it is refused.
async fn a_configured_yen_stub_calculates_and_refuses_pounds() {
    crate::requests::request_open(|request, _ctx| async move {
        let _stub = YenStub::new();
        let org = an_org();
        let yen: Value = request
            .post("/api/workers")
            .json(&json!({
                "person_ref": crate::requests::a_person(),
                "organization_ref": org,
                "worker_number": "E-2201",
                "display_name": "Test Worker E-2201",
                "employment_type": "permanent",
                "department": "engineering",
                "job_title": "Engineer",
                "salary_minor": 6_000_000,
                "salary_currency": "JPY",
                "hired_on": "2026-01-05",
            }))
            .await
            .json();
        let yen = yen["pid"].as_str().unwrap().to_string();
        activate!(&request, &yen).await;
        let (run_pid, status, body) = calculate_july(&request, &org).await;
        assert_eq!(status, 200, "{body}");
        let calculated: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(calculated["payslips"], 1);
        assert_eq!(calculated["tax_stub"]["source"], "configured");
        assert_eq!(calculated["tax_stub"]["currency"], "JPY");
        assert_eq!(calculated["tax_stub"]["allowance_minor"], 100_000);
        assert_eq!(calculated["tax_stub"]["rate_percent"], 10);
        assert_eq!(calculated["tax_stub"]["month_minutes"], 9_600);
        assert_eq!(calculated["tax_stub"]["contracted_day_minutes"], 480);
        let payslips: Value = request
            .get(&format!("/api/payroll-runs/{run_pid}/payslips"))
            .await
            .json();
        let slip = &payslips.as_array().unwrap()[0];
        // 6,000,000 yen a year is 500,000 a month; tax is 10% of what is above 100,000.
        assert_eq!(slip["currency"], "JPY");
        assert_eq!(slip["gross_minor"], 500_000);
        let tax = slip["deductions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["label"] == "tax")
            .unwrap();
        assert_eq!(tax["amount_minor"], 40_000);
        assert_eq!(slip["net_minor"], 460_000);

        // Under the yen stub a worker paid in pounds is refused, naming both currencies; nothing written.
        let other = an_org();
        let pounds = seed_worker!(&request, &other, "E-2202", Some(3_600_000)).await;
        activate!(&request, &pounds).await;
        let (refused_pid, status, text) = calculate_july(&request, &other).await;
        assert_eq!(status, 422);
        assert!(
            text.contains("E-2202") && text.contains("JPY") && text.contains("GBP"),
            "{text}"
        );
        let after: Value = request
            .get(&format!("/api/payroll-runs/{refused_pid}"))
            .await
            .json();
        assert_eq!(after["status"], "draft");
    })
    .await;
}

/// A deployer's contracted day of six hours for the length of a test, removed again however it ends
/// (WPM-T405). Read on every calculation and every timesheet read; these tests run one at a time.
struct SixHourDay;

impl SixHourDay {
    fn new() -> Self {
        unsafe {
            std::env::set_var(
                "WORKFORCE_PLANNING_MANAGEMENT_CONTRACTED_DAY_MINUTES",
                "360",
            )
        };
        Self
    }
}

impl Drop for SixHourDay {
    fn drop(&mut self) {
        unsafe { std::env::remove_var("WORKFORCE_PLANNING_MANAGEMENT_CONTRACTED_DAY_MINUTES") };
    }
}

/// Record a time entry and approve it.
async fn approved_time(request: &axa_test::TestServer, worker: &str, body: Value) {
    let entry: Value = request
        .post(&format!("/api/workers/{worker}/time-entries"))
        .json(&body)
        .await
        .json();
    request
        .post(&format!(
            "/api/time-entries/{}/approve",
            entry["pid"].as_str().expect("time entry pid")
        ))
        .await
        .assert_status_ok();
}

/// The derived overtime minutes per day in a worker's timesheet.
async fn timesheet_overtime(request: &axa_test::TestServer, worker: &str) -> Vec<(String, i64)> {
    let listed: Value = request
        .get(&format!(
            "/api/workers/{worker}/time-entries?from=2026-07-01&to=2026-07-31"
        ))
        .await
        .json();
    listed["overtime"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            (
                d["worked_on"].as_str().unwrap().to_string(),
                d["overtime_minutes"].as_i64().unwrap(),
            )
        })
        .collect()
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-T405 (follows WPM-T401's "Not tested"): with WORKFORCE_PLANNING_MANAGEMENT_CONTRACTED_DAY_MINUTES set to 360, the
// timesheet's derived overtime and the payslip's overtime line both count from the deployer's day,
// scaled by FTE, not from the 450-minute example.
async fn overtime_counts_from_a_configured_contracted_day() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let full = seed_worker!(&request, &org, "E-2301", Some(3_600_000)).await;
        let half: Value = request
            .post("/api/workers")
            .json(&json!({
                "person_ref": crate::requests::a_person(),
                "organization_ref": org,
                "worker_number": "E-2302",
                "display_name": "Test Worker E-2302",
                "employment_type": "permanent",
                "department": "engineering",
                "job_title": "Engineer",
                "salary_minor": 3_600_000,
                "salary_currency": "GBP",
                "fte_percent": 50,
                "hired_on": "2026-01-05",
            }))
            .await
            .json();
        let half = half["pid"].as_str().unwrap().to_string();
        activate!(&request, &full).await;
        activate!(&request, &half).await;
        // Full time: 600 regular minutes one day, 30 explicit overtime minutes the next.
        approved_time(
            &request,
            &full,
            json!({ "worked_on": "2026-07-06", "minutes": 600 }),
        )
        .await;
        approved_time(
            &request,
            &full,
            json!({ "worked_on": "2026-07-07", "minutes": 30, "kind": "overtime" }),
        )
        .await;
        // Half time: 300 regular minutes in a day.
        approved_time(
            &request,
            &half,
            json!({ "worked_on": "2026-07-06", "minutes": 300 }),
        )
        .await;

        // The example day first, so the configured day is seen to change the answer.
        assert_eq!(
            timesheet_overtime(&request, &full).await,
            vec![
                ("2026-07-06".to_string(), 150),
                ("2026-07-07".to_string(), 30)
            ]
        );
        assert_eq!(
            timesheet_overtime(&request, &half).await,
            vec![("2026-07-06".to_string(), 75)]
        );

        let _day = SixHourDay::new();
        // Timesheet: 600 - 360 = 240, the explicit 30 as recorded; half time 300 - 180 = 120.
        assert_eq!(
            timesheet_overtime(&request, &full).await,
            vec![
                ("2026-07-06".to_string(), 240),
                ("2026-07-07".to_string(), 30)
            ]
        );
        assert_eq!(
            timesheet_overtime(&request, &half).await,
            vec![("2026-07-06".to_string(), 120)]
        );

        // Payroll: the same minutes feed the overtime line, and the answer names the day in force.
        let (run_pid, status, body) = calculate_july(&request, &org).await;
        assert_eq!(status, 200, "{body}");
        let calculated: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(calculated["payslips"], 2);
        assert_eq!(calculated["tax_stub"]["contracted_day_minutes"], 360);
        // The contracted day is its own setting: the tax stub is still the example.
        assert_eq!(calculated["tax_stub"]["source"], "example");
        assert_eq!(
            calculated["tax_stub"]["month_minutes"],
            rules::MONTH_MINUTES
        );
        let payslips: Value = request
            .get(&format!("/api/payroll-runs/{run_pid}/payslips"))
            .await
            .json();
        let gross = |worker: &str| {
            payslips
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["worker_pid"].as_str() == Some(worker))
                .unwrap()["gross_minor"]
                .as_i64()
                .unwrap()
        };
        let full_base = rules::monthly_base_minor(3_600_000, 100).unwrap();
        let half_base = rules::monthly_base_minor(3_600_000, 50).unwrap();
        let full_expected =
            full_base + rules::overtime_pay_minor(full_base, 270, rules::MONTH_MINUTES).unwrap();
        let half_expected =
            half_base + rules::overtime_pay_minor(full_base, 120, rules::MONTH_MINUTES).unwrap();
        assert_eq!(gross(&full), full_expected);
        assert_eq!(gross(&half), half_expected);
        // Not what the example day would have paid (150 + 30 and 75 minutes).
        assert_ne!(
            gross(&full),
            full_base + rules::overtime_pay_minor(full_base, 180, rules::MONTH_MINUTES).unwrap()
        );
        assert_ne!(
            gross(&half),
            half_base + rules::overtime_pay_minor(full_base, 75, rules::MONTH_MINUTES).unwrap()
        );
    })
    .await;
}

// WPM-R321: a person working their notice is paid, and the answer names whoever was employed in the month and has no payslip.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_run_pays_notice_and_names_who_it_leaves_off() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let leaving = seed_worker!(&request, &org, "E-4801", Some(3_600_000)).await;
        activate!(&request, &leaving).await;
        request
            .post(&format!("/api/workers/{leaving}/status"))
            .json(&json!({ "to": "offboarding" }))
            .await
            .assert_status_ok();
        let unpaid = seed_worker!(&request, &org, "E-4802", None).await;
        activate!(&request, &unpaid).await;
        let joining = seed_worker!(&request, &org, "E-4803", Some(3_600_000)).await;

        let (run_pid, status, body) = calculate_july(&request, &org).await;
        assert_eq!(status, 200, "{body}");
        let calculated: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(calculated["payslips"], 1);
        assert_eq!(
            calculated["left_off"],
            json!([
                { "worker_pid": unpaid, "worker_number": "E-4802", "reason": "no_salary" },
                { "worker_pid": joining, "worker_number": "E-4803", "reason": "onboarding" },
            ])
        );
        let payslips: Value = request
            .get(&format!("/api/payroll-runs/{run_pid}/payslips"))
            .await
            .json();
        assert_eq!(payslips[0]["worker_pid"], json!(leaving));
    })
    .await;
}

// WPM-T772: a benefit in another currency than the pay is on no payslip and is named in the answer; and a run's payslips stay readable
// when a worker's record is deleted.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_run_names_benefits_it_cannot_deduct_and_outlives_a_worker() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let kept = seed_worker!(&request, &org, "E-4811", Some(3_600_000)).await;
        activate!(&request, &kept).await;
        let removed = seed_worker!(&request, &org, "E-4812", Some(3_600_000)).await;
        activate!(&request, &removed).await;
        for (name, currency) in [("Dental", "GBP"), ("Dental abroad", "EUR")] {
            let plan: Value = request
                .post("/api/benefit-plans")
                .json(&json!({ "name": name, "kind": "dental", "provider": "Provider", "worker_cost_minor": 1_000,
                               "employer_cost_minor": 0, "currency": currency }))
                .await
                .json();
            request
                .post(&format!("/api/workers/{kept}/benefit-enrollments"))
                .json(&json!({ "plan_pid": plan["pid"], "starts_on": "2026-01-05" }))
                .await
                .assert_status_ok();
        }
        let (run_pid, status, body) = calculate_july(&request, &org).await;
        assert_eq!(status, 200, "{body}");
        let calculated: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(
            calculated["benefits_not_deducted"],
            json!([{ "worker_pid": kept, "worker_number": "E-4811", "plan": "Dental abroad", "currency": "EUR" }])
        );
        let revision = calculated["revision"].as_str().unwrap();
        let pending = request.get(&format!("/api/payroll-runs/{run_pid}/exceptions?revision={revision}")).await;
        assert_eq!(pending.json::<Value>(), calculated["benefits_not_deducted"]);
        request.delete(&format!("/api/workers/{removed}")).await.assert_status_ok();
        let answer = request.get(&format!("/api/payroll-runs/{run_pid}/payslips")).await;
        assert_eq!(answer.status_code(), 200, "{}", answer.text());
        let payslips: Value = answer.json();
        let owners: Vec<&str> = payslips.as_array().unwrap().iter().filter_map(|s| s["worker_pid"].as_str()).collect();
        assert_eq!(owners, [kept.as_str(), removed.as_str()]);
        // The advisory checks still judge the removed worker's payslip, as they do the other.
        for check in ["minimum-wage-check", "overtime-check"] {
            let answer: Value = request
                .get(&format!("/api/payroll-runs/{run_pid}/{check}"))
                .await
                .json();
            let reason = |worker: &str| {
                let rows = answer["workers"].as_array().unwrap();
                let row = rows.iter().find(|row| row["worker_pid"] == worker);
                row.map(|row| row["reason"].clone())
            };
            assert_eq!(reason(&removed), Some(json!("no_work_jurisdiction")), "{check}: {answer}");
            assert_eq!(reason(&kept), reason(&removed), "{check}: {answer}");
        }
        let labels = payslips[0]["deductions"].to_string();
        assert!(labels.contains("Dental") && !labels.contains("Dental abroad"), "{labels}");
    })
    .await;
}

// WPM-R322: one live run for an organization and month, whether the second request comes later or at the same moment.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn an_organization_has_one_payroll_run_a_month() {
    crate::requests::request_open(|request, _ctx| async move {
        let open = |org: String, start: &'static str, end: &'static str| {
            let request = &request;
            async move {
                let answer = request
                    .post("/api/payroll-runs")
                    .json(&json!({ "organization_ref": org, "period_start": start, "period_end": end }))
                    .await;
                (answer.status_code().as_u16(), answer.text())
            }
        };
        let org = an_org();
        let (status, first) = open(org.clone(), "2026-07-01", "2026-07-31").await;
        assert_eq!(status, 200, "{first}");
        let first: Value = serde_json::from_str(&first).unwrap();
        let (status, second) = open(org.clone(), "2026-07-01", "2026-07-31").await;
        assert_eq!(status, 422);
        assert!(second.contains(first["pid"].as_str().unwrap()), "{second}");
        // Another month, and the same month elsewhere, are their own runs.
        assert_eq!(open(org, "2026-08-01", "2026-08-31").await.0, 200);
        assert_eq!(open(an_org(), "2026-07-01", "2026-07-31").await.0, 200);

        let raced = an_org();
        let (a, b) = tokio::join!(
            open(raced.clone(), "2026-07-01", "2026-07-31"),
            open(raced, "2026-07-01", "2026-07-31"),
        );
        let mut statuses = [a.0, b.0];
        statuses.sort_unstable();
        assert_eq!(statuses, [200, 422], "{a:?} {b:?}");
    })
    .await;
}

// WPM-R322: of the runs stored for one month before the rule, one stands and the others are marked. A marked run can be read and
// reopened; it is never calculated, approved or paid, so nobody is paid twice.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_run_marked_as_repeating_a_month_is_never_paid() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "RM-1", Some(3_600_000)).await;
        activate!(&request, &worker).await;
        let (run, status, text) = calculate_july(&request, &org).await;
        assert_eq!(status, 200, "{text}");
        sqlx::query("UPDATE payroll_runs SET repeats_month = TRUE WHERE pid = $1::uuid")
            .bind(&run)
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        let step = |action: &'static str| {
            let request = &request;
            let path = format!("/api/payroll-runs/{run}/{action}");
            async move {
                let answer = request.post(&path).await;
                (answer.status_code().as_u16(), answer.text())
            }
        };
        let (status, text) = step("approve").await;
        assert_eq!(status, 422, "{text}");
        assert!(
            text.contains("already covers this organization and month"),
            "{text}"
        );
        let (status, text) = step("reopen").await;
        assert_eq!(
            status, 200,
            "reopening moves it away from being paid: {text}"
        );
        let (status, text) = step("calculate").await;
        assert_eq!(status, 422, "{text}");
        assert!(
            text.contains("already covers this organization and month"),
            "{text}"
        );
        let stored: Value = request
            .get(&format!("/api/payroll-runs/{run}"))
            .await
            .json();
        assert_eq!(stored["status"], "draft", "{stored}");
    })
    .await;
}

// WPM-T670: base pay is a monthly amount, so a run's period is one whole calendar month. A week, a period over a month
// end, two months and a short February are refused when the run is opened, and nothing is stored. A run stored before
// the rule (put there directly) is not calculated as if it were a month, makes no payslip, and can still be read.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_payroll_run_is_one_whole_calendar_month() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "E-4701", Some(3_600_000)).await;
        activate!(&request, &worker).await;
        let open = |start: &'static str, end: &'static str| {
            let (request, org) = (&request, org.clone());
            async move {
                request
                    .post("/api/payroll-runs")
                    .json(&json!({ "organization_ref": org, "period_start": start, "period_end": end }))
                    .await
            }
        };
        for (start, end, why) in [
            ("2026-07-01", "2026-07-07", "seven days"),
            ("2026-07-15", "2026-08-14", "over a month end"),
            ("2026-07-01", "2026-08-31", "two months"),
            ("2026-07-02", "2026-07-31", "a day late"),
            ("2028-02-01", "2028-02-28", "February of a leap year, a day short"),
        ] {
            let refused = open(start, end).await;
            assert_eq!(refused.status_code(), 422, "{why}: {}", refused.text());
            assert!(refused.text().contains("one complete calendar month"), "{why}: {}", refused.text());
        }
        let listed: Value = request.get("/api/payroll-runs").await.json();
        let ours = |listed: &Value| {
            listed
                .as_array()
                .unwrap()
                .iter()
                .filter(|run| run["organization_ref"] == org.as_str())
                .count()
        };
        assert_eq!(ours(&listed), 0, "a refused run is not stored");

        // Whole months are accepted: February in a leap year and in a common year, and a 31-day month.
        for (start, end) in [("2028-02-01", "2028-02-29"), ("2027-02-01", "2027-02-28")] {
            let made = open(start, end).await;
            assert_eq!(made.status_code(), 200, "{start}: {}", made.text());
        }
        let run: Value = open("2026-07-01", "2026-07-31").await.json();
        let run_pid = run["pid"].as_str().unwrap().to_string();

        // A draft stored with a seven-day period before the rule: calculating it is refused, and no payslip is made.
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE payroll_runs SET period_end = '2026-07-07' WHERE pid = '{run_pid}'"
        )))
        .execute(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        let refused = request.post(&format!("/api/payroll-runs/{run_pid}/calculate")).await;
        assert_eq!(refused.status_code(), 422, "{}", refused.text());
        assert!(refused.text().contains("one complete calendar month"), "{}", refused.text());
        let slips: Value = request.get(&format!("/api/payroll-runs/{run_pid}/payslips")).await.json();
        assert_eq!(slips.as_array().map(Vec::len), Some(0), "nothing was paid for the week");
        let read: Value = request.get(&format!("/api/payroll-runs/{run_pid}")).await.json();
        assert_eq!(read["status"], "draft", "the stored run is still there to read");
        assert_eq!(read["period_end"], "2026-07-07");

        // Put back to the whole month, the same run calculates, and the illustrative tax source is still named.
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE payroll_runs SET period_end = '2026-07-31' WHERE pid = '{run_pid}'"
        )))
        .execute(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        let calculated = request.post(&format!("/api/payroll-runs/{run_pid}/calculate")).await;
        assert_eq!(calculated.status_code(), 200, "{}", calculated.text());
        let calculated: Value = calculated.json();
        assert_eq!(calculated["payslips"], 1);
        assert_eq!(calculated["tax_stub"]["source"], "example");

        // A calculated run whose stored period is not a month (finalised before the rule) is left as it is: it reads,
        // its payslip stays, and it can still be approved.
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE payroll_runs SET period_end = '2026-07-07' WHERE pid = '{run_pid}'"
        )))
        .execute(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        let slips: Value = request.get(&format!("/api/payroll-runs/{run_pid}/payslips")).await.json();
        assert_eq!(slips.as_array().map(Vec::len), Some(1));
        let revision = request.get(&format!("/api/payroll-runs/{run_pid}/payslips")).await.header("payroll-revision").to_str().unwrap().to_owned();
        request
            .post(&format!("/api/payroll-runs/{run_pid}/approve?revision={revision}"))
            .await
            .assert_status_ok();
    })
    .await;
}

// WPM-R218, WPM-D156, WPM-D160 (WPM-T415): the advisory minimum-wage check follows each worker's place of work. Six payslips for July,
// each with 160 recorded hours: pay well above, just above (inside the margin), and below the floor; a worker whose place of work is
// not recorded; a jurisdiction recorded as setting no floor; and one that is recorded but configures nothing. Unknown is never ok,
// "none by law" is its own answer, nothing is refused, and the audit entry holds counts and no worker.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn the_minimum_wage_check_is_advisory_and_follows_the_place_of_work() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        // Annual salaries of 36 000.00, 24 960.00 and 12 000.00 pay 3 000.00, 2 080.00 and 1 000.00 for a month: 18.75, 13.00 and
        // 6.25 an hour over 160 hours. The floor below is 12.71.
        let mut slips = Vec::new();
        for (number, salary) in [
            ("MW-ABOVE", 3_600_000),
            ("MW-NEAR", 2_496_000),
            ("MW-BELOW", 1_200_000),
            ("MW-NOWHERE", 3_600_000),
            ("MW-NOFLOOR", 3_600_000),
            ("MW-BLANK", 3_600_000),
        ] {
            let pid = seed_worker!(&request, &org, number, Some(salary)).await;
            activate!(&request, &pid).await;
            let mut day = workforce_planning_management::dates::ymd(2026, 7, 1).unwrap();
            for _ in 0..20 {
                request
                    .post(&format!("/api/workers/{pid}/time-entries"))
                    .json(&json!({ "worked_on": day, "minutes": 480 }))
                    .await
                    .assert_status_ok();
                day += workforce_planning_management::dates::days(1);
            }
            slips.push((number, pid));
        }
        let pid_of = |number: &str| slips.iter().find(|(n, _)| *n == number).unwrap().1.clone();

        for body in [
            json!({ "organization_ref": org, "code": "XA", "layer": "national" }),
            json!({ "organization_ref": org, "code": "XB", "layer": "national" }),
            json!({ "organization_ref": org, "code": "XC", "layer": "national" }),
        ] {
            request.post("/api/jurisdictions").json(&body).await.assert_status_ok();
        }
        for (code, key, value) in [
            ("XA", "minimum_wage.currency", json!(["GBP"])),
            ("XA", "minimum_wage.hourly_minor.adult", json!(1271)),
            ("XA", "minimum_wage.near_margin_bp", json!(500)),
            ("XB", "minimum_wage.none_by_law", json!(true)),
        ] {
            request
                .post("/api/jurisdiction-parameters")
                .json(&json!({ "organization_ref": org, "code": code, "key": key, "value": value,
                               "effective_from": "2000-01-01", "source": "synthetic test profile", "status": "example" }))
                .await
                .assert_status_ok();
        }
        for (number, code) in [
            ("MW-ABOVE", "XA"),
            ("MW-NEAR", "XA"),
            ("MW-BELOW", "XA"),
            ("MW-NOFLOOR", "XB"),
            ("MW-BLANK", "XC"),
        ] {
            request
                .put(&format!("/api/workers/{}", pid_of(number)))
                .json(&json!({ "work_jurisdiction": code }))
                .await
                .assert_status_ok();
        }

        let run: Value = request
            .post("/api/payroll-runs")
            .json(&json!({ "organization_ref": org, "period_start": "2026-07-01", "period_end": "2026-07-31" }))
            .await
            .json();
        let run_pid = run["pid"].as_str().unwrap().to_string();
        request.post(&format!("/api/payroll-runs/{run_pid}/calculate")).await.assert_status_ok();

        let check: Value = request
            .get(&format!("/api/payroll-runs/{run_pid}/minimum-wage-check"))
            .await
            .json();
        assert_eq!(check["indicative"], true);
        assert!(check["note"].as_str().unwrap().contains("not a statement that an employer complies"));
        assert_eq!(check["payslips"], 6);
        assert_eq!(check["counts"]["ok"], 1);
        assert_eq!(check["counts"]["near"], 1);
        assert_eq!(check["counts"]["below"], 1);
        assert_eq!(check["counts"]["none_by_law"], 1);
        assert_eq!(check["counts"]["unknown"], 2);
        assert_eq!(check["unknown_reasons"]["no_work_jurisdiction"], 1);
        assert_eq!(check["unknown_reasons"]["no_floor_configured"], 1);
        let outcome = |number: &str| -> (String, Value) {
            let row = check["workers"]
                .as_array()
                .unwrap()
                .iter()
                .find(|w| w["worker_pid"] == pid_of(number).as_str())
                .unwrap();
            (row["outcome"].as_str().unwrap().to_string(), row["reason"].clone())
        };
        assert_eq!(outcome("MW-ABOVE").0, "ok");
        assert_eq!(outcome("MW-NEAR").0, "near");
        assert_eq!(outcome("MW-BELOW").0, "below");
        assert_eq!(outcome("MW-NOFLOOR").0, "none_by_law");
        assert_eq!(outcome("MW-NOWHERE"), ("unknown".to_string(), json!("no_work_jurisdiction")));
        assert_eq!(outcome("MW-BLANK"), ("unknown".to_string(), json!("no_floor_configured")));
        // One floor for everyone: no age bands, so no birth date was needed and none is returned.
        assert!(check["workers"][0]["band"] == "adult");
        let text = check.to_string();
        assert!(!text.contains("birth") && !text.contains("\"age\""), "no birth date or age in the answer: {text}");

        // Advisory: the run is unchanged and can still be approved.
        let revision = request.get(&format!("/api/payroll-runs/{run_pid}/payslips")).await.header("payroll-revision").to_str().unwrap().to_owned();
        request.post(&format!("/api/payroll-runs/{run_pid}/approve?revision={revision}")).await.assert_status_ok();

        // The audit entry holds the counts and no worker.
        let counted: i64 = sqlx::query(sqlx::AssertSqlSafe(format!("SELECT count(*) AS n FROM audit_logs WHERE entity_pid = '{run_pid}' AND action = 'minimum_wage_checked' AND snapshot->'counts'->>'below' = '1'"))).fetch_optional(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap()
            .unwrap()
            .try_get("n")
            .unwrap();
        assert_eq!(counted, 1);
        for (_, pid) in &slips {
            let leaked: i64 = sqlx::query(sqlx::AssertSqlSafe(format!("SELECT count(*) AS n FROM audit_logs WHERE action = 'minimum_wage_checked' AND snapshot::text LIKE '%{pid}%'"))).fetch_optional(workforce_planning_management::db::pool(&ctx))
                .await
                .unwrap()
                .unwrap()
                .try_get("n")
                .unwrap();
            assert_eq!(leaked, 0, "a worker is named in the audit entry");
        }
    })
    .await;
}

// WPM-D267 (WPM-T773): a run is one calendar month paid a twelfth of the year, so a monthly minimum is compared by the month. Pay of exactly
// the minimum meets it in January and in February, and pay a pound a month under it meets it in neither.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_monthly_minimum_wage_gives_one_answer_in_a_long_month_and_a_short_one() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        request
            .post("/api/jurisdictions")
            .json(&json!({ "organization_ref": org, "code": "XA", "layer": "national" }))
            .await
            .assert_status_ok();
        for (key, value) in [
            ("minimum_wage.currency", json!(["GBP"])),
            ("minimum_wage.monthly_minor.adult", json!(200_000)),
        ] {
            request
                .post("/api/jurisdiction-parameters")
                .json(&json!({ "organization_ref": org, "code": "XA", "key": key, "value": value,
                               "effective_from": "2000-01-01", "source": "synthetic test profile", "status": "example" }))
                .await
                .assert_status_ok();
        }
        // 24 000.00 and 23 988.00 a year are 2 000.00 and 1 999.00 a month.
        let mut people = Vec::new();
        for (number, salary) in [("MW-EXACT", 2_400_000), ("MW-UNDER", 2_398_800)] {
            let pid = seed_worker!(&request, &org, number, Some(salary)).await;
            activate!(&request, &pid).await;
            request
                .put(&format!("/api/workers/{pid}"))
                .json(&json!({ "work_jurisdiction": "XA" }))
                .await
                .assert_status_ok();
            people.push(pid);
        }
        for (start, end) in [("2026-01-01", "2026-01-31"), ("2026-02-01", "2026-02-28")] {
            let run: Value = request
                .post("/api/payroll-runs")
                .json(&json!({ "organization_ref": org, "period_start": start, "period_end": end }))
                .await
                .json();
            let run = run["pid"].as_str().unwrap().to_string();
            request.post(&format!("/api/payroll-runs/{run}/calculate")).await.assert_status_ok();
            let check: Value = request.get(&format!("/api/payroll-runs/{run}/minimum-wage-check")).await.json();
            let outcome = |pid: &str| {
                let rows = check["workers"].as_array().unwrap();
                rows.iter().find(|w| w["worker_pid"] == pid).unwrap()["outcome"].clone()
            };
            assert_eq!(outcome(&people[0]), "ok", "{start}: {check}");
            assert_eq!(outcome(&people[1]), "below", "{start}: {check}");
        }
    })
    .await;
}

// WPM-R219, WPM-D157, WPM-D160, WPM-D162 (WPM-T418): the advisory overtime check. Weekly bands follow the worker's place of work and the
// status a person recorded on the seat they hold; the premium is the extra over the base rate and no payslip changes. An exempt seat
// is `exempt` (with the weekly-floor flag), a seat nobody recorded and a worker with no seat are `unknown`, a place that sets none by
// law says so, and a place with no bands says `no_limit_configured`. Never a silent zero.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
#[allow(clippy::too_many_lines)] // one scenario read top to bottom
async fn the_overtime_premium_is_in_gross_and_the_check_follows_the_seat_and_the_place() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let mut pids = std::collections::BTreeMap::new();
        for (number, salary, code, status) in [
            ("OT-NONEX", 3_600_000, "XA", &["non_exempt"][..]),
            ("OT-HALF", 3_600_000, "XA", &["non_exempt"]),
            ("OT-EXEMPT", 2_400_000, "XA", &["exempt"]),
            ("OT-UNREC", 3_600_000, "XA", &["unknown"]),
            ("OT-NOSEAT", 3_600_000, "XA", &[]),
            ("OT-TWO", 3_600_000, "XA", &["non_exempt", "exempt"]),
            ("OT-NONE", 3_600_000, "XB", &["non_exempt"]),
            ("OT-BLANK", 3_600_000, "XC", &["non_exempt"]),
        ] {
            let pid = seed_worker!(&request, &org, number, Some(salary)).await;
            activate!(&request, &pid).await;
            request
                .put(&format!("/api/workers/{pid}"))
                .json(&json!({ "work_jurisdiction": code }))
                .await
                .assert_status_ok();
            for status in status {
                let seat: Value = request
                    .post("/api/positions")
                    .json(&json!({ "organization_ref": org, "cost_centre": "CC-OT", "title": number,
                                   "budget_fte_percent": 100, "funding_kind": "core", "overtime_status": status }))
                    .await
                    .json();
                let seat = seat["pid"].as_str().unwrap().to_string();
                request
                    .post(&format!("/api/positions/{seat}/status"))
                    .json(&json!({ "to": "approved" }))
                    .await
                    .assert_status_ok();
                request
                    .put(&format!("/api/positions/{seat}/holder"))
                    .json(&json!({ "worker_pid": pid }))
                    .await
                    .assert_status_ok();
            }
            pids.insert(number, pid);
        }
        // The same full-time salary at half time.
        sqlx::query("UPDATE workers SET fte_percent = 50 WHERE pid = $1::uuid")
            .bind(&pids["OT-HALF"])
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        // Monday 2026-07-06 to Friday 2026-07-10: nine hours a day, forty-five in the week.
        for number in ["OT-NONEX", "OT-HALF"] {
            for day in 6..=10 {
                approved_time(
                    &request,
                    &pids[number],
                    json!({ "worked_on": format!("2026-07-{day:02}"), "minutes": 540 }),
                )
                .await;
            }
        }
        for body in [
            json!({ "organization_ref": org, "code": "XA", "layer": "national" }),
            json!({ "organization_ref": org, "code": "XB", "layer": "national" }),
            json!({ "organization_ref": org, "code": "XC", "layer": "national" }),
        ] {
            request.post("/api/jurisdictions").json(&body).await.assert_status_ok();
        }
        for (code, key, value) in [
            ("XA", "overtime.bands", json!(["week:2400:15000"])),
            ("XA", "overtime.exempt_salary_floor_minor_weekly", json!(100_000)),
            ("XB", "overtime.none_by_law", json!(true)),
        ] {
            request
                .post("/api/jurisdiction-parameters")
                .json(&json!({ "organization_ref": org, "code": code, "key": key, "value": value,
                               "effective_from": "2000-01-01", "source": "synthetic test profile", "status": "example" }))
                .await
                .assert_status_ok();
        }
        let run: Value = request
            .post("/api/payroll-runs")
            .json(&json!({ "organization_ref": org, "period_start": "2026-07-01", "period_end": "2026-07-31" }))
            .await
            .json();
        let run_pid = run["pid"].as_str().unwrap().to_string();
        request.post(&format!("/api/payroll-runs/{run_pid}/calculate")).await.assert_status_ok();
        let before: Value = request.get(&format!("/api/payroll-runs/{run_pid}/payslips")).await.json();

        let check: Value = request
            .get(&format!("/api/payroll-runs/{run_pid}/overtime-check"))
            .await
            .json();
        assert_eq!(check["indicative"], true);
        let of = |number: &str| {
            check["workers"]
                .as_array()
                .unwrap()
                .iter()
                .find(|w| w["worker_pid"].as_str() == Some(pids[number].as_str()))
                .cloned()
                .unwrap()
        };
        let non_exempt = of("OT-NONEX");
        assert_eq!(non_exempt["outcome"], "derived", "{non_exempt}");
        assert_eq!(non_exempt["overtime_minutes"], 300, "five hours past forty");
        let base = rules::monthly_base_minor(3_600_000, 100).unwrap();
        let expected = rules::overtime_pay_minor(base, 300, rules::MONTH_MINUTES).unwrap() / 2;
        let premium = non_exempt["premium_minor"].as_i64().unwrap();
        assert!((premium - expected).abs() <= 1, "half the base rate on 300 minutes: {premium} vs {expected}");
        assert_eq!(
            of("OT-HALF")["premium_minor"].as_i64(),
            Some(premium),
            "the same premium at half time (WPM-R320)"
        );
        let exempt = of("OT-EXEMPT");
        assert_eq!(exempt["outcome"], "exempt");
        assert_eq!(exempt["below_exempt_floor"], true, "461.54 a week is under 1000.00");
        assert_eq!(of("OT-UNREC")["outcome"], "unknown");
        assert_eq!(of("OT-UNREC")["reason"], "status_not_recorded");
        assert_eq!(of("OT-NOSEAT")["reason"], "no_position");
        assert_eq!(of("OT-TWO")["reason"], "positions_disagree", "two seats, two answers: neither is chosen");
        assert_eq!(of("OT-NONE")["outcome"], "none_by_law");
        assert_eq!(of("OT-BLANK")["outcome"], "no_limit_configured");
        assert_eq!(check["counts"]["derived"], 2);
        assert!(!check.to_string().contains("OT-NONEX"), "no worker number or name");

        // The check moves no payslip, and the calculation that came first already holds the premium (WPM-D169): in gross, shown as its
        // own line, and for nobody who could not be derived.
        let after: Value = request.get(&format!("/api/payroll-runs/{run_pid}/payslips")).await.json();
        assert_eq!(before, after);
        let slip = |number: &str| {
            before
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["worker_pid"].as_str() == Some(pids[number].as_str()))
                .cloned()
                .unwrap()
        };
        let paid = slip("OT-NONEX");
        assert_eq!(paid["statutory_overtime_minor"].as_i64(), Some(premium), "the same premium the check shows");
        // Nine hours a day against the example 7.5 hour contracted day: 450 minutes of contractual overtime, paid at the base rate. The
        // statutory premium is the extra over that rate, so the two add and never pay the same minute twice.
        let contractual = rules::overtime_pay_minor(base, 450, rules::MONTH_MINUTES).unwrap();
        assert_eq!(
            paid["gross_minor"].as_i64(),
            Some(base + contractual + premium),
            "the premium is in gross, beside the contractual overtime"
        );
        for other in ["OT-EXEMPT", "OT-UNREC", "OT-NOSEAT", "OT-TWO", "OT-NONE", "OT-BLANK"] {
            assert_eq!(slip(other)["statutory_overtime_minor"], 0, "{other} adds nothing");
        }
        assert_eq!(slip("OT-UNREC")["gross_minor"].as_i64(), Some(base), "an unrecorded post is never paid a guess");
    })
    .await;
}

// Whether daily overtime counts towards the week is a fact of the place (WPM-D276): two places with the same bands and the same hours pay
// different premiums, and a place where nobody stated it is refused, by name, and never paid as if no overtime were due.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn daily_overtime_counts_towards_the_week_as_the_place_states_and_is_refused_unstated() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let state = |code: &str, key: &str, value: Value| {
            let body = json!({ "organization_ref": org, "code": code, "key": key, "value": value,
                               "effective_from": "2000-01-01", "source": "synthetic test profile", "status": "example" });
            let request = &request;
            async move {
                request.post("/api/jurisdiction-parameters").json(&body).await.assert_status_ok();
            }
        };
        let mut pids = std::collections::BTreeMap::new();
        for (number, code) in [("DW-ONCE", "XA"), ("DW-TWICE", "XB"), ("DW-UNSTATED", "XC")] {
            let pid = seed_worker!(&request, &org, number, Some(3_600_000)).await;
            activate!(&request, &pid).await;
            request
                .put(&format!("/api/workers/{pid}"))
                .json(&json!({ "work_jurisdiction": code }))
                .await
                .assert_status_ok();
            let seat: Value = request
                .post("/api/positions")
                .json(&json!({ "organization_ref": org, "cost_centre": "CC-DW", "title": number,
                               "budget_fte_percent": 100, "funding_kind": "core", "overtime_status": "non_exempt" }))
                .await
                .json();
            let seat = seat["pid"].as_str().unwrap().to_string();
            for (path, body) in [("status", json!({ "to": "approved" })), ("holder", json!({ "worker_pid": pid }))] {
                let path = format!("/api/positions/{seat}/{path}");
                let made = if path.ends_with("status") { request.post(&path) } else { request.put(&path) };
                made.json(&body).await.assert_status_ok();
            }
            // Monday 2026-07-06 to Friday 2026-07-10: ten hours a day.
            for day in 6..=10 {
                let entry = json!({ "worked_on": format!("2026-07-{day:02}"), "minutes": 600 });
                approved_time(&request, &pid, entry).await;
            }
            request
                .post("/api/jurisdictions")
                .json(&json!({ "organization_ref": org, "code": code, "layer": "national" }))
                .await
                .assert_status_ok();
            state(code, "overtime.bands", json!(["day:480:12500", "week:2400:15000"])).await;
            pids.insert(number, pid);
        }
        state("XA", "overtime.daily_counts_towards_weekly", json!(false)).await;
        state("XB", "overtime.daily_counts_towards_weekly", json!(true)).await;

        let run: Value = request
            .post("/api/payroll-runs")
            .json(&json!({ "organization_ref": org, "period_start": "2026-07-01", "period_end": "2026-07-31" }))
            .await
            .json();
        let run_pid = run["pid"].as_str().unwrap().to_string();
        let refused = request.post(&format!("/api/payroll-runs/{run_pid}/calculate")).await;
        assert_eq!(refused.status_code(), 422, "{}", refused.text());
        for named in ["DW-UNSTATED", "XC", "overtime.daily_counts_towards_weekly"] {
            assert!(refused.text().contains(named), "{named}: {}", refused.text());
        }
        let slips: Value = request.get(&format!("/api/payroll-runs/{run_pid}/payslips")).await.json();
        assert_eq!(slips.as_array().map(Vec::len), Some(0), "a refused calculation pays nobody");

        state("XC", "overtime.daily_counts_towards_weekly", json!(false)).await;
        request.post(&format!("/api/payroll-runs/{run_pid}/calculate")).await.assert_status_ok();
        let check: Value = request.get(&format!("/api/payroll-runs/{run_pid}/overtime-check")).await.json();
        let slips: Value = request.get(&format!("/api/payroll-runs/{run_pid}/payslips")).await.json();
        let of = |list: &Value, number: &str| {
            list.as_array().unwrap().iter().find(|w| w["worker_pid"] == pids[number].as_str()).cloned().unwrap()
        };
        for (number, minutes_at) in [
            ("DW-ONCE", json!({ "10000": 2400, "12500": 480, "15000": 120 })),
            ("DW-TWICE", json!({ "10000": 1920, "12500": 480, "15000": 600 })),
            ("DW-UNSTATED", json!({ "10000": 2400, "12500": 480, "15000": 120 })),
        ] {
            let row = of(&check["workers"], number);
            assert_eq!(row["minutes_at"], minutes_at, "{number}: {row}");
            assert_eq!(of(&slips, number)["statutory_overtime_minor"], row["premium_minor"], "{number}");
        }
    })
    .await;
}

// A rest day and a stored holiday are paid at their own multipliers where the place sets them (WPM-T426); a place with neither
// parameter pays them as ordinary days, and a place with no weekend configured never guesses a rest day.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_rest_day_and_a_holiday_are_paid_at_the_places_multipliers_and_never_guessed() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let mut pids = std::collections::BTreeMap::new();
        for (number, code) in [("KD-A", "XD"), ("KD-B", "XE")] {
            let pid = seed_worker!(&request, &org, number, Some(3_600_000)).await;
            activate!(&request, &pid).await;
            request
                .put(&format!("/api/workers/{pid}"))
                .json(&json!({ "work_jurisdiction": code }))
                .await
                .assert_status_ok();
            let seat: Value = request
                .post("/api/positions")
                .json(&json!({ "organization_ref": org, "cost_centre": "CC-KD", "title": number,
                               "budget_fte_percent": 100, "funding_kind": "core", "overtime_status": "non_exempt" }))
                .await
                .json();
            let seat = seat["pid"].as_str().unwrap().to_string();
            request
                .post(&format!("/api/positions/{seat}/status"))
                .json(&json!({ "to": "approved" }))
                .await
                .assert_status_ok();
            request
                .put(&format!("/api/positions/{seat}/holder"))
                .json(&json!({ "worker_pid": pid }))
                .await
                .assert_status_ok();
            // Friday 2026-07-03 (a holiday), Saturday 2026-07-04 (the weekend) and Monday 2026-07-06 (ordinary).
            for (day, minutes) in [(3, 180), (4, 120), (6, 240)] {
                approved_time(
                    &request,
                    &pid,
                    json!({ "worked_on": format!("2026-07-{day:02}"), "minutes": minutes }),
                )
                .await;
            }
            pids.insert(number, pid);
        }
        for code in ["XD", "XE"] {
            request
                .post("/api/jurisdictions")
                .json(&json!({ "organization_ref": org, "code": code, "layer": "national" }))
                .await
                .assert_status_ok();
        }
        for (code, key, value) in [
            ("XD", "overtime.holiday_multiplier_bp", json!(20_000)),
            ("XD", "overtime.rest_day_multiplier_bp", json!(15_000)),
            ("XD", "holidays.weekend_days", json!([6, 7])),
            // XE sets only a holiday multiplier and no weekend: a Saturday is not guessed to be a rest day.
            ("XE", "overtime.holiday_multiplier_bp", json!(20_000)),
        ] {
            request
                .post("/api/jurisdiction-parameters")
                .json(&json!({ "organization_ref": org, "code": code, "key": key, "value": value,
                               "effective_from": "2000-01-01", "source": "synthetic test profile", "status": "example" }))
                .await
                .assert_status_ok();
        }
        for code in ["XD", "XE"] {
            request
                .post("/api/holidays")
                .json(&json!({ "organization_ref": org, "region": code, "name": "Test day", "on": "2026-07-03" }))
                .await
                .assert_status_ok();
        }
        let run: Value = request
            .post("/api/payroll-runs")
            .json(&json!({ "organization_ref": org, "period_start": "2026-07-01", "period_end": "2026-07-31" }))
            .await
            .json();
        let run_pid = run["pid"].as_str().unwrap().to_string();
        request.post(&format!("/api/payroll-runs/{run_pid}/calculate")).await.assert_status_ok();
        let check: Value = request
            .get(&format!("/api/payroll-runs/{run_pid}/overtime-check"))
            .await
            .json();
        let of = |number: &str| {
            check["workers"]
                .as_array()
                .unwrap()
                .iter()
                .find(|w| w["worker_pid"].as_str() == Some(pids[number].as_str()))
                .cloned()
                .unwrap()
        };
        let a = of("KD-A");
        assert_eq!(a["outcome"], "derived", "{a}");
        assert_eq!(a["minutes_at"]["20000"], 180, "the holiday");
        assert_eq!(a["minutes_at"]["15000"], 120, "the Saturday");
        assert_eq!(a["minutes_at"]["10000"], 240, "the Monday");
        let b = of("KD-B");
        assert_eq!(b["minutes_at"]["20000"], 180, "the holiday");
        assert_eq!(b["minutes_at"]["10000"], 360, "no weekend configured: Saturday is an ordinary day");
    })
    .await;
}

// The advisory caps (WPM-T426): overtime in the month up to the run's end and in the year, over the weeks that begin there. A week
// from the month before counts toward the year and not the month; a place with no cap configured shows none, never "within".
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn the_overtime_check_flags_a_worker_over_the_monthly_and_the_annual_cap() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let mut pids = std::collections::BTreeMap::new();
        for (number, code) in [("CAP-A", "XA"), ("CAP-B", "XB")] {
            let pid = seed_worker!(&request, &org, number, Some(3_600_000)).await;
            activate!(&request, &pid).await;
            request
                .put(&format!("/api/workers/{pid}"))
                .json(&json!({ "work_jurisdiction": code }))
                .await
                .assert_status_ok();
            let seat: Value = request
                .post("/api/positions")
                .json(&json!({ "organization_ref": org, "cost_centre": "CC-CAP", "title": number,
                               "budget_fte_percent": 100, "funding_kind": "core", "overtime_status": "non_exempt" }))
                .await
                .json();
            let seat = seat["pid"].as_str().unwrap().to_string();
            request
                .post(&format!("/api/positions/{seat}/status"))
                .json(&json!({ "to": "approved" }))
                .await
                .assert_status_ok();
            request
                .put(&format!("/api/positions/{seat}/holder"))
                .json(&json!({ "worker_pid": pid }))
                .await
                .assert_status_ok();
            // Three weeks of nine-hour days, Monday to Friday: 300 overtime minutes each, beginning 8 June, 6 July and 13 July.
            for start in [(6, 8), (7, 6), (7, 13)] {
                for offset in 0..5 {
                    approved_time(
                        &request,
                        &pid,
                        json!({ "worked_on": format!("2026-{:02}-{:02}", start.0, start.1 + offset), "minutes": 540 }),
                    )
                    .await;
                }
            }
            pids.insert(number, pid);
        }
        for code in ["XA", "XB"] {
            request
                .post("/api/jurisdictions")
                .json(&json!({ "organization_ref": org, "code": code, "layer": "national" }))
                .await
                .assert_status_ok();
        }
        for (code, key, value) in [
            ("XA", "overtime.bands", json!(["week:2400:15000"])),
            ("XA", "overtime.max_monthly_minutes", json!(500)),
            ("XA", "overtime.max_annual_minutes", json!(1000)),
            ("XB", "overtime.bands", json!(["week:2400:15000"])),
        ] {
            request
                .post("/api/jurisdiction-parameters")
                .json(&json!({ "organization_ref": org, "code": code, "key": key, "value": value,
                               "effective_from": "2000-01-01", "source": "synthetic test profile", "status": "example" }))
                .await
                .assert_status_ok();
        }
        let run: Value = request
            .post("/api/payroll-runs")
            .json(&json!({ "organization_ref": org, "period_start": "2026-07-01", "period_end": "2026-07-31" }))
            .await
            .json();
        let run_pid = run["pid"].as_str().unwrap().to_string();
        request.post(&format!("/api/payroll-runs/{run_pid}/calculate")).await.assert_status_ok();
        let check: Value = request
            .get(&format!("/api/payroll-runs/{run_pid}/overtime-check"))
            .await
            .json();
        let of = |number: &str| {
            check["workers"]
                .as_array()
                .unwrap()
                .iter()
                .find(|w| w["worker_pid"].as_str() == Some(pids[number].as_str()))
                .cloned()
                .unwrap()
        };
        let a = of("CAP-A");
        assert_eq!(a["overtime_minutes"], 600, "the run's two July weeks");
        assert_eq!(a["caps"]["monthly"]["overtime_minutes"], 600, "the June week is not in July");
        assert_eq!(a["caps"]["monthly"]["over"], true, "600 is past 500");
        assert_eq!(a["caps"]["annual"]["overtime_minutes"], 900, "the June week counts toward the year");
        assert_eq!(a["caps"]["annual"]["over"], false, "900 is within 1000");
        let b = of("CAP-B");
        assert_eq!(b["outcome"], "derived");
        assert_eq!(b["caps"], json!({}), "no cap configured shows none");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn employer_cost_lines_follow_the_place_the_class_and_the_wage_base_and_never_touch_net() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let mut pids = std::collections::BTreeMap::new();
        for (number, code) in [("EC-XA", Some("XA")), ("EC-XB", Some("XB")), ("EC-NOPLACE", None)] {
            let pid = seed_worker!(&request, &org, number, Some(3_600_000)).await;
            activate!(&request, &pid).await;
            if let Some(code) = code {
                request
                    .put(&format!("/api/workers/{pid}"))
                    .json(&json!({ "work_jurisdiction": code }))
                    .await
                    .assert_status_ok();
            }
            pids.insert(number, pid);
        }
        for code in ["XA", "XB"] {
            request
                .post("/api/jurisdictions")
                .json(&json!({ "organization_ref": org, "code": code, "layer": "national" }))
                .await
                .assert_status_ok();
        }
        let set = |code: &'static str, key: &'static str, value: Value, from: &'static str| {
            let request = &request;
            let org = org.clone();
            async move {
                request
                    .post("/api/jurisdiction-parameters")
                    .json(&json!({ "organization_ref": org, "code": code, "key": key, "value": value,
                                   "effective_from": from, "source": "synthetic test profile", "status": "example" }))
                    .await
            }
        };
        // XA has three lines: a capped rate, a class-keyed rate with no class set yet, and a flat rate. XB configures nothing.
        let lines = json!(["unemployment:100:450000", "injury@low:50:0", "injury@high:400:0", "pension:300:0"]);
        set("XA", "employer_contribution.lines", lines, "2000-01-01").await.assert_status_ok();
        // A line that does not read is refused when it is set, not skipped later.
        assert_eq!(set("XA", "employer_contribution.lines", json!(["tax:10001:0"]), "2000-02-01").await.status_code(), 422);

        let calc = |start: &'static str, end: &'static str| {
            let request = &request;
            let org = org.clone();
            async move {
                let run: Value = request
                    .post("/api/payroll-runs")
                    .json(&json!({ "organization_ref": org, "period_start": start, "period_end": end }))
                    .await
                    .json();
                let pid = run["pid"].as_str().unwrap().to_string();
                request.post(&format!("/api/payroll-runs/{pid}/calculate")).await.assert_status_ok();
                let slips: Value = request.get(&format!("/api/payroll-runs/{pid}/payslips")).await.json();
                (pid, slips)
            }
        };
        let slip_of = |slips: &Value, number: &str| {
            slips
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["worker_pid"].as_str() == Some(pids[number].as_str()))
                .cloned()
                .unwrap()
        };
        let line = |slip: &Value, name: &str| {
            slip["employer_costs"].as_array().unwrap().iter().find(|c| c["name"] == name).cloned()
        };
        let base = rules::monthly_base_minor(3_600_000, 100).unwrap();

        // May: no class is set, so the injury line is said to be unresolved and costs nothing; it is never the nearest rate.
        let (may, slips) = calc("2026-05-01", "2026-05-31").await;
        let a = slip_of(&slips, "EC-XA");
        assert_eq!(line(&a, "unemployment").unwrap()["amount_minor"], base / 100, "one percent, under the wage base");
        assert_eq!(line(&a, "pension").unwrap()["amount_minor"], base * 3 / 100);
        assert_eq!(line(&a, "injury").unwrap()["unresolved"], true);
        assert_eq!(a["employer_cost_minor"].as_i64(), Some(base / 100 + base * 3 / 100));
        // Never deducted from net: no deduction carries an employer line, and gross less deductions is still net.
        let deducted: i64 = a["deductions"].as_array().unwrap().iter().map(|d| d["amount_minor"].as_i64().unwrap()).try_fold(0_i64, i64::checked_add).unwrap();
        assert_eq!(a["gross_minor"].as_i64().unwrap() - deducted, a["net_minor"].as_i64().unwrap());
        assert!(!a["deductions"].to_string().contains("unemployment") && !a["deductions"].to_string().contains("pension"));
        // A place with nothing configured, and a worker with no place, have no lines: nothing is made up.
        for number in ["EC-XB", "EC-NOPLACE"] {
            let s = slip_of(&slips, number);
            assert_eq!((s["employer_cost_minor"].as_i64(), s["employer_costs"].clone()), (Some(0), json!([])), "{number}");
        }
        let revision = request.get(&format!("/api/payroll-runs/{may}/payslips")).await.header("payroll-revision").to_str().unwrap().to_owned();
        request.post(&format!("/api/payroll-runs/{may}/approve?revision={revision}")).await.assert_status_ok();

        // June: the deployer sets a class; the injury rate follows it. The wage base of 4 500.00 had 3 000.00 used in May, so only
        // 1 500.00 of June's pay is costed for the capped line.
        set("XA", "employer_contribution.class", json!(["low"]), "2026-06-01").await.assert_status_ok();
        let (_, slips) = calc("2026-06-01", "2026-06-30").await;
        let a = slip_of(&slips, "EC-XA");
        let injury = line(&a, "injury").unwrap();
        assert_eq!((injury["class"].clone(), injury["amount_minor"].as_i64()), (json!("low"), Some(base / 200)));
        let capped = line(&a, "unemployment").unwrap();
        assert_eq!((capped["base_minor"].as_i64(), capped["amount_minor"].as_i64()), (Some(150_000), Some(1_500)));

        // A historical amount in a different currency cannot be used against the same cap.
        sqlx::query("UPDATE payslips SET currency = 'EUR' WHERE run_pid = $1")
            .bind(uuid::Uuid::parse_str(&may).unwrap())
            .execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();
        let (_, slips) = calc("2026-07-01", "2026-07-31").await;
        let a = slip_of(&slips, "EC-XA");
        assert_eq!(line(&a, "unemployment").unwrap()["unresolved"], true);
        assert_eq!(line(&a, "pension").unwrap()["amount_minor"], base * 3 / 100);
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A period that ends before it starts is refused; a calculated run reopens to draft; a worker with no salary gets no payslip
// and no row in the benchmark comparison.
async fn a_reversed_period_a_reopened_run_and_a_worker_without_pay() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let paid = seed_worker!(&request, &org, "E-4101", Some(3_600_000)).await;
        let unpaid = seed_worker!(&request, &org, "E-4102", None).await;
        for w in [&paid, &unpaid] {
            activate!(&request, w).await;
        }
        let reversed = request
            .post("/api/payroll-runs")
            .json(&json!({ "organization_ref": org, "period_start": "2026-07-31", "period_end": "2026-07-01" }))
            .await;
        assert_eq!(reversed.status_code(), 422, "{}", reversed.text());
        let run: Value = request
            .post("/api/payroll-runs")
            .json(&json!({ "organization_ref": org, "period_start": "2026-07-01", "period_end": "2026-07-31" }))
            .await
            .json();
        let run_pid = run["pid"].as_str().unwrap().to_string();
        request.post(&format!("/api/payroll-runs/{run_pid}/calculate")).await.assert_status_ok();
        let slips: Value = request.get(&format!("/api/payroll-runs/{run_pid}/payslips")).await.json();
        let text = slips.to_string();
        assert!(text.contains(&paid) && !text.contains(&unpaid), "only the salaried worker is paid: {slips}");
        let reopened = request.post(&format!("/api/payroll-runs/{run_pid}/reopen")).await;
        assert_eq!(reopened.status_code(), 200, "{}", reopened.text());
        let back: Value = request.get(&format!("/api/payroll-runs/{run_pid}")).await.json();
        assert_eq!(back["status"], "draft", "{back}");

        request
            .post("/api/benchmarks")
            .json(&json!({ "job_title": "Engineer", "currency": "GBP", "min_minor": 3_000_000, "median_minor": 3_800_000,
                            "max_minor": 4_600_000, "source": "survey", "as_of": "2026-04-01" }))
            .await
            .assert_status_ok();
        let comparison: Value = request.get(&format!("/api/benchmarks/comparison?organization={org}")).await.json();
        let rows = comparison["rows"].as_array().unwrap();
        assert!(rows.iter().any(|r| r["worker_pid"] == paid.as_str()));
        assert!(!rows.iter().any(|r| r["worker_pid"] == unpaid.as_str()), "no salary, no comparison");
    })
    .await;
}

// WPM-R219, WPM-D169 (WPM-T701): a workweek split between two runs keeps its premium, once. Monday 2026-07-27 starts a week of 18 hours
// in July and 27 in August, so the five hours past forty are worked in August and paid by the August run only.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_workweek_split_across_two_runs_pays_its_premium_once() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let pid = seed_worker!(&request, &org, "SPLIT-1", Some(3_600_000)).await;
        activate!(&request, &pid).await;
        request
            .put(&format!("/api/workers/{pid}"))
            .json(&json!({ "work_jurisdiction": "XA" }))
            .await
            .assert_status_ok();
        let seat: Value = request
            .post("/api/positions")
            .json(&json!({ "organization_ref": org, "cost_centre": "CC-SPLIT", "title": "split",
                           "budget_fte_percent": 100, "funding_kind": "core", "overtime_status": "non_exempt" }))
            .await
            .json();
        let seat = seat["pid"].as_str().unwrap().to_string();
        request
            .post(&format!("/api/positions/{seat}/status"))
            .json(&json!({ "to": "approved" }))
            .await
            .assert_status_ok();
        request
            .put(&format!("/api/positions/{seat}/holder"))
            .json(&json!({ "worker_pid": pid }))
            .await
            .assert_status_ok();
        for (on, minutes) in [("2026-07-30", 540), ("2026-07-31", 540), ("2026-08-01", 810), ("2026-08-02", 810)] {
            approved_time(&request, &pid, json!({ "worked_on": on, "minutes": minutes })).await;
        }
        request
            .post("/api/jurisdictions")
            .json(&json!({ "organization_ref": org, "code": "XA", "layer": "national" }))
            .await
            .assert_status_ok();
        request
            .post("/api/jurisdiction-parameters")
            .json(&json!({ "organization_ref": org, "code": "XA", "key": "overtime.bands", "value": ["week:2400:15000"],
                           "effective_from": "2000-01-01", "source": "synthetic test profile", "status": "example" }))
            .await
            .assert_status_ok();
        let mut found = Vec::new();
        for (start, end) in [("2026-07-01", "2026-07-31"), ("2026-08-01", "2026-08-31")] {
            let run: Value = request
                .post("/api/payroll-runs")
                .json(&json!({ "organization_ref": org, "period_start": start, "period_end": end }))
                .await
                .json();
            let run = run["pid"].as_str().unwrap().to_string();
            request.post(&format!("/api/payroll-runs/{run}/calculate")).await.assert_status_ok();
            let slips: Value = request.get(&format!("/api/payroll-runs/{run}/payslips")).await.json();
            let check: Value = request.get(&format!("/api/payroll-runs/{run}/overtime-check")).await.json();
            found.push((
                slips[0]["statutory_overtime_minor"].as_i64().unwrap(),
                check["workers"][0]["overtime_minutes"].as_i64().unwrap(),
                check["workers"][0]["premium_minor"].as_i64().unwrap(),
            ));
        }
        let base = rules::monthly_base_minor(3_600_000, 100).unwrap();
        let half = rules::overtime_pay_minor(base, 300, rules::MONTH_MINUTES).unwrap() / 2;
        assert_eq!(found[0], (0, 0, 0), "July holds 18 hours of the week");
        let (paid, minutes, checked) = found[1];
        assert_eq!(minutes, 300, "five hours past forty, worked in August");
        assert_eq!(paid, checked, "the payslip and the check agree");
        assert!((paid - half).abs() <= 1, "{paid} against {half}");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A July run calculated after August's staffing change pays who was employed in July: the leaver who worked through July, not
// the August hire who is active today (WPM-T740, the 2026-12-03 audit's first finding).
async fn payroll_run_pays_who_was_employed_in_the_period_not_who_is_today() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let leaver = seed_worker!(&request, &org, "ROSTER-740-L", Some(3_600_000)).await;
        activate!(&request, &leaver).await;
        let hire = seed_worker!(&request, &org, "ROSTER-740-H", Some(3_600_000)).await;
        activate!(&request, &hire).await;
        for to in ["offboarding", "terminated"] {
            request.post(&format!("/api/workers/{leaver}/status")).json(&json!({ "to": to })).await.assert_status_ok();
        }
        // Dates as they would stand in August: the leaver's last day was 31 July, the hire started on 1 August.
        let pool = workforce_planning_management::db::pool(&ctx);
        sqlx::query("UPDATE workers SET terminated_on = '2026-08-01' WHERE pid = $1::uuid")
            .bind(&leaver)
            .execute(pool)
            .await
            .unwrap();
        sqlx::query("UPDATE workers SET hired_on = '2026-08-01' WHERE pid = $1::uuid")
            .bind(&hire)
            .execute(pool)
            .await
            .unwrap();

        let run: Value = request
            .post("/api/payroll-runs")
            .json(&json!({ "organization_ref": org, "period_start": "2026-07-01", "period_end": "2026-07-31" }))
            .await
            .json();
        let run_pid = run["pid"].as_str().unwrap().to_string();
        request.post(&format!("/api/payroll-runs/{run_pid}/calculate")).await.assert_status_ok();
        let slips: Value = request.get(&format!("/api/payroll-runs/{run_pid}/payslips")).await.json();
        let paid: Vec<&str> = slips.as_array().unwrap().iter().filter_map(|s| s["worker_pid"].as_str()).collect();
        assert_eq!(paid, vec![leaver.as_str()], "{slips}");

        // August's run pays the hire and not the leaver.
        let august: Value = request
            .post("/api/payroll-runs")
            .json(&json!({ "organization_ref": org, "period_start": "2026-08-01", "period_end": "2026-08-31" }))
            .await
            .json();
        let august_pid = august["pid"].as_str().unwrap().to_string();
        request.post(&format!("/api/payroll-runs/{august_pid}/calculate")).await.assert_status_ok();
        let slips: Value = request.get(&format!("/api/payroll-runs/{august_pid}/payslips")).await.json();
        let paid: Vec<&str> = slips.as_array().unwrap().iter().filter_map(|s| s["worker_pid"].as_str()).collect();
        assert_eq!(paid, vec![hire.as_str()], "{slips}");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Ended and future benefit enrolments are excluded from payroll deductions across recalculation;
// only enrolments whose effective dates overlap the run period are deducted (WPM-D256, WPM-T734).
async fn payroll_skips_benefit_enrollments_outside_the_run_period() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let pid = seed_worker!(&request, &org, "BEN-734", Some(3_600_000)).await;
        activate!(&request, &pid).await;

        let make_plan = |name: &str, cost: i64| {
            let request = &request;
            let name = name.to_string();
            async move {
                let p: Value = request
                    .post("/api/benefit-plans")
                    .json(&json!({
                        "name": name, "kind": "pension", "provider": "Demo",
                        "worker_cost_minor": cost, "employer_cost_minor": 0, "currency": "GBP",
                    }))
                    .await
                    .json();
                p["pid"].as_str().unwrap().to_string()
            }
        };
        let ended_plan = make_plan("Ended June Pension", 1_000).await;
        let future_plan = make_plan("Future January Pension", 2_000).await;
        let active_plan = make_plan("Active July Pension", 1_500).await;

        let run: Value = request
            .post("/api/payroll-runs")
            .json(&json!({ "organization_ref": org, "period_start": "2026-07-01", "period_end": "2026-07-31" }))
            .await
            .json();
        let run_pid = run["pid"].as_str().unwrap().to_string();

        request.post(&format!("/api/payroll-runs/{run_pid}/calculate")).await.assert_status_ok();
        let baseline: Value = request.get(&format!("/api/payroll-runs/{run_pid}/payslips")).await.json();
        let baseline_net = baseline[0]["net_minor"].as_i64().unwrap();
        assert_eq!(baseline_net, 260_950);

        // Enrol in a plan that ended in June and a plan that starts next January.
        request
            .post(&format!("/api/workers/{pid}/benefit-enrollments"))
            .json(&json!({ "plan_pid": ended_plan, "starts_on": "2026-01-01", "ends_on": "2026-06-30" }))
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/workers/{pid}/benefit-enrollments"))
            .json(&json!({ "plan_pid": future_plan, "starts_on": "2027-01-01" }))
            .await
            .assert_status_ok();

        request.post(&format!("/api/payroll-runs/{run_pid}/reopen")).await.assert_status_ok();
        request.post(&format!("/api/payroll-runs/{run_pid}/calculate")).await.assert_status_ok();
        let after_non_overlapping: Value = request.get(&format!("/api/payroll-runs/{run_pid}/payslips")).await.json();
        assert_eq!(after_non_overlapping[0]["net_minor"].as_i64().unwrap(), baseline_net);
        let labels: Vec<&str> = after_non_overlapping[0]["deductions"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|d| d["label"].as_str())
            .collect();
        assert_eq!(labels, vec!["tax"]);

        // Now add an overlapping plan starting mid-July: only this one is deducted.
        request
            .post(&format!("/api/workers/{pid}/benefit-enrollments"))
            .json(&json!({ "plan_pid": active_plan, "starts_on": "2026-07-15" }))
            .await
            .assert_status_ok();
        request.post(&format!("/api/payroll-runs/{run_pid}/reopen")).await.assert_status_ok();
        request.post(&format!("/api/payroll-runs/{run_pid}/calculate")).await.assert_status_ok();
        let with_active: Value = request.get(&format!("/api/payroll-runs/{run_pid}/payslips")).await.json();
        let labels: Vec<&str> = with_active[0]["deductions"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|d| d["label"].as_str())
            .collect();
        assert_eq!(labels, vec!["tax", "Active July Pension"]);
        assert_eq!(with_active[0]["net_minor"].as_i64().unwrap(), baseline_net - 1_500);
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// At most one live payslip exists per (run_pid, worker_pid) in the database, while soft-deleted
// payslips do not block inserting a fresh live row (WPM-R13, WPM-T720).
async fn payslips_live_unique_index_permits_one_live_row_per_run_and_worker() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let worker_pid = seed_worker!(&request, &org, "U-720", Some(3_600_000)).await;
        activate!(&request, &worker_pid).await;
        let run: Value = request
            .post("/api/payroll-runs")
            .json(&json!({ "organization_ref": org, "period_start": "2026-07-01", "period_end": "2026-07-31" }))
            .await
            .json();
        let run_pid: uuid::Uuid = run["pid"].as_str().unwrap().parse().unwrap();
        let worker_uuid: uuid::Uuid = worker_pid.parse().unwrap();
        let pool = workforce_planning_management::db::pool(&ctx);

        // Insert first live payslip via the schema owner connection so trigger/role rules are unchanged.
        sqlx::query(
            "INSERT INTO payslips (pid, run_pid, worker_pid, currency, gross_minor, deductions, net_minor, deleted_at)
             VALUES ($1, $2, $3, 'GBP', 300000, '[]'::jsonb, 300000, NULL)",
        )
        .bind(uuid::Uuid::new_v4())
        .bind(run_pid)
        .bind(worker_uuid)
        .execute(pool)
        .await
        .expect("first live payslip");

        // Second live payslip for the same (run_pid, worker_pid) violates payslips_live_run_worker_idx (23505).
        let duplicate = sqlx::query(
            "INSERT INTO payslips (pid, run_pid, worker_pid, currency, gross_minor, deductions, net_minor, deleted_at)
             VALUES ($1, $2, $3, 'GBP', 300000, '[]'::jsonb, 300000, NULL)",
        )
        .bind(uuid::Uuid::new_v4())
        .bind(run_pid)
        .bind(worker_uuid)
        .execute(pool)
        .await
        .expect_err("duplicate live payslip must fail");
        let code = duplicate
            .as_database_error()
            .and_then(|e| e.code())
            .map(std::borrow::Cow::into_owned);
        assert_eq!(code.as_deref(), Some("23505"), "{duplicate:?}");

        // Soft-deleted row for the same (run_pid, worker_pid) is permitted alongside the one live row.
        sqlx::query(
            "INSERT INTO payslips (pid, run_pid, worker_pid, currency, gross_minor, deductions, net_minor, deleted_at)
             VALUES ($1, $2, $3, 'GBP', 300000, '[]'::jsonb, 300000, now())",
        )
        .bind(uuid::Uuid::new_v4())
        .bind(run_pid)
        .bind(worker_uuid)
        .execute(pool)
        .await
        .expect("soft-deleted historical payslip is permitted");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn approval_requires_the_calculation_reviewed_and_exceptions_survive_reloads() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        for number in ["REVIEW-001", "REVIEW-002"] {
            let worker = seed_worker!(&request, &org, number, None::<i64>).await;
            activate!(&request, &worker).await;
        }
        let (run, status, text) = calculate_july(&request, &org).await;
        assert_eq!(status, 200, "{text}");
        let base = format!("/api/payroll-runs/{run}");
        let read = request.get(&format!("{base}/payslips")).await;
        let old = read.header("payroll-revision").to_str().unwrap().to_owned();
        let page = format!("{base}/exceptions?revision={old}&limit=1");
        let first = request.get(&page).await;
        let rows = first.json::<Value>();
        assert_eq!(rows.as_array().unwrap().len(), 1);
        assert_eq!(rows[0]["reason"], "no_salary");
        let link = first.header("link").to_str().unwrap().to_owned();
        let next = link.split('<').nth(1).unwrap().split('>').next().unwrap();
        let second = request.get(next).await.json::<Value>();
        assert_ne!(rows[0]["worker_pid"], second[0]["worker_pid"]);
        assert_eq!(rows, request.get(&page).await.json::<Value>());
        assert_eq!(
            request.post(&format!("{base}/approve")).await.status_code(),
            422
        );
        request
            .post(&format!("{base}/reopen"))
            .await
            .assert_status_ok();
        request
            .post(&format!("{base}/calculate"))
            .await
            .assert_status_ok();
        assert_eq!(request.get(&page).await.status_code(), 409);
        assert_eq!(
            request
                .post(&format!("{base}/approve?revision={old}"))
                .await
                .status_code(),
            409
        );
        assert_eq!(
            request.get(&base).await.json::<Value>()["status"],
            "calculated"
        );
        let fresh = request.get(&format!("{base}/payslips")).await;
        let current = fresh
            .header("payroll-revision")
            .to_str()
            .unwrap()
            .to_owned();
        assert_ne!(current, old);
        request
            .post(&format!("{base}/approve?revision={current}"))
            .await
            .assert_status_ok();
        assert_eq!(
            request
                .get(&format!("{base}/exceptions?revision={current}"))
                .await
                .status_code(),
            409
        );
    })
    .await;
}

// WPM-R320, WPM-T877: overtime worked on a seat before leaving is paid the premium although the seat has since been released.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn overtime_worked_before_leaving_keeps_its_premium() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let pid = seed_worker!(&request, &org, "OT-LEFT", Some(3_600_000)).await;
        activate!(&request, &pid).await;
        request
            .put(&format!("/api/workers/{pid}"))
            .json(&json!({ "work_jurisdiction": "XA" }))
            .await
            .assert_status_ok();
        let seat: Value = request
            .post("/api/positions")
            .json(&json!({ "organization_ref": org, "cost_centre": "CC-OT", "title": "Left",
                           "budget_fte_percent": 100, "funding_kind": "core", "overtime_status": "non_exempt" }))
            .await
            .json();
        let seat = seat["pid"].as_str().unwrap().to_string();
        request.post(&format!("/api/positions/{seat}/status")).json(&json!({ "to": "approved" })).await.assert_status_ok();
        request.put(&format!("/api/positions/{seat}/holder")).json(&json!({ "worker_pid": pid })).await.assert_status_ok();
        for day in 6..=10 {
            approved_time(&request, &pid, json!({ "worked_on": format!("2026-07-{day:02}"), "minutes": 540 })).await;
        }
        request.post("/api/jurisdictions").json(&json!({ "organization_ref": org, "code": "XA", "layer": "national" })).await.assert_status_ok();
        request
            .post("/api/jurisdiction-parameters")
            .json(&json!({ "organization_ref": org, "code": "XA", "key": "overtime.bands", "value": ["week:2400:15000"],
                           "effective_from": "2000-01-01", "source": "synthetic test profile", "status": "example" }))
            .await
            .assert_status_ok();
        request.post(&format!("/api/workers/{pid}/status")).json(&json!({ "to": "offboarding" })).await.assert_status_ok();
        request
            .post(&format!("/api/workers/{pid}/status"))
            .json(&json!({ "to": "terminated", "last_day": "2026-07-20" }))
            .await
            .assert_status_ok();

        let (run_pid, status, body) = calculate_july(&request, &org).await;
        assert_eq!(status, 200, "{body}");
        let check: Value = request.get(&format!("/api/payroll-runs/{run_pid}/overtime-check")).await.json();
        assert_eq!(check["workers"][0]["outcome"], "derived", "{check}");
        let payslips: Value = request.get(&format!("/api/payroll-runs/{run_pid}/payslips")).await.json();
        assert!(payslips[0]["statutory_overtime_minor"].as_i64().unwrap() > 0, "{payslips}");
    })
    .await;
}

// WPM-R219, WPM-D310: the overtime status is the one of the post held in the period, not of the post held today. Ending employment
// releases the post; a July run recalculated afterwards pays the premium it paid before, and the check says the same.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_leaver_keeps_the_overtime_premium_of_the_post_they_held_in_the_period() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let pid = seed_worker!(&request, &org, "OT-LEFT", Some(3_600_000)).await;
        activate!(&request, &pid).await;
        request
            .put(&format!("/api/workers/{pid}"))
            .json(&json!({ "work_jurisdiction": "XA" }))
            .await
            .assert_status_ok();
        let mut seats = Vec::new();
        for status in ["exempt", "non_exempt"] {
            let seat: Value = request
                .post("/api/positions")
                .json(&json!({ "organization_ref": org, "cost_centre": "CC-LEFT", "title": status,
                               "budget_fte_percent": 100, "funding_kind": "core", "overtime_status": status }))
                .await
                .json();
            let seat = seat["pid"].as_str().unwrap().to_string();
            request
                .post(&format!("/api/positions/{seat}/status"))
                .json(&json!({ "to": "approved" }))
                .await
                .assert_status_ok();
            seats.push(seat);
        }
        // The exempt post was given up before July; the other is linked now.
        sqlx::query(
            "INSERT INTO position_holders (position_pid, organization_ref, worker_pid, started_on, ended_on)
             VALUES ($1::uuid, $2, $3::uuid, '2026-01-05', '2026-07-01')",
        )
        .bind(&seats[0])
        .bind(&org)
        .bind(&pid)
        .execute(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        request
            .put(&format!("/api/positions/{}/holder", seats[1]))
            .json(&json!({ "worker_pid": pid }))
            .await
            .assert_status_ok();
        for day in 6..=10 {
            approved_time(
                &request,
                &pid,
                json!({ "worked_on": format!("2026-07-{day:02}"), "minutes": 540 }),
            )
            .await;
        }
        request
            .post("/api/jurisdictions")
            .json(&json!({ "organization_ref": org, "code": "XA", "layer": "national" }))
            .await
            .assert_status_ok();
        request
            .post("/api/jurisdiction-parameters")
            .json(&json!({ "organization_ref": org, "code": "XA", "key": "overtime.bands", "value": ["week:2400:15000"],
                           "effective_from": "2000-01-01", "source": "synthetic test profile", "status": "example" }))
            .await
            .assert_status_ok();
        let run: Value = request
            .post("/api/payroll-runs")
            .json(&json!({ "organization_ref": org, "period_start": "2026-07-01", "period_end": "2026-07-31" }))
            .await
            .json();
        let run = run["pid"].as_str().unwrap().to_string();
        let premium = || async {
            let slips: Value = request.get(&format!("/api/payroll-runs/{run}/payslips")).await.json();
            let check: Value = request.get(&format!("/api/payroll-runs/{run}/overtime-check")).await.json();
            (
                slips[0]["statutory_overtime_minor"].as_i64().unwrap(),
                check["workers"][0]["premium_minor"].as_i64(),
            )
        };
        request.post(&format!("/api/payroll-runs/{run}/calculate")).await.assert_status_ok();
        let before = premium().await;
        assert!(before.0 > 0, "{before:?}");

        for body in [
            json!({ "to": "offboarding" }),
            json!({ "to": "terminated", "last_day": "2026-07-31" }),
        ] {
            request
                .post(&format!("/api/workers/{pid}/status"))
                .json(&body)
                .await
                .assert_status_ok();
        }
        request.post(&format!("/api/payroll-runs/{run}/reopen")).await.assert_status_ok();
        request.post(&format!("/api/payroll-runs/{run}/calculate")).await.assert_status_ok();
        assert_eq!(premium().await, before, "the post they held in July still says what July pays");
    })
    .await;
}
