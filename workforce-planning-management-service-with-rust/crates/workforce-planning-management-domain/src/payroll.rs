//! Payslip arithmetic (WPM-R13, WPM-D4/D5), DB-free: minor units
//! only, every operation overflow-checked, and the reconciliation
//! invariant `net = gross − Σ deductions` enforced by construction
//! and re-checked before persist.
//!
//! The tax line is a deliberate **stub** (demo software): a flat rate
//! above a monthly allowance, held in a [`TaxStub`] the caller passes
//! (WPM-T383). The stub is written for **one currency**, because its
//! allowance is an amount of that currency's minor unit, and a payslip
//! in any other currency is refused rather than taxed with a figure that
//! means nothing there. Its example values ([`TaxStub::example`]) are the
//! shape of the UK's income tax for 2025-26 (a personal allowance of
//! £12,570 a year, divided by 12, and the 20% basic rate) and are written
//! for GBP; they are not a statement of any country's tax. Production
//! requires jurisdiction-correct tables (spec `regulatory.md`; gate WPM-G2).

use jiff::civil::Date;

/// One deduction line on a payslip.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Deduction {
    /// Human label (`tax`, `pension`, a benefit plan name, …).
    pub label: String,
    /// Amount in minor units (non-negative).
    pub amount_minor: i64,
}

/// A computed payslip: gross, the deduction lines, and the net.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Payslip {
    /// Gross pay in minor units.
    pub gross_minor: i64,
    /// The deduction lines.
    pub deductions: Vec<Deduction>,
    /// Net pay: always `gross - Σ deductions`.
    pub net_minor: i64,
}

/// Employment types paid **outside** payroll (WPM-D58): a contractor is paid against an
/// invoice through their supplier, so a payroll run produces no payslip for one even if a
/// rate is recorded in the salary field.
pub const OFF_PAYROLL_TYPES: &[&str] = &["contractor"];

/// Whether a worker of this employment type is paid through payroll.
#[must_use]
pub fn on_payroll(employment_type: &str) -> bool {
    !OFF_PAYROLL_TYPES.contains(&employment_type)
}

/// Whether a benefit enrolment (`starts_on`..=`ends_on`) overlaps a payroll period
/// (`period_start`..=`period_end`), both ends inclusive (WPM-R9, WPM-R13, WPM-D256).
/// Inverted ranges never match.
#[must_use]
pub fn enrollment_covers_period(
    starts_on: Date,
    ends_on: Option<Date>,
    period_start: Date,
    period_end: Date,
) -> bool {
    period_start <= period_end
        && starts_on <= period_end
        && ends_on.is_none_or(|end| starts_on <= end && end >= period_start)
}

/// Whether a worker belongs on a payroll run for `period_start`..=`period_end` (WPM-R13, WPM-T740): employed on at least one
/// day of the period by [`crate::metrics::is_employed_on`]'s definition (hired on or before the day, not terminated on or before
/// it), so a run calculated late pays who worked the period, not who works today. A status that has ended employment
/// (`terminated`, `retired`) counts only with a termination date to judge it by; `onboarding` never does. `offboarding` is a
/// person working their notice, so with no termination date they are employed (WPM-R321).
/// An inverted period matches no one.
#[must_use]
pub fn on_payroll_roster(
    status: &str,
    hired_on: Date,
    terminated_on: Option<Date>,
    period_start: Date,
    period_end: Date,
) -> bool {
    let status_allows = match status {
        "active" | "on_leave" | "offboarding" => true,
        "terminated" | "retired" => terminated_on.is_some(),
        _ => false,
    };
    // The first day of the period on which the worker could be employed.
    let first = hired_on.max(period_start);
    status_allows
        && period_start <= period_end
        && first <= period_end
        && terminated_on.is_none_or(|t| t > first)
}

/// Where a worker stands on a payroll run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStanding {
    /// They get a payslip.
    Paid,
    /// They were, or may have been, employed in the period and get none; the code says why.
    LeftOff(&'static str),
    /// Their dates put them outside the period, so no one expects a payslip.
    Outside,
}

/// Where a worker stands on a run for `period_start`..=`period_end`, and why not when they are left off (WPM-R321), so a missing
/// payslip is reported instead of being found by the person who was not paid. The codes: `off_payroll` (paid against an invoice,
/// WPM-D58), `onboarding` (not yet made active), `no_end_date` (employment ended with no date to judge it by), `status_unknown`
/// and `no_salary`.
#[must_use]
pub fn run_standing(
    status: &str,
    employment_type: &str,
    has_salary: bool,
    hired_on: Date,
    terminated_on: Option<Date>,
    period_start: Date,
    period_end: Date,
) -> RunStanding {
    // The dates alone, as if the status were an employed one.
    if !on_payroll_roster("active", hired_on, terminated_on, period_start, period_end) {
        return RunStanding::Outside;
    }
    if !on_payroll(employment_type) {
        return RunStanding::LeftOff("off_payroll");
    }
    if !on_payroll_roster(status, hired_on, terminated_on, period_start, period_end) {
        return RunStanding::LeftOff(match status {
            "onboarding" => "onboarding",
            "terminated" | "retired" => "no_end_date",
            _ => "status_unknown",
        });
    }
    if has_salary {
        RunStanding::Paid
    } else {
        RunStanding::LeftOff("no_salary")
    }
}

/// Why a run's period is refused when it is not one whole calendar month ([`is_whole_calendar_month`]).
pub const WHOLE_MONTH_REASON: &str = "the period must be one complete calendar month, from its first day to its last: \
base pay is a monthly amount and no other period is prorated";

/// Whether `period_start`..=`period_end` is exactly one calendar month: the first day of a month to the last day of
/// that same month (WPM-T670). Base pay is the annual salary over twelve, so this is the only period the calculation
/// pays correctly: a week would be paid a month, and two months would be paid one. An inverted period is not a month.
#[must_use]
pub fn is_whole_calendar_month(period_start: Date, period_end: Date) -> bool {
    period_start.day() == 1 && period_end == period_start.last_of_month()
}

/// A run's compliance counts as an inspector may see them (WPM-R316): each outcome's count, hidden under the small-group
/// `floor` with the total protected from subtraction ([`crate::suppression::with_total`]), so a figure about one or two people is
/// never shown. A count too large for the platform is hidden rather than wrapped.
#[must_use]
pub fn compliance_counts(
    cells: &[(&'static str, u64)],
    floor: usize,
) -> crate::suppression::Suppressed<&'static str> {
    let cells: Vec<(&'static str, usize)> = cells
        .iter()
        .map(|(name, n)| (*name, usize::try_from(*n).unwrap_or(usize::MAX)))
        .collect();
    crate::suppression::with_total(&cells, floor)
}

/// The reasons behind some of a compliance summary's outcomes (`carriers`), shown as [`compliance_counts`] shows them. While one
/// of those outcomes is withheld, every reason and their total are withheld too: the reasons add up to those outcomes, so they
/// would give the hidden figure back (WPM-R316).
#[must_use]
pub fn compliance_reasons(
    outcomes: &crate::suppression::Suppressed<&'static str>,
    carriers: &[&str],
    reasons: &[(&'static str, u64)],
    floor: usize,
) -> crate::suppression::Suppressed<&'static str> {
    let withheld = outcomes
        .cells
        .iter()
        .any(|(name, n)| n.is_none() && carriers.contains(name));
    if withheld {
        return crate::suppression::Suppressed {
            cells: reasons.iter().map(|(name, _)| (*name, None)).collect(),
            total: None,
        };
    }
    compliance_counts(reasons, floor)
}

/// The example stub's flat tax rate (percent) above the allowance: the
/// UK's 20% basic rate, 2025-26 (WPM-T383).
pub const TAX_RATE_PERCENT: i64 = 20;
/// The example stub's monthly tax-free allowance in minor units of
/// [`EXAMPLE_CURRENCY`]: the UK's personal allowance for 2025-26,
/// £12,570 a year, divided by 12 (£1,047.50).
pub const TAX_FREE_MINOR: i64 = 104_750;
/// The currency the example stub's allowance is written in.
pub const EXAMPLE_CURRENCY: &str = "GBP";
/// The example's working minutes in a month, for the hourly rate of
/// overtime: a 7.5-hour day (`workforce::CONTRACTED_DAY_MINUTES`) times
/// about 21.67 working days. A starting point, no regime's.
pub const MONTH_MINUTES: i64 = 9750;
/// The most minutes a month can hold (31 days of 24 hours).
pub const MAX_MONTH_MINUTES: i64 = 31 * 24 * 60;

/// The stub's parameters: the currency it is written for, the monthly
/// allowance in that currency's minor unit, the flat rate above it, and
/// the working minutes in a month that turn a monthly base into an
/// hourly rate for overtime (WPM-T383).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct TaxStub {
    /// The ISO 4217 code the allowance is an amount of.
    pub currency: String,
    /// Monthly tax-free allowance, minor units of `currency`.
    pub allowance_minor: i64,
    /// Flat rate above the allowance, whole percent (0 to 100).
    pub rate_percent: i64,
    /// Working minutes in a month, for the overtime rate.
    pub month_minutes: i64,
}

impl TaxStub {
    /// The example stub: the UK-shaped values above, written for GBP.
    #[must_use]
    pub fn example() -> Self {
        Self {
            currency: EXAMPLE_CURRENCY.to_string(),
            allowance_minor: TAX_FREE_MINOR,
            rate_percent: TAX_RATE_PERCENT,
            month_minutes: MONTH_MINUTES,
        }
    }

    /// Check a stub: a known currency, a non-negative allowance, a rate
    /// of 0 to 100 and 1 to [`MAX_MONTH_MINUTES`] minutes in a month.
    ///
    /// # Errors
    ///
    /// The first problem found.
    pub fn validate(&self) -> Result<(), String> {
        if !super::currency::is_known(&self.currency) {
            return Err(format!(
                "the stub's currency {} is not an ISO 4217 code with a minor unit",
                self.currency
            ));
        }
        if self.allowance_minor < 0 {
            return Err("the stub's allowance must not be negative".to_string());
        }
        if !(0..=100).contains(&self.rate_percent) {
            return Err("the stub's rate must be 0 to 100 percent".to_string());
        }
        if !(1..=MAX_MONTH_MINUTES).contains(&self.month_minutes) {
            return Err(format!(
                "the minutes in a month must be 1 to {MAX_MONTH_MINUTES}"
            ));
        }
        Ok(())
    }

    /// Whether this stub may tax a payslip in `currency`: only its own.
    ///
    /// # Errors
    ///
    /// A refusal naming both currencies.
    pub fn accepts(&self, currency: &str) -> Result<(), String> {
        if currency == self.currency {
            Ok(())
        } else {
            Err(format!(
                "the payroll stub is written for {}, so a payslip in {currency} is refused",
                self.currency
            ))
        }
    }
}

/// Monthly base pay: `annual × fte% / 100 / 12`, overflow-refused.
///
/// # Errors
///
/// `"overflow"`-flavoured message when the arithmetic overflows, or a
/// refusal for a non-positive salary / out-of-range FTE.
pub fn monthly_base_minor(annual_salary_minor: i64, fte_percent: i32) -> Result<i64, String> {
    if annual_salary_minor < 0 {
        return Err("salary must be non-negative".to_string());
    }
    if !(1_i32..=100_i32).contains(&fte_percent) {
        return Err(format!("fte_percent {fte_percent} out of range 1-100"));
    }
    annual_salary_minor
        .checked_mul(i64::from(fte_percent))
        .and_then(|v| v.checked_div(100))
        .and_then(|v| v.checked_div(12))
        .ok_or_else(|| "salary arithmetic overflows".to_string())
}

/// A full-time month's pay, the figure every hourly rate is taken from (WPM-R320, WPM-D266): `annual / 12`, never scaled by FTE,
/// so an hour of overtime pays the same to a part-time worker as to a full-time one on the same full-time salary.
///
/// # Errors
///
/// As [`monthly_base_minor`].
pub fn full_time_month_minor(annual_salary_minor: i64) -> Result<i64, String> {
    monthly_base_minor(annual_salary_minor, 100)
}

/// Overtime pay for the period: `minutes × hourly`, where hourly
/// derives from a full-time month's pay ([`full_time_month_minor`])
/// over `month_minutes`.
///
/// # Errors
///
/// On arithmetic overflow, or `month_minutes` not positive.
pub fn overtime_pay_minor(
    full_time_month_minor: i64,
    overtime_minutes: i64,
    month_minutes: i64,
) -> Result<i64, String> {
    if overtime_minutes <= 0 {
        return Ok(0);
    }
    if month_minutes <= 0 {
        return Err("the minutes in a month must be positive".to_string());
    }
    full_time_month_minor
        .checked_mul(overtime_minutes)
        .and_then(|v| v.checked_div(month_minutes))
        .ok_or_else(|| "overtime arithmetic overflows".to_string())
}

/// The stub tax line: the stub's rate of gross above its allowance,
/// floor zero.
///
/// # Errors
///
/// On arithmetic overflow.
pub fn stub_tax_minor(stub: &TaxStub, gross_minor: i64) -> Result<i64, String> {
    // The stub taxes only what is above its allowance, floor zero (above). A difference past `i64` below the floor is that floor;
    // one above is a figure that cannot be held, so it is an error and not a smaller tax.
    let taxable = match gross_minor.checked_sub(stub.allowance_minor) {
        Some(above) => above.max(0),
        None if gross_minor < stub.allowance_minor => 0,
        None => return Err("tax arithmetic overflows".to_string()),
    };
    taxable
        .checked_mul(stub.rate_percent)
        .and_then(|v| v.checked_div(100))
        .ok_or_else(|| "tax arithmetic overflows".to_string())
}

/// Compute one payslip from the period inputs: monthly base (salary ×
/// FTE), overtime pay, then deductions (stub tax + the benefit
/// worker-costs). The net is derived, never supplied. This is
/// [`compute_payslip_with_premium`] with no statutory overtime premium.
///
/// # Errors
///
/// A payslip in a currency the stub is not written for; overflow
/// anywhere; a negative benefit cost.
pub fn compute_payslip(
    stub: &TaxStub,
    currency: &str,
    annual_salary_minor: i64,
    fte_percent: i32,
    overtime_minutes: i64,
    benefit_costs: &[(String, i64)],
) -> Result<Payslip, String> {
    compute_payslip_with_premium(
        stub,
        currency,
        annual_salary_minor,
        fte_percent,
        overtime_minutes,
        0,
        benefit_costs,
    )
}

/// Compute one payslip with a **statutory overtime premium** (WPM-D169): the extra over the base rate that a jurisdiction's overtime
/// bands require, already derived from approved time. It is part of gross, so the stub tax sees it, and it is separate from the
/// contractual overtime pay, which pays minutes at the base rate: the two add and never overlap.
///
/// # Errors
///
/// A negative premium, a currency the stub is not written for, overflow anywhere, or a negative benefit cost.
pub fn compute_payslip_with_premium(
    stub: &TaxStub,
    currency: &str,
    annual_salary_minor: i64,
    fte_percent: i32,
    overtime_minutes: i64,
    statutory_premium_minor: i64,
    benefit_costs: &[(String, i64)],
) -> Result<Payslip, String> {
    if statutory_premium_minor < 0 {
        return Err("the statutory overtime premium must not be negative".to_string());
    }
    stub.accepts(currency)?;
    let base = monthly_base_minor(annual_salary_minor, fte_percent)?;
    // The rate comes from the full-time month, whatever the FTE: the month's minutes are a full-time month's (WPM-D266).
    let full_time = full_time_month_minor(annual_salary_minor)?;
    let overtime = overtime_pay_minor(full_time, overtime_minutes, stub.month_minutes)?;
    let gross = base
        .checked_add(overtime)
        .and_then(|v| v.checked_add(statutory_premium_minor))
        .ok_or_else(|| "gross overflows".to_string())?;
    let mut deductions = vec![Deduction {
        label: "tax".to_string(),
        amount_minor: stub_tax_minor(stub, gross)?,
    }];
    for (label, cost) in benefit_costs {
        if *cost < 0 {
            return Err(format!("benefit cost for {label} is negative"));
        }
        deductions.push(Deduction {
            label: label.clone(),
            amount_minor: *cost,
        });
    }
    let total: i64 = deductions
        .iter()
        .try_fold(0_i64, |acc, d| acc.checked_add(d.amount_minor))
        .ok_or_else(|| "deductions overflow".to_string())?;
    // Gross and every deduction are non-negative here, so the difference cannot overflow; `reconcile` still checks it.
    let net = gross
        .checked_sub(total)
        .ok_or_else(|| "net pay overflows".to_string())?;
    let slip = Payslip {
        gross_minor: gross,
        deductions,
        net_minor: net,
    };
    reconcile(&slip)?;
    Ok(slip)
}

/// The persist-gate reconciliation: `net = gross − Σ deductions`
/// (WPM-R13). Called by [`compute_payslip`] and again by the
/// controller before insert, so a hand-constructed slip cannot lie.
///
/// # Errors
///
/// When the invariant does not hold or the sum overflows.
pub fn reconcile(slip: &Payslip) -> Result<(), String> {
    let total: i64 = slip
        .deductions
        .iter()
        .try_fold(0_i64, |acc, d| acc.checked_add(d.amount_minor))
        .ok_or_else(|| "deductions overflow".to_string())?;
    let expected = slip
        .gross_minor
        .checked_sub(total)
        .ok_or_else(|| "net overflows".to_string())?;
    if expected == slip.net_minor {
        Ok(())
    } else {
        Err(format!(
            "payslip does not reconcile: gross {} - deductions {} != net {}",
            slip.gross_minor, total, slip.net_minor
        ))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_contractor_is_not_on_payroll_and_everyone_else_is() {
        use super::on_payroll;
        assert!(!on_payroll("contractor"));
        for kind in crate::tokens::EMPLOYMENT_TYPES {
            assert_eq!(on_payroll(kind), *kind != "contractor", "{kind}");
        }
        // An unknown type is not silently dropped from pay.
        assert!(on_payroll("something_new"));
    }

    use super::*;

    /// Base pay pro-rates by FTE and refuses junk inputs.
    #[test]
    fn monthly_base_pro_rates() {
        assert_eq!(monthly_base_minor(3_600_000, 100).unwrap(), 300_000);
        assert_eq!(monthly_base_minor(3_600_000, 50).unwrap(), 150_000);
        assert!(monthly_base_minor(-1, 100).is_err());
        assert!(monthly_base_minor(100, 0).is_err());
        assert!(monthly_base_minor(100, 101).is_err());
        assert!(
            monthly_base_minor(i64::MAX, 99)
                .unwrap_err()
                .contains("overflow")
        );
    }

    /// A statutory premium is part of gross, so tax sees it, and it never overflows quietly.
    #[test]
    fn a_statutory_premium_is_part_of_gross_and_taxed() {
        let stub = TaxStub::example();
        let plain = compute_payslip(&stub, "GBP", 3_600_000, 100, 0, &[]).unwrap();
        let with =
            compute_payslip_with_premium(&stub, "GBP", 3_600_000, 100, 0, 4_500, &[]).unwrap();
        assert_eq!(with.gross_minor, plain.gross_minor + 4_500);
        assert!(with.deductions[0].amount_minor >= plain.deductions[0].amount_minor);
        assert_eq!(
            with.net_minor,
            with.gross_minor
                - with
                    .deductions
                    .iter()
                    .try_fold(0_i64, |total, d| total.checked_add(d.amount_minor))
                    .unwrap()
        );
        assert!(compute_payslip_with_premium(&stub, "GBP", 3_600_000, 100, 0, -1, &[]).is_err());
        assert!(compute_payslip_with_premium(&stub, "GBP", i64::MAX, 100, 0, 1, &[]).is_err());
    }

    /// An hour of overtime pays the same at every FTE on the same full-time salary (WPM-R320).
    #[test]
    fn overtime_pays_one_rate_at_every_fte() {
        let stub = TaxStub::example();
        let extra = |fte: i32| {
            let gross = |minutes| {
                compute_payslip(&stub, "GBP", 3_600_000, fte, minutes, &[])
                    .unwrap()
                    .gross_minor
            };
            gross(60) - gross(0)
        };
        assert_eq!(extra(100), 1_846);
        assert_eq!(extra(50), 1_846);
        assert_eq!(extra(1), 1_846);
    }

    /// Overtime pay derives from the monthly rate; non-positive
    /// minutes cost nothing.
    #[test]
    fn overtime_pay() {
        // £3,000.00 monthly => hourly-ish rate over 9750 min.
        assert_eq!(
            overtime_pay_minor(300_000, MONTH_MINUTES, MONTH_MINUTES).unwrap(),
            300_000
        );
        assert_eq!(overtime_pay_minor(300_000, 0, MONTH_MINUTES).unwrap(), 0);
        assert_eq!(overtime_pay_minor(300_000, -60, MONTH_MINUTES).unwrap(), 0);
        assert!(overtime_pay_minor(i64::MAX, 2, MONTH_MINUTES).is_err());
        // Another month: 8 hours a day for 20 days is 9,600 minutes.
        assert_eq!(overtime_pay_minor(9_600, 60, 9_600).unwrap(), 60);
        assert!(overtime_pay_minor(9_600, 60, 0).is_err());
    }

    /// The stub tax kicks in only above the allowance.
    #[test]
    fn stub_tax() {
        let stub = TaxStub::example();
        assert_eq!(stub_tax_minor(&stub, 100_000).unwrap(), 0);
        assert_eq!(stub_tax_minor(&stub, TAX_FREE_MINOR).unwrap(), 0);
        assert_eq!(
            stub_tax_minor(&stub, TAX_FREE_MINOR + 100_000).unwrap(),
            20_000
        );
        assert_eq!(stub_tax_minor(&stub, i64::MIN).unwrap(), 0);
        let huge_allowance = TaxStub {
            allowance_minor: i64::MIN,
            ..stub.clone()
        };
        assert_eq!(
            stub_tax_minor(&huge_allowance, i64::MAX),
            Err("tax arithmetic overflows".to_string()),
            "a difference past i64 is no tax"
        );
    }

    /// The example is the GBP one, and checks; a stub in another
    /// currency of another exponent carries its own allowance and rate.
    #[test]
    fn a_stub_is_written_for_one_currency() {
        let example = TaxStub::example();
        assert_eq!(example.currency, "GBP");
        assert_eq!(example.validate(), Ok(()));
        // A yen stub (exponent 0): an allowance of 100,000 yen, 10%.
        let yen = TaxStub {
            currency: "JPY".to_string(),
            allowance_minor: 100_000,
            rate_percent: 10,
            month_minutes: 9_600,
        };
        assert_eq!(yen.validate(), Ok(()));
        assert_eq!(stub_tax_minor(&yen, 300_000).unwrap(), 20_000);
        let slip = compute_payslip(&yen, "JPY", 3_600_000, 100, 0, &[]).unwrap();
        assert_eq!(slip.gross_minor, 300_000);
        assert_eq!(slip.net_minor, 280_000);
        // A payslip in a currency the stub was not written for is refused.
        let refused = compute_payslip(&example, "JPY", 3_600_000, 100, 0, &[]).unwrap_err();
        assert!(
            refused.contains("GBP") && refused.contains("JPY"),
            "{refused}"
        );
        assert!(compute_payslip(&yen, "GBP", 3_600_000, 100, 0, &[]).is_err());
        // Bad stubs.
        for (bad, why) in [
            (
                TaxStub {
                    currency: "XXX".into(),
                    ..TaxStub::example()
                },
                "currency",
            ),
            (
                TaxStub {
                    allowance_minor: -1,
                    ..TaxStub::example()
                },
                "allowance",
            ),
            (
                TaxStub {
                    rate_percent: 101,
                    ..TaxStub::example()
                },
                "rate",
            ),
            (
                TaxStub {
                    rate_percent: -1,
                    ..TaxStub::example()
                },
                "rate",
            ),
            (
                TaxStub {
                    month_minutes: 0,
                    ..TaxStub::example()
                },
                "minutes",
            ),
            (
                TaxStub {
                    month_minutes: MAX_MONTH_MINUTES + 1,
                    ..TaxStub::example()
                },
                "minutes",
            ),
        ] {
            assert!(bad.validate().unwrap_err().contains(why), "{why}");
        }
    }

    /// A full slip reconciles by construction: gross = base + overtime,
    /// net = gross − tax − benefits.
    #[test]
    fn compute_reconciles() {
        let stub = TaxStub::example();
        let slip = compute_payslip(
            &stub,
            "GBP",
            3_600_000, // £36,000.00
            100,
            0,
            &[("pension".to_string(), 15_000)],
        )
        .unwrap();
        assert_eq!(slip.gross_minor, 300_000);
        let tax = stub_tax_minor(&stub, 300_000).unwrap();
        assert_eq!(slip.net_minor, 300_000 - tax - 15_000);
        assert!(reconcile(&slip).is_ok());
    }

    /// Tampering with the net fails the persist gate; a negative
    /// benefit cost is refused outright.
    #[test]
    fn reconcile_gate_catches_lies() {
        let stub = TaxStub::example();
        let mut slip = compute_payslip(&stub, "GBP", 3_600_000, 100, 0, &[]).unwrap();
        slip.net_minor += 1;
        assert!(reconcile(&slip).unwrap_err().contains("reconcile"));
        assert!(
            compute_payslip(&stub, "GBP", 3_600_000, 100, 0, &[("x".to_string(), -1)]).is_err()
        );
    }

    /// Overflow anywhere is an error, never a wrap or a panic.
    #[test]
    fn overflow_is_refused() {
        assert!(compute_payslip(&TaxStub::example(), "GBP", i64::MAX, 100, i64::MAX, &[]).is_err());
        let slip = Payslip {
            gross_minor: 0,
            deductions: vec![
                Deduction {
                    label: "a".into(),
                    amount_minor: i64::MAX,
                },
                Deduction {
                    label: "b".into(),
                    amount_minor: 1,
                },
            ],
            net_minor: 0,
        };
        assert!(reconcile(&slip).unwrap_err().contains("overflow"));
    }

    /// Each overflow names where it happened.
    #[test]
    fn each_overflow_is_named() {
        let stub = TaxStub {
            currency: "GBP".into(),
            allowance_minor: 0,
            rate_percent: 100,
            month_minutes: 9_000,
        };
        assert_eq!(
            stub_tax_minor(&stub, i64::MAX),
            Err("tax arithmetic overflows".to_string())
        );
        let gross = compute_payslip_with_premium(
            &TaxStub::example(),
            "GBP",
            1_200_000,
            100,
            0,
            i64::MAX,
            &[],
        );
        assert_eq!(gross, Err("gross overflows".to_string()));
        let costs = [("plan".to_string(), i64::MAX)];
        let deductions = compute_payslip(&TaxStub::example(), "GBP", 1_200_000_000, 100, 0, &costs);
        assert_eq!(deductions, Err("deductions overflow".to_string()));
        let lie = Payslip {
            gross_minor: i64::MIN,
            deductions: vec![Deduction {
                label: "tax".into(),
                amount_minor: 1,
            }],
            net_minor: 0,
        };
        assert_eq!(reconcile(&lie), Err("net overflows".to_string()));
    }

    #[test]
    fn compliance_counts_hide_small_groups_and_protect_the_total() {
        // Three below the minimum wage among forty: the three are hidden, and so is the next smallest, so 3 cannot be
        // recovered by subtraction from the total.
        let shown = compliance_counts(
            &[("below", 3), ("near", 12), ("ok", 25), ("unknown", 0)],
            10,
        );
        let cell = |name: &str| {
            shown
                .cells
                .iter()
                .find(|(k, _)| *k == name)
                .and_then(|(_, n)| *n)
        };
        assert_eq!(cell("below"), None);
        assert_eq!(cell("unknown"), Some(0), "a zero names nobody");
        assert!(cell("near").is_none() || shown.total.is_none(), "{shown:?}");
        // Every count at or above the floor, and the total, shown as they are.
        let all = compliance_counts(&[("below", 10), ("ok", 30)], 10);
        assert_eq!(all.total, Some(40));
        assert_eq!(all.cells, vec![("below", Some(10)), ("ok", Some(30))]);
        // A run of three people shows no count but zeros.
        let tiny = compliance_counts(&[("below", 1), ("ok", 2)], 10);
        assert!(tiny.cells.iter().all(|(_, n)| n.is_none()));
        assert_eq!(tiny.total, None);
    }

    #[test]
    fn a_withheld_outcome_cannot_be_read_from_the_total_of_its_reasons() {
        // 115 payslips: 3 below, 100 ok, 12 unknown, all for want of hours. `below` and `unknown` are withheld; the reasons'
        // total of 12 would give both back.
        let outcomes = compliance_counts(
            &[
                ("below", 3),
                ("near", 0),
                ("none_by_law", 0),
                ("ok", 100),
                ("unknown", 12),
            ],
            10,
        );
        let reasons = compliance_reasons(&outcomes, &["unknown"], &[("no_hours", 12)], 10);
        assert_eq!(reasons.total, None, "{reasons:?}");
        assert!(
            reasons.cells.iter().all(|(_, n)| n.is_none()),
            "{reasons:?}"
        );
        // Overtime has two outcomes with a reason: either one withheld withholds them all.
        let outcomes =
            compliance_counts(&[("derived", 40), ("not_derived", 3), ("unknown", 30)], 10);
        let reasons = compliance_reasons(
            &outcomes,
            &["unknown", "not_derived"],
            &[("no_position", 30), ("daily_counts_not_stated", 3)],
            10,
        );
        assert_eq!(reasons.total, None, "{reasons:?}");
        assert!(
            reasons.cells.iter().all(|(_, n)| n.is_none()),
            "{reasons:?}"
        );
        // Every outcome with a reason shown: the reasons show under their own floor.
        let outcomes = compliance_counts(&[("ok", 100), ("unknown", 30)], 10);
        let reasons = compliance_reasons(&outcomes, &["unknown"], &[("no_hours", 30)], 10);
        assert_eq!(reasons.total, Some(30));
        assert_eq!(reasons.cells, vec![("no_hours", Some(30))]);
    }

    /// WPM-T670: only the first to the last day of one month is a period the monthly calculation pays correctly.
    #[test]
    fn a_pay_period_is_one_whole_calendar_month() {
        let d = |y, m, day| crate::dates::ymd(y, m, day).expect("a date");
        // Every month of a leap year and of a common year, first day to last.
        for (year, february) in [(2028, 29), (2027, 28)] {
            for (month, last) in [
                (1, 31),
                (2, february),
                (3, 31),
                (4, 30),
                (5, 31),
                (6, 30),
                (7, 31),
                (8, 31),
                (9, 30),
                (10, 31),
                (11, 30),
                (12, 31),
            ] {
                assert!(
                    is_whole_calendar_month(d(year, month, 1), d(year, month, last)),
                    "{year}-{month}"
                );
                // One day short at either end is a partial month.
                assert!(!is_whole_calendar_month(
                    d(year, month, 2),
                    d(year, month, last)
                ));
                assert!(!is_whole_calendar_month(
                    d(year, month, 1),
                    d(year, month, last - 1)
                ));
            }
        }
        // February in a leap year ends on the 29th, not the 28th.
        assert!(!is_whole_calendar_month(d(2028, 2, 1), d(2028, 2, 28)));
        // Seven days, a period over a month end, two whole months, a whole year, one day, and an inverted period.
        assert!(!is_whole_calendar_month(d(2026, 7, 1), d(2026, 7, 7)));
        assert!(!is_whole_calendar_month(d(2026, 7, 15), d(2026, 8, 14)));
        assert!(!is_whole_calendar_month(d(2026, 7, 1), d(2026, 8, 31)));
        assert!(!is_whole_calendar_month(d(2026, 1, 1), d(2026, 12, 31)));
        assert!(!is_whole_calendar_month(d(2026, 7, 1), d(2026, 7, 1)));
        assert!(!is_whole_calendar_month(d(2026, 7, 31), d(2026, 7, 1)));
        // The same day of the month in another year is not the same month.
        assert!(!is_whole_calendar_month(d(2026, 7, 1), d(2027, 7, 31)));
    }

    #[test]
    fn a_run_says_who_it_leaves_off_and_why() {
        let d = |y: i32, m: u32, day: u32| crate::dates::ymd(y, m, day).unwrap();
        let standing =
            |status: &str, kind: &str, salary: bool, hired: Date, ended: Option<Date>| {
                run_standing(
                    status,
                    kind,
                    salary,
                    hired,
                    ended,
                    d(2026, 7, 1),
                    d(2026, 7, 31),
                )
            };
        let hired = d(2026, 1, 5);
        for status in ["active", "on_leave", "offboarding"] {
            assert_eq!(
                standing(status, "permanent", true, hired, None),
                RunStanding::Paid,
                "{status}"
            );
        }
        for (status, kind, salary, why) in [
            ("active", "permanent", false, "no_salary"),
            ("active", "contractor", true, "off_payroll"),
            ("onboarding", "permanent", true, "onboarding"),
            ("terminated", "permanent", true, "no_end_date"),
            ("retired", "permanent", true, "no_end_date"),
            ("something", "permanent", true, "status_unknown"),
        ] {
            assert_eq!(
                standing(status, kind, salary, hired, None),
                RunStanding::LeftOff(why),
                "{status} {kind}"
            );
        }
        // Left before the period, or joins after it: no one expects a payslip, so no one is reported.
        assert_eq!(
            standing("terminated", "permanent", true, hired, Some(d(2026, 6, 30))),
            RunStanding::Outside
        );
        assert_eq!(
            standing("onboarding", "permanent", true, d(2026, 8, 1), None),
            RunStanding::Outside
        );
    }

    #[test]
    fn payroll_roster_follows_employment_in_the_period_not_today() {
        let d = |y: i32, m: u32, day: u32| crate::dates::ymd(y, m, day).unwrap();
        let (start, end) = (d(2026, 7, 1), d(2026, 7, 31));
        // The audit's case: hired in August, active today -> not on July's run.
        assert!(!on_payroll_roster(
            "active",
            d(2026, 8, 1),
            None,
            start,
            end
        ));
        // Worked all July, left on 1 August (first day not employed) -> on July's run, whatever the status today.
        for status in ["terminated", "retired", "offboarding", "active", "on_leave"] {
            assert!(
                on_payroll_roster(status, d(2026, 1, 5), Some(d(2026, 8, 1)), start, end),
                "{status}"
            );
        }
        // Working their notice, with no termination date yet -> employed (WPM-R321).
        assert!(on_payroll_roster(
            "offboarding",
            d(2026, 1, 5),
            None,
            start,
            end
        ));
        // An ended status with no date cannot be judged -> not included.
        assert!(!on_payroll_roster(
            "terminated",
            d(2026, 1, 5),
            None,
            start,
            end
        ));
        assert!(!on_payroll_roster(
            "onboarding",
            d(2026, 1, 5),
            None,
            start,
            end
        ));
        assert!(!on_payroll_roster(
            "unknown",
            d(2026, 1, 5),
            None,
            start,
            end
        ));
        // Boundaries: hired on the last day, terminated on the day after the first.
        assert!(on_payroll_roster("active", end, None, start, end));
        assert!(!on_payroll_roster(
            "active",
            d(2026, 8, 1),
            None,
            start,
            end
        ));
        assert!(on_payroll_roster(
            "terminated",
            d(2026, 1, 5),
            Some(d(2026, 7, 2)),
            start,
            end
        ));
        // Terminated on the first day of the period: employed on no day of it.
        assert!(!on_payroll_roster(
            "terminated",
            d(2026, 1, 5),
            Some(start),
            start,
            end
        ));
        assert!(!on_payroll_roster(
            "terminated",
            d(2026, 1, 5),
            Some(d(2026, 6, 30)),
            start,
            end
        ));
        // Hired mid-period and terminated before that start (bad data) -> no employed day.
        assert!(!on_payroll_roster(
            "terminated",
            d(2026, 7, 10),
            Some(d(2026, 7, 10)),
            start,
            end
        ));
        assert!(on_payroll_roster(
            "terminated",
            d(2026, 7, 10),
            Some(d(2026, 7, 11)),
            start,
            end
        ));
        // Inverted period.
        assert!(!on_payroll_roster(
            "active",
            d(2026, 1, 5),
            None,
            end,
            start
        ));
    }

    #[test]
    fn enrollment_covers_overlapping_payroll_periods_only() {
        let d = |y: i32, m: u32, day: u32| crate::dates::ymd(y, m, day).unwrap();
        let july_start = d(2026, 7, 1);
        let july_end = d(2026, 7, 31);

        // Ended before period -> excluded.
        assert!(!enrollment_covers_period(
            d(2026, 1, 1),
            Some(d(2026, 6, 30)),
            july_start,
            july_end
        ));
        // Future start after period -> excluded.
        assert!(!enrollment_covers_period(
            d(2026, 8, 1),
            None,
            july_start,
            july_end
        ));
        assert!(!enrollment_covers_period(
            d(2027, 1, 1),
            Some(d(2027, 12, 31)),
            july_start,
            july_end
        ));
        // Boundary overlaps (single day at either end) -> included.
        assert!(enrollment_covers_period(
            d(2026, 1, 1),
            Some(d(2026, 7, 1)),
            july_start,
            july_end
        ));
        assert!(enrollment_covers_period(
            d(2026, 7, 31),
            None,
            july_start,
            july_end
        ));
        // Open-ended and contained mid-period ranges -> included.
        assert!(enrollment_covers_period(
            d(2026, 7, 10),
            Some(d(2026, 7, 20)),
            july_start,
            july_end
        ));
        assert!(enrollment_covers_period(
            d(2026, 1, 1),
            None,
            july_start,
            july_end
        ));
        // Inverted dates -> never match.
        assert!(!enrollment_covers_period(
            d(2026, 7, 15),
            Some(d(2026, 7, 10)),
            july_start,
            july_end
        ));
        assert!(!enrollment_covers_period(
            d(2026, 1, 1),
            None,
            july_end,
            july_start
        ));
    }
}
