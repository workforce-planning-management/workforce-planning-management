//! Statutory overtime as bands (WPM-R219, WPM-D157, WPM-D162). DB-free and clock-free.
//!
//! Contractual overtime (minutes beyond the contracted day, [`super::workforce::overtime_minutes`]) is a different thing and stays as it
//! is. Here a rule set is a list of **bands**: a period (day, week or month), a threshold in minutes and a multiplier in basis
//! points. A minute worked past a band's threshold in its period is paid at that band's multiplier. Where bands overlap, the rule set
//! says whether the highest multiplier applies ([`Stacking::Highest`], no pyramiding) or the premiums add ([`Stacking::Add`]).
//!
//! **Whether minutes past a daily band also count towards the week** is the law of the place, and places differ (WPM-D276). It is a
//! stated fact, [`Rules::daily_counts`]; where a daily and a longer band are both set and nobody stated it, nothing is derived.
//!
//! **Exemption is a recorded fact, never inferred** from a role's duties: an exempt post has nothing to derive, and an unrecorded status
//! is `Unknown`, never "no overtime". No rule set configured says so ([`Outcome::NoLimitConfigured`]). The figures here are
//! parameters a deployer enters; none is built in. Pay uses the base hourly rate as the regular rate, and says so.

use jiff::civil::Date;
use std::collections::BTreeMap;

/// Basis points in 100 percent: the regular rate.
pub const REGULAR_BP: u32 = 10_000;

/// The premium a multiplier at or below the regular rate adds when premiums stack: none.
const NO_EXTRA_BP: u32 = 0;

/// The most minutes in a day.
const DAY: u32 = 1_440;

/// Why nothing is derived where a daily and a weekly (or monthly) band are both set and nobody stated whether the minutes past the daily
/// one also count towards the longer one.
pub const DAILY_COUNTS_NOT_STATED: &str = "daily_counts_not_stated";

/// The period a band's threshold is counted over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    /// Minutes worked that day.
    Day,
    /// Minutes worked that week.
    Week,
    /// Minutes worked that month (the minutes before the week are an argument).
    Month,
}

/// One band: minutes past `threshold_minutes` in `period` are paid at `multiplier_bp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Band {
    /// What the threshold is counted over.
    pub period: Period,
    /// Minutes in the period before the band starts.
    pub threshold_minutes: u32,
    /// The pay multiplier in basis points (15000 is one and a half times).
    pub multiplier_bp: u32,
}

/// What kind of day a minute was worked on. A public holiday outranks a rest day that falls on the same date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DayKind {
    /// An ordinary working day.
    #[default]
    Ordinary,
    /// The worker's weekly rest day (the jurisdiction's weekend).
    Rest,
    /// A public holiday of the worker's place of work.
    Holiday,
}

/// The multipliers for work on a rest day or a holiday, each in basis points; `None` is not configured (the day pays as any other).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Kinds {
    /// Every minute worked on a rest day.
    pub rest_day_bp: Option<u32>,
    /// Every minute worked on a public holiday.
    pub holiday_bp: Option<u32>,
}

impl Kinds {
    fn bp(self, kind: DayKind) -> Option<u32> {
        match kind {
            DayKind::Ordinary => None,
            DayKind::Rest => self.rest_day_bp,
            DayKind::Holiday => self.holiday_bp,
        }
    }
}

/// How overlapping bands combine for one minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stacking {
    /// The highest multiplier of the bands that apply: no pyramiding.
    #[default]
    Highest,
    /// The premiums (each multiplier less the regular rate) add.
    Add,
}

/// A configured rule set.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rules {
    /// The bands. Empty means no limit is configured.
    pub bands: Vec<Band>,
    /// How overlapping bands combine.
    pub stacking: Stacking,
    /// Whether minutes past a daily band also count towards a weekly or monthly band's threshold; `None` where nobody stated it.
    pub daily_counts: Option<bool>,
    /// The multipliers for a rest day and a holiday. They combine with the bands as another band would.
    pub kinds: Kinds,
}

impl Rules {
    /// Whether a daily and a longer band are both set and nobody stated how the one counts towards the other.
    fn lacks_daily_counts(&self) -> bool {
        self.daily_counts.is_none()
            && self.bands.iter().any(|b| b.period == Period::Day)
            && self.bands.iter().any(|b| b.period != Period::Day)
    }

    /// Whether the minute at `day_pos` of a day counts towards the week and the month: every minute does, unless the rules leave out
    /// those past a daily band and this is one.
    fn counts_beyond_the_day(&self, day_pos: u32) -> bool {
        self.daily_counts != Some(false)
            || !self
                .bands
                .iter()
                .any(|b| b.period == Period::Day && day_pos > b.threshold_minutes)
    }
}

/// Read a bands setting: each name is `period:threshold_minutes:multiplier_bp`, and the one name `none` is no bands. A name that does not
/// read is an error naming it, never skipped (a skipped band would pay too little).
///
/// # Errors
/// A name that is not `period:minutes:bp` with a known period, whole numbers, a threshold of at most a month and a multiplier above
/// the regular rate (and at most 1000 percent).
pub fn parse_premiums(names: &[String]) -> Result<Vec<Band>, String> {
    if matches!(names, [only] if only == "none") {
        return Ok(Vec::new());
    }
    names
        .iter()
        .map(|n| {
            let bad = || format!("{n:?} is not period:threshold_minutes:multiplier_bp");
            let mut parts = n.split(':');
            let (Some(p), Some(t), Some(m), None) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                return Err(bad());
            };
            let period = match p {
                "day" => Period::Day,
                "week" => Period::Week,
                "month" => Period::Month,
                _ => return Err(bad()),
            };
            let threshold_minutes: u32 = t.parse().map_err(|_| bad())?;
            let multiplier_bp: u32 = m.parse().map_err(|_| bad())?;
            if threshold_minutes > 44_640 || multiplier_bp <= REGULAR_BP || multiplier_bp > 100_000
            {
                return Err(bad());
            }
            Ok(Band {
                period,
                threshold_minutes,
                multiplier_bp,
            })
        })
        .collect()
}

/// The recorded exemption of a post: a human's entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Recorded as exempt.
    Exempt,
    /// Recorded as not exempt.
    NonExempt,
    /// Nobody recorded it.
    Unknown,
}

impl Status {
    /// The stored name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Exempt => "exempt",
            Status::NonExempt => "non_exempt",
            Status::Unknown => "unknown",
        }
    }

    /// Read a stored or submitted name; anything else is `None`, never a guess.
    #[must_use]
    pub fn parse(name: &str) -> Option<Status> {
        [Status::Exempt, Status::NonExempt, Status::Unknown]
            .into_iter()
            .find(|s| s.as_str() == name)
    }
}

/// Group worked minutes by week, each week's days in date order, with a week starting on ISO weekday `week_start` (1 Monday to 7
/// Sunday; anything else is read as Monday). Days with no entry are left out, which does not change a derivation. `None` when a
/// week's first day falls before the earliest date there is, which is unknown, not a shorter week.
#[must_use]
pub fn weeks(days: &BTreeMap<Date, u32>, week_start: u32) -> Option<Vec<Vec<u32>>> {
    Some(
        weeks_with(days, week_start, |_| DayKind::Ordinary)?
            .into_iter()
            .map(|week| week.into_iter().map(|(m, _)| m).collect())
            .collect(),
    )
}

/// The ISO weekday a week starts on: 1 Monday to 7 Sunday, anything else is Monday.
fn week_start_day(week_start: u32) -> i64 {
    i64::from(if (1..=7).contains(&week_start) {
        week_start
    } else {
        1
    })
}

/// The first day of the week holding `date`, or `None` when it falls before the earliest date there is.
fn week_beginning(date: Date, start: i64) -> Option<Date> {
    let back = i64::from(date.weekday().to_monday_one_offset())
        .checked_sub(start)?
        .rem_euclid(7);
    date.checked_sub(crate::dates::days(back)).ok()
}

/// [`weeks`] with each day's kind, given by `kind_of`.
#[must_use]
pub fn weeks_with(
    days: &BTreeMap<Date, u32>,
    week_start: u32,
    kind_of: impl Fn(Date) -> DayKind,
) -> Option<Vec<Vec<(u32, DayKind)>>> {
    let start = week_start_day(week_start);
    let mut by_week: BTreeMap<Date, Vec<(u32, DayKind)>> = BTreeMap::new();
    for (date, minutes) in days {
        let first = week_beginning(*date, start)?;
        by_week
            .entry(first)
            .or_default()
            .push((*minutes, kind_of(*date)));
    }
    Some(by_week.into_values().collect())
}

/// The days of the weeks that **begin** on or after `from` and on or before `to`, whole weeks only. A week counts toward the month or
/// year in which it begins, so a week is never split between two (WPM-T426). `week_start` is read as for [`weeks`]. `None` as for
/// [`weeks`].
#[must_use]
pub fn weeks_beginning_between(
    days: &BTreeMap<Date, u32>,
    week_start: u32,
    from: Date,
    to: Date,
) -> Option<BTreeMap<Date, u32>> {
    let start = week_start_day(week_start);
    let mut kept = BTreeMap::new();
    for (date, minutes) in days {
        let first = week_beginning(*date, start)?;
        if first >= from && first <= to {
            kept.insert(*date, *minutes);
        }
    }
    Some(kept)
}

/// The derivation for what was worked from `from` on, in weeks that may have begun before it (WPM-D169): the earlier days of such a
/// week count towards its thresholds, and what they earned is left to the period that holds them. `days` may reach further back than
/// the week holding `from`; earlier weeks are ignored. Two periods that meet therefore share a split week's minutes exactly once.
#[must_use]
pub fn derive_from(
    status: Status,
    rules: &Rules,
    days: &BTreeMap<Date, u32>,
    week_start: u32,
    from: Date,
    kind_of: impl Fn(Date) -> DayKind,
) -> Outcome {
    let Some(first) = week_beginning(from, week_start_day(week_start)) else {
        return Outcome::NotDerived("date_out_of_range");
    };
    let derive_days = |days: &BTreeMap<Date, u32>| {
        weeks_with(days, week_start, &kind_of)
            .map_or(Outcome::NotDerived("date_out_of_range"), |weeks| {
                derive_period_kinds(status, rules, &weeks)
            })
    };
    let touched: BTreeMap<Date, u32> = days.range(first..).map(|(d, m)| (*d, *m)).collect();
    let earlier: BTreeMap<Date, u32> = touched.range(..from).map(|(d, m)| (*d, *m)).collect();
    match (derive_days(&touched), derive_days(&earlier)) {
        (Outcome::Derived(mut whole), Outcome::Derived(before)) => {
            for (bp, minutes) in before.minutes_at {
                let slot = whole.minutes_at.entry(bp).or_insert(0);
                // A minute's multiplier depends only on what came before it, so the earlier days are a part of the whole.
                let Some(left) = slot.checked_sub(minutes) else {
                    return Outcome::NotDerived("overflow");
                };
                *slot = left;
            }
            whole.minutes_at.retain(|_, minutes| *minutes > 0);
            Outcome::Derived(whole)
        }
        (Outcome::Derived(_), other) | (other, _) => other,
    }
}

/// Whether `minutes` is past a cap: `Some(true)` over, `Some(false)` at or under, `None` where no cap is configured (never "fine").
#[must_use]
pub fn over_cap(minutes: u32, cap_minutes: Option<i64>) -> Option<bool> {
    cap_minutes.map(|cap| i64::from(minutes) > cap)
}

/// Derive a run's period: each week on its own, the minutes at each multiplier added up. A monthly band is not derived across weeks
/// here (it needs the month's earlier minutes), so it says so rather than leaving it out.
#[must_use]
pub fn derive_period(status: Status, rules: &Rules, weeks: &[Vec<u32>]) -> Outcome {
    let weeks: Vec<Vec<(u32, DayKind)>> = weeks
        .iter()
        .map(|w| w.iter().map(|m| (*m, DayKind::Ordinary)).collect())
        .collect();
    derive_period_kinds(status, rules, &weeks)
}

/// [`derive_period`] with the kind of each day.
#[must_use]
pub fn derive_period_kinds(
    status: Status,
    rules: &Rules,
    weeks: &[Vec<(u32, DayKind)>],
) -> Outcome {
    if status == Status::NonExempt && rules.bands.iter().any(|b| b.period == Period::Month) {
        return Outcome::NotDerived("monthly_band");
    }
    // The status and the rules decide first; only a derivable post has weeks to add up.
    if !matches!(derive_kinds(status, rules, &[], 0), Outcome::Derived(_)) {
        return derive_kinds(status, rules, &[], 0);
    }
    let total = || -> Option<BTreeMap<u32, u32>> {
        let mut total: BTreeMap<u32, u32> = BTreeMap::new();
        for week in weeks {
            // The status and rules were settled above, so a week that does not derive is an overflow.
            let Outcome::Derived(d) = derive_kinds(status, rules, week, 0) else {
                return None;
            };
            for (bp, m) in d.minutes_at {
                let slot = total.entry(bp).or_insert(0);
                *slot = slot.checked_add(m)?;
            }
        }
        Some(total)
    };
    total().map_or(Outcome::NotDerived("overflow"), |minutes_at| {
        Outcome::Derived(Derived { minutes_at })
    })
}

/// Whether an exempt post's weekly salary is below the configured weekly floor: `Some(true)` below, `Some(false)` at or above, `None`
/// with no floor configured (not "fine") or an FTE outside 0 to 100 (not trusted, not clamped: RCA-INT-6). Advisory; it never classifies a role from its duties (WPM-D157).
#[must_use]
pub fn exempt_below_floor(
    annual_salary_minor: i64,
    fte_percent: i32,
    floor_weekly_minor: Option<i64>,
) -> Option<bool> {
    let floor = floor_weekly_minor?;
    if !(0_i32..=100_i32).contains(&fte_percent) {
        return None;
    }
    let weekly = i128::from(annual_salary_minor)
        .checked_mul(i128::from(fte_percent))?
        .checked_div(100)?
        .checked_div(52)?;
    Some(weekly < i128::from(floor))
}

/// What the derivation comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The post is recorded as exempt: nothing to derive.
    Exempt,
    /// The status is not recorded: not "no overtime".
    Unknown,
    /// No bands are configured: no limit to apply.
    NoLimitConfigured,
    /// Minutes by multiplier (basis points), the regular rate included.
    Derived(Derived),
    /// A rule this derivation does not do yet, with the reason; never read as no overtime.
    NotDerived(&'static str),
}

/// Minutes by effective multiplier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Derived {
    /// Minutes at each effective multiplier in basis points, regular rate included; ascending.
    pub minutes_at: BTreeMap<u32, u32>,
}

impl Derived {
    /// Minutes paid above the regular rate; `None` when they do not fit a `u32` (RCA-AGG-1).
    #[must_use]
    pub fn overtime_minutes(&self) -> Option<u32> {
        self.minutes_at
            .iter()
            .filter(|(bp, _)| **bp > REGULAR_BP)
            .try_fold(0_u32, |total, (_, m)| total.checked_add(*m))
    }

    /// The premium pay in minor units: the extra over the regular rate, where `rate_minor` is the base pay for `per_minutes` minutes
    /// (an hourly rate is 60; a monthly base is the minutes in a month), rounded half up once at the end. `None` when the
    /// arithmetic would overflow or `per_minutes` is not positive, never a wrong figure.
    #[must_use]
    pub fn premium_minor(&self, rate_minor: i64, per_minutes: i64) -> Option<i64> {
        if per_minutes <= 0 {
            return None;
        }
        let mut total: i128 = 0;
        for (bp, minutes) in &self.minutes_at {
            let extra = i128::from(*bp).checked_sub(i128::from(REGULAR_BP))?;
            total = i128::from(*minutes)
                .checked_mul(i128::from(rate_minor))?
                .checked_mul(extra)?
                .checked_add(total)?;
        }
        let unit = i128::from(per_minutes).checked_mul(i128::from(REGULAR_BP))?;
        let rounded = total
            .checked_mul(2)?
            .checked_add(unit.checked_mul(total.signum())?)?
            .checked_div(unit.checked_mul(2)?)?;
        i64::try_from(rounded).ok()
    }
}

/// The multiplier in basis points, or `None` when stacked bands overflow a `u32`.
fn multiplier(
    rules: &Rules,
    day_pos: u32,
    week_pos: u32,
    month_pos: u32,
    kind: DayKind,
) -> Option<u32> {
    let mut hits = rules
        .bands
        .iter()
        .filter(|b| {
            let pos = match b.period {
                Period::Day => day_pos,
                Period::Week => week_pos,
                Period::Month => month_pos,
            };
            pos > b.threshold_minutes
        })
        .map(|b| b.multiplier_bp)
        .chain(rules.kinds.bp(kind));
    match rules.stacking {
        Stacking::Highest => Some(hits.max().unwrap_or(REGULAR_BP).max(REGULAR_BP)),
        Stacking::Add => hits.try_fold(REGULAR_BP, |total, bp| {
            // A multiplier at or below the regular rate adds no premium (the doc on `Stacking::Add`): the extra is `NO_EXTRA_BP`.
            total.checked_add(bp.checked_sub(REGULAR_BP).unwrap_or(NO_EXTRA_BP))
        }),
    }
}

/// Derive one week. `days` are the minutes worked each day, in order (a day is capped at 1440). `month_before_minutes` is what the
/// person had worked earlier in the same month before this week, for a monthly band. Every day is read as an ordinary one; see
/// [`derive_kinds`].
#[must_use]
pub fn derive(status: Status, rules: &Rules, days: &[u32], month_before_minutes: u32) -> Outcome {
    let days: Vec<(u32, DayKind)> = days.iter().map(|m| (*m, DayKind::Ordinary)).collect();
    derive_kinds(status, rules, &days, month_before_minutes)
}

/// [`derive()`] with the kind of each day, so a rest day or a holiday is paid at its own multiplier where the rules set one.
#[must_use]
pub fn derive_kinds(
    status: Status,
    rules: &Rules,
    days: &[(u32, DayKind)],
    month_before_minutes: u32,
) -> Outcome {
    match status {
        Status::Exempt => return Outcome::Exempt,
        Status::Unknown => return Outcome::Unknown,
        Status::NonExempt => {}
    }
    if rules.bands.is_empty() && rules.kinds == Kinds::default() {
        return Outcome::NoLimitConfigured;
    }
    if rules.lacks_daily_counts() {
        return Outcome::NotDerived(DAILY_COUNTS_NOT_STATED);
    }
    minutes_at_each(rules, days, month_before_minutes)
        .map_or(Outcome::NotDerived("overflow"), |minutes_at| {
            Outcome::Derived(Derived { minutes_at })
        })
}

/// The minutes at each multiplier, or `None` when a count or a multiplier does not fit a `u32`.
fn minutes_at_each(
    rules: &Rules,
    days: &[(u32, DayKind)],
    month_before_minutes: u32,
) -> Option<BTreeMap<u32, u32>> {
    let mut minutes_at: BTreeMap<u32, u32> = BTreeMap::new();
    // The minutes of the week so far that count towards it.
    let mut counted: u32 = 0;
    for (worked, kind) in days {
        for day_pos in 1..=(*worked).min(DAY) {
            // This minute's place in the week. One that does not count is still past the week's threshold where the others filled it.
            let week_pos = counted.checked_add(1)?;
            if rules.counts_beyond_the_day(day_pos) {
                counted = week_pos;
            }
            let bp = multiplier(
                rules,
                day_pos,
                week_pos,
                month_before_minutes.checked_add(week_pos)?,
                *kind,
            )?;
            let slot = minutes_at.entry(bp).or_insert(0);
            *slot = slot.checked_add(1)?;
        }
    }
    Some(minutes_at)
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: u32 = 60;

    /// Wherever a week is cut, for every first day of the week and with daily and weekly bands that overlap, the two periods' minutes
    /// add up to the undivided week's.
    #[test]
    fn a_week_cut_between_two_periods_is_counted_once() {
        let rules = Rules {
            bands: vec![band(Period::Day, 8, 12_500), band(Period::Week, 40, 15_000)],
            stacking: Stacking::Highest,
            daily_counts: Some(true),
            kinds: Kinds::default(),
        };
        let first = jiff::civil::date(2026, 7, 20);
        let on = |n: i64| first.checked_add(crate::dates::days(n)).unwrap();
        let worked: BTreeMap<Date, u32> = (0..21_u32)
            .map(|n| (on(i64::from(n)), 4 * H + (n % 5) * 2 * H))
            .collect();
        let at = |outcome: Outcome| match outcome {
            Outcome::Derived(d) => d.minutes_at,
            other => panic!("{other:?}"),
        };
        let of = |days: &BTreeMap<Date, u32>, week_start: u32, from: Date| {
            at(derive_from(
                Status::NonExempt,
                &rules,
                days,
                week_start,
                from,
                |_| DayKind::Ordinary,
            ))
        };
        for week_start in 1..=7 {
            for cut in 7..14 {
                let cut = on(cut);
                let whole = of(&worked, week_start, on(7));
                let before: BTreeMap<Date, u32> =
                    worked.range(..cut).map(|(d, m)| (*d, *m)).collect();
                let mut both = if cut == on(7) {
                    BTreeMap::new()
                } else {
                    of(&before, week_start, on(7))
                };
                for (bp, minutes) in of(&worked, week_start, cut) {
                    *both.entry(bp).or_insert(0) += minutes;
                }
                assert_eq!(both, whole, "week starting {week_start}, cut at {cut}");
            }
        }
    }

    /// The cut weeks above compare one derivation with another; this states the figures. Monday to Friday of ten hours against
    /// a 40-hour week: all ten premium hours fall after Wednesday, so a period starting then holds them. A band earned only on
    /// the earlier days is left out rather than listed as nothing.
    #[test]
    fn a_split_week_gives_the_later_period_its_own_premium() {
        let monday = jiff::civil::date(2026, 7, 20);
        let on = |n: i64| monday.checked_add(crate::dates::days(n)).unwrap();
        let derive = |band_of: Band, worked: &[u32], from: Date| {
            let rules = Rules {
                bands: vec![band_of],
                stacking: Stacking::Highest,
                daily_counts: Some(true),
                kinds: Kinds::default(),
            };
            let days: BTreeMap<Date, u32> = (0..).zip(worked).map(|(n, m)| (on(n), *m)).collect();
            match derive_from(Status::NonExempt, &rules, &days, 1, from, |_| {
                DayKind::Ordinary
            }) {
                Outcome::Derived(d) => d.minutes_at,
                other => panic!("{other:?}"),
            }
        };
        let weekly = derive(band(Period::Week, 40, 15_000), &[10 * H; 5], on(2));
        assert_eq!(weekly.get(&15_000), Some(&(10 * H)));
        let daily = derive(band(Period::Day, 8, 12_500), &[12 * H, 8 * H], on(1));
        assert_eq!(daily.get(&12_500), None);
    }

    fn band(period: Period, hours: u32, bp: u32) -> Band {
        Band {
            period,
            threshold_minutes: hours * H,
            multiplier_bp: bp,
        }
    }

    fn weekly40() -> Rules {
        Rules {
            bands: vec![band(Period::Week, 40, 15_000)],
            stacking: Stacking::Highest,
            daily_counts: Some(true),
            kinds: Kinds::default(),
        }
    }

    #[test]
    fn a_multiplier_below_the_regular_rate_adds_no_premium_when_stacking() {
        let rules = Rules {
            bands: Vec::new(),
            stacking: Stacking::Add,
            daily_counts: Some(true),
            kinds: Kinds {
                rest_day_bp: Some(5_000),
                holiday_bp: None,
            },
        };
        assert_eq!(multiplier(&rules, 0, 0, 0, DayKind::Rest), Some(REGULAR_BP));
    }

    #[test]
    fn overtime_minutes_that_do_not_fit_are_unknown_and_an_odd_fte_is_not_clamped() {
        let at = |bp: u32, m: u32| (bp, m);
        let too_many = Derived {
            minutes_at: BTreeMap::from([at(15_000, u32::MAX), at(20_000, 1)]),
        };
        assert_eq!(too_many.overtime_minutes(), None);
        let few = Derived {
            minutes_at: BTreeMap::from([at(REGULAR_BP, 100), at(15_000, 30), at(20_000, 5)]),
        };
        assert_eq!(few.overtime_minutes(), Some(35));
        assert_eq!(exempt_below_floor(5_200_000, 101, Some(1)), None);
        assert_eq!(exempt_below_floor(5_200_000, -1, Some(1)), None);
        assert_eq!(exempt_below_floor(i64::MAX, 100, Some(1)), Some(false));
        assert_eq!(exempt_below_floor(5_200, 100, Some(101)), Some(true));
    }

    fn derived(o: Outcome) -> Derived {
        match o {
            Outcome::Derived(d) => d,
            other => panic!("expected a derivation, got {other:?}"),
        }
    }

    #[test]
    fn a_forty_hour_week_has_no_overtime_and_a_forty_five_hour_week_has_five_hours() {
        let d = derived(derive(Status::NonExempt, &weekly40(), &[8 * H; 5], 0));
        assert_eq!(d.overtime_minutes(), Some(0));
        let d = derived(derive(Status::NonExempt, &weekly40(), &[9 * H; 5], 0));
        assert_eq!(d.overtime_minutes(), Some(5 * H));
        assert_eq!(d.minutes_at[&REGULAR_BP], 40 * H);
        assert_eq!(d.minutes_at[&15_000], 5 * H);
    }

    #[test]
    fn a_daily_band_pays_the_long_day_and_a_double_time_band_pays_more() {
        let rules = Rules {
            bands: vec![band(Period::Day, 8, 15_000), band(Period::Day, 12, 20_000)],
            stacking: Stacking::Highest,
            daily_counts: Some(true),
            kinds: Kinds::default(),
        };
        let eight = derived(derive(Status::NonExempt, &rules, &[8 * H], 0));
        assert_eq!(
            eight.overtime_minutes(),
            Some(0),
            "an 8-hour day is not overtime"
        );
        let twelve = derived(derive(Status::NonExempt, &rules, &[12 * H], 0));
        assert_eq!(twelve.minutes_at[&15_000], 4 * H);
        assert!(
            !twelve.minutes_at.contains_key(&20_000),
            "12 hours is not past 12"
        );
        let fourteen = derived(derive(Status::NonExempt, &rules, &[14 * H], 0));
        assert_eq!(fourteen.minutes_at[&15_000], 4 * H);
        assert_eq!(
            fourteen.minutes_at[&20_000],
            2 * H,
            "the hours past twelve are double"
        );
    }

    #[test]
    fn overlapping_bands_do_not_pyramid_unless_the_rules_say_to_add() {
        let bands = vec![band(Period::Day, 8, 15_000), band(Period::Week, 40, 15_000)];
        let days = [10 * H; 5]; // 50 hours: 10 are past 40, 10 are past 8 in a day
        let highest = derived(derive(
            Status::NonExempt,
            &Rules {
                bands: bands.clone(),
                stacking: Stacking::Highest,
                daily_counts: Some(true),
                kinds: Kinds::default(),
            },
            &days,
            0,
        ));
        assert_eq!(highest.minutes_at.get(&20_000), None, "no pyramiding");
        assert_eq!(
            highest.overtime_minutes(),
            Some(18 * H),
            "two hours a day past eight on four days, and all ten of the last day past forty"
        );
        let add = derived(derive(
            Status::NonExempt,
            &Rules {
                bands,
                stacking: Stacking::Add,
                daily_counts: Some(true),
                kinds: Kinds::default(),
            },
            &days,
            0,
        ));
        assert_eq!(
            add.minutes_at[&20_000],
            2 * H,
            "only the last day's two hours past eight are also past forty"
        );
    }

    #[test]
    fn daily_overtime_counts_towards_the_week_only_where_the_rules_say_so() {
        let rules = |daily_counts| Rules {
            bands: vec![band(Period::Day, 8, 12_500), band(Period::Week, 40, 15_000)],
            stacking: Stacking::Highest,
            kinds: Kinds::default(),
            daily_counts,
        };
        let at = |daily_counts, days: &[u32]| {
            derived(derive(Status::NonExempt, &rules(daily_counts), days, 0)).minutes_at
        };
        // Five days of ten hours. Counted twice, the whole last day is past forty; counted once, only its last two hours are.
        let five = [10 * H; 5];
        assert_eq!(
            at(Some(true), &five),
            BTreeMap::from([(REGULAR_BP, 32 * H), (12_500, 8 * H), (15_000, 10 * H)])
        );
        assert_eq!(
            at(Some(false), &five),
            BTreeMap::from([(REGULAR_BP, 40 * H), (12_500, 8 * H), (15_000, 2 * H)])
        );
        // A sixth day is past forty in full either way.
        let six = [10 * H; 6];
        assert_eq!(at(Some(false), &six)[&15_000], 12 * H);
        // A week with no long day is the same either way.
        let level = [8 * H; 6];
        assert_eq!(at(Some(true), &level), at(Some(false), &level));
        // Nobody stated it: not derived, and never one of the two. An exempt post and one band alone do not need it.
        assert_eq!(
            derive(Status::NonExempt, &rules(None), &five, 0),
            Outcome::NotDerived(DAILY_COUNTS_NOT_STATED)
        );
        assert_eq!(
            derive_period(Status::NonExempt, &rules(None), &[five.to_vec()]),
            Outcome::NotDerived(DAILY_COUNTS_NOT_STATED)
        );
        assert_eq!(
            derive(Status::Exempt, &rules(None), &five, 0),
            Outcome::Exempt
        );
        for alone in [band(Period::Day, 8, 12_500), band(Period::Week, 40, 15_000)] {
            let one = Rules {
                bands: vec![alone],
                ..rules(None)
            };
            assert!(matches!(
                derive(Status::NonExempt, &one, &five, 0),
                Outcome::Derived(_)
            ));
        }
    }

    #[test]
    fn a_monthly_band_counts_from_what_was_worked_earlier_in_the_month() {
        let rules = Rules {
            bands: vec![band(Period::Month, 100, 15_000)],
            stacking: Stacking::Highest,
            daily_counts: Some(true),
            kinds: Kinds::default(),
        };
        let d = derived(derive(Status::NonExempt, &rules, &[8 * H; 5], 80 * H));
        assert_eq!(
            d.overtime_minutes(),
            Some(20 * H),
            "20 hours past 100 in the month"
        );
    }

    #[test]
    fn an_exempt_post_an_unrecorded_status_and_no_rules_are_each_said_not_zero() {
        assert_eq!(
            derive(Status::Exempt, &weekly40(), &[12 * H; 5], 0),
            Outcome::Exempt
        );
        assert_eq!(
            derive(Status::Unknown, &weekly40(), &[12 * H; 5], 0),
            Outcome::Unknown
        );
        let none = Rules {
            bands: vec![],
            stacking: Stacking::Highest,
            daily_counts: Some(true),
            kinds: Kinds::default(),
        };
        assert_eq!(
            derive(Status::NonExempt, &none, &[12 * H; 5], 0),
            Outcome::NoLimitConfigured
        );
    }

    #[test]
    fn a_band_below_the_regular_rate_never_lowers_pay() {
        let rules = Rules {
            bands: vec![band(Period::Week, 1, 5_000)],
            stacking: Stacking::Highest,
            daily_counts: Some(true),
            kinds: Kinds::default(),
        };
        let d = derived(derive(Status::NonExempt, &rules, &[2 * H], 0));
        assert_eq!(
            d.minutes_at.keys().copied().collect::<Vec<_>>(),
            vec![REGULAR_BP]
        );
    }

    #[test]
    fn a_status_name_reads_back_and_a_stray_one_is_refused() {
        for s in [Status::Exempt, Status::NonExempt, Status::Unknown] {
            assert_eq!(Status::parse(s.as_str()), Some(s));
        }
        assert_eq!(Status::parse("Exempt"), None);
        assert_eq!(Status::parse(""), None);
    }

    #[test]
    fn bands_read_from_names_and_a_bad_name_is_an_error_not_a_skipped_band() {
        let ok = parse_premiums(&["day:480:15000".into(), "week:2400:15000".into()]).unwrap();
        assert_eq!(
            ok,
            vec![band(Period::Day, 8, 15_000), band(Period::Week, 40, 15_000)]
        );
        assert_eq!(parse_premiums(&["none".into()]).unwrap(), vec![]);
        for bad in [
            "day:480",
            "year:480:15000",
            "day:x:15000",
            "day:480:10000",
            "day:480:15000:1",
            "day:99999:15000",
            "day:480:100001",
            "",
        ] {
            assert!(parse_premiums(&[bad.to_string()]).is_err(), "{bad:?}");
        }
        assert!(
            parse_premiums(&["day:480:15000".into(), "oops".into()]).is_err(),
            "one bad name fails them all"
        );
    }

    #[test]
    fn days_group_into_weeks_that_start_where_the_calendar_says() {
        let d = |day| crate::dates::ymd(2026, 11, day).unwrap();
        // 2026-11-01 is a Sunday. Monday weeks: {1} then {2..4}; Sunday weeks: {1..4}.
        let days = BTreeMap::from([(d(1), 60), (d(2), 120), (d(4), 180)]);
        assert_eq!(weeks(&days, 1), Some(vec![vec![60], vec![120, 180]]));
        assert_eq!(weeks(&days, 7), Some(vec![vec![60, 120, 180]]));
        assert_eq!(weeks(&days, 0), weeks(&days, 1), "a stray start is Monday");
    }

    #[test]
    fn a_period_adds_its_weeks_and_a_monthly_band_says_it_is_not_derived() {
        let two = vec![vec![9 * H; 5], vec![9 * H; 5]];
        let d = derived(derive_period(Status::NonExempt, &weekly40(), &two));
        assert_eq!(
            d.overtime_minutes(),
            Some(10 * H),
            "five hours past forty in each week"
        );
        let monthly = Rules {
            bands: vec![band(Period::Month, 100, 15_000)],
            stacking: Stacking::Highest,
            daily_counts: Some(true),
            kinds: Kinds::default(),
        };
        assert_eq!(
            derive_period(Status::NonExempt, &monthly, &two),
            Outcome::NotDerived("monthly_band")
        );
        assert_eq!(
            derive_period(Status::Exempt, &monthly, &two),
            Outcome::Exempt
        );
        assert_eq!(
            derive_period(Status::Unknown, &weekly40(), &two),
            Outcome::Unknown
        );
        let nothing = derived(derive_period(Status::NonExempt, &weekly40(), &[]));
        assert_eq!(nothing.overtime_minutes(), Some(0));
    }

    #[test]
    fn an_exempt_salary_is_compared_with_the_weekly_floor_and_no_floor_is_not_fine() {
        // 52,000.00 a year is 1,000.00 a week.
        assert_eq!(
            exempt_below_floor(5_200_000, 100, Some(100_000)),
            Some(false),
            "at the floor"
        );
        assert_eq!(
            exempt_below_floor(5_200_000, 100, Some(100_001)),
            Some(true)
        );
        assert_eq!(
            exempt_below_floor(5_200_000, 50, Some(100_000)),
            Some(true),
            "half time halves the week"
        );
        assert_eq!(exempt_below_floor(5_200_000, 100, None), None);
    }

    #[test]
    fn a_day_is_capped_at_the_minutes_in_it() {
        let d = derived(derive(Status::NonExempt, &weekly40(), &[5_000], 0));
        assert_eq!(
            d.minutes_at
                .values()
                .try_fold(0_u32, |total, n| total.checked_add(*n))
                .unwrap(),
            1_440
        );
    }

    #[test]
    fn the_premium_is_the_extra_over_the_regular_rate_rounded_once() {
        // 5 hours at one and a half times on 20.00 an hour: 5 * 20.00 * 0.5 = 50.00.
        let d = derived(derive(Status::NonExempt, &weekly40(), &[9 * H; 5], 0));
        assert_eq!(d.premium_minor(2_000, 60), Some(5_000));
        // One minute at 150% on 20.01 an hour: 2001 * 0.5 / 60 = 16.675 -> 17.
        let one = Derived {
            minutes_at: BTreeMap::from([(15_000, 1)]),
        };
        assert_eq!(one.premium_minor(2_001, 60), Some(17));
        let huge = Derived {
            minutes_at: BTreeMap::from([(15_000, u32::MAX)]),
        };
        assert_eq!(
            huge.premium_minor(i64::MAX, 60),
            None,
            "overflow is None, not a wrong figure"
        );
    }

    fn d(y: i32, m: u32, day: u32) -> Date {
        crate::dates::ymd(y, m, day).unwrap()
    }

    #[test]
    fn a_rest_day_and_a_holiday_pay_their_own_multiplier_and_an_ordinary_day_is_untouched() {
        let rules = Rules {
            bands: vec![band(Period::Week, 40, 15_000)],
            stacking: Stacking::Highest,
            daily_counts: Some(true),
            kinds: Kinds {
                rest_day_bp: Some(20_000),
                holiday_bp: Some(30_000),
            },
        };
        let days = [
            (8 * H, DayKind::Ordinary),
            (8 * H, DayKind::Rest),
            (8 * H, DayKind::Holiday),
        ];
        let d = derived(derive_kinds(Status::NonExempt, &rules, &days, 0));
        assert_eq!(d.minutes_at[&REGULAR_BP], 8 * H);
        assert_eq!(d.minutes_at[&20_000], 8 * H);
        assert_eq!(d.minutes_at[&30_000], 8 * H);
    }

    #[test]
    fn a_kind_with_no_multiplier_pays_as_an_ordinary_day() {
        let rules = Rules {
            bands: vec![band(Period::Day, 8, 15_000)],
            stacking: Stacking::Highest,
            daily_counts: Some(true),
            kinds: Kinds {
                rest_day_bp: None,
                holiday_bp: Some(20_000),
            },
        };
        let d = derived(derive_kinds(
            Status::NonExempt,
            &rules,
            &[(9 * H, DayKind::Rest)],
            0,
        ));
        assert_eq!(d.minutes_at[&REGULAR_BP], 8 * H);
        assert_eq!(d.minutes_at[&15_000], H);
    }

    #[test]
    fn where_premiums_add_a_holiday_adds_to_the_long_day_and_otherwise_the_highest_wins() {
        let kinds = Kinds {
            rest_day_bp: None,
            holiday_bp: Some(20_000),
        };
        let add = Rules {
            bands: vec![band(Period::Day, 8, 15_000)],
            stacking: Stacking::Add,
            daily_counts: Some(true),
            kinds,
        };
        let day = [(9 * H, DayKind::Holiday)];
        let got = derived(derive_kinds(Status::NonExempt, &add, &day, 0));
        assert_eq!(got.minutes_at[&20_000], 8 * H);
        assert_eq!(got.minutes_at[&25_000], H);
        let highest = Rules {
            stacking: Stacking::Highest,
            daily_counts: Some(true),
            ..add
        };
        let got = derived(derive_kinds(Status::NonExempt, &highest, &day, 0));
        assert_eq!(got.minutes_at[&20_000], 9 * H);
    }

    #[test]
    fn a_holiday_multiplier_alone_is_a_rule_set_but_nothing_at_all_is_not() {
        let only = Rules {
            kinds: Kinds {
                rest_day_bp: None,
                holiday_bp: Some(20_000),
            },
            ..Rules::default()
        };
        assert!(matches!(
            derive_kinds(Status::NonExempt, &only, &[(H, DayKind::Holiday)], 0),
            Outcome::Derived(_)
        ));
        assert_eq!(
            derive_kinds(
                Status::NonExempt,
                &Rules::default(),
                &[(H, DayKind::Holiday)],
                0
            ),
            Outcome::NoLimitConfigured
        );
    }

    #[test]
    fn weeks_with_labels_each_day_by_its_date() {
        let mut days = BTreeMap::new();
        days.insert(d(2026, 11, 2), 60); // Monday
        days.insert(d(2026, 11, 7), 120); // Saturday
        let weeks = weeks_with(&days, 1, |date| {
            if date.weekday().to_monday_one_offset() == 6 {
                DayKind::Rest
            } else {
                DayKind::Ordinary
            }
        });
        assert_eq!(
            weeks,
            Some(vec![vec![(60, DayKind::Ordinary), (120, DayKind::Rest)]])
        );
    }

    #[test]
    fn a_week_counts_toward_the_period_it_begins_in_and_is_never_split() {
        let mut days = BTreeMap::new();
        days.insert(d(2026, 6, 29), 60); // Monday, week begins in June
        days.insert(d(2026, 7, 2), 60); // Thursday of that same week
        days.insert(d(2026, 7, 6), 60); // Monday, week begins in July
        let july = weeks_beginning_between(&days, 1, d(2026, 7, 1), d(2026, 7, 31)).unwrap();
        assert_eq!(
            july.keys().copied().collect::<Vec<_>>(),
            vec![d(2026, 7, 6)]
        );
        let june = weeks_beginning_between(&days, 1, d(2026, 6, 1), d(2026, 6, 30)).unwrap();
        assert_eq!(june.len(), 2, "both days of the June week");
    }

    #[test]
    fn a_cap_is_over_only_past_it_and_unknown_with_none() {
        assert_eq!(over_cap(36 * H, Some(i64::from(36 * H))), Some(false));
        assert_eq!(over_cap(36 * H + 1, Some(i64::from(36 * H))), Some(true));
        assert_eq!(over_cap(5, None), None);
    }

    #[test]
    fn a_monthly_band_parses_a_bad_week_start_is_monday_and_no_minutes_has_no_premium() {
        let bands = parse_premiums(&["month:9000:15000".to_string()]).unwrap();
        assert_eq!(bands[0].period, Period::Month);
        let monday = crate::dates::ymd(2026, 3, 2).unwrap();
        let wednesday = crate::dates::ymd(2026, 3, 4).unwrap();
        let days: BTreeMap<Date, u32> = [(wednesday, 60)].into_iter().collect();
        assert_eq!(
            weeks_beginning_between(&days, 0, monday, monday),
            weeks_beginning_between(&days, 1, monday, monday),
            "a week start outside 1 to 7 is read as Monday"
        );
        let derived = Derived {
            minutes_at: BTreeMap::new(),
        };
        assert_eq!(derived.premium_minor(1_000, 0), None);
    }

    /// A week that begins before the earliest date there is has no start: unknown, not a shorter week.
    #[test]
    fn a_week_before_the_earliest_date_is_unknown() {
        let days: BTreeMap<Date, u32> = [(Date::MIN, 60)].into_iter().collect();
        assert!((1..=7).any(|start| weeks(&days, start).is_none()));
        assert!((1..=7).any(|start| weeks_with(&days, start, |_| DayKind::Ordinary).is_none()));
        assert!(
            (1..=7)
                .any(|start| weeks_beginning_between(&days, start, Date::MIN, Date::MAX).is_none())
        );
    }

    #[test]
    fn counts_and_multipliers_that_do_not_fit_are_not_derived_not_wrapped() {
        let rules = Rules {
            bands: vec![band(Period::Day, 0, 15_000)],
            kinds: Kinds::default(),
            stacking: Stacking::Highest,
            daily_counts: Some(true),
        };
        assert_eq!(
            derive(Status::NonExempt, &rules, &[1], u32::MAX),
            Outcome::NotDerived("overflow"),
            "the month's earlier minutes plus this week overflow"
        );
        let stacked = Rules {
            bands: vec![
                band(Period::Day, 0, u32::MAX),
                band(Period::Week, 0, u32::MAX),
            ],
            kinds: Kinds::default(),
            stacking: Stacking::Add,
            daily_counts: Some(true),
        };
        assert_eq!(
            derive(Status::NonExempt, &stacked, &[1], 0),
            Outcome::NotDerived("overflow"),
            "stacked multipliers overflow"
        );
        assert_eq!(
            derive_period(Status::NonExempt, &stacked, &[vec![1]]),
            Outcome::NotDerived("overflow"),
            "a week that overflows is not left out of the period"
        );
    }

    #[test]
    fn a_premium_that_does_not_fit_is_none() {
        let derived = Derived {
            minutes_at: BTreeMap::from([(u32::MAX, u32::MAX)]),
        };
        assert_eq!(derived.premium_minor(i64::MAX, 60), None);
        assert_eq!(derived.premium_minor(i64::MAX, i64::MAX), None);
        let regular = Derived {
            minutes_at: BTreeMap::from([(REGULAR_BP, 60)]),
        };
        assert_eq!(regular.premium_minor(i64::MAX, 60), Some(0));
        assert!(parse_premiums(&["week:40:notnum".to_string()]).is_err());
        assert_eq!(week_beginning(Date::MIN, 7), None);
        assert_eq!(week_beginning(Date::MAX, i64::MIN), None);
    }
}
