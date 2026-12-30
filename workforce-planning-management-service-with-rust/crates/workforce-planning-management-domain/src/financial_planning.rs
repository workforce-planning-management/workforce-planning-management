//! **Workforce cost to and from financial planning** (`WPM-R264`, `WPM-T571`), DB-free and clock-free.
//!
//! - **Budget envelope import**: validates every line against the organization's
//!   `cost_centres` register (`WPM-R163`) and refuses unknown or closed cost centres
//!   line by line, never guessing or partially importing.
//! - **Workforce cost export**: groups monthly/annual salary-plus-on-cost projections
//!   by `(cost_centre, financial_code, month, scenario_version, currency)`, applies the
//!   small-group suppression floor ([`MIN_EXPORT_GROUP`]) so groups below the floor are
//!   withheld (`None`, never `0`), computes variance against any matching budget envelope,
//!   and serializes RFC 4180 CSV with spreadsheet formula neutralization.
//! - No ledger posting: WPM states figures and a finance system owns the books (`WPM-R164`).

use std::collections::BTreeSet;

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::coding::{CostCentre, check_open};
use crate::cost::valid_currency;
use crate::csv;
use crate::suppression::visible;

/// Small-group floor for financial cost exports (`WPM-R264`, consistent with cost cohorts).
pub const MIN_EXPORT_GROUP: usize = 10_usize;

/// Maximum months in a single cost export window.
pub const MAX_EXPORT_MONTHS: u32 = 24_u32;

/// Maximum characters allowed for a budget envelope source label.
pub const MAX_SOURCE_LEN: usize = 120_usize;

/// One budget envelope line submitted for import (`WPM-R264`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetEnvelopeLine {
    /// Cost centre code (must exist in the organization's register and be open on `month`).
    pub cost_centre: String,
    /// Calendar month (must be the first day of the month, e.g. `2027-01-01`).
    pub month: Date,
    /// Monthly budget amount in minor currency units (`>= 0`).
    pub amount_minor: i64,
    /// Three-letter uppercase ISO-4217 currency code (e.g. `GBP`).
    pub currency: String,
    /// Named source of the budget figure (1..=120 chars).
    pub source: String,
    /// Date this budget figure took effect.
    pub effective_on: Date,
}

/// One line-level rejection from [`validate_budget_import`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetLineError {
    /// 1-based line index in the import payload.
    pub line: usize,
    /// Cost centre code named on that line.
    pub cost_centre: String,
    /// Human-readable reason the line was refused.
    pub reason: String,
}

/// Validate every line in a budget-envelope import batch against `register` (`WPM-R264`).
///
/// Inspects every line and collects every error (never stopping at the first failure and
/// never guessing an unknown or closed cost centre). Returns normalized lines on success.
///
/// # Errors
/// Returns every failing line with its 1-based line number and reason.
pub fn validate_budget_import(
    lines: &[BudgetEnvelopeLine],
    register: &[CostCentre],
) -> Result<Vec<BudgetEnvelopeLine>, Vec<BudgetLineError>> {
    if lines.is_empty() {
        return Err(vec![BudgetLineError {
            line: 1_usize,
            cost_centre: String::new(),
            reason: "at least one budget envelope line is required".to_string(),
        }]);
    }

    let mut errors = Vec::new();
    let mut normalized = Vec::with_capacity(lines.len());
    let mut seen: BTreeSet<(String, Date, String)> = BTreeSet::new();

    for (line_no, item) in (1_usize..).zip(lines.iter()) {
        let code = item.cost_centre.trim().to_string();
        let currency = item.currency.trim().to_uppercase();
        let source = item.source.trim().to_string();

        if let Err(msg) = check_open(register, &code, item.month) {
            errors.push(BudgetLineError {
                line: line_no,
                cost_centre: code.clone(),
                reason: msg,
            });
            continue;
        }
        if item.month.day() != 1_i8 {
            errors.push(BudgetLineError {
                line: line_no,
                cost_centre: code,
                reason: "month must be the first day of a calendar month".to_string(),
            });
            continue;
        }
        if item.amount_minor < 0_i64 {
            errors.push(BudgetLineError {
                line: line_no,
                cost_centre: code,
                reason: "amount_minor must be zero or positive".to_string(),
            });
            continue;
        }
        if !valid_currency(&currency) {
            errors.push(BudgetLineError {
                line: line_no,
                cost_centre: code,
                reason: "currency must be a 3-letter uppercase ISO-4217 code".to_string(),
            });
            continue;
        }
        let source_len = source.chars().count();
        if source_len == 0_usize || source_len > MAX_SOURCE_LEN {
            errors.push(BudgetLineError {
                line: line_no,
                cost_centre: code,
                reason: format!("source must be 1 to {MAX_SOURCE_LEN} characters"),
            });
            continue;
        }
        if !seen.insert((code.clone(), item.month, currency.clone())) {
            errors.push(BudgetLineError {
                line: line_no,
                cost_centre: code,
                reason: "duplicate (cost_centre, month, currency) in import batch".to_string(),
            });
            continue;
        }

        normalized.push(BudgetEnvelopeLine {
            cost_centre: code,
            month: item.month,
            amount_minor: item.amount_minor,
            currency,
            source,
            effective_on: item.effective_on,
        });
    }

    if errors.is_empty() {
        Ok(normalized)
    } else {
        Err(errors)
    }
}

/// Unmasked aggregate input for one cost export cell before applying the privacy floor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CostExportCellInput {
    /// Cost centre code (`"uncoded"` if not recorded on the assignment).
    pub cost_centre: String,
    /// Assembled financial code (`WPM-R164`), or `None` when incomplete/uncoded.
    pub financial_code: Option<String>,
    /// Calendar month (first day of month).
    pub month: Date,
    /// Published scenario version number, or `None` for live workforce baseline.
    pub scenario_version: Option<u32>,
    /// Three-letter ISO-4217 currency code.
    pub currency: String,
    /// Employed headcount contributing to this cell.
    pub headcount: usize,
    /// Total annual cost in minor units (salary + employer on-cost).
    pub annual_cost_minor: i64,
    /// Matching monthly budget envelope in minor units, if one was imported.
    pub budget_envelope_minor: Option<i64>,
}

/// One masked row of the financial-planning workforce cost export (`WPM-R264`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostExportRow {
    /// Cost centre code (`"uncoded"` when assignment has no cost centre).
    pub cost_centre: String,
    /// Assembled financial code (`WPM-R164`), or `None` when uncoded/incomplete.
    pub financial_code: Option<String>,
    /// Calendar month (first day of month).
    pub month: Date,
    /// Published scenario version number, or `None` for current workforce baseline.
    pub scenario_version: Option<u32>,
    /// ISO-4217 currency code.
    pub currency: String,
    /// `true` when `headcount` is below the small-group suppression floor.
    pub withheld: bool,
    /// Headcount, or `None` when withheld.
    pub headcount: Option<usize>,
    /// Monthly workforce cost run-rate (`annual / 12` rounded), or `None` when withheld.
    pub monthly_cost_minor: Option<i64>,
    /// Annual workforce cost run-rate, or `None` when withheld.
    pub annual_cost_minor: Option<i64>,
    /// Imported monthly budget envelope (non-personal), if present.
    pub budget_envelope_minor: Option<i64>,
    /// Budget variance (`budget_envelope_minor - monthly_cost_minor`), or `None` when withheld
    /// or no budget envelope was imported.
    pub variance_minor: Option<i64>,
}

/// Divide annual minor units by 12 with half-up rounding using checked arithmetic.
fn annual_to_monthly(annual_minor: i64) -> Option<i64> {
    if annual_minor >= 0_i64 {
        annual_minor.checked_add(6_i64)?.checked_div(12_i64)
    } else {
        annual_minor.checked_sub(6_i64)?.checked_div(12_i64)
    }
}

/// Apply the small-group floor (`floor`) to raw export cells (`WPM-R264`).
///
/// Cells below `floor` have `withheld: true` and `None` for `headcount`, `monthly_cost_minor`,
/// `annual_cost_minor`, and `variance_minor` (never `0`). Returns `None` only on overflow.
#[must_use]
pub fn build_cost_export_rows(
    cells: &[CostExportCellInput],
    floor: usize,
) -> Option<Vec<CostExportRow>> {
    let mut rows = Vec::with_capacity(cells.len());
    for cell in cells {
        let shown = visible(cell.headcount, floor);
        if shown {
            let monthly = annual_to_monthly(cell.annual_cost_minor)?;
            let variance = match cell.budget_envelope_minor {
                Some(budget) => Some(budget.checked_sub(monthly)?),
                None => None,
            };
            rows.push(CostExportRow {
                cost_centre: cell.cost_centre.clone(),
                financial_code: cell.financial_code.clone(),
                month: cell.month,
                scenario_version: cell.scenario_version,
                currency: cell.currency.clone(),
                withheld: false,
                headcount: Some(cell.headcount),
                monthly_cost_minor: Some(monthly),
                annual_cost_minor: Some(cell.annual_cost_minor),
                budget_envelope_minor: cell.budget_envelope_minor,
                variance_minor: variance,
            });
        } else {
            rows.push(CostExportRow {
                cost_centre: cell.cost_centre.clone(),
                financial_code: cell.financial_code.clone(),
                month: cell.month,
                scenario_version: cell.scenario_version,
                currency: cell.currency.clone(),
                withheld: true,
                headcount: None,
                monthly_cost_minor: None,
                annual_cost_minor: None,
                budget_envelope_minor: cell.budget_envelope_minor,
                variance_minor: None,
            });
        }
    }
    Some(rows)
}

/// Render [`CostExportRow`]s as RFC 4180 CSV with spreadsheet formula neutralization.
///
/// Withheld or absent numeric values are rendered as empty cells, never `0`.
#[must_use]
pub fn render_cost_export_csv(rows: &[CostExportRow]) -> String {
    let header = [
        "cost_centre",
        "financial_code",
        "month",
        "scenario_version",
        "currency",
        "withheld",
        "headcount",
        "monthly_cost_minor",
        "annual_cost_minor",
        "budget_envelope_minor",
        "variance_minor",
    ]
    .map(ToString::to_string);

    let mut out = csv::row(&header);
    for r in rows {
        let fields = vec![
            csv::field(&r.cost_centre),
            r.financial_code.as_deref().map_or_else(String::new, csv::field),
            r.month.to_string(),
            r.scenario_version
                .map_or_else(String::new, |v| v.to_string()),
            csv::field(&r.currency),
            if r.withheld {
                "true".to_string()
            } else {
                "false".to_string()
            },
            r.headcount.map_or_else(String::new, |n| n.to_string()),
            r.monthly_cost_minor
                .map_or_else(String::new, |n| n.to_string()),
            r.annual_cost_minor
                .map_or_else(String::new, |n| n.to_string()),
            r.budget_envelope_minor
                .map_or_else(String::new, |n| n.to_string()),
            r.variance_minor
                .map_or_else(String::new, |n| n.to_string()),
        ];
        out.push_str(&csv::row(&fields));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i16, m: i8, day: i8) -> Date {
        Date::constant(y, m, day)
    }

    fn sample_register() -> Vec<CostCentre> {
        vec![
            CostCentre {
                code: "CC100".into(),
                parent: None,
                valid_from: d(2025, 1, 1),
                valid_to: None,
            },
            CostCentre {
                code: "CC_CLOSED".into(),
                parent: None,
                valid_from: d(2025, 1, 1),
                valid_to: Some(d(2026, 12, 31)),
            },
        ]
    }

    #[test]
    fn valid_budget_import_normalizes_codes_and_currencies() {
        let lines = vec![BudgetEnvelopeLine {
            cost_centre: " CC100 ".into(),
            month: d(2027, 1, 1),
            amount_minor: 5_000_000,
            currency: "gbp".into(),
            source: "FY27 Finance Envelope v1".into(),
            effective_on: d(2027, 1, 1),
        }];
        let valid = validate_budget_import(&lines, &sample_register()).unwrap();
        assert_eq!(valid.len(), 1);
        assert_eq!(valid[0].cost_centre, "CC100");
        assert_eq!(valid[0].currency, "GBP");
    }

    #[test]
    fn unknown_and_closed_cost_centres_are_refused_line_by_line() {
        let lines = vec![
            BudgetEnvelopeLine {
                cost_centre: "CC100".into(),
                month: d(2027, 1, 1),
                amount_minor: 5_000_000,
                currency: "GBP".into(),
                source: "Finance".into(),
                effective_on: d(2027, 1, 1),
            },
            BudgetEnvelopeLine {
                cost_centre: "CC_UNKNOWN".into(),
                month: d(2027, 1, 1),
                amount_minor: 1_000_000,
                currency: "GBP".into(),
                source: "Finance".into(),
                effective_on: d(2027, 1, 1),
            },
            BudgetEnvelopeLine {
                cost_centre: "CC_CLOSED".into(),
                month: d(2027, 1, 1),
                amount_minor: 2_000_000,
                currency: "GBP".into(),
                source: "Finance".into(),
                effective_on: d(2027, 1, 1),
            },
        ];
        let errs = validate_budget_import(&lines, &sample_register()).unwrap_err();
        assert_eq!(errs.len(), 2);
        assert_eq!(errs[0].line, 2);
        assert_eq!(errs[0].cost_centre, "CC_UNKNOWN");
        assert_eq!(errs[1].line, 3);
        assert_eq!(errs[1].cost_centre, "CC_CLOSED");
    }

    #[test]
    fn export_masks_below_floor_and_renders_formula_safe_csv() {
        let cells = vec![
            CostExportCellInput {
                cost_centre: "CC100".into(),
                financial_code: Some("CC100".into()),
                month: d(2027, 1, 1),
                scenario_version: Some(2),
                currency: "GBP".into(),
                headcount: 10,
                annual_cost_minor: 12_000_000,
                budget_envelope_minor: Some(1_250_000),
            },
            CostExportCellInput {
                cost_centre: "=CC_SMALL".into(),
                financial_code: None,
                month: d(2027, 1, 1),
                scenario_version: Some(2),
                currency: "GBP".into(),
                headcount: 3,
                annual_cost_minor: 3_600_000,
                budget_envelope_minor: Some(400_000),
            },
        ];
        let rows = build_cost_export_rows(&cells, MIN_EXPORT_GROUP).unwrap();
        assert!(!rows[0].withheld);
        assert_eq!(rows[0].monthly_cost_minor, Some(1_000_000));
        assert_eq!(rows[0].variance_minor, Some(250_000));

        assert!(rows[1].withheld);
        assert_eq!(rows[1].headcount, None);
        assert_eq!(rows[1].monthly_cost_minor, None);
        assert_eq!(rows[1].annual_cost_minor, None);
        assert_eq!(rows[1].variance_minor, None);
        assert_eq!(rows[1].budget_envelope_minor, Some(400_000));

        let csv_text = render_cost_export_csv(&rows);
        let lines: Vec<&str> = csv_text.lines().collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(
            lines[1],
            "CC100,CC100,2027-01-01,2,GBP,false,10,1000000,12000000,1250000,250000"
        );
        // Formula neutralized with leading apostrophe, withheld numbers blank (never 0).
        assert_eq!(
            lines[2],
            "'=CC_SMALL,,2027-01-01,2,GBP,true,,,,400000,"
        );
    }
}
