//! **Forecast accuracy** (`WPM-R265`, `WPM-D27`), DB-free and clock-free.
//!
//! Compares a published scenario version's preserved forecast against later
//! `headcount_snapshots` (`WPM-R35`) per unit and calendar month, reporting:
//! - Forecast versus actual headcount and FTE per matched month.
//! - Mean absolute error (MAE) in exact hundredths when at least
//!   `min_months` (default [`DEFAULT_MIN_MONTHS`] = 3) calendar months have
//!   been compared.
//! - [`AccuracyStatus::InsufficientHistory`] with `None` MAE when fewer than
//!   `min_months` months have snapshots (`WPM-D27` — never a misleading
//!   accuracy figure from too few observations, and an unknown FTE forecast
//!   is never treated as zero).

use std::collections::BTreeMap;

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

/// Default minimum number of distinct calendar months required before reporting
/// a mean absolute error (`WPM-D27`).
pub const DEFAULT_MIN_MONTHS: usize = 3_usize;

/// One preserved forecast point for a unit at a target date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForecastPoint {
    /// Unit or department name.
    pub unit: String,
    /// Forecast target date (matched to actuals by calendar `(year, month)`).
    pub target_on: Date,
    /// Forecast headcount.
    pub forecast_headcount: i64,
    /// Forecast FTE in hundredths (`100` = `1.00` FTE), or `None` when not recorded.
    pub forecast_fte_centi: Option<i64>,
}

/// One actual aggregate snapshot recorded for a unit (`WPM-R35`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActualSnapshot {
    /// Unit or department name.
    pub unit: String,
    /// Date the snapshot was taken.
    pub as_of: Date,
    /// Actual employed headcount.
    pub actual_headcount: i64,
    /// Actual employed FTE in hundredths (`100` = `1.00` FTE).
    pub actual_fte_centi: i64,
}

/// Whether enough months were compared to publish an accuracy figure (`WPM-D27`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccuracyStatus {
    /// At least `min_months` calendar months were matched against actuals.
    Measured,
    /// Fewer than `min_months` calendar months had actuals; MAE is withheld.
    InsufficientHistory,
}

/// One matched calendar month comparing forecast against actual snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonthComparison {
    /// Calendar year of the compared month.
    pub year: i16,
    /// Calendar month (`1..=12`).
    pub month: i8,
    /// Forecast target date used for this month.
    pub target_on: Date,
    /// Actual snapshot date matched for this month.
    pub snapshot_as_of: Date,
    /// Forecast headcount.
    pub forecast_headcount: i64,
    /// Actual headcount.
    pub actual_headcount: i64,
    /// Signed headcount error (`actual - forecast`).
    pub headcount_error: i64,
    /// Absolute headcount error (`|actual - forecast|`).
    pub abs_headcount_error: i64,
    /// Forecast FTE in hundredths (`None` if not recorded in the forecast).
    pub forecast_fte_centi: Option<i64>,
    /// Actual FTE in hundredths.
    pub actual_fte_centi: i64,
    /// Signed FTE error in hundredths (`actual - forecast`), or `None` when forecast FTE is unknown.
    pub fte_centi_error: Option<i64>,
    /// Absolute FTE error in hundredths, or `None` when forecast FTE is unknown.
    pub abs_fte_centi_error: Option<i64>,
}

/// Forecast accuracy summary for a single unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitAccuracy {
    /// Unit or department name.
    pub unit: String,
    /// `measured` when `months_compared >= min_months_required`, else `insufficient_history`.
    pub status: AccuracyStatus,
    /// Number of distinct calendar months compared for this unit.
    pub months_compared: usize,
    /// Mean absolute headcount error in hundredths (`100` = `1.00` person), or `None` when
    /// `status == AccuracyStatus::InsufficientHistory`.
    pub mae_headcount_centi: Option<i64>,
    /// Mean absolute FTE error in hundredths (`100` = `1.00` FTE), or `None` when
    /// `status == AccuracyStatus::InsufficientHistory` or fewer than `min_months_required`
    /// matched months carried a forecast FTE.
    pub mae_fte_centi: Option<i64>,
    /// Month-by-month forecast-vs-actual comparisons in chronological order.
    pub comparisons: Vec<MonthComparison>,
}

/// Full forecast accuracy report across all units in a published scenario version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForecastAccuracyReport {
    /// Minimum distinct calendar months required before publishing MAE (`WPM-D27`).
    pub min_months_required: usize,
    /// Units with enough history to publish MAE.
    pub measured_units: usize,
    /// Units with `insufficient_history`.
    pub insufficient_history_units: usize,
    /// Per-unit accuracy breakdown sorted by unit name.
    pub units: Vec<UnitAccuracy>,
}

/// Absolute calendar day distance between two dates, for picking the nearest snapshot
/// within the same calendar month.
fn day_distance(a: Date, b: Date) -> u8 {
    a.day().abs_diff(b.day())
}

/// Rounded non-negative integer mean `round(sum / count)` using checked arithmetic.
fn rounded_mean(sum: i64, count: usize) -> Option<i64> {
    let denom = i64::try_from(count).ok()?;
    if denom <= 0_i64 {
        return None;
    }
    let half = denom.checked_div(2_i64)?;
    sum.checked_add(half)?.checked_div(denom)
}

/// Pick the snapshot in the same calendar month closest to `target_on`
/// (tie-break: later `as_of`).
fn nearest_snapshot<'a>(
    candidates: &[&'a ActualSnapshot],
    target_on: Date,
) -> Option<&'a ActualSnapshot> {
    let mut best: Option<&'a ActualSnapshot> = None;
    for cand in candidates {
        best = match best {
            None => Some(*cand),
            Some(prev) => {
                let d_cand = day_distance(cand.as_of, target_on);
                let d_prev = day_distance(prev.as_of, target_on);
                if d_cand < d_prev || (d_cand == d_prev && cand.as_of > prev.as_of) {
                    Some(*cand)
                } else {
                    Some(prev)
                }
            }
        };
    }
    best
}

/// Summarize a unit's matched months into [`UnitAccuracy`].
fn summarize_unit(
    unit: String,
    comparisons: Vec<MonthComparison>,
    threshold: usize,
) -> Option<UnitAccuracy> {
    let months_compared = comparisons.len();
    let (status, mae_headcount_centi, mae_fte_centi) = if months_compared < threshold {
        (AccuracyStatus::InsufficientHistory, None, None)
    } else {
        let mut sum_abs_hc_centi = 0_i64;
        let mut sum_abs_fte_centi = 0_i64;
        let mut fte_count = 0_usize;
        for c in &comparisons {
            let hc_centi = c.abs_headcount_error.checked_mul(100_i64)?;
            sum_abs_hc_centi = sum_abs_hc_centi.checked_add(hc_centi)?;
            if let Some(af) = c.abs_fte_centi_error {
                sum_abs_fte_centi = sum_abs_fte_centi.checked_add(af)?;
                fte_count = fte_count.checked_add(1_usize)?;
            }
        }
        let mae_hc = rounded_mean(sum_abs_hc_centi, months_compared)?;
        let mae_fte = if fte_count >= threshold {
            Some(rounded_mean(sum_abs_fte_centi, fte_count)?)
        } else {
            None
        };
        (AccuracyStatus::Measured, Some(mae_hc), mae_fte)
    };
    Some(UnitAccuracy {
        unit,
        status,
        months_compared,
        mae_headcount_centi,
        mae_fte_centi,
        comparisons,
    })
}

/// Compare preserved `forecasts` against observed `actuals` per unit and calendar month
/// (`WPM-R265`, `WPM-D27`).
///
/// - Each `(unit, year, month)` is counted at most once (latest `target_on` in the month
///   if multiple forecast lines share a month; nearest snapshot `as_of` in the same
///   calendar month, breaking ties in favour of the later snapshot).
/// - Returns `None` only on integer overflow.
#[must_use]
pub fn evaluate_accuracy(
    forecasts: &[ForecastPoint],
    actuals: &[ActualSnapshot],
    min_months: usize,
) -> Option<ForecastAccuracyReport> {
    let threshold = min_months.max(1_usize);

    let mut forecast_by_unit: BTreeMap<String, BTreeMap<(i16, i8), &ForecastPoint>> =
        BTreeMap::new();
    for point in forecasts {
        let ym = (point.target_on.year(), point.target_on.month());
        let unit_map = forecast_by_unit.entry(point.unit.clone()).or_default();
        match unit_map.get(&ym) {
            Some(prev) if prev.target_on > point.target_on => {}
            _ => {
                unit_map.insert(ym, point);
            }
        }
    }

    let mut actuals_by_ym: BTreeMap<(String, i16, i8), Vec<&ActualSnapshot>> = BTreeMap::new();
    for snap in actuals {
        actuals_by_ym
            .entry((snap.unit.clone(), snap.as_of.year(), snap.as_of.month()))
            .or_default()
            .push(snap);
    }

    let mut units = Vec::with_capacity(forecast_by_unit.len());
    let mut measured_units = 0_usize;
    let mut insufficient_history_units = 0_usize;

    for (unit, month_forecasts) in forecast_by_unit {
        let mut comparisons = Vec::new();
        for ((year, month), fc) in month_forecasts {
            let Some(candidates) = actuals_by_ym.get(&(unit.clone(), year, month)) else {
                continue;
            };
            let Some(actual) = nearest_snapshot(candidates, fc.target_on) else {
                continue;
            };
            let hc_err = actual.actual_headcount.checked_sub(fc.forecast_headcount)?;
            let abs_hc_err = hc_err.checked_abs()?;
            let (fte_err, abs_fte_err) = match fc.forecast_fte_centi {
                Some(f_fte) => {
                    let err = actual.actual_fte_centi.checked_sub(f_fte)?;
                    let abs_err = err.checked_abs()?;
                    (Some(err), Some(abs_err))
                }
                None => (None, None),
            };
            comparisons.push(MonthComparison {
                year,
                month,
                target_on: fc.target_on,
                snapshot_as_of: actual.as_of,
                forecast_headcount: fc.forecast_headcount,
                actual_headcount: actual.actual_headcount,
                headcount_error: hc_err,
                abs_headcount_error: abs_hc_err,
                forecast_fte_centi: fc.forecast_fte_centi,
                actual_fte_centi: actual.actual_fte_centi,
                fte_centi_error: fte_err,
                abs_fte_centi_error: abs_fte_err,
            });
        }

        let summary = summarize_unit(unit, comparisons, threshold)?;
        match summary.status {
            AccuracyStatus::Measured => {
                measured_units = measured_units.checked_add(1_usize)?;
            }
            AccuracyStatus::InsufficientHistory => {
                insufficient_history_units = insufficient_history_units.checked_add(1_usize)?;
            }
        }
        units.push(summary);
    }

    Some(ForecastAccuracyReport {
        min_months_required: threshold,
        measured_units,
        insufficient_history_units,
        units,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i16, m: i8, day: i8) -> Date {
        Date::constant(y, m, day)
    }

    #[test]
    fn too_few_months_reports_insufficient_history_with_no_mae() {
        let forecasts = vec![
            ForecastPoint {
                unit: "care".into(),
                target_on: d(2027, 1, 31),
                forecast_headcount: 20,
                forecast_fte_centi: Some(1900),
            },
            ForecastPoint {
                unit: "care".into(),
                target_on: d(2027, 2, 28),
                forecast_headcount: 22,
                forecast_fte_centi: Some(2100),
            },
        ];
        let actuals = vec![
            ActualSnapshot {
                unit: "care".into(),
                as_of: d(2027, 1, 31),
                actual_headcount: 21,
                actual_fte_centi: 2000,
            },
            ActualSnapshot {
                unit: "care".into(),
                as_of: d(2027, 2, 28),
                actual_headcount: 20,
                actual_fte_centi: 1950,
            },
        ];
        let report = evaluate_accuracy(&forecasts, &actuals, DEFAULT_MIN_MONTHS).unwrap();
        assert_eq!(report.measured_units, 0);
        assert_eq!(report.insufficient_history_units, 1);
        let u = &report.units[0];
        assert_eq!(u.status, AccuracyStatus::InsufficientHistory);
        assert_eq!(u.months_compared, 2);
        assert_eq!(u.mae_headcount_centi, None);
        assert_eq!(u.mae_fte_centi, None);
        assert_eq!(u.comparisons.len(), 2);
    }

    #[test]
    fn three_months_computes_exact_mae_using_absolute_errors() {
        // Signed errors: +2, -1, 0 -> abs errors: 2, 1, 0 -> MAE = 1.00 headcount (100 centi)
        // FTE errors: +150, -50, +100 -> abs errors: 150, 50, 100 -> MAE = 100 centi (1.00 FTE)
        let forecasts = vec![
            ForecastPoint {
                unit: "nursing".into(),
                target_on: d(2027, 1, 31),
                forecast_headcount: 10,
                forecast_fte_centi: Some(950),
            },
            ForecastPoint {
                unit: "nursing".into(),
                target_on: d(2027, 2, 28),
                forecast_headcount: 12,
                forecast_fte_centi: Some(1150),
            },
            ForecastPoint {
                unit: "nursing".into(),
                target_on: d(2027, 3, 31),
                forecast_headcount: 11,
                forecast_fte_centi: Some(1050),
            },
        ];
        let actuals = vec![
            ActualSnapshot {
                unit: "nursing".into(),
                as_of: d(2027, 1, 30),
                actual_headcount: 12,
                actual_fte_centi: 1100,
            },
            ActualSnapshot {
                unit: "nursing".into(),
                as_of: d(2027, 2, 28),
                actual_headcount: 11,
                actual_fte_centi: 1100,
            },
            ActualSnapshot {
                unit: "nursing".into(),
                as_of: d(2027, 3, 31),
                actual_headcount: 11,
                actual_fte_centi: 1150,
            },
        ];
        let report = evaluate_accuracy(&forecasts, &actuals, DEFAULT_MIN_MONTHS).unwrap();
        assert_eq!(report.measured_units, 1);
        assert_eq!(report.insufficient_history_units, 0);
        let u = &report.units[0];
        assert_eq!(u.status, AccuracyStatus::Measured);
        assert_eq!(u.months_compared, 3);
        assert_eq!(u.mae_headcount_centi, Some(100));
        assert_eq!(u.mae_fte_centi, Some(100));
        assert_eq!(u.comparisons[0].headcount_error, 2);
        assert_eq!(u.comparisons[1].headcount_error, -1);
        assert_eq!(u.comparisons[1].abs_headcount_error, 1);
    }

    #[test]
    fn unknown_forecast_fte_is_never_treated_as_zero() {
        let forecasts = vec![
            ForecastPoint {
                unit: "ops".into(),
                target_on: d(2027, 1, 31),
                forecast_headcount: 10,
                forecast_fte_centi: None,
            },
            ForecastPoint {
                unit: "ops".into(),
                target_on: d(2027, 2, 28),
                forecast_headcount: 10,
                forecast_fte_centi: None,
            },
            ForecastPoint {
                unit: "ops".into(),
                target_on: d(2027, 3, 31),
                forecast_headcount: 10,
                forecast_fte_centi: None,
            },
        ];
        let actuals = vec![
            ActualSnapshot {
                unit: "ops".into(),
                as_of: d(2027, 1, 31),
                actual_headcount: 10,
                actual_fte_centi: 900,
            },
            ActualSnapshot {
                unit: "ops".into(),
                as_of: d(2027, 2, 28),
                actual_headcount: 10,
                actual_fte_centi: 900,
            },
            ActualSnapshot {
                unit: "ops".into(),
                as_of: d(2027, 3, 31),
                actual_headcount: 10,
                actual_fte_centi: 900,
            },
        ];
        let report = evaluate_accuracy(&forecasts, &actuals, DEFAULT_MIN_MONTHS).unwrap();
        let u = &report.units[0];
        assert_eq!(u.status, AccuracyStatus::Measured);
        assert_eq!(u.mae_headcount_centi, Some(0));
        assert_eq!(u.mae_fte_centi, None);
    }

    #[test]
    fn picks_nearest_snapshot_within_same_calendar_month_and_isolates_units() {
        let forecasts = vec![
            ForecastPoint {
                unit: "alpha".into(),
                target_on: d(2027, 1, 15),
                forecast_headcount: 5,
                forecast_fte_centi: Some(500),
            },
            ForecastPoint {
                unit: "beta".into(),
                target_on: d(2027, 1, 15),
                forecast_headcount: 8,
                forecast_fte_centi: Some(800),
            },
        ];
        let actuals = vec![
            ActualSnapshot {
                unit: "alpha".into(),
                as_of: d(2027, 1, 2),
                actual_headcount: 99,
                actual_fte_centi: 9900,
            },
            ActualSnapshot {
                unit: "alpha".into(),
                as_of: d(2027, 1, 16),
                actual_headcount: 6,
                actual_fte_centi: 600,
            },
        ];
        let report = evaluate_accuracy(&forecasts, &actuals, 1).unwrap();
        assert_eq!(report.units.len(), 2);
        assert_eq!(report.units[0].unit, "alpha");
        assert_eq!(report.units[0].comparisons[0].snapshot_as_of, d(2027, 1, 16));
        assert_eq!(report.units[0].mae_headcount_centi, Some(100));
        assert_eq!(report.units[1].unit, "beta");
        assert_eq!(report.units[1].status, AccuracyStatus::InsufficientHistory);
        assert_eq!(report.units[1].months_compared, 0);
    }
}
