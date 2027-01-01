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
    /// Staff group of the assignment, if one is recorded.
    pub staff_group: Option<String>,
    /// Assembled financial code (`WPM-R164`), or `None` where there is no coding structure.
    pub financial_code: Option<String>,
    /// Calendar month (first day of month).
    pub month: Date,
    /// Three-letter ISO-4217 currency code.
    pub currency: String,
    /// Employed people whose cost is in this cell.
    pub headcount: usize,
    /// Employed people of the cell whose cost is not: no salary recorded, or another currency.
    pub excluded: usize,
    /// Total annual cost in minor units (salary, and employer on-cost where stated).
    pub annual_cost_minor: i64,
}

/// One masked row of the financial-planning workforce cost export (`WPM-R264`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostExportRow {
    /// Cost centre code (`"uncoded"` when assignment has no cost centre).
    pub cost_centre: String,
    /// Staff group, or `None` when none is recorded.
    pub staff_group: Option<String>,
    /// Assembled financial code (`WPM-R164`), or `None` where there is no coding structure.
    pub financial_code: Option<String>,
    /// Calendar month (first day of month).
    pub month: Date,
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
}

/// One imported budget figure for a cost centre and month.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetFigure {
    /// Cost centre code.
    pub cost_centre: String,
    /// Calendar month (first day of month).
    pub month: Date,
    /// Three-letter ISO-4217 currency code.
    pub currency: String,
    /// Monthly budget in minor units.
    pub amount_minor: i64,
}

/// A cost centre's budget for one month against its whole cost: once, however many staff groups.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostExportBudget {
    /// Cost centre code.
    pub cost_centre: String,
    /// Calendar month (first day of month).
    pub month: Date,
    /// ISO-4217 currency code.
    pub currency: String,
    /// Imported monthly budget envelope (non-personal).
    pub budget_envelope_minor: i64,
    /// The cost centre's monthly run-rate, or `None` when a group in it is withheld or anyone in it
    /// is left out: never a part of the cost presented as the whole.
    pub monthly_cost_minor: Option<i64>,
    /// `budget - cost`, or `None` when the cost is unknown or its on-cost was not stated.
    pub variance_minor: Option<i64>,
}

/// Employed people left out of the cost, over the whole export.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CostExclusions {
    /// No salary recorded.
    pub no_salary: usize,
    /// A salary in a currency other than the one exported.
    pub other_currency: usize,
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
/// Cells below `floor` have `withheld: true` and `None` for `headcount`, `monthly_cost_minor` and
/// `annual_cost_minor` (never `0`). A cell with nobody costed has no row. Returns `None` only on
/// overflow.
#[must_use]
pub fn build_cost_export_rows(
    cells: &[CostExportCellInput],
    floor: usize,
) -> Option<Vec<CostExportRow>> {
    let mut rows = Vec::with_capacity(cells.len());
    for cell in cells.iter().filter(|c| c.headcount > 0_usize) {
        let shown = visible(cell.headcount, floor);
        let monthly = if shown {
            Some(annual_to_monthly(cell.annual_cost_minor)?)
        } else {
            None
        };
        rows.push(CostExportRow {
            cost_centre: cell.cost_centre.clone(),
            staff_group: cell.staff_group.clone(),
            financial_code: cell.financial_code.clone(),
            month: cell.month,
            currency: cell.currency.clone(),
            withheld: !shown,
            headcount: shown.then_some(cell.headcount),
            monthly_cost_minor: monthly,
            annual_cost_minor: shown.then_some(cell.annual_cost_minor),
        });
    }
    Some(rows)
}

/// Set each budget figure against its cost centre's whole cost that month, including a budget with
/// nobody against it. `on_cost_stated` is false where the costs are salary alone. Returns `None`
/// only on overflow.
#[must_use]
pub fn build_cost_export_budgets(
    figures: &[BudgetFigure],
    cells: &[CostExportCellInput],
    floor: usize,
    on_cost_stated: bool,
) -> Option<Vec<CostExportBudget>> {
    let mut out = Vec::with_capacity(figures.len());
    for figure in figures {
        let mut known = true;
        let mut costed = false;
        let mut total = 0_i64;
        for cell in cells.iter().filter(|c| {
            c.cost_centre == figure.cost_centre
                && c.month == figure.month
                && c.currency == figure.currency
        }) {
            known &= cell.excluded == 0_usize;
            if cell.headcount > 0_usize {
                costed = true;
                known &= visible(cell.headcount, floor);
                total = total.checked_add(annual_to_monthly(cell.annual_cost_minor)?)?;
            }
        }
        let monthly = known.then_some(total);
        let variance = match monthly {
            Some(cost) if on_cost_stated || !costed => Some(figure.amount_minor.checked_sub(cost)?),
            _ => None,
        };
        out.push(CostExportBudget {
            cost_centre: figure.cost_centre.clone(),
            month: figure.month,
            currency: figure.currency.clone(),
            budget_envelope_minor: figure.amount_minor,
            monthly_cost_minor: monthly,
            variance_minor: variance,
        });
    }
    Some(out)
}

/// Render the export as RFC 4180 CSV with spreadsheet formula neutralization. `row_type` says what
/// each line is: `cost` (a cost centre and staff group), `budget` (a cost centre against its
/// envelope), or `excluded_no_salary` and `excluded_other_currency` (a count of people left out).
/// Each money column therefore sums without counting anything twice.
///
/// Withheld or absent numeric values are rendered as empty cells, never `0`.
#[must_use]
pub fn render_cost_export_csv(
    rows: &[CostExportRow],
    budgets: &[CostExportBudget],
    exclusions: CostExclusions,
    on_cost_bp: Option<i32>,
) -> String {
    fn number<T: ToString>(value: Option<T>) -> String {
        value.map_or_else(String::new, |v| v.to_string())
    }
    let header = [
        "row_type",
        "cost_centre",
        "staff_group",
        "financial_code",
        "month",
        "currency",
        "withheld",
        "headcount",
        "monthly_cost_minor",
        "annual_cost_minor",
        "budget_envelope_minor",
        "variance_minor",
        "on_cost_bp",
    ]
    .map(ToString::to_string);

    let mut out = csv::row(&header);
    for r in rows {
        out.push_str(&csv::row(&[
            "cost".to_string(),
            csv::field(&r.cost_centre),
            r.staff_group
                .as_deref()
                .map_or_else(String::new, csv::field),
            r.financial_code
                .as_deref()
                .map_or_else(String::new, csv::field),
            r.month.to_string(),
            csv::field(&r.currency),
            r.withheld.to_string(),
            number(r.headcount),
            number(r.monthly_cost_minor),
            number(r.annual_cost_minor),
            String::new(),
            String::new(),
            number(on_cost_bp),
        ]));
    }
    for b in budgets {
        out.push_str(&csv::row(&[
            "budget".to_string(),
            csv::field(&b.cost_centre),
            String::new(),
            String::new(),
            b.month.to_string(),
            csv::field(&b.currency),
            b.monthly_cost_minor.is_none().to_string(),
            String::new(),
            number(b.monthly_cost_minor),
            String::new(),
            b.budget_envelope_minor.to_string(),
            number(b.variance_minor),
            number(on_cost_bp),
        ]));
    }
    for (kind, count) in [
        ("excluded_no_salary", exclusions.no_salary),
        ("excluded_other_currency", exclusions.other_currency),
    ] {
        if count > 0_usize {
            let mut fields = vec![String::new(); header.len()];
            if let Some(first) = fields.first_mut() {
                *first = kind.to_string();
            }
            if let Some(headcount) = fields.get_mut(7_usize) {
                *headcount = count.to_string();
            }
            out.push_str(&csv::row(&fields));
        }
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

    fn cell(
        cost_centre: &str,
        group: Option<&str>,
        headcount: usize,
        annual: i64,
    ) -> CostExportCellInput {
        CostExportCellInput {
            cost_centre: cost_centre.into(),
            staff_group: group.map(str::to_string),
            financial_code: None,
            month: d(2027, 1, 1),
            currency: "GBP".into(),
            headcount,
            excluded: 0,
            annual_cost_minor: annual,
        }
    }

    fn figure(cost_centre: &str, amount_minor: i64) -> BudgetFigure {
        BudgetFigure {
            cost_centre: cost_centre.into(),
            month: d(2027, 1, 1),
            currency: "GBP".into(),
            amount_minor,
        }
    }

    #[test]
    fn export_masks_below_floor_and_renders_formula_safe_csv() {
        let cells = [
            cell("CC100", None, 10, 12_000_000),
            cell("=CC_SMALL", None, 3, 3_600_000),
        ];
        let rows = build_cost_export_rows(&cells, MIN_EXPORT_GROUP).unwrap();
        assert!(!rows[0].withheld);
        assert_eq!(rows[0].monthly_cost_minor, Some(1_000_000));
        assert!(rows[1].withheld);
        assert_eq!(rows[1].headcount, None);
        assert_eq!(rows[1].monthly_cost_minor, None);
        assert_eq!(rows[1].annual_cost_minor, None);

        let budgets = build_cost_export_budgets(
            &[figure("=CC_SMALL", 400_000)],
            &cells,
            MIN_EXPORT_GROUP,
            true,
        )
        .unwrap();
        assert_eq!(budgets[0].monthly_cost_minor, None);
        assert_eq!(budgets[0].variance_minor, None);

        let left_out = CostExclusions {
            no_salary: 2,
            other_currency: 0,
        };
        let csv_text = render_cost_export_csv(&rows, &budgets, left_out, Some(1000));
        let lines: Vec<&str> = csv_text.lines().collect();
        assert_eq!(lines.len(), 5);
        assert_eq!(
            lines[1],
            "cost,CC100,,,2027-01-01,GBP,false,10,1000000,12000000,,,1000"
        );
        // Formula neutralized with leading apostrophe, withheld numbers blank (never 0).
        assert_eq!(lines[2], "cost,'=CC_SMALL,,,2027-01-01,GBP,true,,,,,,1000");
        assert_eq!(
            lines[3],
            "budget,'=CC_SMALL,,,2027-01-01,GBP,true,,,,400000,,1000"
        );
        assert_eq!(lines[4], "excluded_no_salary,,,,,,,2,,,,,");
    }

    #[test]
    fn a_cost_centre_has_one_variance_and_only_from_a_whole_cost() {
        let mut cells = vec![
            cell("CC1", Some("admin"), 10, 6_000_000),
            cell("CC1", Some("nursing"), 10, 8_400_000),
        ];
        let figures = [figure("CC1", 1_000_000), figure("CC2", 500_000)];
        let budgets = |cells: &[CostExportCellInput], stated| {
            build_cost_export_budgets(&figures, cells, MIN_EXPORT_GROUP, stated).unwrap()
        };
        let whole = budgets(&cells, true);
        assert_eq!(whole[0].variance_minor, Some(-200_000));
        assert_eq!(whole[1].monthly_cost_minor, Some(0));
        assert_eq!(whole[1].variance_minor, Some(500_000));
        // Salary alone is not the whole cost.
        assert_eq!(budgets(&cells, false)[0].variance_minor, None);
        // Nor is a cost that leaves someone out.
        cells[0].excluded = 1;
        assert_eq!(budgets(&cells, true)[0].monthly_cost_minor, None);
    }

    #[test]
    fn every_kind_of_bad_budget_line_is_refused_with_its_line_and_reason() {
        let good = BudgetEnvelopeLine {
            cost_centre: "CC100".into(),
            month: d(2027, 1, 1),
            amount_minor: 1,
            currency: "GBP".into(),
            source: "Finance".into(),
            effective_on: d(2027, 1, 1),
        };
        let lines = vec![
            BudgetEnvelopeLine {
                month: d(2027, 1, 2),
                ..good.clone()
            },
            BudgetEnvelopeLine {
                amount_minor: -1,
                ..good.clone()
            },
            BudgetEnvelopeLine {
                currency: "POUNDS".into(),
                ..good.clone()
            },
            BudgetEnvelopeLine {
                source: "  ".into(),
                ..good.clone()
            },
            BudgetEnvelopeLine {
                source: "x".repeat(MAX_SOURCE_LEN + 1),
                ..good.clone()
            },
            good.clone(),
            good,
        ];
        let errors = validate_budget_import(&lines, &sample_register()).unwrap_err();
        let found: Vec<(usize, &str)> = errors
            .iter()
            .map(|e| {
                (
                    e.line,
                    e.reason.split(' ').next().unwrap_or(e.reason.as_str()),
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                (1, "month"),
                (2, "amount_minor"),
                (3, "currency"),
                (4, "source"),
                (5, "source"),
                (7, "duplicate"),
            ]
        );
        let empty = validate_budget_import(&[], &sample_register()).unwrap_err();
        assert!(empty[0].reason.contains("at least one"));
    }

    #[test]
    fn a_negative_cost_rounds_away_from_zero_and_other_currency_people_are_counted() {
        let rows = build_cost_export_rows(&[cell("CC1", None, 10, -18)], MIN_EXPORT_GROUP).unwrap();
        assert_eq!(rows[0].monthly_cost_minor, Some(-2));
        let csv_text = render_cost_export_csv(
            &[],
            &[],
            CostExclusions {
                no_salary: 0,
                other_currency: 4,
            },
            None,
        );
        assert_eq!(
            csv_text.lines().nth(1),
            Some("excluded_other_currency,,,,,,,4,,,,,")
        );
    }

    #[test]
    fn a_budget_of_nothing_with_the_longest_source_is_accepted() {
        let lines = [BudgetEnvelopeLine {
            cost_centre: "CC100".into(),
            month: d(2027, 1, 1),
            amount_minor: 0,
            currency: "GBP".into(),
            source: "x".repeat(MAX_SOURCE_LEN),
            effective_on: d(2027, 1, 1),
        }];
        assert_eq!(
            validate_budget_import(&lines, &sample_register()).map(|v| v.len()),
            Ok(1)
        );
    }

    #[test]
    fn a_cell_with_nobody_costed_has_no_row_and_withholds_no_budget() {
        let cells = [CostExportCellInput {
            cost_centre: "CC100".into(),
            staff_group: Some("nursing".into()),
            financial_code: None,
            month: d(2027, 1, 1),
            currency: "GBP".into(),
            headcount: 0,
            annual_cost_minor: 0,
            excluded: 0,
        }];
        assert_eq!(build_cost_export_rows(&cells, 10).map(|r| r.len()), Some(0));
        let figures = [BudgetFigure {
            cost_centre: "CC100".into(),
            month: d(2027, 1, 1),
            currency: "GBP".into(),
            amount_minor: 500,
        }];
        let budgets = build_cost_export_budgets(&figures, &cells, 10, false).expect("budgets");
        assert_eq!(budgets[0].monthly_cost_minor, Some(0));
        assert_eq!(budgets[0].variance_minor, Some(500));
    }
}
