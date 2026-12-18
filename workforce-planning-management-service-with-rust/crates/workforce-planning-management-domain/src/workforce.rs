//! Time & attendance and scheduling rules (WPM-R4, WPM-R6), DB-free.
//!
//! Time is recorded in whole **minutes** (no float hours). Overtime is
//! **derived** against the contracted day, scaled by FTE (WPM-D3).

use jiff::{Timestamp, civil::Date};

/// Minutes in a day — the hard cap on one day's recorded time.
pub const DAY_MINUTES: i32 = 24 * 60;

/// The example contracted full-time working day, in minutes (7.5 h): a
/// starting point, no regime's. The deployment's own day is passed to
/// [`contracted_day_minutes`] and [`overtime_minutes`] (WPM-T383).
pub const CONTRACTED_DAY_MINUTES: i32 = 450;

/// Check a contracted full-time day: 1 to [`DAY_MINUTES`] minutes.
///
/// # Errors
///
/// A refusal naming the range.
pub fn validate_contracted_day(minutes: i32) -> Result<(), String> {
    if (1..=DAY_MINUTES).contains(&minutes) {
        Ok(())
    } else {
        Err(format!(
            "a contracted day must be 1 to {DAY_MINUTES} minutes"
        ))
    }
}

/// Worked time is recorded on or after the day it is worked, never before (WPM-T704).
///
/// # Errors
///
/// A refusal naming both days, when `worked_on` is after `today`, the date in the entry's time zone (`zone`, WPM-R315).
pub fn check_worked_on(worked_on: Date, today: Date, zone: &str) -> Result<(), String> {
    if worked_on > today {
        return Err(format!(
            "worked_on {worked_on} is in the future (today is {today} in {zone})"
        ));
    }
    Ok(())
}

/// Validate one time entry's minutes: positive, and a single day's
/// total (existing + new) may not exceed 24 h (WPM-R4).
///
/// # Errors
///
/// A human-readable refusal (`422` material).
pub fn check_day_minutes(existing_minutes: i32, new_minutes: i32) -> Result<(), String> {
    if new_minutes <= 0_i32 {
        return Err("minutes must be positive".to_string());
    }
    if new_minutes > DAY_MINUTES {
        return Err(format!(
            "minutes {new_minutes} exceeds a day ({DAY_MINUTES})"
        ));
    }
    match existing_minutes.checked_add(new_minutes) {
        Some(total) if total <= DAY_MINUTES => Ok(()),
        Some(total) => Err(format!(
            "day total {total} minutes exceeds 24h ({existing_minutes} already recorded)"
        )),
        // A sum too large for the type is far past 24 h (WPM-R4): refused, with no invented total.
        None => Err(format!(
            "day total exceeds 24h ({existing_minutes} already recorded)"
        )),
    }
}

/// The contracted day for a worker at `fte_percent` (100 ⇒ full
/// time) of a full-time day of `full_day_minutes`, rounded down to
/// whole minutes. `None` when the FTE is outside 0 to 100 or the full day outside 0 to [`DAY_MINUTES`]: such a figure is not
/// trusted and not clamped (RCA-INT-6).
#[must_use]
pub fn contracted_day_minutes(fte_percent: i32, full_day_minutes: i32) -> Option<i32> {
    if !(0_i32..=100_i32).contains(&fte_percent)
        || !(0_i32..=DAY_MINUTES).contains(&full_day_minutes)
    {
        return None;
    }
    full_day_minutes.checked_mul(fte_percent)?.checked_div(100)
}

/// Overtime is never negative (WPM-D3): the floor of a derived or explicit overtime figure.
const NO_OVERTIME: i32 = 0;

/// Derived overtime for one day: recorded `regular` minutes beyond the
/// FTE-scaled contracted day of `full_day_minutes`, plus all explicit
/// `overtime` minutes. `None` when the contracted day cannot be worked out ([`contracted_day_minutes`]) or the total does
/// not fit: unknown, not a number nobody recorded.
#[must_use]
pub fn overtime_minutes(
    regular_minutes: i32,
    explicit_overtime_minutes: i32,
    fte_percent: i32,
    full_day_minutes: i32,
) -> Option<i32> {
    let contracted = contracted_day_minutes(fte_percent, full_day_minutes)?;
    // A difference below the type's minimum is negative whatever it is, so no overtime (WPM-D3: overtime is never negative).
    let derived = regular_minutes
        .checked_sub(contracted)
        .map_or(NO_OVERTIME, |over| over.max(NO_OVERTIME));
    derived.checked_add(explicit_overtime_minutes.max(NO_OVERTIME))
}

/// Whether two half-open time windows `[start, end)` overlap — the
/// shift double-booking check (WPM-R6).
#[must_use]
pub fn windows_overlap(
    a_start: Timestamp,
    a_end: Timestamp,
    b_start: Timestamp,
    b_end: Timestamp,
) -> bool {
    a_start < b_end && b_start < a_end
}

/// The first and last UTC calendar day a shift touches. A shift is the half-open window `[starts_at, ends_at)`, so one
/// that ends exactly at midnight does not touch the day that begins then: a night duty to 00:00 and leave from the next
/// morning are back to back, not in conflict (WPM-T711). A shift with no length touches the day it starts on. The days
/// are UTC days until a duty site has a time zone (WPM-T712).
#[must_use]
pub fn shift_days(starts_at: Timestamp, ends_at: Timestamp) -> (Date, Date) {
    let first = crate::dates::date_of(starts_at);
    let last = if ends_at > starts_at {
        // The last instant inside the window. Stepping back cannot fail for an end after a start; if it ever did, the
        // end's own day is the wider and safer answer.
        crate::dates::date_of(
            ends_at
                .checked_sub(jiff::SignedDuration::from_nanos(1))
                .unwrap_or(ends_at),
        )
    } else {
        first
    };
    (first, last)
}

/// Whether approved leave from `leave_start` to `leave_end` (both days counted) falls on any day a shift touches
/// ([`shift_days`]): the one rule for refusing an assignment and for showing an assigned seat as not covered (WPM-R6).
#[must_use]
pub fn leave_covers_shift(
    starts_at: Timestamp,
    ends_at: Timestamp,
    leave_start: Date,
    leave_end: Date,
) -> bool {
    let (first, last) = shift_days(starts_at, ends_at);
    crate::leave::ranges_overlap(first, last, leave_start, leave_end)
}

/// A shift's cover: how many of its assigned people are available, and how many seats are still to fill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Cover {
    /// People assigned, whether or not they can come.
    pub assigned: usize,
    /// Assigned people with no approved leave on a day the shift touches.
    pub available: usize,
    /// Seats needed that no available person holds: `required − available`, never below nothing.
    pub gap: usize,
}

/// The cover of a shift that needs `required` people, from whether each assigned person is available. A required count
/// below nothing is read as nothing: stored counts are positive, and a gap is never negative.
#[must_use]
pub fn cover(required: i32, assigned_available: &[bool]) -> Cover {
    let available = assigned_available.iter().filter(|a| **a).count();
    let required = usize::try_from(required).unwrap_or(0);
    Cover {
        assigned: assigned_available.len(),
        available,
        // More people than seats is no gap, not a negative one.
        gap: required.max(available).abs_diff(available),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().expect("a timestamp")
    }

    fn on(year: i32, month: u32, day: u32) -> Date {
        crate::dates::ymd(year, month, day).expect("a date")
    }

    /// WPM-T711: the days a shift touches, and back-to-back duty and leave.
    #[test]
    fn a_shift_touches_the_days_inside_its_window_and_not_the_midnight_it_ends_on() {
        let day = on(2026, 7, 10);
        let next = on(2026, 7, 11);
        // A day shift is on one day.
        assert_eq!(
            shift_days(at("2026-07-10T08:00:00Z"), at("2026-07-10T16:00:00Z")),
            (day, day)
        );
        // A night shift over midnight is on both.
        assert_eq!(
            shift_days(at("2026-07-10T22:00:00Z"), at("2026-07-11T06:00:00Z")),
            (day, next)
        );
        // Ending exactly at midnight does not touch the next day; one nanosecond later does.
        assert_eq!(
            shift_days(at("2026-07-10T16:00:00Z"), at("2026-07-11T00:00:00Z")),
            (day, day)
        );
        assert_eq!(
            shift_days(
                at("2026-07-10T16:00:00Z"),
                at("2026-07-11T00:00:00.000000001Z")
            ),
            (day, next)
        );
        // Starting exactly at midnight is on that day.
        assert_eq!(
            shift_days(at("2026-07-11T00:00:00Z"), at("2026-07-11T08:00:00Z")),
            (next, next)
        );
        // No length, or an inverted window: the day it starts on.
        assert_eq!(
            shift_days(at("2026-07-10T08:00:00Z"), at("2026-07-10T08:00:00Z")),
            (day, day)
        );
        assert_eq!(
            shift_days(at("2026-07-11T00:00:00Z"), at("2026-07-11T00:00:00Z")),
            (next, next),
            "no length at midnight is on the day that begins, not the one that ends"
        );
        assert_eq!(
            shift_days(at("2026-07-10T08:00:00Z"), at("2026-07-09T08:00:00Z")),
            (day, day)
        );

        // Leave the day after a duty that ends at midnight is back to back, not a conflict.
        let (start, end) = (at("2026-07-10T16:00:00Z"), at("2026-07-11T00:00:00Z"));
        assert!(!leave_covers_shift(start, end, next, next));
        assert!(leave_covers_shift(start, end, day, day));
        // Leave that ends the day before, or starts the day after, a night shift does not cover it; either day does.
        let (start, end) = (at("2026-07-10T22:00:00Z"), at("2026-07-11T06:00:00Z"));
        assert!(!leave_covers_shift(
            start,
            end,
            on(2026, 7, 1),
            on(2026, 7, 9)
        ));
        assert!(!leave_covers_shift(
            start,
            end,
            on(2026, 7, 12),
            on(2026, 7, 20)
        ));
        assert!(leave_covers_shift(start, end, on(2026, 7, 1), day));
        assert!(leave_covers_shift(start, end, next, on(2026, 7, 20)));
    }

    /// WPM-T711: a seat held by someone on leave is a gap; over-assignment is not a negative gap.
    #[test]
    fn cover_counts_who_can_come() {
        assert_eq!(
            cover(2, &[]),
            Cover {
                assigned: 0,
                available: 0,
                gap: 2
            }
        );
        assert_eq!(
            cover(2, &[true, true]),
            Cover {
                assigned: 2,
                available: 2,
                gap: 0
            }
        );
        assert_eq!(
            cover(2, &[true, false]),
            Cover {
                assigned: 2,
                available: 1,
                gap: 1
            }
        );
        assert_eq!(
            cover(1, &[false]),
            Cover {
                assigned: 1,
                available: 0,
                gap: 1
            }
        );
        assert_eq!(
            cover(1, &[true, true, false]),
            Cover {
                assigned: 3,
                available: 2,
                gap: 0
            }
        );
        assert_eq!(
            cover(-3, &[true]),
            Cover {
                assigned: 1,
                available: 1,
                gap: 0
            }
        );
    }

    #[test]
    fn worked_time_is_not_recorded_before_it_is_worked() {
        let today = jiff::civil::date(2026, 12, 31);
        assert!(check_worked_on(today, today, "UTC").is_ok());
        assert!(check_worked_on(jiff::civil::date(2020, 1, 1), today, "UTC").is_ok());
        assert!(check_worked_on(jiff::civil::date(2027, 1, 1), today, "UTC").is_err());
    }

    fn t(h: u32) -> Timestamp {
        crate::dates::utc(2026, 8, 3, h, 0, 0).unwrap()
    }

    /// Day-minute caps: zero/negative refused, a single >24h entry
    /// refused, and the running day total enforced.
    #[test]
    fn day_minute_caps() {
        assert!(check_day_minutes(0, 480).is_ok());
        assert!(check_day_minutes(0, 0).is_err());
        assert!(check_day_minutes(0, -5).is_err());
        assert!(check_day_minutes(0, DAY_MINUTES + 1).is_err());
        assert!(check_day_minutes(1000, 441).is_err());
        assert!(check_day_minutes(1000, 440).is_ok());
        // A sum too large for the type is refused, naming no total.
        assert_eq!(
            check_day_minutes(i32::MAX, 1),
            Err(format!(
                "day total exceeds 24h ({} already recorded)",
                i32::MAX
            ))
        );
    }

    /// The contracted day scales by FTE and clamps silly percentages.
    #[test]
    fn contracted_day_scales_by_fte() {
        let day = CONTRACTED_DAY_MINUTES;
        assert_eq!(contracted_day_minutes(100, day), Some(450));
        assert_eq!(contracted_day_minutes(50, day), Some(225));
        assert_eq!(contracted_day_minutes(0, day), Some(0));
        // A percentage outside 0 to 100 is unknown, not clamped.
        assert_eq!(contracted_day_minutes(150, day), None);
        assert_eq!(contracted_day_minutes(-10, day), None);
        // Another deployment's day: 8 hours, and 9 hours 36 minutes.
        assert_eq!(contracted_day_minutes(100, 480), Some(480));
        assert_eq!(contracted_day_minutes(50, 576), Some(288));
        // A day longer than a day, or below zero, is unknown, never trusted.
        assert_eq!(contracted_day_minutes(100, DAY_MINUTES + 60), None);
        assert_eq!(contracted_day_minutes(100, -1), None);
    }

    /// The contracted day is 1 minute to 24 hours.
    #[test]
    fn a_contracted_day_is_checked() {
        assert_eq!(validate_contracted_day(CONTRACTED_DAY_MINUTES), Ok(()));
        assert_eq!(validate_contracted_day(1), Ok(()));
        assert_eq!(validate_contracted_day(DAY_MINUTES), Ok(()));
        assert!(validate_contracted_day(0).is_err());
        assert!(validate_contracted_day(DAY_MINUTES + 1).is_err());
    }

    /// Overtime = regular beyond the FTE-scaled day + explicit
    /// overtime; never negative.
    #[test]
    fn overtime_derivation() {
        let day = CONTRACTED_DAY_MINUTES;
        assert_eq!(overtime_minutes(450, 0, 100, day), Some(0));
        assert_eq!(overtime_minutes(510, 0, 100, day), Some(60));
        assert_eq!(overtime_minutes(300, 0, 50, day), Some(75)); // 225 contracted at 0.5 FTE
        assert_eq!(overtime_minutes(200, 30, 100, day), Some(30)); // under contract + explicit
        assert_eq!(overtime_minutes(500, -10, 100, day), Some(50)); // junk explicit ignored
        // An 8-hour day: 510 minutes is 30 over, not 60.
        assert_eq!(overtime_minutes(510, 0, 100, 480), Some(30));
        // An unknown contracted day, or a total that does not fit, is unknown.
        assert_eq!(overtime_minutes(510, 0, 150, day), None);
        assert_eq!(overtime_minutes(i32::MAX, i32::MAX, 100, day), None);
        // A difference below the type's minimum is negative, so no overtime.
        assert_eq!(overtime_minutes(i32::MIN, 0, 100, day), Some(0));
    }

    /// Half-open windows: back-to-back shifts do NOT overlap;
    /// containment and partial overlap do.
    #[test]
    fn window_overlap() {
        assert!(!windows_overlap(t(8), t(16), t(16), t(23)));
        assert!(windows_overlap(t(8), t(16), t(15), t(23)));
        assert!(windows_overlap(t(8), t(20), t(9), t(10)));
        assert!(!windows_overlap(t(8), t(9), t(10), t(11)));
    }
}
