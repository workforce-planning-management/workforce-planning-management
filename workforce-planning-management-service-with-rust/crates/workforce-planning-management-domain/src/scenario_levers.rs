//! **Scenario lineage and levers** (WPM-R261, WPM-D212), DB-free and clock-free.
//!
//! A scenario starts as a copy of a base plan (recording its parent plan and version),
//! carries named assumption levers (budget change or freeze, hiring freeze, supply
//! shortage, recruitment lag, and objective priority order), and publishes immutable
//! numbered versions for side-by-side comparison (WPM-D212).
//!
//! Forecasting applies every lever transparently, names every lever applied in the
//! answer, clamps shortages at zero supply while reporting any excess loss, treats an
//! unrecorded recruitment lag as `unknown` (never zero), and lists unmet demand lines
//! in priority order.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::capacity::{MAX_FTE_CENTI, shift_month};

/// Maximum recruitment lag in calendar months.
pub const MAX_LAG_MONTHS: u32 = 36_u32;
/// Minimum budget change in basis points (-100%).
pub const MIN_BUDGET_DELTA_BP: i32 = -10_000_i32;
/// Maximum budget change in basis points (+100%).
pub const MAX_BUDGET_DELTA_BP: i32 = 10_000_i32;

/// Publication state of a scenario version (WPM-D212).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionState {
    /// Editable freely while planning.
    Draft,
    /// Immutable numbered snapshot for comparison and forecast accuracy tracking.
    Published,
}

/// Lineage metadata linking a scenario version back to its parent plan/version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenarioVersion {
    /// Identifier of this scenario plan.
    pub plan_pid: Uuid,
    /// Base plan this scenario was copied from (`None` for a root plan).
    pub parent_plan_pid: Option<Uuid>,
    /// Version number of the parent plan at the time of copy.
    pub parent_version_number: Option<u32>,
    /// Number of this version (1-based).
    pub version_number: u32,
    /// Lifecycle state.
    pub state: VersionState,
    /// Actor who published this version (`None` while `Draft`).
    pub published_by: Option<String>,
    /// Date this version was published (`None` while `Draft`).
    pub published_on: Option<Date>,
}

/// Create a new `Draft` scenario version copied from `parent` (WPM-R261).
///
/// # Errors
/// Refuses copying a plan onto itself or from a parent with version number `0`.
pub fn copy_from_parent(
    parent: &ScenarioVersion,
    new_plan_pid: Uuid,
) -> Result<ScenarioVersion, &'static str> {
    if new_plan_pid == parent.plan_pid {
        return Err("copied scenario must have a distinct plan_pid from its parent");
    }
    if parent.version_number == 0_u32 {
        return Err("parent version_number must be at least 1");
    }
    Ok(ScenarioVersion {
        plan_pid: new_plan_pid,
        parent_plan_pid: Some(parent.plan_pid),
        parent_version_number: Some(parent.version_number),
        version_number: 1_u32,
        state: VersionState::Draft,
        published_by: None,
        published_on: None,
    })
}

/// Check whether `version` may be modified in place (WPM-D212).
///
/// # Errors
/// Refuses edits to a `Published` version.
pub fn check_editable(version: &ScenarioVersion) -> Result<(), &'static str> {
    match version.state {
        VersionState::Draft => Ok(()),
        VersionState::Published => {
            Err("published scenario versions are immutable; create a new version instead")
        }
    }
}

/// Publish a `Draft` version into an immutable numbered version (WPM-D212).
///
/// # Errors
/// Refuses publishing a version that is already published, has an invalid actor, or carries
/// invalid levers.
pub fn publish_version(
    draft: &ScenarioVersion,
    levers: &LeverSet,
    actor: &str,
    published_on: Date,
) -> Result<ScenarioVersion, Vec<String>> {
    let mut problems = Vec::new();
    if draft.state != VersionState::Draft {
        problems.push("only a draft scenario version can be published".to_string());
    }
    if draft.version_number == 0_u32 {
        problems.push("version_number must be at least 1".to_string());
    }
    if actor.trim().is_empty() {
        problems.push("published_by actor is required".to_string());
    }
    problems.extend(validate_levers(levers));
    if !problems.is_empty() {
        return Err(problems);
    }
    Ok(ScenarioVersion {
        state: VersionState::Published,
        published_by: Some(actor.trim().to_string()),
        published_on: Some(published_on),
        ..draft.clone()
    })
}

/// Budget lever applied to a scenario (WPM-R261).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BudgetLever {
    /// Adjust budget by `delta_bp` basis points (`-500` = -5%) from `from_month` (first of month).
    ChangePercent {
        /// First month affected (must be day 1).
        from_month: Date,
        /// Basis-point change (`-10_000..=10_000`).
        delta_bp: i32,
    },
    /// Adjust budget by a fixed minor-unit amount from `from_month` (first of month).
    ChangeAmount {
        /// First month affected (must be day 1).
        from_month: Date,
        /// Signed minor-unit delta.
        delta_minor: i64,
        /// Three-letter uppercase ISO 4217 currency code.
        currency: String,
    },
    /// Freeze budget from `from_month`, stopping new hires from that month onwards.
    Freeze {
        /// First month frozen (must be day 1).
        from_month: Date,
    },
}

/// Target scope of a hiring freeze lever.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub enum FreezeScope {
    /// Applies to the entire scenario.
    All,
    /// Applies to one organizational unit or department.
    Unit {
        /// Unit/department name.
        name: String,
    },
    /// Applies to one role profile or job title.
    Role {
        /// Role name.
        name: String,
    },
}

/// A hiring freeze over a scope and month window (positions are frozen, never abolished).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HiringFreeze {
    /// Scope of the freeze.
    pub scope: FreezeScope,
    /// First frozen month (day 1, inclusive).
    pub from_month: Date,
    /// Optional last frozen month (day 1, inclusive); `None` means open-ended.
    #[serde(default)]
    pub until_month: Option<Date>,
}

/// Target scope of a supply shortage lever.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub enum ShortageScope {
    /// Applies across all supply lines.
    All,
    /// Applies to one skill pool.
    Pool {
        /// Pool identifier.
        pool_pid: Uuid,
    },
    /// Applies to one unit/department.
    Unit {
        /// Unit/department name.
        name: String,
    },
    /// Applies to one role.
    Role {
        /// Role name.
        name: String,
    },
}

/// Supply shock reducing available FTE from a month onwards (sickness, industrial action, supplier exit).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortageLever {
    /// Scope of the shortage.
    pub scope: ShortageScope,
    /// First month affected (day 1, inclusive).
    pub from_month: Date,
    /// Optional last month affected (day 1, inclusive); `None` means open-ended.
    #[serde(default)]
    pub until_month: Option<Date>,
    /// FTE lost in hundredths (`1..=MAX_FTE_CENTI`).
    pub loss_fte_centi: i64,
    /// Short label explaining the assumption (e.g. "supplier contract ends").
    pub label: String,
}

/// Target scope of a recruitment lag assumption.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub enum LagScope {
    /// Scenario-wide default lag.
    Default,
    /// Unit-specific lag override.
    Unit {
        /// Unit/department name.
        name: String,
    },
    /// Role-specific lag override (most specific).
    Role {
        /// Role name.
        name: String,
    },
}

/// Calendar months from hire approval to start. `None` means `unknown` (never assumed 0).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecruitmentLag {
    /// Scope of this lag rule.
    pub scope: LagScope,
    /// Calendar months (`0..=36`), or `None` when observed history is insufficient (`unknown`).
    pub lag_months: Option<u32>,
}

/// Complete set of levers attached to a scenario version.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LeverSet {
    /// Optional budget change or freeze.
    pub budget: Option<BudgetLever>,
    /// Hiring freezes (positions are frozen, never abolished).
    pub hiring_freezes: Vec<HiringFreeze>,
    /// Supply shortages.
    pub shortages: Vec<ShortageLever>,
    /// Recruitment lag assumptions (most specific matching scope wins: Role > Unit > Default).
    pub recruitment_lags: Vec<RecruitmentLag>,
    /// Priority order over objective identifiers (highest priority first).
    pub priority_order: Vec<Uuid>,
}

/// Validate every lever in `levers`. Returns an empty `Vec` when valid.
#[must_use]
pub fn validate_levers(levers: &LeverSet) -> Vec<String> {
    let mut problems = Vec::new();
    if let Some(b) = &levers.budget {
        match b {
            BudgetLever::ChangePercent {
                from_month,
                delta_bp,
            } => {
                if from_month.day() != 1_i8 {
                    problems.push("budget from_month must be the first day of a month".to_string());
                }
                if !(MIN_BUDGET_DELTA_BP..=MAX_BUDGET_DELTA_BP).contains(delta_bp) {
                    problems.push(format!(
                        "budget delta_bp must be between {MIN_BUDGET_DELTA_BP} and {MAX_BUDGET_DELTA_BP}"
                    ));
                }
            }
            BudgetLever::ChangeAmount {
                from_month,
                currency,
                ..
            } => {
                if from_month.day() != 1_i8 {
                    problems.push("budget from_month must be the first day of a month".to_string());
                }
                if currency.len() != 3_usize || !currency.bytes().all(|c| c.is_ascii_uppercase()) {
                    problems.push(
                        "budget currency must be a 3-letter uppercase ISO 4217 code".to_string(),
                    );
                }
            }
            BudgetLever::Freeze { from_month } => {
                if from_month.day() != 1_i8 {
                    problems.push(
                        "budget freeze from_month must be the first day of a month".to_string(),
                    );
                }
            }
        }
    }
    for freeze in &levers.hiring_freezes {
        if freeze.from_month.day() != 1_i8 {
            problems.push("hiring freeze from_month must be the first day of a month".to_string());
        }
        if let Some(until) = freeze.until_month {
            if until.day() != 1_i8 {
                problems
                    .push("hiring freeze until_month must be the first day of a month".to_string());
            }
            if until < freeze.from_month {
                problems
                    .push("hiring freeze until_month must not be before from_month".to_string());
            }
        }
        match &freeze.scope {
            FreezeScope::Unit { name } | FreezeScope::Role { name } if name.trim().is_empty() => {
                problems.push("hiring freeze scope name must not be blank".to_string());
            }
            _ => {}
        }
    }
    for shortage in &levers.shortages {
        if shortage.from_month.day() != 1_i8 {
            problems.push("shortage from_month must be the first day of a month".to_string());
        }
        if let Some(until) = shortage.until_month {
            if until.day() != 1_i8 {
                problems.push("shortage until_month must be the first day of a month".to_string());
            }
            if until < shortage.from_month {
                problems.push("shortage until_month must not be before from_month".to_string());
            }
        }
        if !(1_i64..=MAX_FTE_CENTI).contains(&shortage.loss_fte_centi) {
            problems.push(format!(
                "shortage loss_fte_centi must be between 1 and {MAX_FTE_CENTI}"
            ));
        }
        if shortage.label.trim().is_empty() {
            problems.push("shortage label is required".to_string());
        }
    }
    for lag in &levers.recruitment_lags {
        if let Some(m) = lag.lag_months
            && m > MAX_LAG_MONTHS
        {
            problems.push(format!(
                "recruitment lag_months must be between 0 and {MAX_LAG_MONTHS}"
            ));
        }
    }
    let mut seen = BTreeSet::new();
    for obj in &levers.priority_order {
        if !seen.insert(*obj) {
            problems.push(format!("duplicate objective {obj} in priority_order"));
        }
    }
    problems
}

/// The fewest filled requisitions an observed time to fill may rest on (WPM-R261, WPM-D306).
pub const MIN_FILLS: usize = 5_usize;

/// One filled requisition: how long it took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilledPost {
    /// Its department.
    pub unit: String,
    /// Its job title.
    pub role: String,
    /// Calendar days from opening to being filled.
    pub days: i64,
}

/// Whose requisitions an observed time to fill rests on: the narrowest group with [`MIN_FILLS`] of them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub enum FillsFrom {
    /// Those with the line's job title.
    Role {
        /// Role name.
        name: String,
    },
    /// Those of the line's department.
    Unit {
        /// Unit/department name.
        name: String,
    },
    /// All the organization's.
    Organization,
}

/// A recruitment lag taken from how long recent requisitions took to fill.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ObservedLag {
    /// The median time to fill in calendar months, rounded up, and at most [`MAX_LAG_MONTHS`].
    pub months: u32,
    /// Whose requisitions it rests on.
    pub from: FillsFrom,
    /// How many of them.
    pub requisitions: usize,
}

/// The median of `days` in calendar months (of 30.4375 days), rounded up. `None` for too few, or a negative number of days.
fn median_months(mut days: Vec<i64>) -> Option<u32> {
    if days.len() < MIN_FILLS || days.iter().any(|d| *d < 0_i64) {
        return None;
    }
    days.sort_unstable();
    let half = days.len().checked_div(2_usize)?;
    let upper = *days.get(half)?;
    let lower = *days.get(days.len().checked_sub(1_usize)?.checked_div(2_usize)?)?;
    // Twice the median is a whole number of days; a month is 1,461 / 48 days.
    let months = lower
        .checked_add(upper)?
        .checked_mul(24_i64)?
        .checked_add(1_460_i64)?
        .checked_div(1_461_i64)?;
    u32::try_from(months).ok().map(|m| m.min(MAX_LAG_MONTHS))
}

/// The observed time to fill for a line: from the requisitions with its job title, else its department's, else all of them,
/// the first of those with [`MIN_FILLS`]. `None` where even all of them are too few: the lag is then unknown (WPM-D27).
#[must_use]
pub fn observed_lag(history: &[FilledPost], unit: &str, role: &str) -> Option<ObservedLag> {
    let groups = [
        FillsFrom::Role {
            name: role.to_string(),
        },
        FillsFrom::Unit {
            name: unit.to_string(),
        },
        FillsFrom::Organization,
    ];
    groups.into_iter().find_map(|from| {
        let days: Vec<i64> = history
            .iter()
            .filter(|post| match &from {
                FillsFrom::Role { name } => post.role.trim().eq_ignore_ascii_case(name.trim()),
                FillsFrom::Unit { name } => post.unit.trim().eq_ignore_ascii_case(name.trim()),
                FillsFrom::Organization => true,
            })
            .map(|post| post.days)
            .collect();
        let requisitions = days.len();
        Some(ObservedLag {
            months: median_months(days)?,
            from,
            requisitions,
        })
    })
}

/// One demand line evaluated under a scenario's levers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioDemandLine {
    /// Demand line identifier.
    pub line_pid: Uuid,
    /// Organizational unit or department.
    pub unit: String,
    /// Role name.
    pub role: String,
    /// The skill pools that list this line's role profile.
    pub pool_pids: Vec<Uuid>,
    /// Strategic objective served by this line (for priority ordering).
    pub objective_pid: Option<Uuid>,
    /// Target month (day 1) by which the demand must be met.
    pub target_month: Date,
    /// The date the supply was projected to. Lines of one unit and date share that supply.
    pub supply_on: Date,
    /// The whole unit's projected supply at `supply_on` in centi-FTE, before scenario shortages (the
    /// same on every line of that unit and date); `None` when it cannot be projected (`WPM-D27`).
    pub baseline_supply_centi: Option<i64>,
    /// Target demand in centi-FTE.
    pub target_demand_centi: i64,
    /// Annualized cost per 100 centi-FTE (1.00 FTE) in minor units, or `None` if uncosted.
    pub unit_cost_minor: Option<i64>,
    /// There is a unit cost, and it is left out because this forecast is for a reader who may not read salaries.
    pub cost_withheld: bool,
    /// Whether the supply and demand of this line's unit and date are measured in FTE (else in headcount).
    pub in_fte: bool,
    /// The observed time to fill, which stands where no lever states a recruitment lag; `None` without enough history.
    pub observed_lag: Option<ObservedLag>,
}

/// Why a demand line could not be fully met under the scenario's levers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnmetReason {
    /// A budget freeze or hiring freeze stopped approvals in time for the target month.
    HiringFreeze,
    /// Recruitment lag pushes the earliest hire landing past the target month.
    RecruitmentLag,
    /// Recruitment lag is unknown (`None`), so hire landing time cannot be assumed.
    LagUnknown,
    /// Remaining scenario budget is insufficient to fund the required hires.
    BudgetConstrained,
    /// The supply, or what a higher-priority line left of the budget, is unknown.
    SupplyUnknown,
}

/// Forecast outcome for one demand line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LineForecast {
    /// Demand line identifier.
    pub line_pid: Uuid,
    /// Unit/department name.
    pub unit: String,
    /// Role name.
    pub role: String,
    /// Objective served, if any.
    pub objective_pid: Option<Uuid>,
    /// Priority position (0-based; `None` when not in `priority_order`).
    pub priority_index: Option<usize>,
    /// Target month (day 1).
    pub target_month: Date,
    /// The part of the unit's supply that falls to this line before shortages, after the lines
    /// ahead of it in priority order. `None`, like every figure below, when supply is unknown.
    pub baseline_supply_centi: Option<i64>,
    /// Shortage that falls on this line (spare supply of a unit absorbs a shortage first).
    pub shortage_applied_centi: Option<i64>,
    /// Supply remaining after shortages (clamped at 0, never negative).
    pub effective_supply_centi: Option<i64>,
    /// Portion of shortage that exceeded the supply it applies to.
    pub unabsorbed_shortage_centi: Option<i64>,
    /// Demand required in centi-FTE.
    pub target_demand_centi: i64,
    /// FTE gap needing hires (`max(0, target_demand - effective_supply)`).
    pub hires_needed_centi: Option<i64>,
    /// FTE of hires funded and landing on or before `target_month`, those funded for an earlier line included.
    pub hires_met_on_time_centi: Option<i64>,
    /// The part of those that this line funds: the rest were funded for a line ahead of it and are still there.
    pub new_hires_centi: Option<i64>,
    /// Unmet FTE at `target_month`.
    pub unmet_centi: Option<i64>,
    /// Resolved recruitment lag in months (`None` = unknown).
    pub lag_months: Option<u32>,
    /// Earliest month a newly approved hire can land (`None` if blocked indefinitely or lag unknown).
    pub earliest_landing_month: Option<Date>,
    /// Reason the line is unmet (`None` when fully met on time).
    pub unmet_reason: Option<UnmetReason>,
}

/// Complete scenario forecast answer naming every lever applied, every lever that could not act, and
/// every unmet or unknown line in priority order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScenarioForecast {
    /// Planning approval month (day 1) from which new hires can be initiated.
    pub approval_month: Date,
    /// Base budget in minor units (`None` if plan has no budget).
    pub base_budget_minor: Option<i64>,
    /// Effective budget after budget lever (`None` if plan has no budget).
    pub effective_budget_minor: Option<i64>,
    /// Every lever that was evaluated against the demand lines.
    pub levers_applied: Vec<String>,
    /// Every lever that could not act, with why, and a missing assumption the answer rests on.
    pub levers_not_applied: Vec<String>,
    /// All lines evaluated in priority order.
    pub lines: Vec<LineForecast>,
    /// Subset of `lines` with a known `unmet_centi > 0`, in priority order.
    pub unmet_lines: Vec<LineForecast>,
    /// Subset of `lines` whose `unmet_centi` is unknown, in priority order.
    pub unknown_lines: Vec<LineForecast>,
    /// For each unit, the most it is short at any one date (a seat short at two dates is one seat), summed over units;
    /// `None` when any line is unknown.
    pub total_unmet_centi: Option<i64>,
    /// Each unit's supply at each date, before and after the levers, where it can be projected.
    pub unit_supply: Vec<UnitSupply>,
}

/// One unit's supply at one date, as projected and as the levers leave it (WPM-R265).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitSupply {
    /// Unit/department name.
    pub unit: String,
    /// The date the supply was projected to.
    pub supply_on: Date,
    /// Whether it is measured in FTE (else in headcount), in hundredths either way.
    pub in_fte: bool,
    /// The projected supply before any lever.
    pub baseline_centi: i64,
    /// Less the shortages that fall on the unit, with the funded hires that have landed by then.
    pub after_levers_centi: i64,
}

fn month_in_window(month: Date, from: Date, until: Option<Date>) -> bool {
    month >= from && until.is_none_or(|end| month <= end)
}

/// Position in `recruitment_lags` of the rule for a line: role, else unit, else default.
fn matching_lag(levers: &LeverSet, unit: &str, role: &str) -> Option<usize> {
    let find = |wanted: &dyn Fn(&LagScope) -> bool| {
        levers
            .recruitment_lags
            .iter()
            .position(|l| wanted(&l.scope))
    };
    find(&|s| matches!(s, LagScope::Role { name } if name.eq_ignore_ascii_case(role)))
        .or_else(|| {
            find(&|s| matches!(s, LagScope::Unit { name } if name.eq_ignore_ascii_case(unit)))
        })
        .or_else(|| find(&|s| matches!(s, LagScope::Default)))
}

/// The lag a lever states for a line, if one does.
fn stated_lag(levers: &LeverSet, unit: &str, role: &str) -> Option<u32> {
    matching_lag(levers, unit, role)
        .and_then(|i| levers.recruitment_lags.get(i))
        .and_then(|l| l.lag_months)
}

/// A stated lag wins; the observed time to fill stands where none is stated.
fn resolve_lag(levers: &LeverSet, line: &ScenarioDemandLine) -> Option<u32> {
    stated_lag(levers, &line.unit, &line.role)
        .or_else(|| line.observed_lag.as_ref().map(|o| o.months))
}

fn effective_budget(
    base: i64,
    budget_lever: Option<&BudgetLever>,
    approval_month: Date,
) -> Option<i64> {
    let adjusted = match budget_lever {
        None | Some(BudgetLever::Freeze { .. }) => base,
        Some(BudgetLever::ChangePercent {
            from_month,
            delta_bp,
        }) => {
            if approval_month < *from_month {
                base
            } else {
                let factor = 10_000_i128.checked_add(i128::from(*delta_bp))?;
                let scaled = i128::from(base)
                    .checked_mul(factor)?
                    .checked_div(10_000_i128)?;
                i64::try_from(scaled).ok()?.max(0_i64)
            }
        }
        Some(BudgetLever::ChangeAmount {
            from_month,
            delta_minor,
            ..
        }) => {
            if approval_month < *from_month {
                base
            } else {
                base.checked_add(*delta_minor)?.max(0_i64)
            }
        }
    };
    Some(adjusted)
}

/// Earliest approval month at or after `approval_month` not blocked by any matching hiring or budget freeze.
/// Returns `None` if an open-ended freeze blocks approval indefinitely.
fn earliest_unfrozen_approval(
    levers: &LeverSet,
    unit: &str,
    role: &str,
    approval_month: Date,
) -> Option<Date> {
    let mut candidate = approval_month;
    // Budget freeze blocks all approvals on or after `from_month` indefinitely.
    if let Some(BudgetLever::Freeze { from_month }) = &levers.budget
        && candidate >= *from_month
    {
        return None;
    }
    // Iterate up to 64 times to step past any overlapping finite hiring freezes.
    for _ in 0_u8..64_u8 {
        let blocking = levers.hiring_freezes.iter().find(|f| {
            let scope_matches = match &f.scope {
                FreezeScope::All => true,
                FreezeScope::Unit { name } => name.eq_ignore_ascii_case(unit),
                FreezeScope::Role { name } => name.eq_ignore_ascii_case(role),
            };
            scope_matches && month_in_window(candidate, f.from_month, f.until_month)
        });
        let Some(freeze) = blocking else {
            return Some(candidate);
        };
        let until = freeze.until_month?;
        candidate = shift_month(until, 1_u32)?;
        if let Some(BudgetLever::Freeze { from_month }) = &levers.budget
            && candidate >= *from_month
        {
            return None;
        }
    }
    None
}

fn hiring_freeze_covers(scope: &FreezeScope, line: &ScenarioDemandLine) -> bool {
    match scope {
        FreezeScope::All => true,
        FreezeScope::Unit { name } => name.eq_ignore_ascii_case(&line.unit),
        FreezeScope::Role { name } => name.eq_ignore_ascii_case(&line.role),
    }
}

fn shortage_covers(shortage: &ShortageLever, line: &ScenarioDemandLine) -> bool {
    let scope_matches = match &shortage.scope {
        ShortageScope::All => true,
        ShortageScope::Pool { pool_pid } => line.pool_pids.contains(pool_pid),
        ShortageScope::Unit { name } => name.eq_ignore_ascii_case(&line.unit),
        ShortageScope::Role { name } => name.eq_ignore_ascii_case(&line.role),
    };
    scope_matches && month_in_window(line.target_month, shortage.from_month, shortage.until_month)
}

/// Why a budget cannot be set against the hires, if it cannot: every line that needs hires must have a unit cost, or the
/// ones without would be funded for nothing (WPM-D307).
fn uncostable(
    lines: &[ScenarioDemandLine],
    hiring: &[&ScenarioDemandLine],
) -> Option<&'static str> {
    if hiring.iter().any(|l| l.cost_withheld) {
        Some("what hires cost rests on salaries, which you may not read")
    } else if !lines.iter().any(|l| l.unit_cost_minor.is_some()) {
        Some("no demand line has a unit cost")
    } else if hiring.iter().any(|l| l.unit_cost_minor.is_none()) {
        Some("some demand lines that need hires have no unit cost")
    } else {
        None
    }
}

/// The budget lever in words, and why it could not act if it could not.
fn describe_budget(
    approval_month: Date,
    base_budget_minor: Option<i64>,
    lever: &BudgetLever,
    lines: &[ScenarioDemandLine],
    hiring: &[&ScenarioDemandLine],
) -> (String, Option<&'static str>) {
    let change_blocked = |from: Date| {
        if base_budget_minor.is_none() {
            Some("the plan has no budget")
        } else if let Some(why) = uncostable(lines, hiring) {
            Some(why)
        } else if from > approval_month {
            Some("it starts after the month hires are approved")
        } else {
            None
        }
    };
    match lever {
        BudgetLever::ChangePercent {
            from_month,
            delta_bp,
        } => (
            format!("budget_change_bp:{delta_bp}:from:{from_month}"),
            change_blocked(*from_month),
        ),
        BudgetLever::ChangeAmount {
            from_month,
            delta_minor,
            currency,
        } => (
            format!("budget_change_minor:{delta_minor}:{currency}:from:{from_month}"),
            change_blocked(*from_month),
        ),
        BudgetLever::Freeze { from_month } => (
            format!("budget_freeze:from:{from_month}"),
            lines.is_empty().then_some("the plan has no demand line"),
        ),
    }
}

/// The recruitment lags in words, those stated and those observed, each with why it did not act.
fn describe_lags(
    levers: &LeverSet,
    lines: &[ScenarioDemandLine],
) -> Vec<(String, Option<&'static str>)> {
    let mut said = Vec::new();
    let mut sort = |text: String, why_not: Option<&'static str>| said.push((text, why_not));
    for (i, l) in levers.recruitment_lags.iter().enumerate() {
        let months = l
            .lag_months
            .map_or_else(|| "unknown".to_string(), |m| m.to_string());
        let scope = match &l.scope {
            LagScope::Default => "default".to_string(),
            LagScope::Unit { name } => format!("unit:{name}"),
            LagScope::Role { name } => format!("role:{name}"),
        };
        let taking: Vec<&ScenarioDemandLine> = lines
            .iter()
            .filter(|line| matching_lag(levers, &line.unit, &line.role) == Some(i))
            .collect();
        let why_not = if taking.is_empty() {
            Some("no demand line takes it")
        } else if l.lag_months.is_none() && taking.iter().all(|line| line.observed_lag.is_some()) {
            Some("the observed time to fill is used in its place")
        } else {
            None
        };
        sort(format!("recruitment_lag:{scope}:months:{months}"), why_not);
    }
    let observed: BTreeSet<&ObservedLag> = lines
        .iter()
        .filter(|line| stated_lag(levers, &line.unit, &line.role).is_none())
        .filter_map(|line| line.observed_lag.as_ref())
        .collect();
    for lag in observed {
        let from = match &lag.from {
            FillsFrom::Role { name } => format!("role:{name}"),
            FillsFrom::Unit { name } => format!("unit:{name}"),
            FillsFrom::Organization => "organization".to_string(),
        };
        sort(
            format!(
                "recruitment_lag:observed_time_to_fill:months:{}:from:{from}:requisitions:{}",
                lag.months, lag.requisitions
            ),
            None,
        );
    }
    said
}

/// Sort every lever into those that acted and those that could not, with why.
fn describe_levers(
    approval_month: Date,
    base_budget_minor: Option<i64>,
    levers: &LeverSet,
    lines: &[ScenarioDemandLine],
    hiring: &[&ScenarioDemandLine],
) -> (Vec<String>, Vec<String>) {
    let mut applied = Vec::new();
    let mut not_applied = Vec::new();
    let mut sort = |text: String, why_not: Option<&str>| match why_not {
        None => applied.push(text),
        Some(why) => not_applied.push(format!("{text} (not applied: {why})")),
    };
    if let Some(b) = &levers.budget {
        let (text, why_not) = describe_budget(approval_month, base_budget_minor, b, lines, hiring);
        sort(text, why_not);
    }
    // The plan's budget is a lever on the hires too, whether or not one changes it.
    if let Some(budget) = base_budget_minor
        && !matches!(
            levers.budget,
            Some(BudgetLever::ChangePercent { .. } | BudgetLever::ChangeAmount { .. })
        )
        && !hiring.is_empty()
    {
        sort(
            format!("plan_budget:minor:{budget}"),
            uncostable(lines, hiring),
        );
    }
    for f in &levers.hiring_freezes {
        let scope = match &f.scope {
            FreezeScope::All => "all".to_string(),
            FreezeScope::Unit { name } => format!("unit:{name}"),
            FreezeScope::Role { name } => format!("role:{name}"),
        };
        let matched = lines.iter().any(|l| hiring_freeze_covers(&f.scope, l));
        sort(
            format!(
                "hiring_freeze:{scope}:from:{}:until:{}",
                f.from_month,
                f.until_month
                    .map_or_else(|| "open".to_string(), |d| d.to_string())
            ),
            (!matched).then_some("it matches no demand line"),
        );
    }
    for s in &levers.shortages {
        let why_not = if lines.iter().any(|l| shortage_covers(s, l)) {
            None
        } else if let ShortageScope::Pool { pool_pid } = &s.scope
            && !lines.iter().any(|l| l.pool_pids.contains(pool_pid))
        {
            Some("no demand line names a role listed in that pool")
        } else {
            Some("it matches no demand line in its months")
        };
        sort(
            format!(
                "shortage:{}:loss_centi:{}:from:{}",
                s.label, s.loss_fte_centi, s.from_month
            ),
            why_not,
        );
    }
    for (text, why_not) in describe_lags(levers, lines) {
        sort(text, why_not);
    }
    if !levers.priority_order.is_empty() {
        let serves = lines.iter().any(|l| {
            l.objective_pid
                .is_some_and(|o| levers.priority_order.contains(&o))
        });
        sort(
            format!("priority_order:count:{}", levers.priority_order.len()),
            (!serves).then_some("no demand line serves a listed objective"),
        );
    }
    (applied, not_applied)
}

fn cost_for_centi(fte_centi: i64, unit_cost_minor: i64) -> Option<i64> {
    let prod = i128::from(fte_centi).checked_mul(i128::from(unit_cost_minor))?;
    let rounded = prod.checked_add(50_i128)?.checked_div(100_i128)?;
    i64::try_from(rounded).ok()
}

fn affordable_centi(remaining_budget: i64, unit_cost_minor: i64) -> Option<i64> {
    if unit_cost_minor <= 0_i64 {
        return Some(MAX_FTE_CENTI);
    }
    if remaining_budget <= 0_i64 {
        return Some(0_i64);
    }
    let num = i128::from(remaining_budget).checked_mul(100_i128)?;
    let centi = num.checked_div(i128::from(unit_cost_minor))?;
    i64::try_from(centi).ok()
}

/// What falls to one line of its unit's supply.
#[derive(Debug, Clone, Copy)]
struct LineSupply {
    allocated: i64,
    charged: i64,
    unabsorbed: i64,
}

/// Share each unit's supply at each date between its lines, in the order given, then take each
/// shortage once per date: from the spare supply of the units it covers, else from the lines last in
/// priority. An entry is `None` where the supply cannot be said. The second answer is what is left spare of each unit's
/// supply at each date. Returns `None` only on overflow.
fn share_supply<'a>(
    levers: &LeverSet,
    ordered: &[(Option<usize>, &'a ScenarioDemandLine)],
) -> Option<(Vec<Option<LineSupply>>, SpareSupply<'a>)> {
    let mut unused: SpareSupply<'a> = BTreeMap::new();
    let mut shares = Vec::with_capacity(ordered.len());
    for (_, line) in ordered {
        let share = match line.baseline_supply_centi {
            Some(baseline) => {
                let pool = unused
                    .entry((line.unit.as_str(), line.supply_on))
                    .or_insert_with(|| baseline.max(0_i64));
                let allocated = line.target_demand_centi.max(0_i64).min(*pool);
                *pool = pool.checked_sub(allocated)?;
                Some(LineSupply {
                    allocated,
                    charged: 0_i64,
                    unabsorbed: 0_i64,
                })
            }
            None => None,
        };
        shares.push(share);
    }

    for shortage in &levers.shortages {
        let mut by_date: BTreeMap<Date, Vec<usize>> = BTreeMap::new();
        for (i, (_, line)) in ordered.iter().enumerate() {
            if shortage_covers(shortage, line) {
                by_date.entry(line.supply_on).or_default().push(i);
            }
        }
        for (date, covered) in by_date {
            // An unknown supply among those covered leaves it unsaid where the loss falls.
            if covered
                .iter()
                .any(|i| shares.get(*i).is_none_or(Option::is_none))
            {
                for i in covered {
                    *shares.get_mut(i)? = None;
                }
                continue;
            }
            let mut rest = shortage.loss_fte_centi.max(0_i64);
            // A loss to whole units falls on their spare people first.
            if matches!(
                shortage.scope,
                ShortageScope::All | ShortageScope::Unit { .. }
            ) {
                for i in covered.iter().rev() {
                    let (_, line) = ordered.get(*i)?;
                    if let Some(pool) = unused.get_mut(&(line.unit.as_str(), date)) {
                        let take = rest.min(*pool);
                        *pool = pool.checked_sub(take)?;
                        rest = rest.checked_sub(take)?;
                    }
                }
            }
            for i in covered.iter().rev() {
                let share = shares.get_mut(*i)?.as_mut()?;
                let take = rest.min(share.allocated.checked_sub(share.charged)?);
                share.charged = share.charged.checked_add(take)?;
                rest = rest.checked_sub(take)?;
            }
            // Adds nothing where the loss was absorbed.
            if let Some(last) = covered.last() {
                let share = shares.get_mut(*last)?.as_mut()?;
                share.unabsorbed = share.unabsorbed.checked_add(rest)?;
            }
        }
    }
    Some((shares, unused))
}

/// What is left of each unit's supply at each date once its lines have had theirs.
type SpareSupply<'a> = BTreeMap<(&'a str, Date), i64>;

/// The hires funded so far, which stay: a person hired for one date is there at the later ones.
#[derive(Debug, Default)]
struct Hires<'a> {
    /// Each unit's funded hires: the month they land, and their FTE.
    funded: BTreeMap<&'a str, Vec<(Date, i64)>>,
    /// How much of them a line of a unit and date has already taken: one person fills one seat at a time.
    taken: BTreeMap<(&'a str, Date), i64>,
}

impl<'a> Hires<'a> {
    /// The FTE of a unit's hires that have landed by `month`.
    fn landed(&self, unit: &str, month: Date) -> Option<i64> {
        self.funded
            .get(unit)
            .into_iter()
            .flatten()
            .filter(|(lands, _)| *lands <= month)
            .try_fold(0_i64, |sum, (_, fte)| sum.checked_add(*fte))
    }

    /// The hires already there for a line, not yet filling a seat of its unit and date.
    fn spare(&self, line: &ScenarioDemandLine) -> Option<i64> {
        let taken = self
            .taken
            .get(&(line.unit.as_str(), line.supply_on))
            .copied()
            .unwrap_or(0_i64);
        Some(
            self.landed(&line.unit, line.target_month)?
                .checked_sub(taken)?
                .max(0_i64),
        )
    }

    fn take(&mut self, line: &'a ScenarioDemandLine, fte_centi: i64) -> Option<()> {
        let taken = self
            .taken
            .entry((line.unit.as_str(), line.supply_on))
            .or_insert(0_i64);
        *taken = taken.checked_add(fte_centi)?;
        Some(())
    }
}

/// What is left of the scenario budget as lines are funded in order.
#[derive(Debug, Clone, Copy)]
struct Budget {
    remaining: Option<i64>,
    /// A line ahead had an unknown number of hires, so what is left cannot be said.
    unknown: bool,
}

fn evaluate_line<'a>(
    approval_month: Date,
    levers: &LeverSet,
    prio: Option<usize>,
    line: &'a ScenarioDemandLine,
    supply: Option<LineSupply>,
    budget: &mut Budget,
    hires: &mut Hires<'a>,
) -> Option<LineForecast> {
    let effective_supply = match supply {
        Some(s) => Some(s.allocated.checked_sub(s.charged)?),
        None => None,
    };
    // No demand needs no hires, whatever the supply.
    let hires_needed = match effective_supply {
        Some(supply) => Some(line.target_demand_centi.checked_sub(supply)?.max(0_i64)),
        None => (line.target_demand_centi <= 0_i64).then_some(0_i64),
    };

    let lag = resolve_lag(levers, line);
    let unfrozen_approval =
        earliest_unfrozen_approval(levers, &line.unit, &line.role, approval_month);
    let earliest_landing = match (unfrozen_approval, lag) {
        (Some(app), Some(lag_m)) => shift_month(app, lag_m),
        _ => None,
    };

    // Those hired for a line ahead, and landed by now, fill seats of this one first: they cost nothing more.
    let carried = match hires_needed {
        Some(needed) => Some(needed.min(hires.spare(line)?)),
        None => None,
    };
    let to_hire = match (hires_needed, carried) {
        (Some(needed), Some(carried)) => Some(needed.checked_sub(carried)?),
        _ => None,
    };
    let costed = budget.remaining.is_some() && line.unit_cost_minor.is_some();
    let (new_hires, unmet_reason) = match to_hire {
        None => {
            budget.unknown |= costed;
            (None, Some(UnmetReason::SupplyUnknown))
        }
        Some(0_i64) => (Some(0_i64), None),
        Some(_) if unfrozen_approval.is_none() => (Some(0_i64), Some(UnmetReason::HiringFreeze)),
        Some(_) if lag.is_none() => (Some(0_i64), Some(UnmetReason::LagUnknown)),
        Some(_) if earliest_landing.is_some_and(|landing| landing > line.target_month) => {
            let pure_landing = lag.and_then(|m| shift_month(approval_month, m));
            let reason = if pure_landing.is_some_and(|p| p <= line.target_month) {
                UnmetReason::HiringFreeze
            } else {
                UnmetReason::RecruitmentLag
            };
            (Some(0_i64), Some(reason))
        }
        Some(_) if costed && budget.unknown => (None, Some(UnmetReason::SupplyUnknown)),
        Some(needed) => match (budget.remaining, line.unit_cost_minor) {
            (Some(budget_left), Some(unit_cost)) => {
                let can_afford = affordable_centi(budget_left, unit_cost)?.min(needed);
                let spent = cost_for_centi(can_afford, unit_cost)?;
                budget.remaining = Some(budget_left.checked_sub(spent)?.max(0_i64));
                let short = (can_afford < needed).then_some(UnmetReason::BudgetConstrained);
                (Some(can_afford), short)
            }
            _ => (Some(needed), None),
        },
    };

    if let (Some(new), Some(lands)) = (new_hires, earliest_landing) {
        hires
            .funded
            .entry(line.unit.as_str())
            .or_default()
            .push((lands, new));
    }
    let hires_met = match (carried, new_hires) {
        (Some(carried), Some(new)) => {
            let met = carried.checked_add(new)?;
            hires.take(line, met)?;
            Some(met)
        }
        _ => None,
    };
    let unmet_centi = match (hires_needed, hires_met) {
        (Some(needed), Some(met)) => Some(needed.checked_sub(met)?),
        _ => None,
    };
    let shortage_applied = match supply {
        Some(s) => Some(s.charged.checked_add(s.unabsorbed)?),
        None => None,
    };
    Some(LineForecast {
        line_pid: line.line_pid,
        unit: line.unit.clone(),
        role: line.role.clone(),
        objective_pid: line.objective_pid,
        priority_index: prio,
        target_month: line.target_month,
        baseline_supply_centi: supply.map(|s| s.allocated),
        shortage_applied_centi: shortage_applied,
        effective_supply_centi: effective_supply,
        unabsorbed_shortage_centi: supply.map(|s| s.unabsorbed),
        target_demand_centi: line.target_demand_centi,
        hires_needed_centi: hires_needed,
        hires_met_on_time_centi: hires_met,
        new_hires_centi: new_hires,
        unmet_centi,
        lag_months: lag,
        earliest_landing_month: earliest_landing,
        unmet_reason,
    })
}

/// Apply `levers` to `demand_lines` starting from `approval_month` (WPM-R261).
///
/// Demand lines are ordered by `levers.priority_order` (then `target_month`, then `line_pid`), and in
/// that order they share each unit's supply and the budget. Returns `None` on arithmetic overflow.
#[must_use]
pub fn apply_levers(
    approval_month: Date,
    base_budget_minor: Option<i64>,
    levers: &LeverSet,
    demand_lines: &[ScenarioDemandLine],
) -> Option<ScenarioForecast> {
    let eff_budget = match base_budget_minor {
        Some(b) => Some(effective_budget(b, levers.budget.as_ref(), approval_month)?),
        None => None,
    };
    let mut ordered: Vec<(Option<usize>, &ScenarioDemandLine)> = demand_lines
        .iter()
        .map(|line| {
            let prio = line.objective_pid.and_then(|obj| {
                levers
                    .priority_order
                    .iter()
                    .position(|listed| *listed == obj)
            });
            (prio, line)
        })
        .collect();
    ordered.sort_by(|(pa, a), (pb, b)| {
        let ka = pa.unwrap_or(usize::MAX);
        let kb = pb.unwrap_or(usize::MAX);
        ka.cmp(&kb)
            .then_with(|| a.target_month.cmp(&b.target_month))
            .then_with(|| a.line_pid.cmp(&b.line_pid))
    });

    let (shares, spare) = share_supply(levers, &ordered)?;
    let hiring = lines_to_hire_for(&ordered, &shares);
    let mut budget = Budget {
        remaining: eff_budget.filter(|_| hiring.iter().all(|l| l.unit_cost_minor.is_some())),
        unknown: false,
    };
    let mut hires = Hires::default();
    let unit_supply_before = effective_by_unit(&ordered, &shares, &spare)?;
    let mut results = Vec::with_capacity(ordered.len());
    let mut unmet = Vec::new();
    let mut unknown = Vec::new();
    let mut lag_missing = false;
    for ((prio, line), supply) in ordered.into_iter().zip(shares) {
        let row = evaluate_line(
            approval_month,
            levers,
            prio,
            line,
            supply,
            &mut budget,
            &mut hires,
        )?;
        match row.unmet_centi {
            Some(n) if n > 0_i64 => unmet.push(row.clone()),
            Some(_) => {}
            None => unknown.push(row.clone()),
        }
        lag_missing |= row.unmet_reason == Some(UnmetReason::LagUnknown)
            && matching_lag(levers, &line.unit, &line.role).is_none();
        results.push(row);
    }

    let (levers_applied, mut levers_not_applied) = describe_levers(
        approval_month,
        base_budget_minor,
        levers,
        demand_lines,
        &hiring,
    );
    if lag_missing {
        levers_not_applied.push(
            format!(
                "recruitment_lag:unknown (no lag is set for a line that needs hires, and fewer than \
                 {MIN_FILLS} requisitions were filled lately to take one from, so none of them lands \
                 on time)"
            ),
        );
    }
    let total_unmet_centi = if unknown.is_empty() {
        Some(total_unmet(&results, demand_lines)?)
    } else {
        None
    };
    let unit_supply = with_hires(unit_supply_before, &hires)?;

    Some(ScenarioForecast {
        approval_month,
        base_budget_minor,
        effective_budget_minor: eff_budget,
        levers_applied,
        levers_not_applied,
        lines: results,
        unmet_lines: unmet,
        unknown_lines: unknown,
        total_unmet_centi,
        unit_supply,
    })
}

/// The lines that need hires once the supply is shared: a budget is set against them only when every one has a unit cost. A
/// line whose supply cannot be said may need them.
fn lines_to_hire_for<'a>(
    ordered: &[(Option<usize>, &'a ScenarioDemandLine)],
    shares: &[Option<LineSupply>],
) -> Vec<&'a ScenarioDemandLine> {
    ordered
        .iter()
        .zip(shares)
        .filter(|((_, line), share)| {
            share.is_some_and(|s| {
                s.allocated
                    .checked_sub(s.charged)
                    .is_none_or(|left| line.target_demand_centi > left)
            })
        })
        .map(|((_, line), _)| *line)
        .collect()
}

/// Each unit's supply after the levers: what was spare or allocated to it, with the hires that have landed by the date.
fn with_hires(before: UnitEffective<'_>, hires: &Hires<'_>) -> Option<Vec<UnitSupply>> {
    before
        .into_iter()
        .map(|((unit, supply_on), (in_fte, baseline_centi, left))| {
            let landed_by_then = hires.landed(unit, crate::capacity::month_start(supply_on))?;
            Some(UnitSupply {
                unit: unit.to_string(),
                supply_on,
                in_fte,
                baseline_centi,
                after_levers_centi: left.checked_add(landed_by_then)?,
            })
        })
        .collect()
}

/// By unit and date: whether it is in FTE, the projected supply, and what the shortages leave of it.
type UnitEffective<'a> = BTreeMap<(&'a str, Date), (bool, i64, i64)>;

/// For each unit and date: how it is measured, its projected supply, and what the shortages leave of it. A unit and date
/// with a line whose supply cannot be said is left out.
fn effective_by_unit<'a>(
    ordered: &[(Option<usize>, &'a ScenarioDemandLine)],
    shares: &[Option<LineSupply>],
    spare: &SpareSupply<'a>,
) -> Option<UnitEffective<'a>> {
    let mut out = BTreeMap::new();
    let mut unsaid = BTreeSet::new();
    for ((_, line), got) in ordered.iter().zip(shares) {
        let key = (line.unit.as_str(), line.supply_on);
        let (Some(got), Some(projected)) = (got, line.baseline_supply_centi) else {
            unsaid.insert(key);
            continue;
        };
        let start = spare.get(&key).copied().unwrap_or(0_i64);
        let entry = out
            .entry(key)
            .or_insert((line.in_fte, projected.max(0_i64), start));
        entry.2 = entry
            .2
            .checked_add(got.allocated.checked_sub(got.charged)?)?;
    }
    out.retain(|key, _| !unsaid.contains(key));
    Some(out)
}

/// The most each unit is short at any one date, summed over units.
fn total_unmet(rows: &[LineForecast], lines: &[ScenarioDemandLine]) -> Option<i64> {
    let dates: BTreeMap<Uuid, Date> = lines.iter().map(|l| (l.line_pid, l.supply_on)).collect();
    let mut at_date: BTreeMap<(&str, Date), i64> = BTreeMap::new();
    for row in rows {
        let short = at_date
            .entry((row.unit.as_str(), *dates.get(&row.line_pid)?))
            .or_insert(0_i64);
        *short = short.checked_add(row.unmet_centi?)?;
    }
    let mut most: BTreeMap<&str, i64> = BTreeMap::new();
    for ((unit, _), short) in at_date {
        let held = most.entry(unit).or_insert(0_i64);
        *held = (*held).max(short);
    }
    most.into_values().try_fold(0_i64, i64::checked_add)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ym(y: i16, m: i8) -> Date {
        Date::constant(y, m, 1)
    }

    #[test]
    fn lineage_copy_and_immutable_publish_enforce_version_rules() {
        let root = ScenarioVersion {
            plan_pid: Uuid::from_u128(1),
            parent_plan_pid: None,
            parent_version_number: None,
            version_number: 2,
            state: VersionState::Published,
            published_by: Some("planner:a".to_string()),
            published_on: Some(ym(2026, 4)),
        };
        assert!(check_editable(&root).is_err());
        assert!(copy_from_parent(&root, root.plan_pid).is_err());

        let draft = copy_from_parent(&root, Uuid::from_u128(2)).expect("copied draft");
        assert_eq!(draft.parent_plan_pid, Some(root.plan_pid));
        assert_eq!(draft.parent_version_number, Some(2));
        assert_eq!(draft.state, VersionState::Draft);
        assert!(check_editable(&draft).is_ok());

        let published =
            publish_version(&draft, &LeverSet::default(), "planner:b", ym(2026, 5)).expect("pub");
        assert_eq!(published.state, VersionState::Published);
        assert!(check_editable(&published).is_err());
        assert!(
            publish_version(&published, &LeverSet::default(), "planner:b", ym(2026, 5)).is_err()
        );
    }

    #[test]
    fn freeze_combined_with_recruitment_lag_shifts_landing_past_target() {
        // Approval starts 2026-04-01. A finite hiring freeze covers 2026-04..=2026-06 (3 months).
        // Recruitment lag is 2 months.
        // Without freeze: approval 2026-04 + 2m = 2026-06 <= target 2026-08 (would have landed on time).
        // With freeze: earliest approval = 2026-07, + 2m lag = 2026-09 > target 2026-08 -> Unmet (HiringFreeze).
        let levers = LeverSet {
            hiring_freezes: vec![HiringFreeze {
                scope: FreezeScope::Unit {
                    name: "Urgent Care".to_string(),
                },
                from_month: ym(2026, 4),
                until_month: Some(ym(2026, 6)),
            }],
            recruitment_lags: vec![RecruitmentLag {
                scope: LagScope::Default,
                lag_months: Some(2),
            }],
            ..LeverSet::default()
        };
        assert_eq!(validate_levers(&levers), Vec::<String>::new());

        let line = ScenarioDemandLine {
            line_pid: Uuid::from_u128(10),
            unit: "Urgent Care".to_string(),
            role: "Nurse".to_string(),
            pool_pids: Vec::new(),
            objective_pid: None,
            target_month: ym(2026, 8),
            supply_on: ym(2026, 8),
            baseline_supply_centi: Some(500),
            target_demand_centi: 700,
            unit_cost_minor: None,
            cost_withheld: false,
            in_fte: false,
            observed_lag: None,
        };
        let forecast = apply_levers(ym(2026, 4), None, &levers, &[line]).expect("forecast");
        assert_eq!(forecast.unmet_lines.len(), 1);
        assert_eq!(forecast.lines[0].earliest_landing_month, Some(ym(2026, 9)));
        assert_eq!(
            forecast.lines[0].unmet_reason,
            Some(UnmetReason::HiringFreeze)
        );
        assert_eq!(forecast.lines[0].unmet_centi, Some(200));
        assert!(
            forecast
                .levers_applied
                .iter()
                .any(|s| s.contains("hiring_freeze"))
        );
        assert!(
            forecast
                .levers_applied
                .iter()
                .any(|s| s.contains("recruitment_lag"))
        );
    }

    #[test]
    fn shortage_larger_than_supply_clamps_to_zero_and_records_unabsorbed_loss() {
        let levers = LeverSet {
            shortages: vec![ShortageLever {
                scope: ShortageScope::Unit {
                    name: "Imaging".to_string(),
                },
                from_month: ym(2026, 6),
                until_month: None,
                loss_fte_centi: 800,
                label: "Agency contract expiry".to_string(),
            }],
            recruitment_lags: vec![RecruitmentLag {
                scope: LagScope::Default,
                lag_months: None, // Unknown lag -> cannot claim hires land on time
            }],
            ..LeverSet::default()
        };
        let line = ScenarioDemandLine {
            line_pid: Uuid::from_u128(20),
            unit: "Imaging".to_string(),
            role: "Radiographer".to_string(),
            pool_pids: Vec::new(),
            objective_pid: None,
            target_month: ym(2026, 7),
            supply_on: ym(2026, 7),
            baseline_supply_centi: Some(300),
            target_demand_centi: 400,
            unit_cost_minor: None,
            cost_withheld: false,
            in_fte: false,
            observed_lag: None,
        };
        let forecast = apply_levers(ym(2026, 4), None, &levers, &[line]).expect("forecast");
        let row = &forecast.lines[0];
        assert_eq!(row.effective_supply_centi, Some(0));
        assert_eq!(row.unabsorbed_shortage_centi, Some(500));
        assert_eq!(row.hires_needed_centi, Some(400));
        assert_eq!(row.unmet_centi, Some(400));
        assert_eq!(row.lag_months, None);
        assert_eq!(row.unmet_reason, Some(UnmetReason::LagUnknown));
    }

    #[test]
    fn priority_order_allocates_reduced_budget_to_top_objective_first() {
        let obj_high = Uuid::from_u128(100);
        let obj_low = Uuid::from_u128(200);
        // Base budget 10,000,000 minor units reduced by 20% (-2,000 bp) -> 8,000,000.
        // Each FTE costs 5,000,000, so budget funds 160 centi-FTE total.
        // High-priority objective needs 100 centi-FTE (fully met, costs 5,000,000).
        // Low-priority objective needs 100 centi-FTE (only 60 centi-FTE funded, 40 unmet).
        let levers = LeverSet {
            budget: Some(BudgetLever::ChangePercent {
                from_month: ym(2026, 4),
                delta_bp: -2_000,
            }),
            recruitment_lags: vec![RecruitmentLag {
                scope: LagScope::Default,
                lag_months: Some(1),
            }],
            priority_order: vec![obj_high, obj_low],
            ..LeverSet::default()
        };
        let low_line = ScenarioDemandLine {
            line_pid: Uuid::from_u128(1),
            unit: "Back Office".to_string(),
            role: "Analyst".to_string(),
            pool_pids: Vec::new(),
            objective_pid: Some(obj_low),
            target_month: ym(2026, 6),
            supply_on: ym(2026, 6),
            baseline_supply_centi: Some(100),
            target_demand_centi: 200,
            unit_cost_minor: Some(5_000_000),
            cost_withheld: false,
            in_fte: false,
            observed_lag: None,
        };
        let high_line = ScenarioDemandLine {
            line_pid: Uuid::from_u128(2),
            unit: "Emergency".to_string(),
            role: "Clinician".to_string(),
            pool_pids: Vec::new(),
            objective_pid: Some(obj_high),
            target_month: ym(2026, 6),
            supply_on: ym(2026, 6),
            baseline_supply_centi: Some(100),
            target_demand_centi: 200,
            unit_cost_minor: Some(5_000_000),
            cost_withheld: false,
            in_fte: false,
            observed_lag: None,
        };
        let forecast = apply_levers(
            ym(2026, 4),
            Some(10_000_000),
            &levers,
            &[low_line, high_line],
        )
        .expect("forecast");
        assert_eq!(forecast.effective_budget_minor, Some(8_000_000));
        assert_eq!(forecast.lines[0].line_pid, Uuid::from_u128(2)); // high first
        assert_eq!(forecast.lines[0].hires_met_on_time_centi, Some(100));
        assert_eq!(forecast.lines[0].unmet_centi, Some(0));

        assert_eq!(forecast.unmet_lines.len(), 1);
        assert_eq!(forecast.unmet_lines[0].line_pid, Uuid::from_u128(1));
        assert_eq!(forecast.unmet_lines[0].hires_met_on_time_centi, Some(60));
        assert_eq!(forecast.unmet_lines[0].unmet_centi, Some(40));
        assert_eq!(
            forecast.unmet_lines[0].unmet_reason,
            Some(UnmetReason::BudgetConstrained)
        );
    }

    #[test]
    fn budget_freeze_blocks_all_new_hires_and_validation_catches_bad_levers() {
        let levers = LeverSet {
            budget: Some(BudgetLever::Freeze {
                from_month: ym(2026, 4),
            }),
            recruitment_lags: vec![RecruitmentLag {
                scope: LagScope::Default,
                lag_months: Some(0),
            }],
            ..LeverSet::default()
        };
        let line = ScenarioDemandLine {
            line_pid: Uuid::from_u128(30),
            unit: "Digital".to_string(),
            role: "Engineer".to_string(),
            pool_pids: Vec::new(),
            objective_pid: None,
            target_month: ym(2026, 6),
            supply_on: ym(2026, 6),
            baseline_supply_centi: Some(100),
            target_demand_centi: 200,
            unit_cost_minor: Some(4_000_000),
            cost_withheld: false,
            in_fte: false,
            observed_lag: None,
        };
        let forecast =
            apply_levers(ym(2026, 4), Some(10_000_000), &levers, &[line]).expect("forecast");
        assert_eq!(forecast.unmet_lines.len(), 1);
        assert_eq!(
            forecast.unmet_lines[0].unmet_reason,
            Some(UnmetReason::HiringFreeze)
        );

        let bad = LeverSet {
            budget: Some(BudgetLever::ChangePercent {
                from_month: Date::constant(2026, 4, 15),
                delta_bp: 50_000,
            }),
            hiring_freezes: vec![HiringFreeze {
                scope: FreezeScope::Unit {
                    name: String::new(),
                },
                from_month: ym(2026, 6),
                until_month: Some(ym(2026, 5)),
            }],
            shortages: vec![ShortageLever {
                scope: ShortageScope::All,
                from_month: ym(2026, 4),
                until_month: None,
                loss_fte_centi: 0,
                label: String::new(),
            }],
            recruitment_lags: vec![RecruitmentLag {
                scope: LagScope::Default,
                lag_months: Some(99),
            }],
            priority_order: vec![Uuid::from_u128(1), Uuid::from_u128(1)],
        };
        let errs = validate_levers(&bad);
        assert!(errs.len() >= 8, "got {errs:?}");
    }

    fn line(pid: u128, unit: &str, supply: Option<i64>, demand: i64) -> ScenarioDemandLine {
        ScenarioDemandLine {
            line_pid: Uuid::from_u128(pid),
            unit: unit.to_string(),
            role: format!("role-{pid}"),
            pool_pids: Vec::new(),
            objective_pid: None,
            target_month: ym(2026, 8),
            supply_on: ym(2026, 8),
            baseline_supply_centi: supply,
            target_demand_centi: demand,
            unit_cost_minor: None,
            cost_withheld: false,
            in_fte: false,
            observed_lag: None,
        }
    }

    fn shortage(scope: ShortageScope, loss_fte_centi: i64) -> ShortageLever {
        ShortageLever {
            scope,
            from_month: ym(2026, 4),
            until_month: None,
            loss_fte_centi,
            label: "loss".to_string(),
        }
    }

    fn unmet(forecast: &ScenarioForecast) -> Vec<Option<i64>> {
        forecast.lines.iter().map(|l| l.unmet_centi).collect()
    }

    #[test]
    fn lines_of_one_unit_and_date_share_its_supply() {
        let lines = [
            line(1, "care", Some(1200), 1000),
            line(2, "care", Some(1200), 500),
        ];
        let forecast = apply_levers(ym(2026, 4), None, &LeverSet::default(), &lines).expect("ok");
        assert_eq!(unmet(&forecast), vec![Some(0), Some(300)]);
    }

    #[test]
    fn a_shortage_is_taken_once_and_from_spare_supply_first() {
        let levers = LeverSet {
            shortages: vec![shortage(ShortageScope::All, 400)],
            ..LeverSet::default()
        };
        // 200 spare in "care" and none in "digital": 200 of the loss falls on the last line.
        let lines = [
            line(1, "care", Some(700), 500),
            line(2, "digital", Some(300), 400),
        ];
        let forecast = apply_levers(ym(2026, 4), None, &levers, &lines).expect("ok");
        assert_eq!(unmet(&forecast), vec![Some(0), Some(300)]);
    }

    #[test]
    fn unknown_supply_is_unknown_unmet_not_zero_and_not_all_of_demand() {
        let lines = [
            line(1, "care", None, 1000),
            line(2, "digital", Some(100), 100),
        ];
        let forecast = apply_levers(ym(2026, 4), None, &LeverSet::default(), &lines).expect("ok");
        assert_eq!(unmet(&forecast), vec![None, Some(0)]);
        assert_eq!(forecast.unmet_lines.len(), 0);
        assert_eq!(forecast.unknown_lines.len(), 1);
        assert_eq!(
            forecast.lines[0].unmet_reason,
            Some(UnmetReason::SupplyUnknown)
        );
    }

    #[test]
    fn levers_that_cannot_act_are_not_listed_as_applied() {
        let levers = LeverSet {
            budget: Some(BudgetLever::ChangePercent {
                from_month: ym(2026, 4),
                delta_bp: -10_000,
            }),
            shortages: vec![shortage(
                ShortageScope::Pool {
                    pool_pid: Uuid::from_u128(9),
                },
                100,
            )],
            priority_order: vec![Uuid::from_u128(8)],
            ..LeverSet::default()
        };
        let lines = [line(1, "care", Some(0), 100)];
        let forecast = apply_levers(ym(2026, 4), Some(1), &levers, &lines).expect("ok");
        assert_eq!(forecast.levers_applied.len(), 0, "{forecast:?}");
        // The three levers, and the missing recruitment lag.
        assert_eq!(forecast.levers_not_applied.len(), 4, "{forecast:?}");
    }

    fn at(mut l: ScenarioDemandLine, month: i8) -> ScenarioDemandLine {
        l.target_month = ym(2026, month);
        l.supply_on = ym(2026, month);
        l
    }

    fn lags(months: u32) -> LeverSet {
        LeverSet {
            recruitment_lags: vec![RecruitmentLag {
                scope: LagScope::Default,
                lag_months: Some(months),
            }],
            ..LeverSet::default()
        }
    }

    #[test]
    fn a_seat_short_at_two_dates_is_one_seat_and_a_hire_stays() {
        let lines = [
            at(line(1, "care", Some(500), 1000), 6),
            at(line(2, "care", Some(500), 1000), 9),
        ];
        let run = |months: Option<u32>| {
            let levers = months.map_or_else(LeverSet::default, lags);
            apply_levers(ym(2026, 4), None, &levers, &lines).expect("forecast")
        };
        // Nobody can be hired: five seats short, in June and still in September.
        let none = run(None);
        assert_eq!(unmet(&none), vec![Some(500), Some(500)]);
        assert_eq!(none.total_unmet_centi, Some(500));
        // Four months to hire: short in June, filled by September.
        let late = run(Some(4));
        assert_eq!(unmet(&late), vec![Some(500), Some(0)]);
        assert_eq!(late.total_unmet_centi, Some(500));
        // One month: the five hired for June are there in September.
        let early = run(Some(1));
        assert_eq!(early.total_unmet_centi, Some(0));
        let new: Vec<_> = early.lines.iter().map(|l| l.new_hires_centi).collect();
        assert_eq!(new, vec![Some(500), Some(0)]);
        assert_eq!(early.lines[1].hires_met_on_time_centi, Some(500));
        let supply: Vec<_> = early
            .unit_supply
            .iter()
            .map(|s| (s.baseline_centi, s.after_levers_centi))
            .collect();
        assert_eq!(supply, vec![(500, 1000), (500, 1000)]);
    }

    #[test]
    fn one_hire_fills_one_seat_of_a_date() {
        // Two lines of one date share the supply: the first line's hires are not the second's too.
        let lines = [line(1, "care", Some(0), 300), line(2, "care", Some(0), 300)];
        let forecast = apply_levers(ym(2026, 4), None, &lags(1), &lines).expect("forecast");
        let new: Vec<_> = forecast.lines.iter().map(|l| l.new_hires_centi).collect();
        assert_eq!(new, vec![Some(300), Some(300)]);
    }

    #[test]
    fn the_observed_time_to_fill_comes_from_the_narrowest_group_with_enough() {
        let post = |unit: &str, role: &str, days| FilledPost {
            unit: unit.to_string(),
            role: role.to_string(),
            days,
        };
        let mut history: Vec<FilledPost> = (0..5).map(|_| post("care", "Nurse", 45)).collect();
        history.extend((0..4).map(|_| post("labs", "Scientist", 400)));
        let nurse = observed_lag(&history, "care", "nurse").expect("five of the role");
        assert_eq!((nurse.months, nurse.requisitions), (2, 5));
        assert_eq!(
            nurse.from,
            FillsFrom::Role {
                name: "nurse".to_string()
            }
        );
        let porter = observed_lag(&history, "Care", "Porter").expect("five of the unit");
        assert_eq!(
            porter.from,
            FillsFrom::Unit {
                name: "Care".to_string()
            }
        );
        // Four in labs are too few, so all nine are used: the median is 45 days.
        let scientist = observed_lag(&history, "labs", "Scientist").expect("all of them");
        assert_eq!(
            (scientist.months, scientist.from, scientist.requisitions),
            (2, FillsFrom::Organization, 9)
        );
        assert_eq!(observed_lag(&history[..4], "care", "Nurse"), None);
    }

    #[test]
    fn a_time_to_fill_is_rounded_up_to_months_and_capped() {
        let months = |days: i64| median_months(vec![days; MIN_FILLS]).expect("enough");
        assert_eq!(
            [
                months(0),
                months(1),
                months(30),
                months(31),
                months(61),
                months(5_000)
            ],
            [0, 1, 1, 2, 3, MAX_LAG_MONTHS]
        );
        // An even count takes the mean of the two in the middle: (30 + 62) / 2 is 46 days.
        assert_eq!(median_months(vec![1, 2, 30, 62, 90, 91]), Some(2));
        assert_eq!(median_months(vec![30; MIN_FILLS - 1]), None);
        assert_eq!(median_months(vec![-1, 1, 1, 1, 1]), None);
    }

    #[test]
    fn a_stated_lag_wins_over_the_observed_one() {
        let mut nurse = line(1, "care", Some(0), 100);
        nurse.observed_lag = Some(ObservedLag {
            months: 2,
            from: FillsFrom::Organization,
            requisitions: 8,
        });
        let lines = [nurse];
        let observed =
            apply_levers(ym(2026, 4), None, &LeverSet::default(), &lines).expect("forecast");
        assert_eq!(observed.total_unmet_centi, Some(0));
        assert_eq!(
            observed.levers_applied,
            vec![
                "recruitment_lag:observed_time_to_fill:months:2:from:organization:requisitions:8"
                    .to_string()
            ]
        );
        let stated = apply_levers(ym(2026, 4), None, &lags(9), &lines).expect("forecast");
        assert_eq!(stated.total_unmet_centi, Some(100));
        assert_eq!(
            stated.levers_applied,
            vec!["recruitment_lag:default:months:9".to_string()]
        );
    }

    #[test]
    fn a_budget_is_not_set_against_hires_it_cannot_cost() {
        let priced = |pid, cost, withheld| {
            let mut l = line(pid, "care", Some(0), 1000);
            l.unit_cost_minor = cost;
            l.cost_withheld = withheld;
            l
        };
        let mut levers = lags(1);
        levers.budget = Some(BudgetLever::ChangePercent {
            from_month: ym(2026, 4),
            delta_bp: -10_000,
        });
        let run = |lines: &[ScenarioDemandLine]| {
            apply_levers(ym(2026, 4), Some(1_000_000), &levers, lines).expect("forecast")
        };
        let all = run(&[priced(1, Some(10), false), priced(2, Some(10), false)]);
        assert_eq!(all.total_unmet_centi, Some(2000));
        for (lines, why) in [
            (
                [priced(1, Some(10), false), priced(2, None, false)],
                "some demand lines that need hires have no unit cost",
            ),
            (
                [priced(1, None, true), priced(2, None, true)],
                "what hires cost rests on salaries",
            ),
            (
                [priced(1, None, false), priced(2, None, false)],
                "no demand line has a unit cost",
            ),
        ] {
            let forecast = run(&lines);
            assert_eq!(forecast.total_unmet_centi, Some(0), "{why}");
            assert!(
                forecast
                    .levers_not_applied
                    .iter()
                    .any(|l| l.starts_with("budget_change_bp:") && l.contains(why)),
                "{why}: {forecast:?}"
            );
        }
        // With no lever on it, the plan's own budget says whether it acted.
        let plain = apply_levers(
            ym(2026, 4),
            Some(50),
            &lags(1),
            &[priced(1, Some(10), false)],
        )
        .expect("forecast");
        assert_eq!(plain.total_unmet_centi, Some(500));
        assert!(
            plain
                .levers_applied
                .contains(&"plan_budget:minor:50".to_string())
        );
    }

    #[test]
    fn a_pool_shortage_falls_on_the_lines_whose_role_the_pool_lists() {
        let pool = Uuid::from_u128(9);
        let mut welder = line(1, "yard", Some(1000), 1000);
        welder.pool_pids = vec![pool];
        let other = line(2, "office", Some(500), 500);
        let levers = LeverSet {
            shortages: vec![shortage(ShortageScope::Pool { pool_pid: pool }, 300)],
            ..LeverSet::default()
        };
        let forecast =
            apply_levers(ym(2026, 4), None, &levers, &[welder, other]).expect("forecast");
        assert_eq!(unmet(&forecast), vec![Some(300), Some(0)]);
    }

    fn demand(unit: &str, role: &str) -> ScenarioDemandLine {
        ScenarioDemandLine {
            line_pid: Uuid::from_u128(30),
            unit: unit.to_string(),
            role: role.to_string(),
            pool_pids: Vec::new(),
            objective_pid: None,
            target_month: ym(2026, 9),
            supply_on: ym(2026, 9),
            baseline_supply_centi: Some(100),
            target_demand_centi: 300,
            unit_cost_minor: Some(1_000),
            cost_withheld: false,
            in_fte: false,
            observed_lag: None,
        }
    }

    #[test]
    fn levers_that_start_mid_month_or_run_backwards_are_each_named() {
        let mid = Date::constant(2026, 4, 2);
        let amount = LeverSet {
            budget: Some(BudgetLever::ChangeAmount {
                from_month: mid,
                delta_minor: 1,
                currency: "pounds".to_string(),
            }),
            hiring_freezes: vec![HiringFreeze {
                scope: FreezeScope::All,
                from_month: mid,
                until_month: Some(Date::constant(2026, 3, 2)),
            }],
            shortages: vec![ShortageLever {
                scope: ShortageScope::All,
                from_month: mid,
                until_month: Some(Date::constant(2026, 3, 2)),
                loss_fte_centi: 0,
                label: " ".to_string(),
            }],
            ..LeverSet::default()
        };
        let problems = validate_levers(&amount);
        for wanted in [
            "budget from_month",
            "currency",
            "hiring freeze from_month",
            "hiring freeze until_month must be the first day",
            "hiring freeze until_month must not be before",
            "shortage from_month",
            "shortage until_month must be the first day",
            "shortage until_month must not be before",
            "loss_fte_centi",
            "label",
        ] {
            assert!(
                problems.iter().any(|p| p.contains(wanted)),
                "{wanted}: {problems:?}"
            );
        }
        for budget in [
            BudgetLever::Freeze { from_month: mid },
            BudgetLever::ChangePercent {
                from_month: mid,
                delta_bp: MAX_BUDGET_DELTA_BP + 1,
            },
        ] {
            let levers = LeverSet {
                budget: Some(budget),
                ..LeverSet::default()
            };
            assert_ne!(validate_levers(&levers), Vec::<String>::new());
        }
    }

    #[test]
    fn a_plan_numbered_zero_is_neither_copied_nor_published() {
        let zero = ScenarioVersion {
            plan_pid: Uuid::from_u128(1),
            parent_plan_pid: None,
            parent_version_number: None,
            version_number: 0,
            state: VersionState::Draft,
            published_by: None,
            published_on: None,
        };
        assert!(copy_from_parent(&zero, Uuid::from_u128(2)).is_err());
        let problems = publish_version(&zero, &LeverSet::default(), " ", ym(2026, 5)).unwrap_err();
        assert_eq!(problems.len(), 2, "{problems:?}");
    }

    #[test]
    fn levers_that_cannot_act_say_why_and_scoped_levers_name_their_scope() {
        let levers = LeverSet {
            budget: Some(BudgetLever::ChangeAmount {
                from_month: ym(2027, 1),
                delta_minor: -10,
                currency: "GBP".to_string(),
            }),
            hiring_freezes: vec![
                HiringFreeze {
                    scope: FreezeScope::All,
                    from_month: ym(2026, 4),
                    until_month: Some(ym(2026, 4)),
                },
                HiringFreeze {
                    scope: FreezeScope::Role {
                        name: "porter".to_string(),
                    },
                    from_month: ym(2026, 4),
                    until_month: None,
                },
            ],
            shortages: vec![ShortageLever {
                scope: ShortageScope::Role {
                    name: "nurse".to_string(),
                },
                from_month: ym(2030, 1),
                until_month: None,
                loss_fte_centi: 10,
                label: "later".to_string(),
            }],
            recruitment_lags: vec![
                RecruitmentLag {
                    scope: LagScope::Unit {
                        name: "Wards".to_string(),
                    },
                    lag_months: Some(1),
                },
                RecruitmentLag {
                    scope: LagScope::Role {
                        name: "Porter".to_string(),
                    },
                    lag_months: Some(2),
                },
            ],
            ..LeverSet::default()
        };
        let forecast = apply_levers(
            ym(2026, 4),
            Some(1_000_000),
            &levers,
            &[demand("Wards", "Nurse")],
        )
        .expect("forecast");
        let not_applied = forecast.levers_not_applied.join("\n");
        for wanted in [
            "budget_change_minor:-10:GBP:from:2027-01-01 (not applied: it starts after",
            "hiring_freeze:role:porter:from:2026-04-01:until:open (not applied: it matches no demand line)",
            "(not applied: it matches no demand line in its months)",
            "recruitment_lag:role:Porter:months:2 (not applied: no demand line takes it)",
        ] {
            assert!(not_applied.contains(wanted), "{wanted}: {not_applied}");
        }
        let applied = forecast.levers_applied.join("\n");
        assert!(applied.contains("hiring_freeze:all:"), "{applied}");
        assert!(
            applied.contains("recruitment_lag:unit:Wards:months:1"),
            "{applied}"
        );
        // Frozen in April, approved in May, landed a month later.
        assert_eq!(forecast.lines[0].earliest_landing_month, Some(ym(2026, 6)));
    }

    #[test]
    fn a_budget_freeze_after_a_hiring_freeze_and_no_budget_are_both_said() {
        let frozen = LeverSet {
            budget: Some(BudgetLever::Freeze {
                from_month: ym(2026, 6),
            }),
            hiring_freezes: vec![HiringFreeze {
                scope: FreezeScope::All,
                from_month: ym(2026, 4),
                until_month: Some(ym(2026, 6)),
            }],
            ..LeverSet::default()
        };
        let forecast =
            apply_levers(ym(2026, 4), None, &frozen, &[demand("Wards", "Nurse")]).expect("frozen");
        assert_eq!(forecast.lines[0].earliest_landing_month, None);

        let percent = LeverSet {
            budget: Some(BudgetLever::ChangePercent {
                from_month: ym(2026, 4),
                delta_bp: 10,
            }),
            ..LeverSet::default()
        };
        let forecast =
            apply_levers(ym(2026, 4), None, &percent, &[demand("Wards", "Nurse")]).expect("none");
        assert!(
            forecast
                .levers_not_applied
                .iter()
                .any(|s| s.contains("the plan has no budget")),
            "{forecast:?}"
        );
    }

    #[test]
    fn observed_lags_are_named_by_what_they_rest_on_and_stand_in_for_an_unstated_one() {
        let line = |id, unit: &str, from: FillsFrom| ScenarioDemandLine {
            line_pid: Uuid::from_u128(id),
            observed_lag: Some(ObservedLag {
                months: 3,
                from,
                requisitions: 7,
            }),
            ..demand(unit, "Nurse")
        };
        let lines = [
            line(
                1,
                "A",
                FillsFrom::Role {
                    name: "Nurse".to_string(),
                },
            ),
            line(
                2,
                "B",
                FillsFrom::Unit {
                    name: "B".to_string(),
                },
            ),
        ];
        let levers = LeverSet {
            recruitment_lags: vec![RecruitmentLag {
                scope: LagScope::Default,
                lag_months: None,
            }],
            ..LeverSet::default()
        };
        let forecast = apply_levers(ym(2026, 4), None, &levers, &lines).expect("forecast");
        let applied = forecast.levers_applied.join("\n");
        for wanted in [
            "from:role:Nurse:requisitions:7",
            "from:unit:B:requisitions:7",
        ] {
            assert!(applied.contains(wanted), "{wanted}: {applied}");
        }
        assert!(
            forecast
                .levers_not_applied
                .iter()
                .any(|s| s.contains("the observed time to fill is used in its place")),
            "{forecast:?}"
        );
        assert_eq!(forecast.lines[0].lag_months, Some(3));
    }

    #[test]
    fn publishing_records_who_and_when() {
        let draft = ScenarioVersion {
            plan_pid: Uuid::from_u128(1),
            parent_plan_pid: None,
            parent_version_number: None,
            version_number: 1,
            state: VersionState::Draft,
            published_by: None,
            published_on: None,
        };
        let published =
            publish_version(&draft, &LeverSet::default(), " planner:a ", ym(2026, 5)).expect("pub");
        assert_eq!(published.published_by.as_deref(), Some("planner:a"));
        assert_eq!(published.published_on, Some(ym(2026, 5)));
    }

    #[test]
    fn lever_values_at_their_limits_are_accepted() {
        for delta_bp in [MIN_BUDGET_DELTA_BP, -500, MAX_BUDGET_DELTA_BP] {
            let levers = LeverSet {
                budget: Some(BudgetLever::ChangePercent {
                    from_month: ym(2026, 4),
                    delta_bp,
                }),
                ..LeverSet::default()
            };
            assert_eq!(validate_levers(&levers), Vec::<String>::new(), "{delta_bp}");
        }
        let levers = LeverSet {
            hiring_freezes: vec![HiringFreeze {
                scope: FreezeScope::Unit {
                    name: "care".to_string(),
                },
                from_month: ym(2026, 4),
                until_month: Some(ym(2026, 4)),
            }],
            recruitment_lags: vec![RecruitmentLag {
                scope: LagScope::Default,
                lag_months: Some(MAX_LAG_MONTHS),
            }],
            ..LeverSet::default()
        };
        assert_eq!(validate_levers(&levers), Vec::<String>::new());
    }

    #[test]
    fn a_budget_amount_needs_a_three_letter_uppercase_currency() {
        let problems = |currency: &str| {
            validate_levers(&LeverSet {
                budget: Some(BudgetLever::ChangeAmount {
                    from_month: ym(2026, 4),
                    delta_minor: 1,
                    currency: currency.to_string(),
                }),
                ..LeverSet::default()
            })
            .len()
        };
        assert_eq!(problems("GBP"), 0);
        for bad in ["XT", "GBPX", "gbp"] {
            assert_eq!(problems(bad), 1, "{bad}");
        }
    }

    #[test]
    fn a_budget_change_applies_from_its_month_onwards() {
        let percent = BudgetLever::ChangePercent {
            from_month: ym(2026, 4),
            delta_bp: 1_000,
        };
        let amount = BudgetLever::ChangeAmount {
            from_month: ym(2026, 4),
            delta_minor: 100,
            currency: "GBP".to_string(),
        };
        for lever in [percent, amount] {
            let at = |month| effective_budget(1_000, Some(&lever), ym(2026, month));
            assert_eq!(
                [at(3), at(4), at(5)],
                [Some(1_000), Some(1_100), Some(1_100)],
                "{lever:?}"
            );
        }
    }

    #[test]
    fn a_budget_freeze_later_than_the_thaw_does_not_block() {
        let levers = LeverSet {
            budget: Some(BudgetLever::Freeze {
                from_month: ym(2026, 10),
            }),
            hiring_freezes: vec![HiringFreeze {
                scope: FreezeScope::All,
                from_month: ym(2026, 4),
                until_month: Some(ym(2026, 6)),
            }],
            ..LeverSet::default()
        };
        assert_eq!(
            earliest_unfrozen_approval(&levers, "care", "nurse", ym(2026, 4)),
            Some(ym(2026, 7))
        );
    }

    /// A priced line needing 200 in September, with 100 of supply.
    fn priced(pid: u128, supply: Option<i64>) -> ScenarioDemandLine {
        let mut l = demand("care", "nurse");
        l.line_pid = Uuid::from_u128(pid);
        l.supply_on = ym(2026, 9);
        l.baseline_supply_centi = supply;
        l
    }

    #[test]
    fn a_budget_change_from_the_approval_month_acts() {
        let mut levers = lags(1);
        levers.budget = Some(BudgetLever::ChangePercent {
            from_month: ym(2026, 4),
            delta_bp: 0,
        });
        let forecast = apply_levers(
            ym(2026, 4),
            Some(1_000_000),
            &levers,
            &[priced(1, Some(100))],
        )
        .expect("forecast");
        assert_eq!(forecast.levers_not_applied, Vec::<String>::new());
    }

    #[test]
    fn a_pool_shortage_that_reaches_no_line_says_why() {
        let (listed, unlisted) = (Uuid::from_u128(8), Uuid::from_u128(9));
        let mut line = priced(1, Some(100));
        line.pool_pids = vec![listed];
        let why = |pool_pid| {
            let mut short = shortage(ShortageScope::Pool { pool_pid }, 100);
            short.from_month = ym(2027, 1);
            let levers = LeverSet {
                shortages: vec![short],
                ..LeverSet::default()
            };
            apply_levers(ym(2026, 4), None, &levers, std::slice::from_ref(&line))
                .expect("forecast")
                .levers_not_applied
                .into_iter()
                .find(|l| l.starts_with("shortage:"))
                .expect("named")
        };
        assert!(why(listed).contains("in its months"), "{}", why(listed));
        assert!(
            why(unlisted).contains("no demand line names a role"),
            "{}",
            why(unlisted)
        );
    }

    #[test]
    fn hires_behind_a_line_of_unknown_supply_are_unknown_only_against_a_budget() {
        let lines = [priced(1, None), priced(2, Some(100))];
        let run = |budget| {
            apply_levers(ym(2026, 4), budget, &lags(1), &lines)
                .expect("forecast")
                .lines[1]
                .clone()
        };
        let budgeted = run(Some(1_000_000));
        assert_eq!(budgeted.new_hires_centi, None);
        assert_eq!(budgeted.unmet_reason, Some(UnmetReason::SupplyUnknown));
        let free = run(None);
        assert_eq!(free.new_hires_centi, Some(200));
        assert_eq!(free.unmet_reason, None);
    }

    #[test]
    fn a_hire_landing_in_the_target_month_and_costing_the_whole_budget_meets_the_line() {
        // Approved April, five months' lag: lands September. 200 at 1,000 a whole FTE costs 2,000.
        let forecast = apply_levers(ym(2026, 4), Some(2_000), &lags(5), &[priced(1, Some(100))])
            .expect("forecast");
        let row = &forecast.lines[0];
        assert_eq!(row.new_hires_centi, Some(200));
        assert_eq!(row.unmet_centi, Some(0));
        assert_eq!(row.unmet_reason, None);
    }

    #[test]
    fn a_missing_lag_is_reported_only_when_it_left_a_line_unmet() {
        let said = |levers: &LeverSet, supply| {
            apply_levers(ym(2026, 4), None, levers, &[priced(1, Some(supply))])
                .expect("forecast")
                .levers_not_applied
                .iter()
                .any(|l| l.starts_with("recruitment_lag:unknown"))
        };
        assert!(said(&LeverSet::default(), 100));
        // No hires needed, so no lag is missed.
        assert!(!said(&LeverSet::default(), 300));
        // A rule that states no lag is named as a lever of its own instead.
        let unstated = LeverSet {
            recruitment_lags: vec![RecruitmentLag {
                scope: LagScope::Default,
                lag_months: None,
            }],
            ..LeverSet::default()
        };
        assert!(!said(&unstated, 100));
    }

    #[test]
    fn a_line_whose_supply_meets_its_demand_needs_no_unit_cost() {
        let mut met = priced(2, Some(300));
        met.unit = "office".to_string();
        met.unit_cost_minor = None;
        let forecast = apply_levers(ym(2026, 4), Some(0), &lags(1), &[priced(1, Some(100)), met])
            .expect("forecast");
        assert_eq!(
            forecast.lines[0].unmet_reason,
            Some(UnmetReason::BudgetConstrained)
        );
    }

    #[test]
    fn a_one_month_shortage_and_distinct_priorities_are_accepted() {
        let mut short = shortage(ShortageScope::All, 100);
        short.until_month = Some(short.from_month);
        let levers = LeverSet {
            shortages: vec![short],
            priority_order: vec![Uuid::from_u128(1), Uuid::from_u128(2)],
            ..LeverSet::default()
        };
        assert_eq!(validate_levers(&levers), Vec::<String>::new());
        let twice = LeverSet {
            priority_order: vec![Uuid::from_u128(1), Uuid::from_u128(1)],
            ..LeverSet::default()
        };
        assert_eq!(validate_levers(&twice).len(), 1);
    }
}
