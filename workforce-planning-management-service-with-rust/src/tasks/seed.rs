//! `cargo run -- task seed` — create a synthetic demo organization so
//! the HR views demo instantly. **Synthetic data only** (spec
//! `regulatory.md`): person/worker URNs are random UUIDs, names are
//! obviously fictional.

use crate::sql_time::SqlDate;
use axa::prelude::*;
use axa::task::{TaskInfo, Vars};
use jiff::civil::Date;
use uuid::Uuid;

/// The demo-organization seed task.
pub struct Seed;

#[async_trait]
impl Task for Seed {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "seed".to_string(),
            detail:
                "Seed synthetic demo organizations (~40 workers paid in GBP, 3 in JPY; requisitions, plans, benchmarks)"
                    .to_string(),
        }
    }

    /// Made-up workers must not reach real records (WPM-R240): `axa` refuses this
    /// task unless the process and any `--environment` are development or test.
    fn development_only(&self) -> bool {
        true
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one linear walk building the demo org"
    )]
    async fn run(&self, ctx: &AppContext, _vars: &Vars) -> Result<()> {
        let mut tx = crate::db::pool(ctx).begin().await?;
        let org = format!("organization:{}", Uuid::new_v4());
        let departments = ["engineering", "clinical", "operations", "finance"];
        let titles = [
            ("Engineer", 3_600_000_i64),
            ("Senior Engineer", 4_800_000),
            ("Nurse", 3_200_000),
            ("Analyst", 3_000_000),
            ("Coordinator", 2_800_000),
        ];
        let mut n = 0_i32;
        for department in departments {
            // One department head (no manager), then nine reports.
            let head = Uuid::new_v4();
            crate::controllers::tally::bump(&mut n);
            sqlx::query!(
                "INSERT INTO workers (pid, person_ref, upstream_worker_ref, organization_ref, work_jurisdiction, worker_number, display_name, status, employment_type, fte_percent, department, job_title, salary_minor, salary_currency, hired_on) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
                head,
                format!("person:{}", Uuid::new_v4()),
                Some(format!("worker:{}", Uuid::new_v4())),
                org.clone(),
                Some("GB".to_string()),
                format!("E-{n:04}"),
                format!("Test Head {n:03}"),
                "active".to_string(),
                "permanent".to_string(),
                100_i32,
                department.to_string(),
                "Head of Department".to_string(),
                Some(6_500_000),
                Some("GBP".to_string()),
                crate::dates::ymd(2020, 1, 6).map(SqlDate).ok_or_else(|| {
                        Error::string("seed data: invalid department-head hired_on date")
                    })?,
            )
            .execute(&mut *tx)
            .await?;
            for i in 0_i32..9_i32 {
                crate::controllers::tally::bump(&mut n);
                let (title, salary) = *usize::try_from(n)
                    .unwrap_or(0)
                    .checked_rem(titles.len())
                    .and_then(|index| titles.get(index))
                    .ok_or_else(|| Error::string("seed data: no job titles"))?;
                let pid = Uuid::new_v4();
                sqlx::query!(
                    "INSERT INTO workers (pid, person_ref, organization_ref, work_jurisdiction, worker_number, display_name, status, employment_type, fte_percent, department, job_title, manager_pid, salary_minor, salary_currency, hired_on, engagement_ends_on) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)",
                    pid,
                    format!("person:{}", Uuid::new_v4()),
                    org.clone(),
                    Some("GB".to_string()),
                    format!("E-{n:04}"),
                    format!("Test Worker {n:03}"),
                    if i == 8_i32 { "onboarding" } else { "active" }.to_string(),
                    if i.rem_euclid(4_i32) == 3_i32 {
                            "fixed_term"
                        } else {
                            "permanent"
                        }
                        .to_string(),
                    if i.rem_euclid(5_i32) == 4_i32 { 60_i32 } else { 100_i32 },
                    department.to_string(),
                    title.to_string(),
                    Some(head),
                    Some(salary),
                    Some("GBP".to_string()),
                    crate::dates::ymd(2023, 3, 1).map(SqlDate).ok_or_else(|| {
                            Error::string("seed data: invalid worker hired_on date")
                        })?,
                    // A fixed-term engagement needs an end date (WPM-R79).
                    (i.rem_euclid(4_i32) == 3_i32)
                            .then(|| crate::dates::ymd(2028, 3, 1).map(SqlDate))
                            .flatten(),
                )
                .execute(&mut *tx)
                .await?;
                // Annual + sick entitlements for the current year.
                for (kind, days) in [("annual", 25_i32), ("sick", 10_i32)] {
                    sqlx::query!(
                        "INSERT INTO leave_entitlements (pid, worker_pid, kind, year, entitled_days, used_days) VALUES ($1, $2, $3, $4, $5, $6)",
                        Uuid::new_v4(),
                        pid,
                        kind.to_string(),
                        i32::from(crate::dates::today().year()),
                        days,
                        0_i32,
                    )
                    .execute(&mut *tx)
                    .await?;
                }
            }
        }
        // Requisitions across the pipeline.
        for (department, title, status) in [
            ("engineering", "Platform Engineer", "open"),
            ("clinical", "Ward Nurse", "interviewing"),
            ("operations", "Scheduler", "draft"),
            ("finance", "Payroll Analyst", "offer"),
        ] {
            sqlx::query!(
                "INSERT INTO requisitions (pid, organization_ref, department, job_title, headcount, salary_min_minor, salary_max_minor, salary_currency, status, opened_on) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
                Uuid::new_v4(),
                org.clone(),
                department.to_string(),
                title.to_string(),
                1_i32,
                Some(2_800_000),
                Some(5_000_000),
                Some("GBP".to_string()),
                status.to_string(),
                Some(
                    crate::dates::ymd(2026, 6, 1).map(SqlDate).ok_or_else(|| {
                        Error::string("seed data: invalid requisition opened_on date")
                    })?,
                ),
            )
            .execute(&mut *tx)
            .await?;
        }
        // Benefit plans + benchmarks.
        for (name, kind, worker_cost, employer_cost) in [
            ("Pension 5%", "pension", 15_000_i64, 30_000_i64),
            ("Health Cover", "health", 8_000, 20_000),
        ] {
            sqlx::query!(
                "INSERT INTO benefit_plans (pid, name, kind, provider, worker_cost_minor, employer_cost_minor, currency) VALUES ($1, $2, $3, $4, $5, $6, $7)",
                Uuid::new_v4(),
                name.to_string(),
                kind.to_string(),
                "Demo Provider Ltd".to_string(),
                worker_cost,
                employer_cost,
                "GBP".to_string(),
            )
            .execute(&mut *tx)
            .await?;
        }
        for (title, min, median, max) in [
            ("Engineer", 3_200_000_i64, 3_800_000_i64, 4_600_000_i64),
            ("Nurse", 2_900_000, 3_300_000, 3_900_000),
            ("Analyst", 2_600_000, 3_100_000, 3_700_000),
        ] {
            sqlx::query!(
                "INSERT INTO benchmarks (pid, job_title, currency, min_minor, median_minor, max_minor, source, as_of) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
                Uuid::new_v4(),
                title.to_string(),
                "GBP".to_string(),
                min,
                median,
                max,
                "Demo Salary Survey 2026".to_string(),
                crate::dates::ymd(2026, 4, 1).map(SqlDate)
                        .ok_or_else(|| Error::string("seed data: invalid benchmark as_of date"))?,
            )
            .execute(&mut *tx)
            .await?;
        }
        // Not only GBP (WPM-T385): money in currencies of other ISO 4217 exponents beside the
        // pounds (exponent 2). A second organization pays in yen (exponent 0, so 6,000,000 is
        // 6,000,000 yen, not 60,000), with a requisition and a benchmark in yen; a benchmark and a
        // benefit plan in Kuwaiti dinars (exponent 3, so 12_500 is 12.500 dinars). The payroll stub is
        // written for GBP, so a run for the yen organization is refused until a deployer sets a stub for
        // yen (WPM-T383); the demo runs payroll for the GBP organization only.
        let yen_org = format!("organization:{}", Uuid::new_v4());
        for (title, salary) in [
            ("Engineer", 6_000_000_i64),
            ("Analyst", 5_200_000),
            ("Coordinator", 4_400_000),
        ] {
            crate::controllers::tally::bump(&mut n);
            sqlx::query!(
                "INSERT INTO workers (pid, person_ref, organization_ref, work_jurisdiction, worker_number, display_name, status, employment_type, fte_percent, department, job_title, salary_minor, salary_currency, hired_on) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
                Uuid::new_v4(),
                format!("person:{}", Uuid::new_v4()),
                yen_org.clone(),
                Some("JP".to_string()),
                format!("E-{n:04}"),
                format!("Test Worker {n:03}"),
                "active".to_string(),
                "permanent".to_string(),
                100_i32,
                "engineering".to_string(),
                title.to_string(),
                Some(salary),
                Some("JPY".to_string()),
                crate::dates::ymd(2024, 4, 1).map(SqlDate).ok_or_else(|| {
                        Error::string("seed data: invalid yen worker hired_on date")
                    })?,
            )
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query!(
            "INSERT INTO requisitions (pid, organization_ref, department, job_title, headcount, salary_min_minor, salary_max_minor, salary_currency, status, opened_on) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
            Uuid::new_v4(),
            yen_org.clone(),
            "engineering".to_string(),
            "Platform Engineer".to_string(),
            1_i32,
            Some(5_500_000),
            Some(8_000_000),
            Some("JPY".to_string()),
            "open".to_string(),
            Some(
                crate::dates::ymd(2026, 6, 1).map(SqlDate).ok_or_else(|| {
                    Error::string("seed data: invalid yen requisition opened_on date")
                })?,
            ),
        )
        .execute(&mut *tx)
        .await?;
        // Each seeded requisition's history starts where it stands, with the start of that stage unknown (WPM-R292, WPM-D234).
        sqlx::query!(
            "INSERT INTO requisition_status_moves
                 (requisition_pid, organization_ref, from_state, to_state, moved_on, start_known, recorded_by)
             SELECT r.pid, r.organization_ref, NULL, r.status, r.created_at::date, FALSE, 'seed'
               FROM requisitions r
              WHERE NOT EXISTS (SELECT 1 FROM requisition_status_moves m WHERE m.requisition_pid = r.pid)"
        )
        .execute(&mut *tx)
        .await?;
        for (title, currency, min, median, max) in [
            (
                "Engineer",
                "JPY",
                5_200_000_i64,
                6_200_000_i64,
                7_600_000_i64,
            ),
            ("Analyst", "KWD", 7_800_000, 9_000_000, 10_800_000),
        ] {
            sqlx::query!(
                "INSERT INTO benchmarks (pid, job_title, currency, min_minor, median_minor, max_minor, source, as_of) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
                Uuid::new_v4(),
                title.to_string(),
                currency.to_string(),
                min,
                median,
                max,
                "Demo Salary Survey 2026".to_string(),
                crate::dates::ymd(2026, 4, 1).map(SqlDate)
                        .ok_or_else(|| Error::string("seed data: invalid benchmark as_of date"))?,
            )
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query!(
            "INSERT INTO benefit_plans (pid, name, kind, provider, worker_cost_minor, employer_cost_minor, currency) VALUES ($1, $2, $3, $4, $5, $6, $7)",
            Uuid::new_v4(),
            "Health Cover (dinars)".to_string(),
            "health".to_string(),
            "Demo Provider Ltd".to_string(),
            12_500,
            30_000,
            "KWD".to_string(),
        )
        .execute(&mut *tx)
        .await?;
        // A synthetic oversight scale (WPM-D48): the product ships no real framework, so this one is
        // labelled synthetic in its names and its flag, and exists only to make the views demonstrable.
        let level_pids = [Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()];
        for (pid, (ordinal, name)) in level_pids.into_iter().zip([
            (1_i32, "Synthetic level 1 (routine)"),
            (2_i32, "Synthetic level 2 (enhanced)"),
            (3_i32, "Synthetic level 3 (intervention)"),
        ]) {
            sqlx::query!(
                "INSERT INTO oversight_levels (pid, organization_ref, ordinal, name, synthetic) VALUES ($1, $2, $3, $4, $5)",
                pid,
                org.clone(),
                ordinal,
                name.to_string(),
                true,
            )
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query!(
            "INSERT INTO oversight_positions (pid, organization_ref, level_pid, effective_on, deciding_body, reason) VALUES ($1, $2, $3, $4, $5, $6)",
            Uuid::new_v4(),
            org.clone(),
            level_pids[1],
            crate::dates::ymd(2026, 1, 1).map(SqlDate)
                    .ok_or_else(|| Error::string("seed data: invalid position date"))?,
            "Synthetic oversight panel".to_string(),
            "Synthetic demonstration position.".to_string(),
        )
        .execute(&mut *tx)
        .await?;
        let criterion = Uuid::new_v4();
        sqlx::query!(
            "INSERT INTO oversight_criteria (pid, level_pid, name, synthetic) VALUES ($1, $2, $3, $4)",
            criterion,
            level_pids[1],
            "Synthetic criterion: staffing is stable".to_string(),
            true,
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            "INSERT INTO oversight_measures (pid, criterion_pid, name, origin, unit, threshold, direction, sustain) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            Uuid::new_v4(),
            criterion,
            "Synthetic vacancy rate".to_string(),
            "reported".to_string(),
            "basis points".to_string(),
            800,
            "at_most".to_string(),
            3_i32,
        )
        .execute(&mut *tx)
        .await?;
        seed_profile(&mut tx, &org, &example_profile_gb()).await?;
        // The EU Directive's values as an example supranational profile (WPM-T384). No seed worker works in the EU and no seed
        // organization's home is under it, so these rows resolve for no one here: the GBP organization's organization-level readers
        // still take the defaults, which are the same values, and the demo's behaviour is unchanged.
        seed_profile(&mut tx, &org, &example_profile_eu()).await?;
        seed_profile(&mut tx, &yen_org, &example_profile_jp()).await?;
        // A third organization (WPM-T385), paid in rupees, works under the example India profile, in a state with no rows of its own,
        // so its limits come from the country's layer through the chain.
        let rupee_org = format!("organization:{}", Uuid::new_v4());
        for (title, salary) in [
            ("Engineer", 180_000_000_i64),
            ("Analyst", 120_000_000),
            ("Coordinator", 90_000_000),
        ] {
            crate::controllers::tally::bump(&mut n);
            sqlx::query!(
                "INSERT INTO workers (pid, person_ref, organization_ref, work_jurisdiction, worker_number, display_name, status, employment_type, fte_percent, department, job_title, salary_minor, salary_currency, hired_on) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
                Uuid::new_v4(),
                format!("person:{}", Uuid::new_v4()),
                rupee_org.clone(),
                Some("IN-MH".to_string()),
                format!("E-{n:04}"),
                format!("Test Worker {n:03}"),
                "active".to_string(),
                "permanent".to_string(),
                100_i32,
                "engineering".to_string(),
                title.to_string(),
                Some(salary),
                Some("INR".to_string()),
                crate::dates::ymd(2025, 4, 1).map(SqlDate).ok_or_else(|| {
                        Error::string("seed data: invalid rupee worker hired_on date")
                    })?,
            )
            .execute(&mut *tx)
            .await?;
        }
        seed_profile(&mut tx, &rupee_org, &example_profile_in()).await?;
        // Each organization's home jurisdiction (WPM-D153): the country of the example legal entity.
        for (organization, home) in [(&org, "GB"), (&yen_org, "JP"), (&rupee_org, "IN")] {
            sqlx::query!(
                "INSERT INTO organization_settings (organization_ref, home_jurisdiction) VALUES ($1, $2)
                 ON CONFLICT (organization_ref) DO NOTHING",
                organization.as_str(),
                home,
            )
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        tracing::info!(organization = %org, yen_organization = %yen_org, workers = n, "seeded synthetic demo organizations");
        println!(
            "seeded: organization {org} (GBP, example GB profile), {yen_org} (JPY, example JP profile) and {rupee_org} (INR, example IN profile), {n} workers in all"
        );
        Ok(())
    }
}

/// One example jurisdiction profile for the demo: the codes and the parameter rows, every row labelled `example` (D144 question 1:
/// the demo always loads example profiles; none is the default and none is claimed as read).
pub struct ExampleProfile {
    /// `(code, layer, parent, name)`.
    pub codes: &'static [(
        &'static str,
        &'static str,
        Option<&'static str>,
        &'static str,
    )],
    /// `(code, key, value as JSON, effective_from, source)`.
    pub rows: &'static [(
        &'static str,
        &'static str,
        &'static str,
        &'static str,
        &'static str,
    )],
}

/// The example `GB` profile: working time in the shape of the Working Time Regulations 1998 (a 17-week reference period, an average
/// of 48 hours a week, 11 hours' daily rest), the values the service used to hard-code; and flexible working in the shape of the
/// Employment Rights Act 1996, Part 8A as amended from 6 April 2024 (two calendar months to decide, two requests a year, the eight
/// business reasons and `other_recorded`), the `WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_*` defaults (WPM-T384). **Example, unverified**: neither was read against
/// the text in this work.
#[must_use]
#[expect(clippy::too_many_lines, reason = "a table of example rows")]
pub const fn example_profile_gb() -> ExampleProfile {
    const SOURCE: &str = "Example in the shape of the Working Time Regulations 1998 (SI 1998/1833), regs 4 and 10; not read against \
                          the text (WPM-T380)";
    const FLEXIBLE: &str = "Example in the shape of the Employment Rights Act 1996, Part 8A, as amended by the Employment Relations \
                            (Flexible Working) Act 2023 from 6 April 2024; modelled on common rules, not read against the text \
                            (WPM-T212, WPM-T384)";
    const WAGE: &str = "Example from the GOV.UK press release (the adult rate) and a Business Wales summary citing GOV.UK (the other bands); the \
                        GOV.UK rate table was not read, apprentices are not modelled (WPM-T410, WPM-T413; to be read in WPM-T411)";
    ExampleProfile {
        codes: &[("GB", "national", None, "United Kingdom (example)")],
        rows: &[
            (
                "GB",
                "minimum_wage.currency",
                r#"["GBP"]"#,
                "2025-04-01",
                WAGE,
            ),
            (
                "GB",
                "minimum_wage.adult_from_age",
                "21",
                "2025-04-01",
                WAGE,
            ),
            (
                "GB",
                "minimum_wage.young_adult_from_age",
                "18",
                "2025-04-01",
                WAGE,
            ),
            (
                "GB",
                "minimum_wage.hourly_minor.adult",
                "1221",
                "2025-04-01",
                WAGE,
            ),
            (
                "GB",
                "minimum_wage.hourly_minor.young_adult",
                "1000",
                "2025-04-01",
                WAGE,
            ),
            (
                "GB",
                "minimum_wage.hourly_minor.youth",
                "755",
                "2025-04-01",
                WAGE,
            ),
            (
                "GB",
                "minimum_wage.hourly_minor.adult",
                "1271",
                "2026-04-01",
                WAGE,
            ),
            (
                "GB",
                "minimum_wage.hourly_minor.young_adult",
                "1085",
                "2026-04-01",
                WAGE,
            ),
            (
                "GB",
                "minimum_wage.hourly_minor.youth",
                "800",
                "2026-04-01",
                WAGE,
            ),
            (
                "GB",
                "working_time.reference_weeks",
                "17",
                "1998-10-01",
                SOURCE,
            ),
            (
                "GB",
                "working_time.max_average_weekly_minutes",
                "2880",
                "1998-10-01",
                SOURCE,
            ),
            (
                "GB",
                "working_time.min_daily_rest_minutes",
                "660",
                "1998-10-01",
                SOURCE,
            ),
            (
                "GB",
                "flexible_working.decision_months",
                "2",
                "2024-04-06",
                FLEXIBLE,
            ),
            (
                "GB",
                "flexible_working.requests_per_year",
                "2",
                "2024-04-06",
                FLEXIBLE,
            ),
            (
                "GB",
                "flexible_working.refusal_reasons",
                r#"["additional_cost", "cannot_meet_demand", "cannot_reorganise_work", "cannot_recruit", "quality_impact",
                    "performance_impact", "insufficient_work_in_periods", "planned_changes", "other_recorded"]"#,
                "2024-04-06",
                FLEXIBLE,
            ),
        ],
    }
}

/// The example `EU` profile (WPM-T384): a supranational code holding the Pay Transparency Directive's values, the
/// `WORKFORCE_PLANNING_MANAGEMENT_PAY_INFORMATION_MONTHS`, `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_PAY_RANGE`, `WORKFORCE_PLANNING_MANAGEMENT_JOINT_ASSESSMENT_*` and `WORKFORCE_PLANNING_MANAGEMENT_PAY_GAP_TIERS` defaults (two calendar
/// months to answer, a pay range before a vacancy opens, a 5% gap and six calendar months to remedy it, the three reporting tiers),
/// from the date its transposition was due. **Example, unverified**: the Directive was seen only as search excerpts (WPM-T268,
/// WPM-T404). A country is under it only where an organization records the country with `EU` as its parent; the seed records none.
#[must_use]
pub const fn example_profile_eu() -> ExampleProfile {
    const SOURCE: &str = "Example in the shape of the Pay Transparency Directive (EU) 2023/970, Articles 5, 7, 9 and 10(1); taken from \
                          search excerpts of its EUR-Lex text and the Commission's FAQ, not read against the whole text (WPM-T268, \
                          WPM-T404, WPM-T384)";
    ExampleProfile {
        codes: &[("EU", "supranational", None, "European Union (example)")],
        rows: &[
            (
                "EU",
                "pay_transparency.information_months",
                "2",
                "2026-06-07",
                SOURCE,
            ),
            (
                "EU",
                "pay_transparency.pay_range_required",
                "true",
                "2026-06-07",
                SOURCE,
            ),
            (
                "EU",
                "pay_transparency.joint_assessment_percent",
                "5",
                "2026-06-07",
                SOURCE,
            ),
            (
                "EU",
                "pay_transparency.joint_assessment_months",
                "6",
                "2026-06-07",
                SOURCE,
            ),
            (
                "EU",
                "pay_transparency.reporting_tiers",
                r#"["250:1:2027-06-07", "150:3:2027-06-07", "100:3:2031-06-07"]"#,
                "2026-06-07",
                SOURCE,
            ),
        ],
    }
}

/// The example `IN` profile, the first of the two D144 question 5 named (India, then Japan): a federal shape (a state, `IN-MH`,
/// under the country, with no rows of its own), a one-week window, a 48-hour week, a Sunday-only weekend and **no** daily rest floor
/// (none was taken, so the view says "no limit configured" for it). In the shape of the Factories Act 1948, sections 51 and 52.
/// **Example, unverified**: not read against the Act in this work; a state's shops and establishments act is not modelled.
#[must_use]
pub const fn example_profile_in() -> ExampleProfile {
    const SOURCE: &str = "Example in the shape of India's Factories Act 1948, sections 51 (48 hours in a week) and 52 (a weekly \
                          holiday, here Sunday); not read against the text (WPM-T385)";
    ExampleProfile {
        codes: &[
            ("IN", "national", None, "India (example)"),
            ("IN-MH", "subnational", Some("IN"), "Maharashtra (example)"),
        ],
        rows: &[
            (
                "IN",
                "working_time.reference_weeks",
                "1",
                "1948-09-23",
                SOURCE,
            ),
            (
                "IN",
                "working_time.max_average_weekly_minutes",
                "2880",
                "1948-09-23",
                SOURCE,
            ),
            ("IN", "holidays.weekend_days", "[7]", "1948-09-23", SOURCE),
        ],
    }
}

/// The example `JP` profile, the second D144 question 5 named: a one-week window, a 40-hour week, a Saturday and Sunday weekend (a
/// common practice, not a statute: the Act asks for one rest day a week) and no daily rest floor. In the shape of the Labour
/// Standards Act 1947, Articles 32 and 35. **Example, unverified**: not read against the Act in this work.
#[must_use]
pub const fn example_profile_jp() -> ExampleProfile {
    const SOURCE: &str = "Example in the shape of Japan's Labour Standards Act 1947, Articles 32 (40 hours a week) and 35 (a \
                          weekly rest day; the Saturday and Sunday weekend is common practice); not read against the text (WPM-T385)";
    ExampleProfile {
        codes: &[("JP", "national", None, "Japan (example)")],
        rows: &[
            (
                "JP",
                "working_time.reference_weeks",
                "1",
                "1947-09-01",
                SOURCE,
            ),
            (
                "JP",
                "working_time.max_average_weekly_minutes",
                "2400",
                "1947-09-01",
                SOURCE,
            ),
            (
                "JP",
                "holidays.weekend_days",
                "[6, 7]",
                "1947-09-01",
                SOURCE,
            ),
        ],
    }
}

/// Load `profile` for `organization`: its codes, then its rows (validated against the registry; a row that does not fit is an
/// error, so the seed cannot ship a value the API would refuse).
///
/// # Errors
///
/// A database error, or a row the registry refuses.
pub async fn seed_profile(
    connection: &mut sqlx::PgConnection,
    organization: &str,
    profile: &ExampleProfile,
) -> Result<()> {
    for (code, layer, parent, name) in profile.codes {
        sqlx::query!(
            "INSERT INTO jurisdictions (organization_ref, code, layer, parent_code, name) VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (organization_ref, code) DO NOTHING",
            organization,
            code,
            layer,
            *parent,
            name,
        )
        .execute(&mut *connection)
        .await?;
    }
    for (code, key, value, from, source) in profile.rows {
        let raw: serde_json::Value =
            serde_json::from_str(value).map_err(|e| Error::Message(e.to_string()))?;
        let value = crate::rules::jurisdiction::validate(key, &raw).map_err(Error::Message)?;
        let from = from
            .parse::<Date>()
            .map_err(|e| Error::Message(e.to_string()))?;
        sqlx::query!(
            "INSERT INTO jurisdiction_parameters (pid, organization_ref, code, key, value, effective_from, source, status)
             VALUES ($1, $2, $3, $4, $5, $6, $7, 'example')",
            Uuid::new_v4(),
            organization,
            code,
            key,
            serde_json::to_value(value).unwrap_or_default(),
            SqlDate(from),
            source,
        )
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every example row fits the registry and every code is well formed, so the seed cannot fail on its own data.
    #[test]
    fn the_example_profiles_fit_the_registry() {
        for profile in [
            example_profile_eu(),
            example_profile_gb(),
            example_profile_in(),
            example_profile_jp(),
        ] {
            for (code, layer, _, _) in profile.codes {
                let layer = crate::rules::jurisdiction::Layer::parse(layer).unwrap();
                assert!(
                    crate::rules::jurisdiction::layer_fits(code, layer),
                    "{code}"
                );
            }
            for (code, key, value, from, source) in profile.rows {
                assert!(crate::rules::jurisdiction::valid_code(code));
                let raw: serde_json::Value = serde_json::from_str(value).unwrap();
                assert!(
                    crate::rules::jurisdiction::validate(key, &raw).is_ok(),
                    "{key}"
                );
                assert!(from.parse::<Date>().is_ok());
                assert!(
                    source.contains("not read"),
                    "an example says it was not read: {key}"
                );
            }
        }
    }

    /// The example profiles hold exactly the defaults they stand for (WPM-T384), so loading them does not change what the demo
    /// does: each row read through its setting's reader gives the setting's default.
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per setting with an example row"
    )]
    fn the_example_profiles_hold_the_defaults() {
        use crate::controllers::jurisdictions::{Profile, Reader, Scope};
        use crate::controllers::{
            flexible_working as fw, pay_assessment as pa, pay_information as pi,
        };
        use crate::rules::jurisdiction::{Layer, Link, Row, Status};
        let as_of = crate::dates::ymd(2026, 10, 31).unwrap();
        for (profile, start) in [(example_profile_eu(), "EU"), (example_profile_gb(), "GB")] {
            let rows: Vec<Row> = profile
                .rows
                .iter()
                .enumerate()
                .map(|(seq, (code, key, value, from, source))| Row {
                    code: (*code).into(),
                    key: (*key).into(),
                    value: crate::rules::jurisdiction::validate(
                        key,
                        &serde_json::from_str(value).unwrap(),
                    )
                    .unwrap(),
                    effective_from: from.parse::<Date>().unwrap(),
                    effective_to: None,
                    source: (*source).into(),
                    status: Status::Example,
                    seq: i64::try_from(seq).unwrap(),
                })
                .collect();
            let links: Vec<Link> = profile
                .codes
                .iter()
                .map(|(code, layer, parent, _)| Link {
                    code: (*code).into(),
                    layer: Layer::parse(layer).unwrap(),
                    parent: parent.map(Into::into),
                })
                .collect();
            for reader in [Reader::Worker, Reader::Organization] {
                let scope = Scope {
                    organization: "organization:seed".into(),
                    reader,
                    start: Some(start.into()),
                    profile: Profile {
                        links: links.clone(),
                        rows: rows.clone(),
                    },
                };
                let s = Some(&scope);
                let listed = crate::statutory_defaults::DEFAULTS.iter().filter(|d| {
                    d.key
                        .is_some_and(|key| profile.rows.iter().any(|row| row.1 == key))
                });
                for d in listed {
                    let came = |c: &serde_json::Value| c["kind"] == "profile";
                    let (value, from_profile) = match d.setting {
                        "WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_DECISION_MONTHS" => (
                            fw::decision_months(s, as_of).value.to_string(),
                            came(&fw::decision_months(s, as_of).came_from),
                        ),
                        "WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_REQUESTS_PER_YEAR" => (
                            fw::requests_per_year(s, as_of).value.to_string(),
                            came(&fw::requests_per_year(s, as_of).came_from),
                        ),
                        "WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_REFUSAL_REASONS" => {
                            let found = fw::refusal_reasons(s, as_of);
                            let mut want: Vec<String> =
                                crate::rules::flexible_working::DEFAULT_REFUSAL_REASONS
                                    .iter()
                                    .map(|r| (*r).to_string())
                                    .collect();
                            want.sort();
                            let mut got = found.value.clone();
                            got.sort();
                            assert_eq!(got, want);
                            (d.default.to_string(), came(&found.came_from))
                        }
                        "WORKFORCE_PLANNING_MANAGEMENT_PAY_INFORMATION_MONTHS" => (
                            pi::answer_months(s, as_of).value.to_string(),
                            came(&pi::answer_months(s, as_of).came_from),
                        ),
                        "WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_PAY_RANGE" => {
                            let found = pi::pay_range_required(s, as_of);
                            (
                                (if found.value { "on" } else { "off" }).to_string(),
                                came(&found.came_from),
                            )
                        }
                        "WORKFORCE_PLANNING_MANAGEMENT_JOINT_ASSESSMENT_THRESHOLD_PERCENT" => {
                            let c = pa::configured(s, as_of);
                            (
                                (c.config.threshold_bp / 100).to_string(),
                                came(&c.threshold_from),
                            )
                        }
                        "WORKFORCE_PLANNING_MANAGEMENT_JOINT_ASSESSMENT_MONTHS" => {
                            let c = pa::configured(s, as_of);
                            (c.config.remedy_months.to_string(), came(&c.months_from))
                        }
                        "WORKFORCE_PLANNING_MANAGEMENT_PAY_GAP_TIERS" => {
                            let found =
                                crate::controllers::pay_transparency::reporting_tiers(s, as_of);
                            assert_eq!(found.value, crate::rules::pay_gap::directive_tiers());
                            (d.default.to_string(), came(&found.came_from))
                        }
                        other => panic!("{other} has an example row but no check here"),
                    };
                    assert!(from_profile, "{}: read from the example profile", d.setting);
                    assert_eq!(
                        value, d.default,
                        "{}: the example holds the default",
                        d.setting
                    );
                }
            }
        }
    }
}
