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

use std::collections::BTreeSet;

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
                    problems.push("budget currency must be a 3-letter uppercase ISO 4217 code".to_string());
                }
            }
            BudgetLever::Freeze { from_month } => {
                if from_month.day() != 1_i8 {
                    problems.push("budget freeze from_month must be the first day of a month".to_string());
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
                problems.push("hiring freeze until_month must be the first day of a month".to_string());
            }
            if until < freeze.from_month {
                problems.push("hiring freeze until_month must not be before from_month".to_string());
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

/// One demand line evaluated under a scenario's levers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioDemandLine {
    /// Demand line identifier.
    pub line_pid: Uuid,
    /// Organizational unit or department.
    pub unit: String,
    /// Role name.
    pub role: String,
    /// Optional skill pool linked to this line.
    pub pool_pid: Option<Uuid>,
    /// Strategic objective served by this line (for priority ordering).
    pub objective_pid: Option<Uuid>,
    /// Target month (day 1) by which the demand must be met.
    pub target_month: Date,
    /// Baseline projected supply in centi-FTE before scenario shortages.
    pub baseline_supply_centi: i64,
    /// Target demand in centi-FTE.
    pub target_demand_centi: i64,
    /// Annualized cost per 100 centi-FTE (1.00 FTE) in minor units, or `None` if uncosted.
    pub unit_cost_minor: Option<i64>,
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
    /// Baseline supply before scenario shortages.
    pub baseline_supply_centi: i64,
    /// Total shortage applied from matching shortage levers.
    pub shortage_applied_centi: i64,
    /// Supply remaining after shortages (clamped at 0, never negative).
    pub effective_supply_centi: i64,
    /// Portion of shortage that exceeded baseline supply (0 when supply absorbed it all).
    pub unabsorbed_shortage_centi: i64,
    /// Demand required in centi-FTE.
    pub target_demand_centi: i64,
    /// FTE gap needing hires (`max(0, target_demand - effective_supply)`).
    pub hires_needed_centi: i64,
    /// FTE of hires funded and landing on or before `target_month`.
    pub hires_met_on_time_centi: i64,
    /// Unmet FTE at `target_month`.
    pub unmet_centi: i64,
    /// Resolved recruitment lag in months (`None` = unknown).
    pub lag_months: Option<u32>,
    /// Earliest month a newly approved hire can land (`None` if blocked indefinitely or lag unknown).
    pub earliest_landing_month: Option<Date>,
    /// Reason the line is unmet (`None` when fully met on time).
    pub unmet_reason: Option<UnmetReason>,
}

/// Complete scenario forecast answer naming every lever applied and every unmet line in priority order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScenarioForecast {
    /// Planning approval month (day 1) from which new hires can be initiated.
    pub approval_month: Date,
    /// Base budget in minor units (`None` if plan has no budget).
    pub base_budget_minor: Option<i64>,
    /// Effective budget after budget lever (`None` if plan has no budget).
    pub effective_budget_minor: Option<i64>,
    /// Human-readable summary of every lever applied.
    pub levers_applied: Vec<String>,
    /// All lines evaluated in priority order.
    pub lines: Vec<LineForecast>,
    /// Subset of `lines` with `unmet_centi > 0`, in priority order.
    pub unmet_lines: Vec<LineForecast>,
}

fn month_in_window(month: Date, from: Date, until: Option<Date>) -> bool {
    month >= from && until.is_none_or(|end| month <= end)
}

fn resolve_lag(levers: &LeverSet, unit: &str, role: &str) -> Option<u32> {
    if let Some(r) = levers.recruitment_lags.iter().find(|l| {
        matches!(&l.scope, LagScope::Role { name } if name.eq_ignore_ascii_case(role))
    }) {
        return r.lag_months;
    }
    if let Some(u) = levers.recruitment_lags.iter().find(|l| {
        matches!(&l.scope, LagScope::Unit { name } if name.eq_ignore_ascii_case(unit))
    }) {
        return u.lag_months;
    }
    levers
        .recruitment_lags
        .iter()
        .find(|l| matches!(l.scope, LagScope::Default))
        .and_then(|l| l.lag_months)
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

fn describe_levers(levers: &LeverSet) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(b) = &levers.budget {
        match b {
            BudgetLever::ChangePercent {
                from_month,
                delta_bp,
            } => out.push(format!("budget_change_bp:{delta_bp}:from:{from_month}")),
            BudgetLever::ChangeAmount {
                from_month,
                delta_minor,
                currency,
            } => out.push(format!(
                "budget_change_minor:{delta_minor}:{currency}:from:{from_month}"
            )),
            BudgetLever::Freeze { from_month } => {
                out.push(format!("budget_freeze:from:{from_month}"));
            }
        }
    }
    for f in &levers.hiring_freezes {
        let scope = match &f.scope {
            FreezeScope::All => "all".to_string(),
            FreezeScope::Unit { name } => format!("unit:{name}"),
            FreezeScope::Role { name } => format!("role:{name}"),
        };
        out.push(format!(
            "hiring_freeze:{scope}:from:{}:until:{}",
            f.from_month,
            f.until_month
                .map_or_else(|| "open".to_string(), |d| d.to_string())
        ));
    }
    for s in &levers.shortages {
        out.push(format!(
            "shortage:{}:loss_centi:{}:from:{}",
            s.label, s.loss_fte_centi, s.from_month
        ));
    }
    for l in &levers.recruitment_lags {
        let months = l
            .lag_months
            .map_or_else(|| "unknown".to_string(), |m| m.to_string());
        let scope = match &l.scope {
            LagScope::Default => "default".to_string(),
            LagScope::Unit { name } => format!("unit:{name}"),
            LagScope::Role { name } => format!("role:{name}"),
        };
        out.push(format!("recruitment_lag:{scope}:months:{months}"));
    }
    if !levers.priority_order.is_empty() {
        out.push(format!("priority_order:count:{}", levers.priority_order.len()));
    }
    out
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

fn evaluate_line(
    approval_month: Date,
    levers: &LeverSet,
    prio: Option<usize>,
    line: &ScenarioDemandLine,
    remaining_budget: &mut Option<i64>,
) -> Option<LineForecast> {
    let mut shortage_total = 0_i64;
    for s in &levers.shortages {
        let scope_matches = match &s.scope {
            ShortageScope::All => true,
            ShortageScope::Pool { pool_pid } => line.pool_pid == Some(*pool_pid),
            ShortageScope::Unit { name } => name.eq_ignore_ascii_case(&line.unit),
            ShortageScope::Role { name } => name.eq_ignore_ascii_case(&line.role),
        };
        if scope_matches && month_in_window(line.target_month, s.from_month, s.until_month) {
            shortage_total = shortage_total.checked_add(s.loss_fte_centi)?;
        }
    }
    let baseline = line.baseline_supply_centi.max(0_i64);
    let (effective_supply, unabsorbed_shortage) = if shortage_total > baseline {
        (0_i64, shortage_total.checked_sub(baseline)?)
    } else {
        (baseline.checked_sub(shortage_total)?, 0_i64)
    };
    let hires_needed = line
        .target_demand_centi
        .checked_sub(effective_supply)?
        .max(0_i64);

    let lag = resolve_lag(levers, &line.unit, &line.role);
    let unfrozen_approval =
        earliest_unfrozen_approval(levers, &line.unit, &line.role, approval_month);
    let earliest_landing = match (unfrozen_approval, lag) {
        (Some(app), Some(lag_m)) => shift_month(app, lag_m),
        _ => None,
    };

    let (hires_met, unmet_reason) = if hires_needed == 0_i64 {
        (0_i64, None)
    } else if unfrozen_approval.is_none() {
        (0_i64, Some(UnmetReason::HiringFreeze))
    } else if lag.is_none() {
        (0_i64, Some(UnmetReason::LagUnknown))
    } else if let Some(landing) = earliest_landing
        && landing > line.target_month
    {
        let pure_landing = lag.and_then(|m| shift_month(approval_month, m));
        let reason = if pure_landing.is_some_and(|p| p <= line.target_month) {
            UnmetReason::HiringFreeze
        } else {
            UnmetReason::RecruitmentLag
        };
        (0_i64, Some(reason))
    } else {
        match (*remaining_budget, line.unit_cost_minor) {
            (Some(budget_left), Some(unit_cost)) => {
                let can_afford = affordable_centi(budget_left, unit_cost)?.min(hires_needed);
                let spent = cost_for_centi(can_afford, unit_cost)?;
                *remaining_budget = Some(budget_left.checked_sub(spent)?.max(0_i64));
                if can_afford < hires_needed {
                    (can_afford, Some(UnmetReason::BudgetConstrained))
                } else {
                    (hires_needed, None)
                }
            }
            _ => (hires_needed, None),
        }
    };

    let unmet_centi = hires_needed.checked_sub(hires_met)?;
    Some(LineForecast {
        line_pid: line.line_pid,
        unit: line.unit.clone(),
        role: line.role.clone(),
        objective_pid: line.objective_pid,
        priority_index: prio,
        target_month: line.target_month,
        baseline_supply_centi: baseline,
        shortage_applied_centi: shortage_total,
        effective_supply_centi: effective_supply,
        unabsorbed_shortage_centi: unabsorbed_shortage,
        target_demand_centi: line.target_demand_centi,
        hires_needed_centi: hires_needed,
        hires_met_on_time_centi: hires_met,
        unmet_centi,
        lag_months: lag,
        earliest_landing_month: earliest_landing,
        unmet_reason,
    })
}

/// Apply `levers` to `demand_lines` starting from `approval_month` (WPM-R261).
///
/// Demand lines are ordered by `levers.priority_order` (then `target_month`, then `line_pid`).
/// Returns `None` on arithmetic overflow.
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
    let mut remaining_budget = eff_budget;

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

    let mut results = Vec::with_capacity(ordered.len());
    let mut unmet = Vec::new();
    for (prio, line) in ordered {
        let row = evaluate_line(approval_month, levers, prio, line, &mut remaining_budget)?;
        if row.unmet_centi > 0_i64 {
            unmet.push(row.clone());
        }
        results.push(row);
    }

    Some(ScenarioForecast {
        approval_month,
        base_budget_minor,
        effective_budget_minor: eff_budget,
        levers_applied: describe_levers(levers),
        lines: results,
        unmet_lines: unmet,
    })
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
        assert!(publish_version(&published, &LeverSet::default(), "planner:b", ym(2026, 5)).is_err());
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
            pool_pid: None,
            objective_pid: None,
            target_month: ym(2026, 8),
            baseline_supply_centi: 500,
            target_demand_centi: 700,
            unit_cost_minor: None,
        };
        let forecast = apply_levers(ym(2026, 4), None, &levers, &[line]).expect("forecast");
        assert_eq!(forecast.unmet_lines.len(), 1);
        assert_eq!(
            forecast.lines[0].earliest_landing_month,
            Some(ym(2026, 9))
        );
        assert_eq!(
            forecast.lines[0].unmet_reason,
            Some(UnmetReason::HiringFreeze)
        );
        assert_eq!(forecast.lines[0].unmet_centi, 200);
        assert!(forecast.levers_applied.iter().any(|s| s.contains("hiring_freeze")));
        assert!(forecast.levers_applied.iter().any(|s| s.contains("recruitment_lag")));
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
            pool_pid: None,
            objective_pid: None,
            target_month: ym(2026, 7),
            baseline_supply_centi: 300,
            target_demand_centi: 400,
            unit_cost_minor: None,
        };
        let forecast = apply_levers(ym(2026, 4), None, &levers, &[line]).expect("forecast");
        let row = &forecast.lines[0];
        assert_eq!(row.effective_supply_centi, 0);
        assert_eq!(row.unabsorbed_shortage_centi, 500);
        assert_eq!(row.hires_needed_centi, 400);
        assert_eq!(row.unmet_centi, 400);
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
            pool_pid: None,
            objective_pid: Some(obj_low),
            target_month: ym(2026, 6),
            baseline_supply_centi: 100,
            target_demand_centi: 200,
            unit_cost_minor: Some(5_000_000),
        };
        let high_line = ScenarioDemandLine {
            line_pid: Uuid::from_u128(2),
            unit: "Emergency".to_string(),
            role: "Clinician".to_string(),
            pool_pid: None,
            objective_pid: Some(obj_high),
            target_month: ym(2026, 6),
            baseline_supply_centi: 100,
            target_demand_centi: 200,
            unit_cost_minor: Some(5_000_000),
        };
        let forecast =
            apply_levers(ym(2026, 4), Some(10_000_000), &levers, &[low_line, high_line])
                .expect("forecast");
        assert_eq!(forecast.effective_budget_minor, Some(8_000_000));
        assert_eq!(forecast.lines[0].line_pid, Uuid::from_u128(2)); // high first
        assert_eq!(forecast.lines[0].hires_met_on_time_centi, 100);
        assert_eq!(forecast.lines[0].unmet_centi, 0);

        assert_eq!(forecast.unmet_lines.len(), 1);
        assert_eq!(forecast.unmet_lines[0].line_pid, Uuid::from_u128(1));
        assert_eq!(forecast.unmet_lines[0].hires_met_on_time_centi, 60);
        assert_eq!(forecast.unmet_lines[0].unmet_centi, 40);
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
            pool_pid: None,
            objective_pid: None,
            target_month: ym(2026, 6),
            baseline_supply_centi: 100,
            target_demand_centi: 200,
            unit_cost_minor: Some(4_000_000),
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
}
