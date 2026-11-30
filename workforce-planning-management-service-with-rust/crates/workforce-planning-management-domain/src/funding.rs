//! **Post funding** (WPM-R62, WPM-R83, WPM-R98): pure, database-free and clock-free rules about
//! where a post's money comes from and when it stops. Only a kind and an end date are held, never an
//! amount.

use jiff::civil::Date;

/// Where the money comes from.
pub const KINDS: &[&str] = &["core", "time_limited", "external", "programme"];

/// Check a funding kind.
///
/// # Errors
///
/// A kind that is not on the list.
pub fn validate_kind(kind: &str) -> Result<(), String> {
    if KINDS.contains(&kind) {
        Ok(())
    } else {
        Err(format!("kind must be one of {}", KINDS.join(", ")))
    }
}

/// Check a funding record: a time-limited or external funding names its end; a funding that ends
/// is not already over before the engagement started.
///
/// # Errors
///
/// A refusal that says what to change.
pub fn validate(
    kind: &str,
    ends_on: Option<Date>,
    engagement_started_on: Date,
) -> Result<(), String> {
    validate_kind(kind)?;
    if matches!(kind, "time_limited" | "external") && ends_on.is_none() {
        return Err(format!("a {kind} funding needs the date it ends"));
    }
    if let Some(end) = ends_on
        && end < engagement_started_on
    {
        return Err("the funding cannot end before the engagement started".to_string());
    }
    Ok(())
}

/// How the contract end and the funding end compare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alignment {
    /// They end on the same day.
    Matched,
    /// The contract runs past the money: someone is paid with no funding.
    ContractOutlastsFunding,
    /// The money runs past the contract: funding with no one engaged, or a conversion to plan.
    FundingOutlastsContract,
    /// The funding has no end (core funding), so it cannot run out first.
    FundingOpenEnded,
    /// No funding is recorded, or the contract has no end date: nothing can be said.
    Unknown,
}

impl Alignment {
    /// The reported token.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Matched => "matched",
            Self::ContractOutlastsFunding => "contract_outlasts_funding",
            Self::FundingOutlastsContract => "funding_outlasts_contract",
            Self::FundingOpenEnded => "funding_open_ended",
            Self::Unknown => "unknown",
        }
    }

    /// Whether a person should look at it.
    #[must_use]
    pub const fn needs_attention(self) -> bool {
        matches!(
            self,
            Self::ContractOutlastsFunding | Self::FundingOutlastsContract
        )
    }
}

/// Compare the two ends. `funding` is `None` when no record exists; `Some(None)` is a funding with
/// no end. An unknown is never a match.
#[must_use]
pub fn align(contract_ends_on: Option<Date>, funding: Option<Option<Date>>) -> Alignment {
    let Some(funding_end) = funding else {
        return Alignment::Unknown;
    };
    let Some(contract_end) = contract_ends_on else {
        return Alignment::Unknown;
    };
    match funding_end {
        None => Alignment::FundingOpenEnded,
        Some(f) if f == contract_end => Alignment::Matched,
        Some(f) if contract_end > f => Alignment::ContractOutlastsFunding,
        Some(_) => Alignment::FundingOutlastsContract,
    }
}

/// One department's contingent figures. A figure is `None` when the breakdown is withheld.
#[derive(Debug, Clone, PartialEq)]
pub struct DepartmentShare {
    /// The department.
    pub department: String,
    /// People employed in it; `None` when withheld.
    pub headcount: Option<usize>,
    /// Contractor share of FTE, in percent of one decimal place; `None` when withheld.
    pub contractor_percent: Option<f64>,
    /// Fixed-term share of FTE, in percent of one decimal place; `None` when withheld.
    pub fixed_term_percent: Option<f64>,
}

/// The contingent share of the workforce (WPM-R62).
#[derive(Debug, Clone, PartialEq)]
pub struct ContingentShare {
    /// People employed.
    pub headcount: usize,
    /// FTE employed.
    pub fte: f64,
    /// Contractor share of FTE; `None` when there is no FTE to take a share of.
    pub contractor_percent: Option<f64>,
    /// Fixed-term share of FTE; `None` when there is no FTE to take a share of.
    pub fixed_term_percent: Option<f64>,
    /// Whether the department breakdown is shown.
    pub departments_shown: bool,
    /// By department, in name order. Every figure is `None` unless every department reaches the floor.
    pub departments: Vec<DepartmentShare>,
}

fn percent(part: i64, whole: i64) -> Option<f64> {
    if whole <= 0 {
        return None;
    }
    // Counts and amounts above 2^53 are not held exactly by an `f64`, so their share is unknown (RCA-CONV-4).
    Some(
        (crate::exact_float::from_i64(part)? * 1000.0 / crate::exact_float::from_i64(whole)?)
            .round()
            / 10.0,
    )
}

/// The share of FTE that is contractor, and that is fixed-term, each shown separately. `rows` is
/// `(department, employment_type, fte_percent)` for each person employed. The organization's figure
/// is always shown; the breakdown by department is shown only when every department reaches the
/// floor, so a withheld one cannot be worked out from the others.
/// `None` when a sum of people or FTE does not fit its type: the figures are then unknown, not capped.
#[must_use]
pub fn contingent_share(rows: &[(String, String, i32)], floor: usize) -> Option<ContingentShare> {
    let counted: Vec<(String, String, i32, usize)> = rows
        .iter()
        .map(|(department, kind, fte)| (department.clone(), kind.clone(), *fte, 1))
        .collect();
    contingent_share_counted(&counted, floor)
}

/// [`contingent_share`] over groups: each row is `(department, basis, fte_percent, people)`, the
/// number of people who share those three values. The same answer as one row per person, from a
/// few hundred groups instead of one row per worker of the organization. `None` when a sum of people or FTE does not fit its type.
#[must_use]
pub fn contingent_share_counted(
    rows: &[(String, String, i32, usize)],
    floor: usize,
) -> Option<ContingentShare> {
    use std::collections::BTreeMap;
    #[derive(Default)]
    struct Sum {
        people: usize,
        fte: i64,
        contractor: i64,
        fixed_term: i64,
    }
    let mut by: BTreeMap<&str, Sum> = BTreeMap::new();
    let mut all = Sum::default();
    for (department, kind, fte, people) in rows {
        let people = *people;
        let fte = i64::from(*fte).checked_mul(i64::try_from(people).ok()?)?;
        for sum in [by.entry(department).or_default(), &mut all] {
            sum.people = sum.people.checked_add(people)?;
            sum.fte = sum.fte.checked_add(fte)?;
            match kind.as_str() {
                "contractor" => sum.contractor = sum.contractor.checked_add(fte)?,
                "fixed_term" => sum.fixed_term = sum.fixed_term.checked_add(fte)?,
                _ => {}
            }
        }
    }
    let shown = by.values().all(|s| s.people >= floor);
    let fte = crate::exact_float::from_i64(all.fte)? / 100.0_f64;
    Some(ContingentShare {
        headcount: all.people,
        fte,
        contractor_percent: percent(all.contractor, all.fte),
        fixed_term_percent: percent(all.fixed_term, all.fte),
        departments_shown: shown,
        departments: by
            .into_iter()
            .map(|(department, s)| DepartmentShare {
                department: department.to_string(),
                headcount: shown.then_some(s.people),
                contractor_percent: if shown {
                    percent(s.contractor, s.fte)
                } else {
                    None
                },
                fixed_term_percent: if shown {
                    percent(s.fixed_term, s.fte)
                } else {
                    None
                },
            })
            .collect(),
    })
}

/// People whose funding ends in one month (or has already ended).
#[derive(Debug, Clone, PartialEq)]
pub struct FundingMonth {
    /// `YYYY-MM`, or `already_ended` for funding that has run out under someone still employed.
    pub month: String,
    /// People; `None` when the count is above zero but below the floor.
    pub people: Option<usize>,
    /// FTE; `None` when withheld.
    pub fte: Option<f64>,
}

/// Funding ends, by month, for the next `months` months (WPM-R62). `ends` is `(funding end,
/// fte_percent)` for each person employed whose funding has an end. Nobody counts twice. A month
/// with no one shows zero; a month with some, but fewer than the floor, is withheld; **no total is
/// shown**, so a withheld month cannot be worked out. Funding that has already ended is its own
/// entry, because someone is still engaged on it. `None` when a count or a month index does not fit.
#[must_use]
pub fn funding_horizon(
    ends: &[(Date, i32)],
    today: Date,
    months: u32,
    floor: usize,
) -> Option<Vec<FundingMonth>> {
    let index = |d: Date| {
        i64::from(d.year())
            .checked_mul(12)?
            .checked_add(i64::from(d.month()))?
            .checked_sub(1)
    };
    let start = index(today)?;
    let mut buckets: Vec<(usize, i64)> =
        vec![(0, 0); usize::try_from(months).ok()?.checked_add(1)?];
    for (end, fte) in ends {
        let slot = if *end < today {
            0
        } else {
            let offset = index(*end)?.checked_sub(start)?;
            if offset >= i64::from(months) {
                continue;
            }
            usize::try_from(offset).ok()?.checked_add(1)?
        };
        let Some(bucket) = buckets.get_mut(slot) else {
            continue;
        };
        bucket.0 = bucket.0.checked_add(1)?;
        bucket.1 = bucket.1.checked_add(i64::from(*fte))?;
    }
    buckets
        .into_iter()
        .enumerate()
        .map(|(slot, (people, fte))| {
            let month = if slot == 0 {
                "already_ended".to_string()
            } else {
                let i = start
                    .checked_add(i64::try_from(slot).ok()?)?
                    .checked_sub(1)?;
                format!(
                    "{:04}-{:02}",
                    i.div_euclid(12),
                    i.rem_euclid(12).checked_add(1)?
                )
            };
            let shown = people == 0 || people >= floor;
            let fte_units = crate::exact_float::from_i64(fte)? / 100.0_f64;
            Some(FundingMonth {
                month,
                people: shown.then_some(people),
                fte: shown.then_some(fte_units),
            })
        })
        .collect()
}

/// One department's snapshot on one date, with the split by basis when it is known.
#[derive(Debug, Clone, Copy)]
pub struct SplitRow {
    /// The snapshot date.
    pub as_of: Date,
    /// People employed.
    pub headcount: i64,
    /// Their FTE, in hundredths of a person.
    pub fte: i64,
    /// Contractor FTE; `None` for a row recorded before the split existed.
    pub contractor_fte: Option<i64>,
    /// Fixed-term FTE; `None` likewise.
    pub fixed_term_fte: Option<i64>,
}

/// The contingent share on one date.
#[derive(Debug, Clone, PartialEq)]
pub struct TrendPoint {
    /// The date.
    pub as_of: Date,
    /// Contractor share of FTE.
    pub contractor_percent: Option<f64>,
    /// Fixed-term share of FTE.
    pub fixed_term_percent: Option<f64>,
}

/// The trend of the contingent share over the snapshots (WPM-R62, WPM-R84).
#[derive(Debug, Clone, PartialEq)]
pub struct ContingentTrend {
    /// `ok`, or `insufficient_history`, in which case no point is given and nothing is extrapolated.
    pub status: &'static str,
    /// The dates, oldest first.
    pub points: Vec<TrendPoint>,
    /// Dates left out because any department's row there predates the split, or a sum of their figures does not fit (unknown, not zero).
    pub dates_without_split: usize,
    /// Dates left out because fewer people than the floor were employed.
    pub dates_below_floor: usize,
}

/// What one snapshot date gives the trend.
enum DateVerdict {
    /// Some row predates the split, or a sum of the date's figures does not fit: the figures are unknown.
    WithoutSplit,
    /// Fewer people than the floor were employed.
    BelowFloor,
    /// The date's point.
    Usable(TrendPoint),
}

/// Sum one figure of a date's rows; `None` when the sum does not fit.
fn sum_rows<'a>(
    group: &[&'a SplitRow],
    figure: impl Fn(&'a SplitRow) -> Option<i64>,
) -> Option<i64> {
    group
        .iter()
        .try_fold(0_i64, |sum, r| sum.checked_add(figure(r)?))
}

fn trend_date(as_of: Date, group: &[&SplitRow], floor: usize) -> DateVerdict {
    if group
        .iter()
        .any(|r| r.contractor_fte.is_none() || r.fixed_term_fte.is_none())
    {
        return DateVerdict::WithoutSplit;
    }
    let Some(people) = sum_rows(group, |r| Some(r.headcount)) else {
        return DateVerdict::WithoutSplit;
    };
    if usize::try_from(people).unwrap_or(0) < floor {
        return DateVerdict::BelowFloor;
    }
    match (
        sum_rows(group, |r| Some(r.fte)),
        sum_rows(group, |r| r.contractor_fte),
        sum_rows(group, |r| r.fixed_term_fte),
    ) {
        (Some(fte), Some(contractor), Some(fixed)) => DateVerdict::Usable(TrendPoint {
            as_of,
            contractor_percent: percent(contractor, fte),
            fixed_term_percent: percent(fixed, fte),
        }),
        _ => DateVerdict::WithoutSplit,
    }
}

/// The trend of the contingent share, organization wide, from the snapshots (WPM-D27: too little
/// history is `insufficient_history`, not an extrapolation). A date counts only when **every** row on
/// it has the split, so a mix of old and new rows is never read as a zero; a date with fewer people
/// than the floor is left out. At least [`crate::planning::MIN_SNAPSHOTS`] usable dates
/// spanning at least [`crate::planning::MIN_WINDOW_DAYS`] calendar days are needed.
#[must_use]
pub fn contingent_trend(rows: &[SplitRow], floor: usize) -> ContingentTrend {
    use crate::planning::{MIN_SNAPSHOTS, MIN_WINDOW_DAYS};
    use std::collections::BTreeMap;
    let mut by: BTreeMap<Date, Vec<&SplitRow>> = BTreeMap::new();
    for r in rows {
        by.entry(r.as_of).or_default().push(r);
    }
    let verdicts: Vec<DateVerdict> = by
        .into_iter()
        .map(|(as_of, group)| trend_date(as_of, &group, floor))
        .collect();
    let without_split = verdicts
        .iter()
        .filter(|v| matches!(v, DateVerdict::WithoutSplit))
        .count();
    let below_floor = verdicts
        .iter()
        .filter(|v| matches!(v, DateVerdict::BelowFloor))
        .count();
    let points: Vec<TrendPoint> = verdicts
        .into_iter()
        .filter_map(|v| match v {
            DateVerdict::Usable(point) => Some(point),
            DateVerdict::WithoutSplit | DateVerdict::BelowFloor => None,
        })
        .collect();
    let span = match (points.first(), points.last()) {
        (Some(a), Some(b)) => crate::dates::days_between(a.as_of, b.as_of),
        _ => 0,
    };
    let enough = points.len() >= MIN_SNAPSHOTS && span >= MIN_WINDOW_DAYS;
    ContingentTrend {
        status: if enough { "ok" } else { "insufficient_history" },
        points: if enough { points } else { Vec::new() },
        dates_without_split: without_split,
        dates_below_floor: below_floor,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> Date {
        crate::dates::ymd(y, m, day).unwrap()
    }

    /// Groups of people give exactly the answer that one row per person gives.
    #[test]
    fn grouped_share_equals_one_row_per_person() {
        let mut rows = Vec::new();
        let groups = [
            ("a", "contractor", 100, 7_usize),
            ("a", "permanent", 50, 4),
            ("b", "fixed_term", 80, 6),
            ("b", "permanent", 100, 9),
            ("c", "contractor", 20, 1),
        ];
        let mut counted = Vec::new();
        for (department, basis, fte, people) in groups {
            counted.push((department.to_string(), basis.to_string(), fte, people));
            for _ in 0..people {
                rows.push((department.to_string(), basis.to_string(), fte));
            }
        }
        for floor in [1, 5, 8] {
            let one = contingent_share(&rows, floor).unwrap();
            let many = contingent_share_counted(&counted, floor).unwrap();
            assert_eq!(format!("{one:?}"), format!("{many:?}"), "floor {floor}");
        }
    }

    #[test]
    fn the_kinds_are_the_four() {
        for k in KINDS {
            assert!(validate_kind(k).is_ok());
        }
        assert!(validate_kind("lottery").is_err());
        assert!(validate_kind("").is_err());
    }

    #[test]
    fn time_limited_and_external_funding_need_an_end() {
        let start = d(2026, 1, 5);
        assert!(validate("time_limited", None, start).is_err());
        assert!(validate("external", None, start).is_err());
        assert!(validate("core", None, start).is_ok());
        assert!(validate("programme", None, start).is_ok());
        assert!(validate("time_limited", Some(d(2027, 1, 1)), start).is_ok());
    }

    #[test]
    fn funding_cannot_end_before_the_engagement_started() {
        let start = d(2026, 1, 5);
        assert!(validate("core", Some(d(2026, 1, 4)), start).is_err());
        assert!(validate("core", Some(d(2026, 1, 5)), start).is_ok());
    }

    #[test]
    fn the_ends_are_compared() {
        let c = Some(d(2026, 12, 31));
        assert_eq!(align(c, Some(Some(d(2026, 12, 31)))), Alignment::Matched);
        assert_eq!(
            align(c, Some(Some(d(2026, 9, 30)))),
            Alignment::ContractOutlastsFunding
        );
        assert_eq!(
            align(c, Some(Some(d(2027, 3, 31)))),
            Alignment::FundingOutlastsContract
        );
        assert_eq!(align(c, Some(None)), Alignment::FundingOpenEnded);
    }

    #[test]
    fn an_unknown_is_never_a_match() {
        assert_eq!(align(Some(d(2026, 12, 31)), None), Alignment::Unknown);
        assert_eq!(align(None, Some(Some(d(2026, 12, 31)))), Alignment::Unknown);
        assert_eq!(align(None, None), Alignment::Unknown);
        assert_eq!(align(None, Some(None)), Alignment::Unknown);
    }

    #[test]
    fn only_a_mismatch_needs_attention() {
        assert!(Alignment::ContractOutlastsFunding.needs_attention());
        assert!(Alignment::FundingOutlastsContract.needs_attention());
        for a in [
            Alignment::Matched,
            Alignment::FundingOpenEnded,
            Alignment::Unknown,
        ] {
            assert!(!a.needs_attention(), "{a:?}");
        }
    }

    fn row(dept: &str, kind: &str, fte: i32) -> (String, String, i32) {
        (dept.to_string(), kind.to_string(), fte)
    }

    fn people(dept: &str, kind: &str, n: usize) -> Vec<(String, String, i32)> {
        (0..n).map(|_| row(dept, kind, 100)).collect()
    }

    #[test]
    fn contractors_and_fixed_term_are_shown_apart() {
        let mut rows = people("A", "permanent", 6);
        rows.extend(people("A", "contractor", 2));
        rows.extend(people("A", "fixed_term", 2));
        let s = contingent_share(&rows, 5).unwrap();
        assert_eq!(s.contractor_percent, Some(20.0));
        assert_eq!(s.fixed_term_percent, Some(20.0));
        assert_eq!(s.headcount, 10);
    }

    #[test]
    fn the_share_is_of_fte_not_of_heads() {
        let rows = vec![row("A", "permanent", 100), row("A", "contractor", 50)];
        assert_eq!(
            contingent_share(&rows, 1).unwrap().contractor_percent,
            Some(33.3)
        );
    }

    #[test]
    fn no_fte_gives_no_share_not_zero() {
        let s = contingent_share(&[], 5).unwrap();
        assert_eq!(s.contractor_percent, None);
        assert_eq!(s.fixed_term_percent, None);
    }

    #[test]
    fn departments_show_only_when_every_one_reaches_the_floor() {
        let mut rows = people("Big", "permanent", 8);
        rows.extend(people("Big", "contractor", 2));
        rows.extend(people("Small", "contractor", 4));
        let s = contingent_share(&rows, 5).unwrap();
        assert!(!s.departments_shown);
        assert!(s.departments.iter().all(|d| d.headcount.is_none()
            && d.contractor_percent.is_none()
            && d.fixed_term_percent.is_none()));
        assert!(s.contractor_percent.is_some());
        rows.extend(people("Small", "permanent", 1));
        let s = contingent_share(&rows, 5).unwrap();
        assert!(s.departments_shown);
        assert_eq!(s.departments[0].contractor_percent, Some(20.0));
    }

    #[test]
    fn the_floor_is_inclusive_for_departments() {
        assert!(
            contingent_share(&people("A", "permanent", 5), 5)
                .unwrap()
                .departments_shown
        );
        assert!(
            !contingent_share(&people("A", "permanent", 4), 5)
                .unwrap()
                .departments_shown
        );
    }

    fn ends(spec: &[(Date, i32)]) -> Vec<(Date, i32)> {
        spec.to_vec()
    }

    #[test]
    fn the_horizon_buckets_by_month_and_crosses_the_year() {
        let today = d(2026, 11, 20);
        let spec: Vec<_> = (0..6)
            .map(|_| (d(2026, 11, 30), 100))
            .chain((0..5).map(|_| (d(2027, 1, 5), 50)))
            .collect();
        let h = funding_horizon(&ends(&spec), today, 3, 5).unwrap();
        assert_eq!(h.len(), 4);
        assert_eq!(h[0].month, "already_ended");
        assert_eq!(h[1].month, "2026-11");
        assert_eq!(h[1].people, Some(6));
        assert_eq!(h[1].fte, Some(6.0));
        assert_eq!(h[2].month, "2026-12");
        assert_eq!(h[2].people, Some(0));
        assert_eq!(h[3].month, "2027-01");
        assert_eq!(h[3].fte, Some(2.5));
    }

    #[test]
    fn a_month_with_a_few_is_withheld_and_a_month_with_none_is_zero() {
        let today = d(2026, 11, 20);
        let spec = vec![(d(2026, 12, 1), 100), (d(2026, 12, 2), 100)];
        let h = funding_horizon(&spec, today, 2, 5).unwrap();
        assert_eq!(h[2].people, None);
        assert_eq!(h[2].fte, None);
        assert_eq!(h[1].people, Some(0));
    }

    #[test]
    fn funding_already_over_is_its_own_entry_and_the_far_future_is_left_out() {
        let today = d(2026, 11, 20);
        let mut spec: Vec<_> = (0..5).map(|_| (d(2026, 11, 19), 100)).collect();
        spec.push((d(2030, 1, 1), 100));
        let h = funding_horizon(&spec, today, 12, 5).unwrap();
        assert_eq!(h[0].people, Some(5));
        assert!(h[1..].iter().all(|m| m.people == Some(0)));
    }

    #[test]
    fn the_end_of_the_window_is_exclusive_and_today_is_not_over() {
        let today = d(2026, 11, 20);
        let h = funding_horizon(&[(today, 100)], today, 1, 1).unwrap();
        assert_eq!(h[0].people, Some(0));
        assert_eq!(h[1].people, Some(1));
        assert_eq!(
            funding_horizon(&[(d(2026, 12, 1), 100)], today, 1, 1).unwrap()[1].people,
            Some(0)
        );
    }

    fn split(date: Date, people: i64, fte: i64, c: Option<i64>, f: Option<i64>) -> SplitRow {
        SplitRow {
            as_of: date,
            headcount: people,
            fte,
            contractor_fte: c,
            fixed_term_fte: f,
        }
    }

    #[test]
    fn the_trend_needs_enough_dates_and_enough_span() {
        let a = d(2026, 1, 1);
        let day = |n: i64| a + crate::dates::days(n);
        let row = |n| split(day(n), 50, 5000, Some(500), Some(250));
        assert_eq!(
            contingent_trend(&[row(0), row(30)], 10).status,
            "insufficient_history"
        );
        assert_eq!(
            contingent_trend(&[row(0), row(10), row(20)], 10).status,
            "insufficient_history",
            "three dates but under 60 calendar days"
        );
        let ok = contingent_trend(&[row(0), row(30), row(60)], 10);
        assert_eq!(ok.status, "ok");
        assert_eq!(ok.points.len(), 3);
        assert_eq!(ok.points[0].contractor_percent, Some(10.0));
        assert_eq!(ok.points[0].fixed_term_percent, Some(5.0));
        let short = contingent_trend(&[row(0), row(30)], 10);
        assert!(
            short.points.is_empty(),
            "nothing is shown when history is short"
        );
    }

    #[test]
    fn a_date_with_any_unsplit_row_is_unknown_not_zero() {
        let a = d(2026, 1, 1);
        let day = |n: i64| a + crate::dates::days(n);
        let rows = [
            split(day(0), 50, 5000, None, None),
            split(day(0), 50, 5000, Some(0), Some(0)),
            split(day(30), 50, 5000, Some(0), Some(0)),
            split(day(60), 50, 5000, Some(0), Some(0)),
            split(day(90), 50, 5000, Some(0), Some(0)),
        ];
        let t = contingent_trend(&rows, 10);
        assert_eq!(t.dates_without_split, 1);
        assert_eq!(t.points.len(), 3, "the mixed date is left out");
        assert_eq!(
            t.points[0].contractor_percent,
            Some(0.0),
            "a known zero is shown"
        );
    }

    #[test]
    fn a_date_below_the_floor_is_left_out() {
        let a = d(2026, 1, 1);
        let day = |n: i64| a + crate::dates::days(n);
        let small = split(day(30), 9, 900, Some(100), Some(0));
        let big = |n| split(day(n), 10, 1000, Some(100), Some(0));
        let t = contingent_trend(&[big(0), small, big(60), big(90)], 10);
        assert_eq!(t.dates_below_floor, 1);
        assert_eq!(t.points.len(), 3);
    }

    #[test]
    fn every_alignment_has_its_token_and_no_snapshot_is_insufficient() {
        let tokens: Vec<&str> = [
            Alignment::Matched,
            Alignment::ContractOutlastsFunding,
            Alignment::FundingOutlastsContract,
            Alignment::FundingOpenEnded,
            Alignment::Unknown,
        ]
        .iter()
        .map(|a| a.as_str())
        .collect();
        assert_eq!(
            tokens,
            [
                "matched",
                "contract_outlasts_funding",
                "funding_outlasts_contract",
                "funding_open_ended",
                "unknown"
            ]
        );
        let none = contingent_trend(&[], 10);
        assert_eq!(none.status, "insufficient_history");
        assert_eq!(
            (
                none.points.len(),
                none.dates_without_split,
                none.dates_below_floor
            ),
            (0, 0, 0)
        );
    }

    /// A sum that does not fit is unknown, never capped or wrapped.
    #[test]
    fn overflowing_sums_are_unknown() {
        let big =
            |fte: i32, people: usize| ("A".to_string(), "contractor".to_string(), fte, people);
        assert!(contingent_share_counted(&[big(100, usize::MAX)], 1).is_none());
        assert!(contingent_share_counted(&[big(100, usize::MAX), big(100, 1)], 1).is_none());
        let huge = usize::try_from(i64::MAX).unwrap();
        assert!(contingent_share_counted(&[big(100, huge)], 1).is_none());
        assert!(
            contingent_share_counted(&[big(2, huge / 2), big(2, huge / 2), big(2, huge / 2)], 1)
                .is_none()
        );
        assert!(
            contingent_share_counted(
                &[big(1, 1), ("B".into(), "contractor".into(), 1, usize::MAX)],
                1
            )
            .is_none()
        );
        // Fixed-term overflow and inexact FTE (> 2^53) return None.
        assert!(
            contingent_share_counted(
                &[
                    ("A".into(), "fixed_term".into(), 2, huge / 2),
                    ("A".into(), "fixed_term".into(), 2, huge / 2),
                    ("A".into(), "fixed_term".into(), 2, huge / 2),
                ],
                1
            )
            .is_none()
        );
        assert!(
            contingent_share_counted(&[("A".into(), "permanent".into(), 100, 1_usize << 53)], 1)
                .is_none()
        );
        let row = |as_of: Date, headcount: i64, fte: i64| SplitRow {
            as_of,
            headcount,
            fte,
            contractor_fte: Some(1),
            fixed_term_fte: Some(1),
        };
        let rows = [
            row(d(2026, 1, 1), 1, i64::MAX),
            row(d(2026, 1, 1), 1, 1),
            row(d(2026, 1, 2), i64::MAX, 1),
            row(d(2026, 1, 2), 1, 1),
        ];
        let t = contingent_trend(&rows, 1);
        assert_eq!(t.dates_without_split, 2, "both dates' sums overflow");
        assert_eq!(t.points, Vec::<TrendPoint>::new());
    }
}
