//! Golden files for what WPM sends (`WPM-T515`).
//!
//! Compares canonical outputs of outbound payloads and worked statutory calculations against
//! committed fixtures in `tests/fixtures/golden/`:
//!
//! - `webhook_payloads.json`: outbound webhook bodies (`WPM-R151`, `WPM-D106`, `WPM-D145`)
//! - `scim_users.json`: outbound SCIM 2.0 User payloads (`WPM-R150`, `WPM-D102`)
//! - `open_badge_credential.json`: outbound Open Badges 3.0 JSON-LD (`WPM-R157`, `WPM-D109`)
//! - `financial_cost_export.csv`: the cost-by-cost-centre export for financial planning (`WPM-R264`)
//! - `separation_export.csv`: the separation records export (`WPM-R222`)
//! - `statutory_worked_examples.json`: payslip, minimum-wage, and statutory-overtime worked cases
//!   (`WPM-R13`, `WPM-R218`, `WPM-R219`, `WPM-D156`, `WPM-D157`, `WPM-D160`, `WPM-D266`)
//!
//! **Policy (`spec/testing.md`):** a golden file changes only with a deliberate specification change
//! or design decision — never solely to make a failing test pass. When an intentional contract change
//! requires refreshing fixtures, run with `WORKFORCE_PLANNING_MANAGEMENT_UPDATE_GOLDEN=1` and review
//! the diff line by line.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};
use uuid::Uuid;
use workforce_planning_management::rules::{
    credential::{self, Alignment, Badge},
    dates,
    financial_planning::{
        BudgetFigure, CostExclusions, CostExportCellInput, MIN_EXPORT_GROUP,
        build_cost_export_budgets, build_cost_export_rows, render_cost_export_csv,
    },
    minimum_wage::{
        self, Band as WageBand, Floor, Floors, Inputs, Outcome as WageOutcome, Period as WagePeriod,
    },
    payroll::{self, TaxStub},
    scim::{self, Employment},
    separation,
    statutory_overtime::{
        self, Band as OtBand, Outcome as OtOutcome, Period as OtPeriod, Rules as OtRules, Stacking,
        Status as OtStatus,
    },
    webhook,
};

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/golden")
}

/// Recursively sort JSON object keys for canonical, deterministic comparison.
fn canonicalize_json(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            entries.sort_by_key(|(k, _)| *k);
            let mut sorted = serde_json::Map::new();
            for (k, v) in entries {
                sorted.insert(k.clone(), canonicalize_json(v));
            }
            Value::Object(sorted)
        }
        Value::Array(items) => Value::Array(items.iter().map(canonicalize_json).collect()),
        other => other.clone(),
    }
}

fn check_golden_text(filename: &str, actual: &str) {
    let path = golden_dir().join(filename);
    if std::env::var("WORKFORCE_PLANNING_MANAGEMENT_UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::create_dir_all(golden_dir()).expect("create golden directory");
        fs::write(&path, actual).expect("write golden fixture");
        return;
    }
    let expected = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("missing golden fixture {}: {e}", path.display()));
    assert_eq!(
        actual,
        expected,
        "golden fixture {} drifted — update only with an intentional spec/decision change",
        path.display()
    );
}

fn check_golden_json(filename: &str, value: &Value) {
    let canonical = canonicalize_json(value);
    let mut rendered = serde_json::to_string_pretty(&canonical).expect("serialize canonical JSON");
    rendered.push('\n');
    check_golden_text(filename, &rendered);
}

#[test]
fn golden_webhook_payloads_match_contract() {
    let occurred = dates::utc(2026, 6, 15, 9, 30, 0).expect("valid timestamp");

    let hired = webhook::payload(
        "00000000-0000-4000-8000-000000000101",
        "worker_hired",
        &webhook::subject("worker", "00000000-0000-4000-8000-000000000201"),
        occurred,
        Some(&json!({
            "person_ref": "person:00000000-0000-4000-8000-000000000301",
            "organization_ref": "organization:00000000-0000-4000-8000-000000000401",
            "effective_on": "2026-07-01",
            "display_name": "MUST NEVER LEAVE"
        })),
    );

    let terminated = webhook::payload(
        "00000000-0000-4000-8000-000000000102",
        "worker_terminated",
        &webhook::subject("worker", "00000000-0000-4000-8000-000000000201"),
        occurred,
        Some(&json!({
            "person_ref": "person:00000000-0000-4000-8000-000000000301",
            "organization_ref": "organization:00000000-0000-4000-8000-000000000401",
            "effective_on": "2026-09-30",
            "from": "active",
            "to": "terminated",
            "reason": "MUST NEVER LEAVE"
        })),
    );

    let activated = webhook::payload(
        "00000000-0000-4000-8000-000000000103",
        "worker_activated",
        &webhook::subject("worker", "00000000-0000-4000-8000-000000000201"),
        occurred,
        Some(&json!({ "from": "onboarding", "to": "active" })),
    );

    check_golden_json(
        "webhook_payloads.json",
        &json!({
            "worker_hired": hired,
            "worker_terminated": terminated,
            "worker_activated": activated,
        }),
    );
}

#[test]
fn golden_scim_user_payloads_match_contract() {
    let today = dates::ymd(2026, 6, 15).expect("valid date");
    let active = Employment {
        pid: "00000000-0000-4000-8000-000000000201".to_string(),
        worker_number: "W-1001".to_string(),
        display_name: "Ada Lovelace".to_string(),
        job_title: "Principal Engineer".to_string(),
        department: "Engineering".to_string(),
        hired_on: dates::ymd(2024, 1, 15).expect("valid date"),
        terminated_on: None,
        deleted: false,
    };
    let terminated = Employment {
        pid: "00000000-0000-4000-8000-000000000202".to_string(),
        worker_number: "W-1002".to_string(),
        display_name: "Grace Hopper".to_string(),
        job_title: "Staff Analyst".to_string(),
        department: "Operations".to_string(),
        hired_on: dates::ymd(2023, 3, 1).expect("valid date"),
        terminated_on: Some(dates::ymd(2026, 5, 31).expect("valid date")),
        deleted: false,
    };

    check_golden_json(
        "scim_users.json",
        &json!({
            "active_with_manager": scim::user(&active, today, Some("scim-mgr-42")),
            "terminated_without_manager": scim::user(&terminated, today, None),
            "lookup_query": scim::lookup_query(&scim::external_id(&active.pid)),
        }),
    );
}

#[test]
fn golden_open_badge_credential_matches_contract() {
    let alignments = [
        Alignment {
            framework: "ESCO",
            code: "http://data.europa.eu/esco/skill/00000000-0000-4000-8000-000000000901",
            label: "clinical safety risk management",
        },
        Alignment {
            framework: "SFIA",
            code: "INCA",
            label: "Incident management",
        },
    ];
    let issuance = Uuid::parse_str("00000000-0000-4000-8000-000000000501").expect("uuid");
    let badge = credential::badge(&Badge {
        issuer_id: "https://wpm.example",
        issuer_name: "Example Health Service",
        issuance,
        name: "Clinical Safety Officer Foundation",
        description: "Completed and verified continuing professional development entry.",
        criteria: "Verified by an authorized training reviewer.",
        valid_from: "2026-06-15T00:00:00Z",
        status_list_url: "https://wpm.example/credentials/status/1",
        status_index: 17,
        alignments: &alignments,
    });
    check_golden_json("open_badge_credential.json", &badge);
}

// The CSV goldens are made by the functions the service exports with, so a change to either export shows here.
#[test]
fn golden_financial_cost_export_matches_contract() {
    let month = dates::ymd(2027, 1, 1).expect("valid date");
    let cell = |cost_centre: &str, headcount, excluded, annual_cost_minor| CostExportCellInput {
        cost_centre: cost_centre.to_string(),
        staff_group: Some("clinical".to_string()),
        financial_code: Some("FIN-1".to_string()),
        month,
        currency: "GBP".to_string(),
        headcount,
        excluded,
        annual_cost_minor,
    };
    let cells = [
        cell("CC100", 10, 0, 12_000_000),
        cell("Wards, \"North\"", 12, 1, 6_000_000),
        cell("=CC_SMALL", 3, 0, 3_600_000),
    ];
    let budget = |cost_centre: &str, amount_minor| BudgetFigure {
        cost_centre: cost_centre.to_string(),
        month,
        currency: "GBP".to_string(),
        amount_minor,
    };
    let rows = build_cost_export_rows(&cells, MIN_EXPORT_GROUP).expect("cost rows");
    let budgets = build_cost_export_budgets(
        &[
            budget("CC100", 900_000),
            budget("Wards, \"North\"", 500_000),
            budget("=CC_SMALL", 400_000),
        ],
        &cells,
        MIN_EXPORT_GROUP,
        true,
    )
    .expect("budget rows");
    let exclusions = CostExclusions {
        no_salary: 1,
        other_currency: 0,
    };
    check_golden_text(
        "financial_cost_export.csv",
        &render_cost_export_csv(&rows, &budgets, exclusions, Some(2_000)),
    );
}

#[test]
fn golden_separation_export_matches_contract() {
    let day = |month, day| dates::ymd(2026, month, day).expect("valid date");
    let complete = separation::Line {
        worker_number: "W-1001".to_string(),
        display_name: "Ada \"Countess\" Lovelace, FRS".to_string(),
        last_day: day(3, 31),
        reason_code: Some("resignation".to_string()),
        final_pay_on: Some(day(4, 25)),
        pay_summary_ref: Some("payroll:run-42".to_string()),
    };
    let incomplete = separation::Line {
        worker_number: "W-1002".to_string(),
        display_name: "=SUM(A1:A2)".to_string(),
        last_day: day(5, 1),
        reason_code: None,
        final_pay_on: None,
        pay_summary_ref: None,
    };
    check_golden_text(
        "separation_export.csv",
        &separation::to_csv(&[complete, incomplete]),
    );
}

#[test]
fn golden_statutory_worked_examples_match_contract() {
    let stub = TaxStub::example();
    let full_time = payroll::compute_payslip_with_premium(
        &stub,
        "GBP",
        4_800_000,
        100,
        120,
        5_000,
        &[("pension".to_string(), 20_000)],
    )
    .expect("full-time payslip");
    let part_time = payroll::compute_payslip_with_premium(&stub, "GBP", 4_800_000, 50, 120, 0, &[])
        .expect("part-time payslip");

    let hourly_floors = Floors {
        adult: Floor {
            hourly_minor: Some(1_221),
            monthly_minor: None,
        },
        young_adult: Floor {
            hourly_minor: Some(1_000),
            monthly_minor: None,
        },
        youth: Floor {
            hourly_minor: Some(755),
            monthly_minor: None,
        },
    };
    let mw_ok = minimum_wage::check(
        Ok(WageBand::Adult),
        &hourly_floors,
        false,
        Some("GBP"),
        "GBP",
        &Inputs {
            pay_minor: 220_000,
            worked_minutes: 9_600,
            period: WagePeriod::CalendarMonth,
            fte_percent: 100,
            payments_per_year: 12,
            near_margin_bp: 500,
        },
    );
    let mw_below = minimum_wage::check(
        Ok(WageBand::Adult),
        &hourly_floors,
        false,
        Some("GBP"),
        "GBP",
        &Inputs {
            pay_minor: 180_000,
            worked_minutes: 9_600,
            period: WagePeriod::CalendarMonth,
            fte_percent: 100,
            payments_per_year: 12,
            near_margin_bp: 500,
        },
    );
    let monthly_14 = Floors {
        adult: Floor {
            hourly_minor: None,
            monthly_minor: Some(122_100),
        },
        ..Floors::default()
    };
    let mw_monthly_14 = minimum_wage::check(
        Ok(WageBand::Adult),
        &monthly_14,
        false,
        Some("EUR"),
        "EUR",
        &Inputs {
            pay_minor: 142_500,
            worked_minutes: 9_600,
            period: WagePeriod::CalendarMonth,
            fte_percent: 100,
            payments_per_year: 14,
            near_margin_bp: 200,
        },
    );
    let mw_none_by_law = minimum_wage::check(
        Ok(WageBand::Adult),
        &Floors::default(),
        true,
        None,
        "SEK",
        &Inputs {
            pay_minor: 3_000_000,
            worked_minutes: 9_600,
            period: WagePeriod::CalendarMonth,
            fte_percent: 100,
            payments_per_year: 12,
            near_margin_bp: 0,
        },
    );

    let wage_json = |o: WageOutcome| match o {
        WageOutcome::Unknown(reason) => json!({ "outcome": "unknown", "reason": reason }),
        other => json!({ "outcome": other.name() }),
    };

    let weekly_rules = OtRules {
        bands: vec![OtBand {
            period: OtPeriod::Week,
            threshold_minutes: 2_400,
            multiplier_bp: 15_000,
        }],
        stacking: Stacking::Highest,
        daily_counts: None,
        kinds: statutory_overtime::Kinds::default(),
    };
    let ot_weekly = statutory_overtime::derive(
        OtStatus::NonExempt,
        &weekly_rules,
        &[480, 480, 480, 480, 600, 0, 0],
        0,
    );
    let ambiguous_rules = OtRules {
        bands: vec![
            OtBand {
                period: OtPeriod::Day,
                threshold_minutes: 480,
                multiplier_bp: 15_000,
            },
            OtBand {
                period: OtPeriod::Week,
                threshold_minutes: 2_400,
                multiplier_bp: 15_000,
            },
        ],
        stacking: Stacking::Highest,
        daily_counts: None,
        kinds: statutory_overtime::Kinds::default(),
    };
    let ot_ambiguous = statutory_overtime::derive(
        OtStatus::NonExempt,
        &ambiguous_rules,
        &[540, 480, 480, 480, 480, 0, 0],
        0,
    );

    let ot_json = |o: OtOutcome| match o {
        OtOutcome::Derived(d) => json!({
            "outcome": "derived",
            "minutes_at": d.minutes_at,
            "overtime_minutes": d.overtime_minutes(),
            "premium_minor_at_2000_per_hour": d.premium_minor(2_000, 60),
        }),
        OtOutcome::NotDerived(reason) => json!({ "outcome": "not_derived", "reason": reason }),
        OtOutcome::Exempt => json!({ "outcome": "exempt" }),
        OtOutcome::Unknown => json!({ "outcome": "unknown" }),
        OtOutcome::NoLimitConfigured => json!({ "outcome": "no_limit_configured" }),
    };

    check_golden_json(
        "statutory_worked_examples.json",
        &json!({
            "payslip_full_time_gbp_stub": full_time,
            "payslip_part_time_gbp_stub": part_time,
            "minimum_wage": {
                "adult_hourly_ok": wage_json(mw_ok),
                "adult_hourly_below": wage_json(mw_below),
                "monthly_14_payments_near": wage_json(mw_monthly_14),
                "none_by_law": wage_json(mw_none_by_law),
            },
            "statutory_overtime": {
                "weekly_42h_at_1_5x": ot_json(ot_weekly),
                "daily_and_weekly_without_daily_counts": ot_json(ot_ambiguous),
                "exempt": ot_json(statutory_overtime::derive(OtStatus::Exempt, &weekly_rules, &[600], 0)),
                "unknown": ot_json(statutory_overtime::derive(OtStatus::Unknown, &weekly_rules, &[600], 0)),
            },
        }),
    );
}
