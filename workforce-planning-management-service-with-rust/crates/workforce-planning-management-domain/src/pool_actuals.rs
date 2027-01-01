//! **Planned versus actual at pool level** (WPM-R260, WPM-D211, WPM-T564): pure, database-free and clock-free.
//!
//! Actuals are **aggregates** per skill pool, demand source (`EntityRef` URN), and calendar month — never per person
//! (timesheets remain out of scope under WPM-D211). Each recorded actual carries its source (`pool_owner` or `ppm`) and
//! when it was recorded. An unrecorded month is **unknown (`None`)**, never zero; a recorded zero (`Some(0)`) is a
//! distinct, known observation.
//!
//! Planned FTE comes either from active demand claims (`PlannedBasis::ActiveClaim`) or, where the organization tracks
//! allocations, from confirmed allocations (`PlannedBasis::ConfirmedAllocations`), and the variance report names which
//! basis was used. Cumulative variance sums only across months with a known actual so an unknown month is never treated
//! as zero, and sets `complete = false` whenever any month in the window lacks an actual.

use std::collections::{BTreeMap, BTreeSet};

use jiff::{Timestamp, civil::Date};
use serde::Serialize;

use crate::allocation::SOURCE_MAX;
use crate::service_floors::parse_demand_source;

/// Who supplied a recorded pool-level actual.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActualSource {
    /// Entered directly by the pool owner in WPM.
    PoolOwner,
    /// Received from project-portfolio-management through the bridge.
    Ppm,
}

impl ActualSource {
    /// Parse a stored or submitted source token.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "pool_owner" => Some(Self::PoolOwner),
            "ppm" => Some(Self::Ppm),
            _ => None,
        }
    }

    /// The canonical stored token.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PoolOwner => "pool_owner",
            Self::Ppm => "ppm",
        }
    }
}

/// Which source supplied the planned FTE in a planned-versus-actual view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlannedBasis {
    /// Active programme/product/service demand claims (`programme_demands` where `status = 'active'`).
    ActiveClaim,
    /// Sum of confirmed allocations (`allocations` where `status = 'confirmed'`), when allocation tracking is enabled.
    ConfirmedAllocations,
}

impl PlannedBasis {
    /// The canonical token reported in the API response.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ActiveClaim => "active_claim",
            Self::ConfirmedAllocations => "confirmed_allocations",
        }
    }
}

/// Validate a pool-level actual submission.
///
/// # Errors
/// Describes the first invalid field: `source_ref` (a `programme:`, `product:`, `service:` or `thing:` URN of 3–200 chars, as a
/// demand claim names one),
/// `month` (must be the first day of a month), `actual_fte_centi` (must be non-negative), or `source`
/// (`pool_owner` or `ppm`).
pub fn validate_actual(
    source_ref: &str,
    month: Date,
    actual_fte_centi: i32,
    source: &str,
) -> Result<ActualSource, String> {
    let trimmed = source_ref.trim();
    if trimmed.len() < 3_usize || trimmed.len() > SOURCE_MAX {
        return Err(format!(
            "source_ref must be between 3 and {SOURCE_MAX} characters"
        ));
    }
    parse_demand_source(trimmed).map_err(|e| format!("source_ref: {e}"))?;
    if month.day() != 1_i8 {
        return Err("month must be the first day of a calendar month (YYYY-MM-01)".to_string());
    }
    if actual_fte_centi < 0_i32 {
        return Err("actual_fte_centi must be non-negative".to_string());
    }
    ActualSource::parse(source).ok_or_else(|| "source must be one of: pool_owner, ppm".to_string())
}

/// One recorded aggregate actual for a `(pool, source_ref, month)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordedActual {
    /// Actual FTE used in hundredths (`100` = 1.00 FTE). Zero is a known zero.
    pub actual_fte_centi: i64,
    /// Who supplied this figure.
    pub source: ActualSource,
    /// When the figure was recorded.
    pub recorded_at: Timestamp,
    /// Calendar date on which the figure was recorded (used with `as_of` to compute age without reading a clock).
    pub recorded_on: Date,
}

/// Planned versus actual comparison for a single month.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MonthVariance {
    /// First day of the calendar month.
    pub month: Date,
    /// Planned FTE in hundredths (`None` when withheld from this reader).
    pub planned_fte_centi: Option<i64>,
    /// Recorded actual FTE in hundredths, or `None` when unrecorded (`unknown`).
    pub actual_fte_centi: Option<i64>,
    /// `actual - planned` in hundredths when actual is known, else `None`.
    pub variance_fte_centi: Option<i64>,
    /// `"withheld"` when the plan is, `"unknown"` when actual is absent, `"over"` when variance > 0, `"under"` when variance < 0, `"on_plan"` when 0.
    pub status: &'static str,
    /// Who supplied the actual, when present.
    pub actual_source: Option<&'static str>,
    /// RFC 3339 timestamp when the actual was recorded, when present.
    pub recorded_at: Option<String>,
    /// Whole calendar days elapsed between `recorded_on` and `as_of` (`None` when absent or recorded in the future).
    pub age_days: Option<i64>,
}

/// Cumulative planned-versus-actual summary across a window of months.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CumulativeVariance {
    /// Total planned FTE across all months in the window (`None` on overflow).
    pub planned_fte_centi: Option<i64>,
    /// Total planned FTE across only the months that have a recorded actual (`None` on overflow).
    pub planned_for_known_months_fte_centi: Option<i64>,
    /// Total recorded actual FTE across known months (`None` when no month has an actual or on overflow).
    pub actual_fte_centi: Option<i64>,
    /// `actual - planned_for_known_months` across known months (`None` when no month has an actual or on overflow).
    pub variance_fte_centi: Option<i64>,
    /// Count of months in the window with a recorded actual.
    pub known_months: usize,
    /// Count of months in the window with no recorded actual.
    pub unknown_months: usize,
    /// `true` when every month in the window has a recorded actual (`unknown_months == 0`).
    pub complete: bool,
}

/// Planned-versus-actual variance report for one `(pool, demand_source)` across `months`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VarianceReport {
    /// Which source provided the planned FTE (`active_claim` or `confirmed_allocations`).
    pub planned_basis: PlannedBasis,
    /// Per-month comparisons in the order of `months`.
    pub months: Vec<MonthVariance>,
    /// Cumulative summary across the window.
    pub cumulative: CumulativeVariance,
}

/// Compute monthly and cumulative planned-versus-actual variance for one `(pool, source)` over `months`.
///
/// A month in `withheld` shows no planned figure and no variance (too few people for this reader, WPM-D211), and neither do the
/// totals that would give it back. Unrecorded actuals remain `None` (`status = "unknown"`), never `0`. Cumulative variance compares recorded actuals
/// strictly against planned FTE for the months with known actuals so missing months are never treated as zero actuals.
#[must_use]
pub fn variance_series(
    planned_basis: PlannedBasis,
    months: &[Date],
    planned: &BTreeMap<Date, i64>,
    withheld: &BTreeSet<Date>,
    actuals: &BTreeMap<Date, RecordedActual>,
    as_of: Date,
) -> VarianceReport {
    let mut rows = Vec::with_capacity(months.len());
    let mut total_planned: Option<i64> = Some(0_i64);
    let mut planned_known: Option<i64> = Some(0_i64);
    let mut total_actual: Option<i64> = Some(0_i64);

    for &month in months {
        let planned_fte =
            (!withheld.contains(&month)).then(|| planned.get(&month).copied().unwrap_or(0_i64));
        total_planned = total_planned
            .zip(planned_fte)
            .and_then(|(acc, p)| acc.checked_add(p));

        if let Some(rec) = actuals.get(&month) {
            planned_known = planned_known
                .zip(planned_fte)
                .and_then(|(acc, p)| acc.checked_add(p));
            total_actual = total_actual.and_then(|acc| acc.checked_add(rec.actual_fte_centi));

            let variance = planned_fte.and_then(|p| rec.actual_fte_centi.checked_sub(p));
            let status = match variance {
                None if planned_fte.is_none() => "withheld",
                None => "unknown",
                Some(v) if v > 0_i64 => "over",
                Some(v) if v < 0_i64 => "under",
                Some(_) => "on_plan",
            };
            let elapsed = crate::dates::days_between(rec.recorded_on, as_of);
            let age_days = (elapsed >= 0_i64).then_some(elapsed);

            rows.push(MonthVariance {
                month,
                planned_fte_centi: planned_fte,
                actual_fte_centi: Some(rec.actual_fte_centi),
                variance_fte_centi: variance,
                status,
                actual_source: Some(rec.source.as_str()),
                recorded_at: Some(crate::dates::rfc3339_seconds(rec.recorded_at)),
                age_days,
            });
        } else {
            rows.push(MonthVariance {
                month,
                planned_fte_centi: planned_fte,
                actual_fte_centi: None,
                variance_fte_centi: None,
                status: if planned_fte.is_none() {
                    "withheld"
                } else {
                    "unknown"
                },
                actual_source: None,
                recorded_at: None,
                age_days: None,
            });
        }
    }

    let known_months = rows
        .iter()
        .filter(|row| row.actual_fte_centi.is_some())
        .count();
    let unknown_months = rows
        .iter()
        .filter(|row| row.actual_fte_centi.is_none())
        .count();

    let (actual_sum, variance_sum) = if known_months == 0_usize {
        (None, None)
    } else {
        let var = total_actual
            .zip(planned_known)
            .and_then(|(a, p)| a.checked_sub(p));
        (total_actual, var)
    };

    VarianceReport {
        planned_basis,
        months: rows,
        cumulative: CumulativeVariance {
            planned_fte_centi: total_planned,
            planned_for_known_months_fte_centi: planned_known,
            actual_fte_centi: actual_sum,
            variance_fte_centi: variance_sum,
            known_months,
            unknown_months,
            complete: unknown_months == 0_usize,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> Date {
        crate::dates::ymd(y, m, day).unwrap()
    }

    fn ts(y: i32, m: u32, day: u32) -> Timestamp {
        crate::dates::utc(y, m, day, 12, 0, 0).unwrap()
    }

    #[test]
    fn validate_actual_accepts_valid_inputs_and_refuses_bad_ones() {
        assert_eq!(
            validate_actual("programme:alpha", d(2026, 6, 1), 0, "pool_owner"),
            Ok(ActualSource::PoolOwner)
        );
        assert_eq!(
            validate_actual("service:acute-ward", d(2026, 6, 1), 250, "ppm"),
            Ok(ActualSource::Ppm)
        );
        assert!(validate_actual("ab", d(2026, 6, 1), 100, "ppm").is_err());
        assert!(validate_actual("no-colon", d(2026, 6, 1), 100, "ppm").is_err());
        assert!(validate_actual("programme:", d(2026, 6, 1), 100, "ppm").is_err());
        assert!(validate_actual("PROGRAMME:a", d(2026, 6, 1), 100, "ppm").is_err());
        assert!(validate_actual("programme:a b", d(2026, 6, 1), 100, "ppm").is_err());
        // An actual names a demand source, never a person or a worker.
        assert!(validate_actual("person:a", d(2026, 6, 1), 100, "ppm").is_err());
        assert!(validate_actual("worker:a", d(2026, 6, 1), 100, "pool_owner").is_err());
        assert!(validate_actual("programme:a", d(2026, 6, 2), 100, "ppm").is_err());
        assert!(validate_actual("programme:a", d(2026, 6, 1), -1, "ppm").is_err());
        assert!(validate_actual("programme:a", d(2026, 6, 1), 100, "timesheet").is_err());
    }

    #[test]
    fn variance_series_tracks_over_under_on_plan_zero_and_unknown_distinctly() {
        // WPM-R260, WPM-D211: unrecorded actual is unknown (None), distinct from recorded 0;
        // cumulative variance never treats an unknown month as zero.
        let m1 = d(2026, 4, 1);
        let m2 = d(2026, 5, 1);
        let m3 = d(2026, 6, 1);
        let m4 = d(2026, 7, 1);
        let planned = BTreeMap::from([(m1, 200), (m2, 200), (m3, 150), (m4, 100)]);
        let actuals = BTreeMap::from([
            (
                m1,
                RecordedActual {
                    actual_fte_centi: 250,
                    source: ActualSource::Ppm,
                    recorded_at: ts(2026, 5, 5),
                    recorded_on: d(2026, 5, 5),
                },
            ),
            (
                m2,
                RecordedActual {
                    actual_fte_centi: 200,
                    source: ActualSource::PoolOwner,
                    recorded_at: ts(2026, 6, 1),
                    recorded_on: d(2026, 6, 1),
                },
            ),
            (
                m3,
                RecordedActual {
                    actual_fte_centi: 0,
                    source: ActualSource::PoolOwner,
                    recorded_at: ts(2026, 7, 2),
                    recorded_on: d(2026, 7, 2),
                },
            ),
        ]);

        let report = variance_series(
            PlannedBasis::ConfirmedAllocations,
            &[m1, m2, m3, m4],
            &planned,
            &BTreeSet::new(),
            &actuals,
            d(2026, 7, 10),
        );
        assert_eq!(report.planned_basis, PlannedBasis::ConfirmedAllocations);
        assert_eq!(report.months[0].status, "over");
        assert_eq!(report.months[0].variance_fte_centi, Some(50));
        assert_eq!(report.months[0].actual_source, Some("ppm"));
        assert_eq!(report.months[0].age_days, Some(66));

        assert_eq!(report.months[1].status, "on_plan");
        assert_eq!(report.months[1].variance_fte_centi, Some(0));

        assert_eq!(report.months[2].status, "under");
        assert_eq!(report.months[2].actual_fte_centi, Some(0));
        assert_eq!(report.months[2].variance_fte_centi, Some(-150));

        assert_eq!(report.months[3].status, "unknown");
        assert_eq!(report.months[3].actual_fte_centi, None);
        assert_eq!(report.months[3].variance_fte_centi, None);
        assert_eq!(report.months[3].age_days, None);

        assert_eq!(report.cumulative.planned_fte_centi, Some(650));
        assert_eq!(
            report.cumulative.planned_for_known_months_fte_centi,
            Some(550)
        );
        assert_eq!(report.cumulative.actual_fte_centi, Some(450));
        assert_eq!(report.cumulative.variance_fte_centi, Some(-100));
        assert_eq!(report.cumulative.known_months, 3);
        assert_eq!(report.cumulative.unknown_months, 1);
        assert!(!report.cumulative.complete);
    }

    #[test]
    fn a_withheld_plan_gives_neither_its_month_nor_the_total_that_holds_it() {
        let (m1, m2) = (d(2026, 1, 1), d(2026, 2, 1));
        let report = variance_series(
            PlannedBasis::ConfirmedAllocations,
            &[m1, m2],
            &BTreeMap::from([(m1, 80), (m2, 900)]),
            &BTreeSet::from([m1]),
            &BTreeMap::from([(
                m1,
                RecordedActual {
                    actual_fte_centi: 10,
                    source: ActualSource::PoolOwner,
                    recorded_at: ts(2026, 3, 5),
                    recorded_on: d(2026, 3, 5),
                },
            )]),
            d(2026, 3, 6),
        );
        assert_eq!(report.months[0].planned_fte_centi, None);
        assert_eq!(report.months[0].variance_fte_centi, None);
        assert_eq!(report.months[0].status, "withheld");
        assert_eq!(report.months[1].planned_fte_centi, Some(900));
        assert_eq!(report.cumulative.planned_fte_centi, None);
        assert_eq!(report.cumulative.planned_for_known_months_fte_centi, None);
        assert_eq!(report.cumulative.variance_fte_centi, None);
        assert_eq!(report.cumulative.actual_fte_centi, Some(10));
    }

    #[test]
    fn variance_series_with_no_actuals_reports_unknown_cumulative_and_handles_overflow() {
        let m1 = d(2026, 1, 1);
        let m2 = d(2026, 2, 1);
        let planned = BTreeMap::from([(m1, 300), (m2, 200)]);
        let empty = variance_series(
            PlannedBasis::ActiveClaim,
            &[m1, m2],
            &planned,
            &BTreeSet::new(),
            &BTreeMap::new(),
            d(2026, 3, 1),
        );
        assert_eq!(empty.cumulative.planned_fte_centi, Some(500));
        assert_eq!(empty.cumulative.actual_fte_centi, None);
        assert_eq!(empty.cumulative.variance_fte_centi, None);
        assert_eq!(empty.cumulative.known_months, 0);
        assert_eq!(empty.cumulative.unknown_months, 2);
        assert!(!empty.cumulative.complete);

        // Overflow is reported as None, never wrapped.
        let huge_planned = BTreeMap::from([(m1, i64::MAX), (m2, 1)]);
        let huge_actuals = BTreeMap::from([(
            m1,
            RecordedActual {
                actual_fte_centi: i64::MIN,
                source: ActualSource::Ppm,
                recorded_at: ts(2026, 3, 5),
                recorded_on: d(2026, 3, 5),
            },
        )]);
        let overflowed = variance_series(
            PlannedBasis::ActiveClaim,
            &[m1, m2],
            &huge_planned,
            &BTreeSet::new(),
            &huge_actuals,
            d(2026, 3, 1),
        );
        assert_eq!(overflowed.months[0].variance_fte_centi, None);
        assert_eq!(overflowed.months[0].status, "unknown");
        assert_eq!(
            overflowed.months[0].age_days, None,
            "future recorded_on has no negative age"
        );
        assert_eq!(overflowed.cumulative.planned_fte_centi, None);
    }

    #[test]
    fn a_source_reference_of_the_wrong_length_is_refused_for_its_length() {
        let long = format!("programme:{}", "a".repeat(SOURCE_MAX));
        for source_ref in ["ab", long.as_str()] {
            let refused = validate_actual(source_ref, d(2026, 6, 1), 100, "ppm").unwrap_err();
            assert!(
                refused.starts_with("source_ref must be between"),
                "{refused}"
            );
        }
    }

    #[test]
    fn the_planned_basis_and_source_length_limits_are_as_stated() {
        assert_eq!(PlannedBasis::ActiveClaim.as_str(), "active_claim");
        assert_eq!(
            PlannedBasis::ConfirmedAllocations.as_str(),
            "confirmed_allocations"
        );
        let longest = format!("thing:{}", "a".repeat(SOURCE_MAX - 6));
        assert!(validate_actual(&longest, d(2026, 6, 1), 1, "ppm").is_ok());
        // Three characters is long enough: what is wrong with it is its form.
        let said = validate_actual("a:b", d(2026, 6, 1), 1, "ppm").unwrap_err();
        assert!(said.starts_with("source_ref: "), "{said}");
    }
}
