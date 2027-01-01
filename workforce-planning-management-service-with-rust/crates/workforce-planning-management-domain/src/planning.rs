//! Pure rules for **strategic workforce planning** (WPM-R36, WPM-R37,
//! WPM-D26–D28): workforce plans, demand lines, and the transparent
//! arithmetic behind the supply projection and the headcount gap.
//!
//! DB-free and clock-free (dates are always supplied). Forecasting here is
//! **stated assumptions plus arithmetic** — no model, nothing imputed: with
//! too little history the answer is `None` (`insufficient_history`), never
//! an extrapolation (WPM-D27).

use jiff::civil::Date;

use crate::lifecycle;

/// Plan lifecycle statuses.
pub const STATUSES: &[&str] = &["draft", "active", "archived"];

/// The legal plan transitions; `archived` is terminal.
pub const MACHINE: &[(&str, &str)] = &[
    ("draft", "active"),
    ("draft", "archived"),
    ("active", "archived"),
];

/// The most headcount one demand line may ask for.
pub const MAX_LINE_HEADCOUNT: i32 = 100_000;

/// Snapshots needed before an observed attrition rate is offered (the first
/// has no leavers figure, so this is `MIN_SNAPSHOTS - 1` measured windows).
pub const MIN_SNAPSHOTS: usize = 3;

/// The shortest span of history (days) an observed rate may rest on.
pub const MIN_WINDOW_DAYS: i64 = 60;

/// Check a plan status transition.
///
/// # Errors
/// A message naming the current state.
pub fn check_transition(from: &str, to: &str) -> Result<(), String> {
    lifecycle::check("workforce plan", MACHINE, from, to)
}

/// Validate a plan: a name, an ordered horizon, and an attrition
/// assumption (basis points per year, 0–10000) when given.
///
/// # Errors
/// A message naming the offending field.
pub fn validate_plan(
    name: &str,
    horizon_start: Date,
    horizon_end: Date,
    attrition_bp: Option<i32>,
) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("name is required".to_string());
    }
    if horizon_end < horizon_start {
        return Err("horizon_end must not be before horizon_start".to_string());
    }
    if attrition_bp.is_some_and(|bp| !(0_i32..=10_000_i32).contains(&bp)) {
        return Err("attrition_bp must be between 0 and 10000".to_string());
    }
    Ok(())
}

/// Validate a demand line: a department, a target date inside the plan's
/// horizon, and a sane headcount.
///
/// # Errors
/// A message naming the offending field.
pub fn validate_line(
    department: &str,
    target_on: Date,
    horizon_start: Date,
    horizon_end: Date,
    target_headcount: i32,
) -> Result<(), String> {
    if department.trim().is_empty() {
        return Err("department is required".to_string());
    }
    if target_on < horizon_start || target_on > horizon_end {
        return Err("target_on must fall within the plan's horizon".to_string());
    }
    if !(0_i32..=MAX_LINE_HEADCOUNT).contains(&target_headcount) {
        return Err(format!(
            "target_headcount must be between 0 and {MAX_LINE_HEADCOUNT}"
        ));
    }
    Ok(())
}

/// The most calendar months a requisition is expected to run.
pub const MAX_DURATION_MONTHS: i32 = 120;

/// Check the basis of a demand line (WPM-R82): a known basis; an end date required for
/// `fixed_term` and `contractor`, allowed for `intern`, refused for `permanent`, and after the
/// target date; and an FTE target that is not negative and does not exceed one full-time person
/// per head.
///
/// # Errors
/// A message naming the offending field.
pub fn validate_line_basis(
    basis: &str,
    target_on: Date,
    expected_ends_on: Option<Date>,
    target_headcount: i32,
    target_fte_percent: Option<i32>,
) -> Result<(), String> {
    use crate::engagement::{Basis, EndDate, end_date_rule};
    let parsed = Basis::parse(basis)
        .ok_or_else(|| "basis must be permanent, fixed_term, contractor or intern".to_string())?;
    match (end_date_rule(parsed), expected_ends_on) {
        (EndDate::Required, None) => {
            return Err(format!("expected_ends_on is required for a {basis} line"));
        }
        (EndDate::Refused, Some(_)) => {
            return Err("expected_ends_on is not allowed for a permanent line".to_string());
        }
        _ => {}
    }
    if expected_ends_on.is_some_and(|end| end <= target_on) {
        return Err("expected_ends_on must be after target_on".to_string());
    }
    // The most FTE the line can state is 100 for each person. A product that does not fit an `i32` is beyond every `i32` FTE (and,
    // for a negative headcount, below every one): the comparison is made without inventing a bound.
    let within = |fte: i32| match target_headcount.checked_mul(100) {
        Some(most) => (0_i32..=most).contains(&fte),
        None => target_headcount > 0_i32 && fte >= 0_i32,
    };
    if let Some(fte) = target_fte_percent
        && !within(fte)
    {
        return Err(
            "target_fte_percent must be between 0 and 100 for each person of target_headcount"
                .to_string(),
        );
    }
    Ok(())
}

/// Check the basis of a requisition (WPM-R82): a known basis, and an expected duration in calendar
/// months required for `fixed_term` and `contractor`, allowed for `intern`, refused for `permanent`.
///
/// # Errors
/// A message naming the offending field.
pub fn validate_requisition_basis(basis: &str, duration_months: Option<i32>) -> Result<(), String> {
    use crate::engagement::{Basis, EndDate, end_date_rule};
    let parsed = Basis::parse(basis)
        .ok_or_else(|| "basis must be permanent, fixed_term, contractor or intern".to_string())?;
    match (end_date_rule(parsed), duration_months) {
        (EndDate::Required, None) => {
            return Err(format!(
                "expected_duration_months is required for a {basis} requisition"
            ));
        }
        (EndDate::Refused, Some(_)) => {
            return Err(
                "expected_duration_months is not allowed for a permanent requisition".to_string(),
            );
        }
        _ => {}
    }
    if duration_months.is_some_and(|m| !(1_i32..=MAX_DURATION_MONTHS).contains(&m)) {
        return Err(format!(
            "expected_duration_months must be between 1 and {MAX_DURATION_MONTHS}"
        ));
    }
    Ok(())
}

/// The last day of an engagement that starts on `hired_on` and runs `months` calendar months: the
/// day before the same day `months` later. `None` for a start that cannot take the duration.
#[must_use]
pub fn end_from_duration(hired_on: Date, months: i32) -> Option<Date> {
    let months = u32::try_from(months).ok()?;
    hired_on
        .checked_add(jiff::Span::new().try_months(months).ok()?)
        .ok()?
        .yesterday()
        .ok()
}

/// One demand line as the forecast sees it.
#[derive(Debug, Clone)]
pub struct DemandLine {
    /// The programme, if any.
    pub programme: Option<String>,
    /// The basis token.
    pub basis: String,
    /// Planned headcount.
    pub headcount: i64,
    /// FTE target in percent; `None` when not stated.
    pub fte_percent: Option<i64>,
}

/// Planned demand for one group of lines: headcount, and FTE only when **every** line states one
/// (a line without an FTE target makes the total unknown, never a guess).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemandTotal {
    /// People; `None` when the sum does not fit an `i64` (RCA-AGG-1).
    pub headcount: Option<i64>,
    /// FTE in percent; `None` when any line gives none, or the sum does not fit an `i64`.
    pub fte_percent: Option<i64>,
}

fn total(lines: &[&DemandLine]) -> DemandTotal {
    DemandTotal {
        headcount: lines
            .iter()
            .try_fold(0_i64, |sum, l| sum.checked_add(l.headcount)),
        fte_percent: lines
            .iter()
            .try_fold(0_i64, |sum, l| sum.checked_add(l.fte_percent?)),
    }
}

/// Demand for the lines, in total, by basis and by programme (WPM-R82). A line with no programme is
/// under `None`. Bases and programmes appear in order.
#[must_use]
pub fn demand_breakdown(lines: &[DemandLine]) -> Breakdown {
    use std::collections::BTreeMap;
    let all: Vec<&DemandLine> = lines.iter().collect();
    let mut by_basis: BTreeMap<&str, Vec<&DemandLine>> = BTreeMap::new();
    let mut by_programme: BTreeMap<Option<&str>, Vec<&DemandLine>> = BTreeMap::new();
    for l in lines {
        by_basis.entry(&l.basis).or_default().push(l);
        by_programme
            .entry(l.programme.as_deref())
            .or_default()
            .push(l);
    }
    Breakdown {
        total: total(&all),
        by_basis: by_basis
            .into_iter()
            .map(|(k, v)| (k.to_string(), total(&v)))
            .collect(),
        by_programme: by_programme
            .into_iter()
            .map(|(k, v)| (k.map(str::to_string), total(&v)))
            .collect(),
    }
}

/// Demand in total, by basis and by programme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breakdown {
    /// All the lines.
    pub total: DemandTotal,
    /// By basis token.
    pub by_basis: Vec<(String, DemandTotal)>,
    /// By programme; `None` is the lines with no programme.
    pub by_programme: Vec<(Option<String>, DemandTotal)>,
}

/// One recorded headcount snapshot, aggregated over the series being rated.
#[derive(Debug, Clone, Copy)]
pub struct Snap {
    /// Snapshot date.
    pub as_of: Date,
    /// Employed headcount on that date.
    pub headcount: i64,
    /// Leavers since the previous snapshot; `None` for the first.
    pub leavers: Option<i64>,
}

/// Observed annual attrition in basis points from a series of snapshots:
/// leavers over the window, annualised, divided by the mean headcount.
/// `None` — *insufficient history* — when there are fewer than
/// [`MIN_SNAPSHOTS`] snapshots with known leavers, the span is shorter than
/// [`MIN_WINDOW_DAYS`], or the mean headcount is zero.
#[must_use]
pub fn observed_attrition_bp(snaps: &[Snap]) -> Option<i32> {
    let mut sorted = snaps.to_vec();
    sorted.sort_by_key(|s| s.as_of);
    if sorted.len() < MIN_SNAPSHOTS {
        return None;
    }
    // Every snapshot after the first must say how many people left.
    let known: Vec<&Snap> = sorted.iter().skip(1).collect();
    if known.iter().any(|s| s.leavers.is_none()) {
        return None;
    }
    let first = sorted.first()?;
    let last = sorted.last()?;
    let days = crate::dates::days_between(first.as_of, last.as_of);
    if days < MIN_WINDOW_DAYS {
        return None;
    }
    let leavers: i64 = known
        .iter()
        .filter_map(|s| s.leavers)
        .try_fold(0_i64, i64::checked_add)?;
    let mean_headcount_x = sorted
        .iter()
        .map(|s| s.headcount)
        .try_fold(0_i64, i64::checked_add)?;
    let n = i64::try_from(sorted.len()).ok()?;
    if mean_headcount_x == 0 {
        return None;
    }
    // bp = leavers * (365 / days) / (sum / n) * 10000, in integer arithmetic.
    let numerator = i128::from(leavers)
        .checked_mul(365)?
        .checked_mul(i128::from(n))?
        .checked_mul(10_000)?;
    let denominator = i128::from(days).checked_mul(i128::from(mean_headcount_x))?;
    let bp = numerator
        .checked_add(denominator.checked_div(2)?)?
        .checked_div(denominator)?;
    i32::try_from(bp).ok()
}

/// Projected supply after `days` at an annual attrition of `attrition_bp`
/// basis points, from `opening` employed workers; **no hires are assumed**.
/// Rounded to the nearest whole person and never negative. `None` when the figure does not
/// fit (an overflow is an unknown, never a zero).
#[must_use]
pub fn project_supply(opening: usize, attrition_bp: i32, days: i64) -> Option<i64> {
    attrit(i64::try_from(opening).ok()?, attrition_bp, days)
}

/// One employed worker, as the basis-aware projection sees them (WPM-R85). No name and no
/// reference to the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Person {
    /// How they are engaged.
    pub basis: crate::engagement::Basis,
    /// Contracted FTE as a percentage (`100` is full time).
    pub fte_percent: i32,
    /// The last day of the engagement; `None` where none is recorded. An extension moves
    /// this date, so a recorded extension is already in it.
    pub ends_on: Option<Date>,
}

/// A SQL-grouped count of identical [`Person`] records (WPM-R142, WPM-D95, WPM-T672).
/// Keeping counts instead of repeating `Person` keeps projection memory proportional to
/// distinct groups rather than workforce size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeightedPerson {
    /// The shared basis, FTE, and end date of the group.
    pub person: Person,
    /// Number of employed workers in this group.
    pub count: usize,
}

/// Total headcount across weighted groups, or `None` on overflow.
#[must_use]
pub fn group_headcount(groups: &[WeightedPerson]) -> Option<usize> {
    groups
        .iter()
        .try_fold(0_usize, |acc, g| acc.checked_add(g.count))
}

/// Supply from one basis at the target date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BasisSupply {
    /// People engaged on the target date. `None` when it cannot be said (permanent staff
    /// exist and there is not enough history for an attrition rate).
    pub headcount: Option<i64>,
    /// Their FTE in hundredths, under the same condition.
    pub fte_centi: Option<i64>,
    /// People of a basis that needs an end date, or an intern, with none recorded; they
    /// are counted as continuing and named in the assumptions.
    pub no_end_date: usize,
    /// People whose recorded end falls before the target date, so are not counted.
    pub leaving_before: usize,
}

/// The supply projection for every basis at one target date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Projection {
    /// Permanent staff, projected by attrition.
    pub permanent: BasisSupply,
    /// Fixed-term staff, projected by their known end dates.
    pub fixed_term: BasisSupply,
    /// Contractors, projected by their known end dates.
    pub contractor: BasisSupply,
    /// Interns, projected by their end dates where they have one.
    pub intern: BasisSupply,
    /// All bases together; `None` when any part cannot be said.
    pub total_headcount: Option<i64>,
    /// All bases together, in FTE hundredths.
    pub total_fte_centi: Option<i64>,
    /// Each assumption, named.
    pub assumptions: Vec<String>,
}

/// Apply an annual attrition (basis points) over `days` calendar days to an amount,
/// rounded to the nearest whole unit and never negative. `None` when it does not fit.
fn attrit(opening: i64, attrition_bp: i32, days: i64) -> Option<i64> {
    let days = i128::from(days.max(0));
    let bp = i128::from(attrition_bp.max(0_i32));
    let opening = i128::from(opening);
    let denominator: i128 = 3_650_000;
    let leavers = opening
        .checked_mul(bp)?
        .checked_mul(days)?
        .checked_add(denominator.checked_div(2)?)?
        .checked_div(denominator)?;
    i64::try_from(opening.checked_sub(leavers)?.max(0)).ok()
}

/// Sum of figures, `None` when the total does not fit an `i64`.
fn checked_sum(mut values: impl Iterator<Item = i64>) -> Option<i64> {
    values.try_fold(0_i64, i64::checked_add)
}

/// Sum of `count` across groups as `i64`, `None` on overflow.
fn checked_group_count_i64(groups: &[&WeightedPerson]) -> Option<i64> {
    groups.iter().try_fold(0_i64, |acc, g| {
        i64::try_from(g.count).ok().and_then(|n| acc.checked_add(n))
    })
}

/// Sum of `count` across groups as `usize`, `None` on overflow.
fn checked_group_count_usize(mut groups: impl Iterator<Item = usize>) -> Option<usize> {
    groups.try_fold(0_usize, usize::checked_add)
}

/// Sum of `fte_percent * count` across groups as `i64`, `None` on overflow.
fn checked_group_fte(groups: &[&WeightedPerson], clamp_negative: bool) -> Option<i64> {
    groups.iter().try_fold(0_i64, |acc, g| {
        let fte = if clamp_negative {
            i64::from(g.person.fte_percent.max(0_i32))
        } else {
            i64::from(g.person.fte_percent)
        };
        let n = i64::try_from(g.count).ok()?;
        let prod = fte.checked_mul(n)?;
        acc.checked_add(prod)
    })
}

/// Assemble a [`Projection`] and its assumptions from the four basis supplies.
fn assemble_projection(
    permanent: BasisSupply,
    fixed_term: BasisSupply,
    contractor: BasisSupply,
    intern: BasisSupply,
    permanent_attrition_bp: Option<i32>,
    attrition_source: &str,
) -> Projection {
    let parts = [permanent, fixed_term, contractor, intern];
    let sum = |pick: fn(&BasisSupply) -> Option<i64>| -> Option<i64> {
        parts
            .iter()
            .try_fold(0_i64, |total, part| total.checked_add(pick(part)?))
    };
    let mut assumptions = vec!["No hires are assumed.".to_string()];
    match permanent_attrition_bp {
        Some(bp) => assumptions.push(format!(
            "Permanent staff leave at {bp} basis points a year ({attrition_source}); the rate is applied to permanent staff only."
        )),
        None => assumptions.push(
            "Permanent staff: insufficient history for an attrition rate, so their supply is not projected.".to_string(),
        ),
    }
    assumptions.push(
        "Fixed-term, contractor and intern engagements leave the day after their recorded end date; a recorded extension has already moved it.".to_string(),
    );
    for (label, part) in [
        ("fixed-term", fixed_term),
        ("contractor", contractor),
        ("intern", intern),
    ] {
        if part.no_end_date > 0 {
            assumptions.push(format!(
                "{} {label} engagement(s) have no end date recorded and are counted as continuing.",
                part.no_end_date
            ));
        }
    }
    Projection {
        permanent,
        fixed_term,
        contractor,
        intern,
        total_headcount: sum(|p| p.headcount),
        total_fte_centi: sum(|p| p.fte_centi),
        assumptions,
    }
}

/// Project supply at `target` directly from SQL-grouped [`WeightedPerson`] counts without
/// expanding each group into individual [`Person`] records (WPM-R85, WPM-R142, WPM-D57, WPM-D95, WPM-T672).
///
/// Produces the exact same [`Projection`] as [`project_by_basis`] on the expanded slice across all
/// contract types, FTEs, end dates, unknowns, and overflow conditions.
#[must_use]
pub fn project_by_basis_groups(
    groups: &[WeightedPerson],
    as_of: Date,
    target: Date,
    permanent_attrition_bp: Option<i32>,
    attrition_source: &str,
) -> Projection {
    use crate::engagement::Basis;
    let days = crate::dates::days_between(as_of, target).max(0);
    let supply_of = |basis: Basis| -> BasisSupply {
        let matching: Vec<&WeightedPerson> =
            groups.iter().filter(|g| g.person.basis == basis).collect();
        let Some(opening) = checked_group_count_i64(&matching) else {
            return BasisSupply {
                headcount: None,
                fte_centi: None,
                no_end_date: 0,
                leaving_before: 0,
            };
        };
        let opening_fte = checked_group_fte(&matching, true);
        if basis == Basis::Permanent {
            return match (opening, permanent_attrition_bp) {
                (0, _) => BasisSupply {
                    headcount: Some(0),
                    fte_centi: Some(0),
                    no_end_date: 0,
                    leaving_before: 0,
                },
                (_, Some(bp)) => BasisSupply {
                    headcount: attrit(opening, bp, days),
                    fte_centi: opening_fte.and_then(|fte| attrit(fte, bp, days)),
                    no_end_date: 0,
                    leaving_before: 0,
                },
                (_, None) => BasisSupply {
                    headcount: None,
                    fte_centi: None,
                    no_end_date: 0,
                    leaving_before: 0,
                },
            };
        }
        let engaged: Vec<&WeightedPerson> = matching
            .iter()
            .copied()
            .filter(|g| g.person.ends_on.is_none_or(|end| end >= target))
            .collect();
        let no_end_date = checked_group_count_usize(
            matching
                .iter()
                .filter(|g| g.person.ends_on.is_none())
                .map(|g| g.count),
        );
        let leaving_before = checked_group_count_usize(
            matching
                .iter()
                .filter(|g| g.person.ends_on.is_some_and(|end| end < target))
                .map(|g| g.count),
        );
        BasisSupply {
            headcount: checked_group_count_i64(&engaged),
            fte_centi: checked_group_fte(&engaged, true),
            no_end_date: no_end_date.unwrap_or(0),
            leaving_before: leaving_before.unwrap_or(0),
        }
    };
    assemble_projection(
        supply_of(Basis::Permanent),
        supply_of(Basis::FixedTerm),
        supply_of(Basis::Contractor),
        supply_of(Basis::Intern),
        permanent_attrition_bp,
        attrition_source,
    )
}

/// Project supply at `target`, each basis on its own terms (WPM-R85, WPM-D57):
///
/// - **fixed-term, contractor and intern** leave on their known end date: engaged on that
///   day, gone the day after. Someone with no end date recorded is counted as continuing
///   and the assumption says how many;
/// - **permanent** staff leave at the observed or stated annual attrition, which applies to
///   them **only**. With permanent staff and no rate (`insufficient_history`) their supply,
///   and the totals, are `None`, never zero. With no permanent staff the permanent supply
///   is a known zero.
///
/// No hires are assumed. Headcount and FTE are both given.
#[must_use]
pub fn project_by_basis(
    people: &[Person],
    as_of: Date,
    target: Date,
    permanent_attrition_bp: Option<i32>,
    attrition_source: &str,
) -> Projection {
    use crate::engagement::Basis;
    let days = crate::dates::days_between(as_of, target).max(0);
    let supply_of = |basis: Basis| -> BasisSupply {
        let group: Vec<&Person> = people.iter().filter(|p| p.basis == basis).collect();
        // A count that does not fit an `i64` leaves the supply unknown.
        let Ok(opening) = i64::try_from(group.len()) else {
            return BasisSupply {
                headcount: None,
                fte_centi: None,
                no_end_date: 0,
                leaving_before: 0,
            };
        };
        let opening_fte = checked_sum(group.iter().map(|p| i64::from(p.fte_percent.max(0_i32))));
        if basis == Basis::Permanent {
            return match (opening, permanent_attrition_bp) {
                (0, _) => BasisSupply {
                    headcount: Some(0),
                    fte_centi: Some(0),
                    no_end_date: 0,
                    leaving_before: 0,
                },
                (_, Some(bp)) => BasisSupply {
                    headcount: attrit(opening, bp, days),
                    fte_centi: opening_fte.and_then(|fte| attrit(fte, bp, days)),
                    no_end_date: 0,
                    leaving_before: 0,
                },
                (_, None) => BasisSupply {
                    headcount: None,
                    fte_centi: None,
                    no_end_date: 0,
                    leaving_before: 0,
                },
            };
        }
        // Engaged on the target date: no end recorded, or an end on or after it.
        let engaged = || {
            group
                .iter()
                .filter(|p| p.ends_on.is_none_or(|end| end >= target))
        };
        BasisSupply {
            headcount: i64::try_from(engaged().count()).ok(),
            fte_centi: checked_sum(engaged().map(|p| i64::from(p.fte_percent.max(0_i32)))),
            no_end_date: group.iter().filter(|p| p.ends_on.is_none()).count(),
            leaving_before: group
                .iter()
                .filter(|p| p.ends_on.is_some_and(|end| end < target))
                .count(),
        }
    };
    let permanent = supply_of(Basis::Permanent);
    let fixed_term = supply_of(Basis::FixedTerm);
    let contractor = supply_of(Basis::Contractor);
    let intern = supply_of(Basis::Intern);
    let parts = [permanent, fixed_term, contractor, intern];
    let sum = |pick: fn(&BasisSupply) -> Option<i64>| -> Option<i64> {
        parts
            .iter()
            .try_fold(0_i64, |total, part| total.checked_add(pick(part)?))
    };
    let mut assumptions = vec!["No hires are assumed.".to_string()];
    match permanent_attrition_bp {
        Some(bp) => assumptions.push(format!(
            "Permanent staff leave at {bp} basis points a year ({attrition_source}); the rate is applied to permanent staff only."
        )),
        None => assumptions.push(
            "Permanent staff: insufficient history for an attrition rate, so their supply is not projected.".to_string(),
        ),
    }
    assumptions.push(
        "Fixed-term, contractor and intern engagements leave the day after their recorded end date; a recorded extension has already moved it.".to_string(),
    );
    for (label, part) in [
        ("fixed-term", fixed_term),
        ("contractor", contractor),
        ("intern", intern),
    ] {
        if part.no_end_date > 0 {
            assumptions.push(format!(
                "{} {label} engagement(s) have no end date recorded and are counted as continuing.",
                part.no_end_date
            ));
        }
    }
    Projection {
        permanent,
        fixed_term,
        contractor,
        intern,
        total_headcount: sum(|p| p.headcount),
        total_fte_centi: sum(|p| p.fte_centi),
        assumptions,
    }
}

/// Headcount gap: demand minus projected supply. Positive is a shortfall,
/// negative a surplus. `None` when the difference does not fit an `i64`.
#[must_use]
pub fn headcount_gap(demand: i64, supply: i64) -> Option<i64> {
    demand.checked_sub(supply)
}

/// The contract FTE a department holds today, which is the evidence for the conversion lever
/// (WPM-R63). Contractors and fixed-term staff are kept apart; an intern is neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ContractFte {
    /// Contractors.
    pub contractor_headcount: usize,
    /// Their contracted FTE, in hundredths of an FTE.
    pub contractor_fte_centi: i64,
    /// Fixed-term staff.
    pub fixed_term_headcount: usize,
    /// Their contracted FTE, in hundredths of an FTE.
    pub fixed_term_fte_centi: i64,
}

impl ContractFte {
    /// True when anyone is engaged on a contract basis.
    #[must_use]
    pub fn any(&self) -> bool {
        self.contractor_headcount > 0 || self.fixed_term_headcount > 0
    }
}

/// Contractors and fixed-term staff among SQL-grouped `groups`, counted at today's contract
/// without expanding to per-worker rows (WPM-R63, WPM-R142, WPM-T672).
#[must_use]
pub fn contract_fte_groups(groups: &[WeightedPerson]) -> Option<ContractFte> {
    use crate::engagement::Basis;
    let matching = |basis: Basis| -> Vec<&WeightedPerson> {
        groups.iter().filter(|g| g.person.basis == basis).collect()
    };
    let contractors = matching(Basis::Contractor);
    let fixed_terms = matching(Basis::FixedTerm);
    Some(ContractFte {
        contractor_headcount: checked_group_count_usize(contractors.iter().map(|g| g.count))?,
        contractor_fte_centi: checked_group_fte(&contractors, false)?,
        fixed_term_headcount: checked_group_count_usize(fixed_terms.iter().map(|g| g.count))?,
        fixed_term_fte_centi: checked_group_fte(&fixed_terms, false)?,
    })
}

/// Contractors and fixed-term staff among `people`, counted at today's contract, whatever their
/// end date (a conversion is decided before the end, so an engagement that has not yet ended is
/// the one that can be converted).
#[must_use]
pub fn contract_fte(people: &[Person]) -> Option<ContractFte> {
    use crate::engagement::Basis;
    let on = |basis: Basis| people.iter().filter(move |p| p.basis == basis);
    Some(ContractFte {
        contractor_headcount: on(Basis::Contractor).count(),
        contractor_fte_centi: checked_sum(on(Basis::Contractor).map(|p| i64::from(p.fte_percent)))?,
        fixed_term_headcount: on(Basis::FixedTerm).count(),
        fixed_term_fte_centi: checked_sum(on(Basis::FixedTerm).map(|p| i64::from(p.fte_percent)))?,
    })
}

/// What the conversion plans of a department's contract staff come to (WPM-T164). A plan to convert
/// that a person has **approved** is an agreed conversion; one only **proposed** is a hope. The
/// planner is shown both apart, and neither changes the projected supply: an agreed conversion keeps
/// a fixed-term or contract worker beyond their end date, so the projection understates it, and the
/// planner decides what to make of that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConversionCover {
    /// People whose conversion to permanent a person has approved.
    pub agreed_headcount: usize,
    /// Their contracted FTE, in hundredths of an FTE.
    pub agreed_fte_centi: i64,
    /// People whose conversion is proposed and not yet approved.
    pub hoped_headcount: usize,
    /// Their contracted FTE, in hundredths of an FTE.
    pub hoped_fte_centi: i64,
}

/// Count the open plans to convert. `plans` is each plan's status and its worker's FTE; a plan that
/// is done, abandoned or of any other status is not counted (a done one has already made the worker
/// permanent, so they are in the supply).
#[must_use]
pub fn conversion_cover(plans: &[(&str, i32)]) -> Option<ConversionCover> {
    let with = |status: &str| {
        let open = plans.iter().filter(move |(s, _)| *s == status);
        (
            open.clone().count(),
            checked_sum(open.map(|(_, fte)| i64::from(*fte))),
        )
    };
    let (agreed_headcount, agreed_fte) = with("approved");
    let (hoped_headcount, hoped_fte) = with("proposed");
    Some(ConversionCover {
        agreed_headcount,
        agreed_fte_centi: agreed_fte?,
        hoped_headcount,
        hoped_fte_centi: hoped_fte?,
    })
}

/// Suggested levers for a headcount gap — suggestions with evidence, never
/// decisions (WPM-D28). "Convert contingent to permanent" is offered only for a shortfall in a
/// department that has contract FTE to convert (WPM-R63).
#[must_use]
pub fn suggested_levers(gap: i64, contract: &ContractFte) -> Vec<&'static str> {
    match gap.cmp(&0) {
        std::cmp::Ordering::Greater => {
            let mut levers = vec!["hire"];
            if contract.any() {
                levers.push("convert_contingent");
            }
            levers.extend(["fixed_term_hire", "engage_contractor", "reskill", "promote"]);
            levers
        }
        std::cmp::Ordering::Less => vec!["redeploy"],
        std::cmp::Ordering::Equal => Vec::new(),
    }
}

/// No shortfall: the floor of [`competency_shortfall`].
const NO_SHORTFALL: usize = 0;

/// People still needed with a skill: the line's headcount less those
/// already proficient (never negative).
#[must_use]
pub fn competency_shortfall(needed: usize, proficient: usize) -> usize {
    // More proficient people than the line needs leave none to find: the shortfall is never negative (the doc above).
    needed.checked_sub(proficient).unwrap_or(NO_SHORTFALL)
}

/// Split `(declared level, people)` counts at a requirement's bar: those at or
/// above it are proficient, those declared below it are the reskill pool.
/// `None` when the counts do not fit a `usize`.
#[must_use]
pub fn proficiency_split<'a>(
    declared: impl IntoIterator<Item = &'a (i32, usize)>,
    min_proficiency: i32,
) -> Option<(usize, usize)> {
    declared
        .into_iter()
        .try_fold((0_usize, 0_usize), |(proficient, pool), (level, n)| {
            if *level >= min_proficiency {
                Some((proficient.checked_add(*n)?, pool))
            } else {
                Some((proficient, pool.checked_add(*n)?))
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(basis: crate::engagement::Basis, fte: i32, ends: Option<Date>) -> Person {
        Person {
            basis,
            fte_percent: fte,
            ends_on: ends,
        }
    }

    #[test]
    fn each_basis_is_projected_on_its_own_terms() {
        use crate::engagement::Basis::{Contractor, FixedTerm, Intern, Permanent};
        let as_of = day(2026, 1, 1);
        let target = day(2026, 7, 1);
        let people = [
            person(Permanent, 100, None),
            person(Permanent, 50, None),
            person(FixedTerm, 100, Some(day(2026, 7, 1))), // ends on the target date: still engaged
            person(FixedTerm, 100, Some(day(2026, 6, 30))), // ends the day before: gone
            person(Contractor, 100, Some(day(2026, 12, 31))), // an extension past the target
            person(Contractor, 80, None),                  // no end date: counted, and named
            person(Intern, 100, Some(day(2026, 3, 1))),
        ];
        let p = project_by_basis(&people, as_of, target, Some(0), "stated");
        assert_eq!(p.fixed_term.headcount, Some(1));
        assert_eq!(p.fixed_term.fte_centi, Some(100));
        assert_eq!(p.fixed_term.leaving_before, 1);
        assert_eq!(p.contractor.headcount, Some(2));
        assert_eq!(p.contractor.fte_centi, Some(180));
        assert_eq!(p.contractor.no_end_date, 1);
        assert_eq!(p.intern.headcount, Some(0));
        // With no attrition every permanent worker stays.
        assert_eq!(p.permanent.headcount, Some(2));
        assert_eq!(p.permanent.fte_centi, Some(150));
        assert_eq!(p.total_headcount, Some(5));
        assert_eq!(p.total_fte_centi, Some(100 + 150 + 180));
        assert!(
            p.assumptions
                .iter()
                .any(|a| a.contains("1 contractor engagement(s) have no end date"))
        );
    }

    /// WPM-R85, WPM-R98. Only a completed conversion carries supply past the old end
    /// without an extension. Its new basis needs a permanent attrition estimate.
    #[test]
    fn conversion_changes_the_forecast_after_the_contract_end() {
        use crate::engagement::Basis::{Contractor, FixedTerm, Permanent};
        let end = day(2026, 6, 30);
        let tomorrow = day(2026, 7, 1);
        for basis in [Contractor, FixedTerm] {
            let contract = [person(basis, 65, Some(end))];
            let last = project_by_basis(&contract, end, end, None, "none");
            assert_eq!(
                (last.total_headcount, last.total_fte_centi),
                (Some(1), Some(65))
            );
            let expired = project_by_basis(&contract, end, tomorrow, None, "none");
            assert_eq!(
                (expired.total_headcount, expired.total_fte_centi),
                (Some(0), Some(0))
            );
        }
        let converted = [person(Permanent, 65, None)];
        let unknown = project_by_basis(&converted, end, tomorrow, None, "none");
        assert_eq!(
            (unknown.total_headcount, unknown.total_fte_centi),
            (None, None)
        );
        let retained = project_by_basis(&converted, end, tomorrow, Some(0), "stated");
        assert_eq!(
            (retained.total_headcount, retained.total_fte_centi),
            (Some(1), Some(65))
        );
    }

    #[test]
    fn attrition_applies_to_permanent_staff_only() {
        use crate::engagement::Basis::{Contractor, Permanent};
        let as_of = day(2026, 1, 1);
        let target = day(2027, 1, 1); // 365 calendar days
        let mut people = vec![person(Contractor, 100, Some(day(2028, 1, 1))); 10];
        people.extend(vec![person(Permanent, 100, None); 10]);
        // 10% a year: one of ten permanent staff leaves; the ten contractors are untouched.
        let p = project_by_basis(&people, as_of, target, Some(1_000), "observed");
        assert_eq!(p.permanent.headcount, Some(9));
        assert_eq!(p.permanent.fte_centi, Some(900));
        assert_eq!(p.contractor.headcount, Some(10));
        assert_eq!(p.total_headcount, Some(19));
        assert!(
            p.assumptions
                .iter()
                .any(|a| a.contains("permanent staff only"))
        );
    }

    #[test]
    fn permanent_without_a_rate_is_unknown_never_zero() {
        use crate::engagement::Basis::{Contractor, Permanent};
        let people = [
            person(Permanent, 100, None),
            person(Contractor, 100, Some(day(2027, 1, 1))),
        ];
        let p = project_by_basis(&people, day(2026, 1, 1), day(2026, 7, 1), None, "none");
        assert_eq!(p.permanent.headcount, None, "insufficient history");
        assert_eq!(p.permanent.fte_centi, None);
        assert_eq!(
            p.contractor.headcount,
            Some(1),
            "known end dates need no history"
        );
        assert_eq!(
            p.total_headcount, None,
            "a total with an unknown part is unknown"
        );
        assert_eq!(p.total_fte_centi, None);
        assert!(
            p.assumptions
                .iter()
                .any(|a| a.contains("insufficient history"))
        );
    }

    #[test]
    fn no_permanent_staff_is_a_known_zero_even_without_a_rate() {
        use crate::engagement::Basis::Contractor;
        let people = [person(Contractor, 100, Some(day(2027, 1, 1)))];
        let p = project_by_basis(&people, day(2026, 1, 1), day(2026, 7, 1), None, "none");
        assert_eq!(p.permanent.headcount, Some(0));
        assert_eq!(p.total_headcount, Some(1));
    }

    #[test]
    fn a_target_in_the_past_projects_no_attrition() {
        use crate::engagement::Basis::Permanent;
        let people = [person(Permanent, 100, None)];
        let p = project_by_basis(
            &people,
            day(2026, 6, 1),
            day(2026, 1, 1),
            Some(5_000),
            "stated",
        );
        assert_eq!(p.permanent.headcount, Some(1));
    }

    fn day(y: i32, m: u32, d: u32) -> Date {
        crate::dates::ymd(y, m, d).expect("valid date")
    }

    /// Plans are one-way: draft → active → archived.
    #[test]
    fn lifecycle_machine() {
        assert!(check_transition("draft", "active").is_ok());
        assert!(check_transition("active", "archived").is_ok());
        assert!(check_transition("draft", "archived").is_ok());
        assert!(check_transition("archived", "active").is_err());
        assert!(check_transition("active", "draft").is_err());
        for (from, to) in MACHINE {
            assert!(STATUSES.contains(from) && STATUSES.contains(to));
        }
    }

    /// A plan needs a name, an ordered horizon, and an in-range assumption.
    #[test]
    fn plans_are_validated() {
        let (a, b) = (day(2027, 1, 1), day(2027, 12, 31));
        assert!(validate_plan("FY27", a, b, Some(1200)).is_ok());
        assert!(validate_plan("FY27", a, b, None).is_ok());
        assert!(validate_plan(" ", a, b, None).is_err());
        assert!(validate_plan("x", b, a, None).is_err());
        assert!(validate_plan("x", a, b, Some(10_001)).is_err());
        assert!(validate_plan("x", a, b, Some(-1)).is_err());
    }

    /// A demand line must sit inside the horizon with a sane headcount.
    #[test]
    fn lines_are_validated() {
        let (a, b) = (day(2027, 1, 1), day(2027, 12, 31));
        assert!(validate_line("eng", day(2027, 6, 30), a, b, 12).is_ok());
        assert!(
            validate_line("eng", a, a, b, 0).is_ok(),
            "zero is a real target"
        );
        assert!(validate_line("", day(2027, 6, 30), a, b, 1).is_err());
        assert!(validate_line("eng", day(2028, 1, 1), a, b, 1).is_err());
        assert!(validate_line("eng", day(2027, 6, 30), a, b, -1).is_err());
        assert!(validate_line("eng", day(2027, 6, 30), a, b, 100_001).is_err());
    }

    #[test]
    fn a_total_that_does_not_fit_is_unknown() {
        assert_eq!(checked_sum([1, 2].into_iter()), Some(3));
        assert_eq!(checked_sum([i64::MAX, 1].into_iter()), None);
        let huge = [
            snap(day(2026, 1, 1), i64::MAX, None),
            snap(day(2026, 7, 1), 1, Some(0)),
            snap(day(2027, 1, 1), 1, Some(0)),
        ];
        assert_eq!(observed_attrition_bp(&huge), None);
        let many_leavers = [
            snap(day(2026, 1, 1), 1, None),
            snap(day(2026, 7, 1), 1, Some(i64::MAX)),
            snap(day(2027, 1, 1), 1, Some(i64::MAX)),
        ];
        assert_eq!(observed_attrition_bp(&many_leavers), None);
        let big_rate = [
            snap(day(2026, 1, 1), 1, None),
            snap(day(2026, 7, 1), 1, Some(i64::MAX)),
            snap(day(2027, 1, 1), 1, Some(0)),
        ];
        assert_eq!(observed_attrition_bp(&big_rate), None, "rate does not fit");
        assert_eq!(attrit(i64::MAX, i32::MAX, i64::MAX), None);
    }

    fn snap(d: Date, headcount: i64, leavers: Option<i64>) -> Snap {
        Snap {
            as_of: d,
            headcount,
            leavers,
        }
    }

    /// An observed rate needs enough snapshots over enough time; otherwise
    /// it is `None`, not a guess.
    #[test]
    fn observed_attrition_needs_history() {
        assert_eq!(observed_attrition_bp(&[]), None);
        let two = [
            snap(day(2026, 1, 1), 100, None),
            snap(day(2026, 7, 1), 100, Some(5)),
        ];
        assert_eq!(
            observed_attrition_bp(&two),
            None,
            "two snapshots are not enough"
        );
        let gap = [
            snap(day(2026, 1, 1), 100, None),
            snap(day(2026, 7, 1), 100, None),
            snap(day(2027, 1, 1), 100, Some(5)),
        ];
        assert_eq!(
            observed_attrition_bp(&gap),
            None,
            "a snapshot without a leavers figure breaks the window"
        );
        let short = [
            snap(day(2026, 1, 1), 100, None),
            snap(day(2026, 1, 8), 100, Some(1)),
            snap(day(2026, 1, 15), 100, Some(1)),
            snap(day(2026, 1, 22), 100, Some(1)),
        ];
        assert_eq!(
            observed_attrition_bp(&short),
            None,
            "three weeks is too short"
        );
    }

    /// 10 leavers over 365 days at a mean headcount of 100 is 1000 bp.
    #[test]
    fn observed_attrition_is_annualised() {
        let series = [
            snap(day(2026, 1, 1), 100, None),
            snap(day(2026, 7, 1), 100, Some(5)),
            snap(day(2027, 1, 1), 100, Some(5)),
        ];
        // 365 days: 10 leavers / mean 100 = 10% = 1000 bp.
        assert_eq!(observed_attrition_bp(&series), Some(1000));
        // Order of input does not matter.
        let shuffled = [series[2], series[0], series[1]];
        assert_eq!(observed_attrition_bp(&shuffled), Some(1000));
        // No leavers is a real 0, not absent.
        let none = [
            snap(day(2026, 1, 1), 50, None),
            snap(day(2026, 7, 1), 50, Some(0)),
            snap(day(2027, 1, 1), 50, Some(0)),
        ];
        assert_eq!(observed_attrition_bp(&none), Some(0));
        let empty = [
            snap(day(2026, 1, 1), 0, None),
            snap(day(2026, 7, 1), 0, Some(0)),
            snap(day(2027, 1, 1), 0, Some(0)),
        ];
        assert_eq!(observed_attrition_bp(&empty), None, "no base ⇒ no rate");
    }

    /// Supply falls by expected leavers, rounds to a person, never goes
    /// below zero, and assumes no hires.
    #[test]
    fn supply_projection() {
        assert_eq!(project_supply(100, 1000, 365), Some(90));
        assert_eq!(project_supply(100, 1000, 0), Some(100), "today is today");
        assert_eq!(project_supply(100, 0, 365), Some(100));
        assert_eq!(
            project_supply(100, 1000, 182),
            Some(95),
            "half a year ≈ 5 leavers"
        );
        assert_eq!(
            project_supply(3, 10_000, 365 * 5),
            Some(0),
            "never negative"
        );
        assert_eq!(project_supply(0, 1000, 365), Some(0));
        assert_eq!(
            project_supply(usize::MAX, i32::MAX, i64::MAX),
            None,
            "an overflow is unknown, not a number"
        );
        assert_eq!(project_supply(usize::MAX, 0, 0), None, "too many to count");
        assert_eq!(
            project_supply(100, 1000, -5),
            Some(100),
            "past dates do not grow supply"
        );
    }

    /// Gap sign and lever suggestions.
    #[test]
    fn gap_and_levers() {
        assert_eq!(headcount_gap(12, 9), Some(3));
        assert_eq!(headcount_gap(8, 9), Some(-1));
        assert_eq!(headcount_gap(i64::MAX, -1), None);
        assert_eq!(headcount_gap(i64::MIN, 1), None);
        assert_eq!(
            suggested_levers(3, &ContractFte::default()),
            [
                "hire",
                "fixed_term_hire",
                "engage_contractor",
                "reskill",
                "promote"
            ]
        );
        assert_eq!(suggested_levers(-1, &ContractFte::default()), ["redeploy"]);
        assert_eq!(
            suggested_levers(0, &ContractFte::default()),
            Vec::<&str>::new()
        );
        assert_eq!(competency_shortfall(10, 4), 6);
        assert_eq!(competency_shortfall(3, 8), 0);
    }

    /// The bar is inclusive; no declarations is nobody, not an error.
    #[test]
    fn declared_levels_split_at_the_bar() {
        assert_eq!(
            proficiency_split(&[(2, 3), (3, 4), (4, 1), (1, 6)], 3),
            Some((5, 9))
        );
        assert_eq!(proficiency_split(&[], 3), Some((0, 0)));
        assert_eq!(proficiency_split(&[(3, usize::MAX), (4, 1)], 3), None);
        assert_eq!(proficiency_split(&[(1, usize::MAX), (2, 1)], 3), None);
        assert_eq!(
            proficiency_split(&[(3, 2)], 3),
            Some((2, 0)),
            "at the bar is proficient"
        );
    }

    #[test]
    fn a_line_basis_needs_an_end_date_only_where_the_basis_ends() {
        let on = day(2026, 6, 1);
        let end = Some(day(2027, 6, 1));
        assert!(validate_line_basis("permanent", on, None, 2, None).is_ok());
        assert!(validate_line_basis("permanent", on, end, 2, None).is_err());
        assert!(validate_line_basis("fixed_term", on, None, 2, None).is_err());
        assert!(validate_line_basis("fixed_term", on, end, 2, None).is_ok());
        assert!(validate_line_basis("contractor", on, end, 2, None).is_ok());
        assert!(validate_line_basis("intern", on, None, 2, None).is_ok());
        assert!(validate_line_basis("intern", on, end, 2, None).is_ok());
        assert!(validate_line_basis("volunteer", on, None, 2, None).is_err());
        assert!(
            validate_line_basis("fixed_term", on, Some(on), 2, None).is_err(),
            "the end is after the target date, not on it"
        );
    }

    #[test]
    fn an_fte_target_is_bounded_by_the_heads() {
        let on = day(2026, 6, 1);
        assert!(validate_line_basis("permanent", on, None, 3, Some(300)).is_ok());
        assert!(validate_line_basis("permanent", on, None, 3, Some(301)).is_err());
        assert!(validate_line_basis("permanent", on, None, 3, Some(-1)).is_err());
        assert!(validate_line_basis("permanent", on, None, 3, Some(0)).is_ok());
    }

    #[test]
    fn a_requisition_duration_follows_the_basis() {
        assert!(validate_requisition_basis("permanent", None).is_ok());
        assert!(validate_requisition_basis("permanent", Some(6)).is_err());
        assert!(validate_requisition_basis("contractor", None).is_err());
        assert!(validate_requisition_basis("contractor", Some(6)).is_ok());
        assert!(validate_requisition_basis("fixed_term", Some(0)).is_err());
        assert!(validate_requisition_basis("fixed_term", Some(120)).is_ok());
        assert!(validate_requisition_basis("fixed_term", Some(121)).is_err());
        assert!(validate_requisition_basis("intern", None).is_ok());
    }

    #[test]
    fn a_duration_ends_the_day_before_the_same_day_later() {
        assert_eq!(end_from_duration(day(2026, 1, 5), 6), Some(day(2026, 7, 4)));
        assert_eq!(
            end_from_duration(day(2026, 1, 31), 1),
            Some(day(2026, 2, 27))
        );
        assert_eq!(
            end_from_duration(day(2026, 1, 1), 12),
            Some(day(2026, 12, 31))
        );
        assert_eq!(end_from_duration(day(2026, 1, 1), -1), None);
    }

    #[test]
    fn demand_fte_is_unknown_when_any_line_gives_none() {
        let line = |p: Option<&str>, basis: &str, h: i64, f: Option<i64>| DemandLine {
            programme: p.map(str::to_string),
            basis: basis.into(),
            headcount: h,
            fte_percent: f,
        };
        let Breakdown {
            total: all,
            by_basis,
            by_programme,
        } = demand_breakdown(&[
            line(Some("thing:a"), "permanent", 2, Some(200)),
            line(Some("thing:a"), "fixed_term", 1, Some(50)),
            line(None, "permanent", 3, None),
        ]);
        assert_eq!(
            (all.headcount, all.fte_percent),
            (Some(6), None),
            "one unknown makes the total unknown"
        );
        let basis = |name: &str| {
            by_basis
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, t)| t.clone())
        };
        assert_eq!(
            basis("fixed_term").unwrap(),
            DemandTotal {
                headcount: Some(1),
                fte_percent: Some(50)
            }
        );
        assert_eq!(
            basis("permanent").unwrap(),
            DemandTotal {
                headcount: Some(5),
                fte_percent: None
            }
        );
        let prog = by_programme
            .iter()
            .find(|(k, _)| k.as_deref() == Some("thing:a"))
            .unwrap();
        assert_eq!(
            prog.1,
            DemandTotal {
                headcount: Some(3),
                fte_percent: Some(250)
            }
        );
        assert!(
            by_programme.iter().any(|(k, _)| k.is_none()),
            "lines with no programme stay apart"
        );
    }

    #[test]
    fn demand_sums_that_do_not_fit_are_unknown_not_wrapped() {
        let line = |h: i64, f: Option<i64>| DemandLine {
            programme: None,
            basis: "permanent".into(),
            headcount: h,
            fte_percent: f,
        };
        let all = demand_breakdown(&[line(i64::MAX, Some(i64::MAX)), line(1, Some(1))]).total;
        assert_eq!((all.headcount, all.fte_percent), (None, None));
        let none = demand_breakdown(&[]).total;
        assert_eq!((none.headcount, none.fte_percent), (Some(0), Some(0)));
    }

    #[test]
    fn fte_above_what_the_headcount_allows_is_refused_even_past_i32() {
        let check = |headcount: i32, fte: i32| {
            validate_line_basis("permanent", day(2026, 1, 1), None, headcount, Some(fte)).is_ok()
        };
        assert!(check(2, 200));
        assert!(!check(2, 201));
        assert!(!check(2, -1));
        // 100 × headcount does not fit an i32: the bound is beyond every i32 FTE.
        assert!(check(i32::MAX, i32::MAX));
        assert!(!check(i32::MAX, -1));
        assert!(!check(i32::MIN, 0));
    }

    #[test]
    fn a_shortfall_offers_the_contingent_levers_too() {
        let none = ContractFte::default();
        let levers = suggested_levers(2, &none);
        assert!(levers.contains(&"fixed_term_hire") && levers.contains(&"engage_contractor"));
        assert_eq!(levers[0], "hire");
        assert!(!suggested_levers(-1, &none).contains(&"engage_contractor"));
    }

    #[test]
    fn contract_fte_counts_each_contract_basis_apart() {
        use crate::engagement::Basis;
        let c = contract_fte(&[
            person(Basis::Permanent, 100, None),
            person(Basis::Contractor, 100, None),
            person(Basis::Contractor, 50, None),
            person(Basis::FixedTerm, 80, None),
            person(Basis::Intern, 100, None),
        ])
        .unwrap();
        assert_eq!((c.contractor_headcount, c.contractor_fte_centi), (2, 150));
        assert_eq!((c.fixed_term_headcount, c.fixed_term_fte_centi), (1, 80));
        assert!(c.any());
        assert!(
            !contract_fte(&[
                person(Basis::Permanent, 100, None),
                person(Basis::Intern, 100, None)
            ])
            .unwrap()
            .any()
        );
    }

    #[test]
    fn conversion_cover_keeps_agreed_and_hoped_apart_and_ignores_settled_plans() {
        let cover = conversion_cover(&[
            ("approved", 100),
            ("approved", 50),
            ("proposed", 100),
            ("done", 100),
            ("abandoned", 100),
        ]);
        assert_eq!(
            cover,
            Some(ConversionCover {
                agreed_headcount: 2,
                agreed_fte_centi: 150,
                hoped_headcount: 1,
                hoped_fte_centi: 100,
            })
        );
        assert_eq!(conversion_cover(&[]), Some(ConversionCover::default()));
    }

    #[test]
    fn the_conversion_lever_needs_a_shortfall_and_contract_fte() {
        use crate::engagement::Basis;
        let with = contract_fte(&[person(Basis::FixedTerm, 100, None)]).unwrap();
        let none = ContractFte::default();
        assert_eq!(
            suggested_levers(2, &with)[..2],
            ["hire", "convert_contingent"]
        );
        assert!(!suggested_levers(2, &none).contains(&"convert_contingent"));
        assert!(!suggested_levers(-1, &with).contains(&"convert_contingent"));
        assert_eq!(suggested_levers(0, &with), [] as [&str; 0]);
    }

    #[test]
    fn an_unknown_requisition_basis_is_refused() {
        assert_eq!(
            validate_requisition_basis("gig", None),
            Err("basis must be permanent, fixed_term, contractor or intern".to_string())
        );
        // Overflow in attrition projection returns None rather than wrapping or saturating.
        assert_eq!(project_supply(usize::MAX, 100, 365), None);
        assert_eq!(attrit(i64::MAX, i32::MAX, i64::MAX), None);
        assert_eq!(end_from_duration(Date::MAX, 1), None);
        assert_eq!(
            end_from_duration(jiff::civil::date(2026, 1, 1), i32::MAX),
            None
        );
        assert_eq!(
            observed_attrition_bp(&[
                Snap {
                    as_of: jiff::civil::date(2026, 1, 1),
                    headcount: i64::MAX,
                    leavers: None,
                },
                Snap {
                    as_of: jiff::civil::date(2026, 6, 1),
                    headcount: 1,
                    leavers: Some(1),
                },
            ]),
            None
        );
        assert_eq!(
            observed_attrition_bp(&[
                Snap {
                    as_of: jiff::civil::date(2026, 1, 1),
                    headcount: 10,
                    leavers: None,
                },
                Snap {
                    as_of: jiff::civil::date(2026, 6, 1),
                    headcount: 10,
                    leavers: Some(i64::MAX),
                },
                Snap {
                    as_of: jiff::civil::date(2026, 7, 1),
                    headcount: 10,
                    leavers: Some(1),
                },
            ]),
            None
        );
    }

    #[test]
    fn weighted_groups_match_expanded_people_across_bases_ftes_dates_unknowns_and_overflow() {
        use crate::engagement::Basis;
        // WPM-R142, WPM-T672: weighted group projection equals expanded Person slice exactly.
        let as_of = day(2026, 1, 1);
        let target = day(2026, 7, 1);
        let groups = vec![
            WeightedPerson {
                person: person(Basis::Permanent, 100, None),
                count: 40,
            },
            WeightedPerson {
                person: person(Basis::Permanent, 60, None),
                count: 15,
            },
            WeightedPerson {
                person: person(Basis::Permanent, 0, None),
                count: 0, // zero-count group ignored
            },
            WeightedPerson {
                person: person(Basis::FixedTerm, 80, Some(day(2026, 6, 30))), // leaves before target
                count: 5,
            },
            WeightedPerson {
                person: person(Basis::FixedTerm, 100, Some(day(2026, 7, 1))), // engaged on target
                count: 7,
            },
            WeightedPerson {
                person: person(Basis::FixedTerm, 50, None), // unknown end date
                count: 3,
            },
            WeightedPerson {
                person: person(Basis::Contractor, 100, Some(day(2026, 12, 31))),
                count: 9,
            },
            WeightedPerson {
                person: person(Basis::Contractor, 100, None),
                count: 2,
            },
            WeightedPerson {
                person: person(Basis::Intern, 100, Some(day(2026, 5, 1))),
                count: 4,
            },
            WeightedPerson {
                person: person(Basis::Intern, 50, None),
                count: 6,
            },
        ];
        let expanded: Vec<Person> = groups
            .iter()
            .flat_map(|g| std::iter::repeat_n(g.person, g.count))
            .collect();

        assert_eq!(group_headcount(&groups), Some(expanded.len()));
        assert_eq!(contract_fte_groups(&groups), contract_fte(&expanded));

        for (rate, source) in [
            (None, "none"),
            (Some(0), "stated"),
            (Some(1_000), "observed"),
            (Some(10_000), "stated"),
        ] {
            assert_eq!(
                project_by_basis_groups(&groups, as_of, target, rate, source),
                project_by_basis(&expanded, as_of, target, rate, source),
                "rate={rate:?}"
            );
        }

        // Overflow handling: huge counts return None rather than wrapping or saturating.
        let overflow_count = vec![
            WeightedPerson {
                person: person(Basis::Permanent, 100, None),
                count: usize::MAX,
            },
            WeightedPerson {
                person: person(Basis::Permanent, 100, None),
                count: 1,
            },
        ];
        assert_eq!(group_headcount(&overflow_count), None);
        let overflow_proj =
            project_by_basis_groups(&overflow_count, as_of, target, Some(500), "stated");
        assert_eq!(overflow_proj.permanent.headcount, None);
        assert_eq!(overflow_proj.total_headcount, None);

        let fte_overflow = vec![WeightedPerson {
            person: person(Basis::Contractor, 100, Some(day(2026, 12, 31))),
            count: usize::try_from(i64::MAX / 50).unwrap(),
        }];
        assert_eq!(contract_fte_groups(&fte_overflow), None);
        let fte_proj = project_by_basis_groups(&fte_overflow, as_of, target, Some(0), "stated");
        assert_eq!(fte_proj.contractor.fte_centi, None);
        assert_eq!(fte_proj.total_fte_centi, None);
    }

    #[test]
    fn a_basis_with_everyone_s_end_date_recorded_adds_no_assumption_about_one() {
        let people = [person(
            crate::engagement::Basis::Contractor,
            100,
            Some(day(2026, 12, 31)),
        )];
        let (as_of, target) = (day(2026, 1, 1), day(2026, 7, 1));
        let grouped = [WeightedPerson {
            person: people[0],
            count: 2,
        }];
        for p in [
            project_by_basis(&people, as_of, target, None, "none"),
            project_by_basis_groups(&grouped, as_of, target, None, "none"),
        ] {
            assert!(
                !p.assumptions.iter().any(|a| a.contains("no end date")),
                "{:?}",
                p.assumptions
            );
        }
    }
}
