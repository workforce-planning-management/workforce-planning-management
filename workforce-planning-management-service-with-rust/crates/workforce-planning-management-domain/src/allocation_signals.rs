//! **Allocation signals and reallocation suggestions** (WPM-R259, WPM-D210),
//! DB-free and clock-free.
//!
//! Computes four advisory planning signals from pool capacity and skill facts:
//! 1. **Under-use (`slack`)**: a pool-month whose committed demand sits below a
//!    configured share of supply (default 80%). A pool with no demand recorded is
//!    `unknown`, never slack (WPM-D46).
//! 2. **Critical-service conflicts**: active claims that put a critical service below
//!    its required minimum (WPM-R258), naming the claims and never people.
//! 3. **Reallocation suggestions**: slack pools in the same month whose members hold
//!    an over-committed pool's required skills at its minimum proficiency, with the
//!    FTE that could move and its evidence; never applied automatically (WPM-D28, WPM-D50).
//! 4. **Internal-first check** (WPM-D210): matching internal slack for a partner request
//!    or contractor requisition; proceeding despite slack requires a recorded reason
//!    but is never blocked.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::capacity::FULL_BP;
use crate::service_floors::FloorStanding;

/// Default share of pool supply below which a pool-month reports `slack`: 80% (8,000 bp).
pub const DEFAULT_SLACK_THRESHOLD_BP: i32 = 8_000_i32;
/// Maximum length of a recorded internal-first proceed reason.
pub const MAX_PROCEED_REASON_CHARS: usize = 500_usize;

/// Validate a configured slack threshold in basis points (`1..=10_000`).
///
/// # Errors
/// Returns an error if the threshold is outside `1..=10_000`.
pub fn validate_slack_threshold_bp(bp: i32) -> Result<(), String> {
    if (1_i32..=FULL_BP).contains(&bp) {
        Ok(())
    } else {
        Err(format!(
            "slack_threshold_bp must be between 1 and {FULL_BP}, not {bp}"
        ))
    }
}

/// Under-use standing for one pool-month (WPM-R259).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SlackStanding {
    /// Committed demand is below the configured share of supply.
    Slack {
        /// Uncommitted FTE (`supply_centi - committed_demand_centi`).
        free_fte_centi: i64,
    },
    /// Committed demand is at or above the configured share of supply (or supply is zero).
    NoSlack,
    /// Demand is not known or no demand has been recorded for the pool (WPM-D46).
    Unknown,
}

/// Evaluate under-use (`slack`) for one pool-month (WPM-R259, WPM-D46).
///
/// Uses exact cross-multiplication (`committed * 10_000 < supply * threshold_bp`) so
/// fractional shares never suffer rounding drift. Returns `None` on invalid threshold
/// or arithmetic overflow.
#[must_use]
pub fn evaluate_slack(
    supply_centi: i64,
    committed_demand_centi: i64,
    has_recorded_demand: bool,
    demand_known: bool,
    threshold_bp: i32,
) -> Option<SlackStanding> {
    if !(1_i32..=FULL_BP).contains(&threshold_bp) {
        return None;
    }
    if !demand_known || !has_recorded_demand {
        return Some(SlackStanding::Unknown);
    }
    if supply_centi <= 0_i64 || committed_demand_centi < 0_i64 {
        return Some(SlackStanding::NoSlack);
    }
    let lhs = i128::from(committed_demand_centi).checked_mul(i128::from(FULL_BP))?;
    let rhs = i128::from(supply_centi).checked_mul(i128::from(threshold_bp))?;
    if lhs < rhs {
        // Below a share of at most the whole supply, so something is free.
        let free_fte_centi = supply_centi.checked_sub(committed_demand_centi)?;
        return Some(SlackStanding::Slack { free_fte_centi });
    }
    Some(SlackStanding::NoSlack)
}

/// The part of a pool's critical-service floors that is not met by the services' own active claims (WPM-R258): capacity
/// that must stay where it is, so it counts as committed when slack is judged. Each floor is `(service_ref, minimum)`.
/// Returns `None` on overflow.
#[must_use]
pub fn unmet_floor_centi(floors: &[(&str, i64)], active_claims: &[NamedClaim]) -> Option<i64> {
    let mut unmet = 0_i64;
    for (service_ref, minimum) in floors {
        let own = active_claims
            .iter()
            .filter(|c| c.source_ref == *service_ref)
            .try_fold(0_i64, |sum, c| sum.checked_add(c.fte_centi))?;
        unmet = unmet.checked_add(minimum.checked_sub(own)?.max(0_i64))?;
    }
    Some(unmet)
}

/// An active demand claim referenced in a critical-service conflict (never names people).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedClaim {
    /// Claim identifier.
    pub claim_pid: Uuid,
    /// Demand source URN (`programme:`, `product:`, `service:`, or `thing:`).
    pub source_ref: String,
    /// Active claimed FTE in hundredths.
    pub fte_centi: i64,
}

/// A conflict where active claims push a critical service under its required minimum (WPM-R259).
///
/// Names only claims and their sources — never people.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CriticalConflict {
    /// Critical service URN being squeezed.
    pub service_ref: String,
    /// Required minimum FTE for the service in hundredths.
    pub minimum_fte_centi: i64,
    /// Conflicting claims (a single claim that breaches alone, a pair whose combined FTE
    /// breaches, or the full non-service active set if 3+ claims combine to breach).
    pub claims: Vec<NamedClaim>,
    /// Combined FTE of `claims` in hundredths.
    pub combined_fte_centi: i64,
    /// `below_floor`, or `unknown` while a partner who has not answered for the month could still cover the gap.
    pub standing: FloorStanding,
    /// Resulting shortfall below `minimum_fte_centi` in hundredths (`None` when the standing is unknown).
    pub shortfall_centi: Option<i64>,
}

/// Find conflicts among active claims against one critical service minimum (WPM-R259).
///
/// Returns an empty list if total firm supply after all other active claims still covers
/// `minimum_fte_centi`, or if `demand_known` is false. When the pool-month's standing is
/// `unanswered` (as the capacity view's floor check, a partner could still cover the gap) each
/// conflict is reported as unknown, with no shortfall. Returns `None` on arithmetic overflow.
#[must_use]
pub fn find_critical_conflicts(
    service_ref: &str,
    minimum_fte_centi: i64,
    supply_centi: i64,
    firm_partner_centi: i64,
    demand_known: bool,
    unanswered: bool,
    active_claims: &[NamedClaim],
) -> Option<Vec<CriticalConflict>> {
    if !demand_known {
        return Some(Vec::new());
    }
    let total_firm = supply_centi.checked_add(firm_partner_centi)?;
    let mut others: Vec<NamedClaim> = active_claims
        .iter()
        .filter(|c| c.source_ref != service_ref && c.fte_centi > 0_i64)
        .cloned()
        .collect();
    others.sort_by(|a, b| {
        a.source_ref
            .cmp(&b.source_ref)
            .then_with(|| a.claim_pid.cmp(&b.claim_pid))
    });

    let mut total_other = 0_i64;
    for claim in &others {
        total_other = total_other.checked_add(claim.fte_centi)?;
    }
    let remaining_all = total_firm.checked_sub(total_other)?;
    if remaining_all >= minimum_fte_centi {
        return Some(Vec::new());
    }

    let standing = if unanswered {
        FloorStanding::Unknown
    } else {
        FloorStanding::BelowFloor
    };
    let mut conflicts = Vec::new();
    // 1. Single claims that breach the critical minimum on their own.
    for claim in &others {
        let remaining = total_firm.checked_sub(claim.fte_centi)?;
        if remaining < minimum_fte_centi {
            let shortfall = minimum_fte_centi.checked_sub(remaining)?;
            conflicts.push(CriticalConflict {
                service_ref: service_ref.to_string(),
                minimum_fte_centi,
                claims: vec![claim.clone()],
                combined_fte_centi: claim.fte_centi,
                standing,
                shortfall_centi: (!unanswered).then_some(shortfall),
            });
        }
    }

    // 2. Pairs of claims whose combined demand breaches the minimum (where neither breaches alone).
    for (i, a) in others.iter().enumerate() {
        let a_alone = total_firm.checked_sub(a.fte_centi)?;
        if a_alone < minimum_fte_centi {
            continue;
        }
        let next_start = i.checked_add(1_usize)?;
        let Some(tail) = others.get(next_start..) else {
            continue;
        };
        for b in tail {
            let b_alone = total_firm.checked_sub(b.fte_centi)?;
            if b_alone < minimum_fte_centi {
                continue;
            }
            let combined = a.fte_centi.checked_add(b.fte_centi)?;
            let remaining = total_firm.checked_sub(combined)?;
            if remaining < minimum_fte_centi {
                let shortfall = minimum_fte_centi.checked_sub(remaining)?;
                conflicts.push(CriticalConflict {
                    service_ref: service_ref.to_string(),
                    minimum_fte_centi,
                    claims: vec![a.clone(), b.clone()],
                    combined_fte_centi: combined,
                    standing,
                    shortfall_centi: (!unanswered).then_some(shortfall),
                });
            }
        }
    }

    // 3. If 3 or more claims combine to breach without any single or pair breaching alone,
    // report the full active set so the breach is never hidden.
    if conflicts.is_empty() && !others.is_empty() {
        let shortfall = minimum_fte_centi.checked_sub(remaining_all)?;
        conflicts.push(CriticalConflict {
            service_ref: service_ref.to_string(),
            minimum_fte_centi,
            claims: others,
            combined_fte_centi: total_other,
            standing,
            shortfall_centi: (!unanswered).then_some(shortfall),
        });
    }

    Some(conflicts)
}

/// One required skill and minimum proficiency for a pool (1..=5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct RequiredSkill {
    /// Skill identifier.
    pub skill_pid: Uuid,
    /// Minimum proficiency required (`1..=5`).
    pub min_proficiency: i32,
}

/// An anonymous member's declared skills and FTE inside a pool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberSkillProfile {
    /// Tells one member from another across pools, so no one is counted twice. Never part of an answer.
    pub member: Uuid,
    /// Whether they hold the role profile a request is for.
    pub holds_role: bool,
    /// Member's available centi-FTE in the month.
    pub fte_centi: i64,
    /// Pairs of `(skill_pid, declared_proficiency)`.
    pub skills: Vec<(Uuid, i32)>,
}

/// An over-committed pool-month needing capacity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverPoolMonth {
    /// Pool identifier.
    pub pool_pid: Uuid,
    /// Pool display name.
    pub pool_name: String,
    /// Month (first day).
    pub month: Date,
    /// Remaining shortfall in centi-FTE (`> 0`).
    pub shortfall_centi: i64,
    /// Skills required to work in this pool (must be non-empty to suggest matches).
    pub required_skills: Vec<RequiredSkill>,
    /// The people already counted in this pool's supply: moving one of them to it adds nothing.
    pub counted: BTreeSet<Uuid>,
}

/// A pool-month with spare capacity (`slack`) that may donate skilled FTE.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlackPoolMonth {
    /// Pool identifier.
    pub pool_pid: Uuid,
    /// Pool display name.
    pub pool_name: String,
    /// Month (first day).
    pub month: Date,
    /// Free FTE available under slack (`> 0`).
    pub free_fte_centi: i64,
    /// Anonymous member skill profiles inside this pool.
    pub members: Vec<MemberSkillProfile>,
}

/// An advisory reallocation suggestion with its evidence (never applied automatically).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReallocationSuggestion {
    /// Month (first day).
    pub month: Date,
    /// Donating slack pool id.
    pub from_pool_pid: Uuid,
    /// Donating slack pool name.
    pub from_pool_name: String,
    /// Receiving over-committed pool id.
    pub to_pool_pid: Uuid,
    /// Receiving over-committed pool name.
    pub to_pool_name: String,
    /// Free FTE in the donating pool.
    pub from_free_fte_centi: i64,
    /// Number of members in the donating pool meeting every required skill.
    pub qualified_member_count: usize,
    /// Combined FTE of those qualified members.
    pub qualified_fte_centi: i64,
    /// Shortfall in the receiving pool.
    pub to_shortfall_centi: i64,
    /// FTE that could move: `min(from_free_fte_centi, qualified_fte_centi, to_shortfall_centi)`.
    pub movable_fte_centi: i64,
    /// Skills that had to be matched for this suggestion.
    pub matched_skills: Vec<RequiredSkill>,
}

fn member_meets_all(member: &MemberSkillProfile, required: &[RequiredSkill]) -> bool {
    if member.fte_centi <= 0_i64 || required.is_empty() {
        return false;
    }
    required.iter().all(|req| {
        member
            .skills
            .iter()
            .any(|&(skill, prof)| skill == req.skill_pid && prof >= req.min_proficiency)
    })
}

/// Suggest reallocations from `slack_pools` to `over_pools` in the same month (WPM-R259, WPM-D304).
///
/// Only people who hold **every** required skill of the over pool at or above its minimum proficiency are counted, and nobody
/// counted in a pool that is over that month: their time is already spoken for. The suggestions **add up**: in one month no
/// pool gives more than its free FTE, nobody gives more than their own FTE however many donating pools count them, and no over
/// pool is offered more than its shortfall. Within that, as much as can move is suggested (a maximum flow). A pair that
/// nothing is left for is not listed. Results are ordered by month, then alphabetically by receiving and donating pool name
/// (never ranked or scored). Returns `None` on overflow.
#[must_use]
pub fn suggest_reallocations(
    over_pools: &[OverPoolMonth],
    slack_pools: &[SlackPoolMonth],
) -> Option<Vec<ReallocationSuggestion>> {
    let months: BTreeSet<Date> = over_pools.iter().map(|o| o.month).collect();
    let mut suggestions = Vec::new();
    for month in months {
        suggestions.extend(suggest_month(month, over_pools, slack_pools)?);
    }
    suggestions.sort_by(|a, b| {
        a.month
            .cmp(&b.month)
            .then_with(|| a.to_pool_name.cmp(&b.to_pool_name))
            .then_with(|| a.from_pool_name.cmp(&b.from_pool_name))
            .then_with(|| a.from_pool_pid.cmp(&b.from_pool_pid))
    });
    Some(suggestions)
}

/// People who are in the same donating pools and can work in the same over pools are one node of the flow, with their FTE
/// added up: which of them moves makes no difference to the figures.
type Alike = (BTreeSet<usize>, BTreeSet<usize>);

/// Who of a donating pool could work in an over pool: how many, and their FTE.
#[derive(Debug, Clone, Copy, Default)]
struct Qualified {
    count: usize,
    fte_centi: i64,
}

#[expect(
    clippy::too_many_lines,
    reason = "Builds one month's flow network, runs it, and reads each pair of pools back off it"
)]
fn suggest_month(
    month: Date,
    over_pools: &[OverPoolMonth],
    slack_pools: &[SlackPoolMonth],
) -> Option<Vec<ReallocationSuggestion>> {
    let short = |o: &&OverPoolMonth| o.month == month && o.shortfall_centi > 0_i64;
    let spoken_for: BTreeSet<Uuid> = over_pools
        .iter()
        .filter(short)
        .flat_map(|o| o.counted.iter().copied())
        .collect();
    let mut overs: Vec<&OverPoolMonth> = over_pools
        .iter()
        .filter(short)
        .filter(|o| !o.required_skills.is_empty())
        .collect();
    overs.sort_by(|a, b| (&a.pool_name, a.pool_pid).cmp(&(&b.pool_name, b.pool_pid)));
    let mut donors: Vec<&SlackPoolMonth> = slack_pools
        .iter()
        .filter(|s| s.month == month && s.free_fte_centi.is_positive())
        .collect();
    donors.sort_by(|a, b| (&a.pool_name, a.pool_pid).cmp(&(&b.pool_name, b.pool_pid)));

    let mut people: BTreeMap<Uuid, (i64, Alike)> = BTreeMap::new();
    let mut qualified: BTreeMap<(usize, usize), Qualified> = BTreeMap::new();
    for (d, donor) in donors.iter().enumerate() {
        for member in &donor.members {
            if spoken_for.contains(&member.member) {
                continue;
            }
            for (o, over) in overs.iter().enumerate() {
                if donor.pool_pid == over.pool_pid
                    || !member_meets_all(member, &over.required_skills)
                {
                    continue;
                }
                let found = qualified.entry((d, o)).or_default();
                found.count = found.count.checked_add(1_usize)?;
                found.fte_centi = found.fte_centi.checked_add(member.fte_centi)?;
                let (_, alike) = people
                    .entry(member.member)
                    .or_insert_with(|| (member.fte_centi, Alike::default()));
                alike.0.insert(d);
                alike.1.insert(o);
            }
        }
    }
    let mut groups: BTreeMap<Alike, i64> = BTreeMap::new();
    for (fte_centi, alike) in people.into_values() {
        let total = groups.entry(alike).or_insert(0_i64);
        *total = total.checked_add(fte_centi)?;
    }

    // Nodes: the source, the sink, then each donating pool, each group twice (its FTE is the edge between), each over pool.
    let (source, sink) = (0_usize, 1_usize);
    let donor_node = |d: usize| d.checked_add(2_usize);
    let group_in = |g: usize| {
        g.checked_mul(2_usize)?
            .checked_add(donors.len())?
            .checked_add(2_usize)
    };
    let group_out = |g: usize| group_in(g)?.checked_add(1_usize);
    let over_node = |o: usize| group_in(groups.len())?.checked_add(o);

    let mut residual: BTreeMap<(usize, usize), i64> = BTreeMap::new();
    for (d, donor) in donors.iter().enumerate() {
        residual.insert((source, donor_node(d)?), donor.free_fte_centi);
    }
    for (g, ((in_donors, can_work_in), fte_centi)) in groups.iter().enumerate() {
        for &d in in_donors {
            residual.insert((donor_node(d)?, group_in(g)?), *fte_centi);
        }
        residual.insert((group_in(g)?, group_out(g)?), *fte_centi);
        for &o in can_work_in {
            residual.insert((group_out(g)?, over_node(o)?), *fte_centi);
        }
    }
    for (o, over) in overs.iter().enumerate() {
        residual.insert((over_node(o)?, sink), over.shortfall_centi);
    }
    push_flow(&mut residual, source, sink)?;

    // What went along an edge is what its reverse now holds. Follow each group's intake to where it went.
    let went = |from: usize, to: usize| residual.get(&(to, from)).copied().unwrap_or(0_i64);
    let mut moved: BTreeMap<(usize, usize), i64> = BTreeMap::new();
    for (g, (in_donors, can_work_in)) in groups.keys().enumerate() {
        let mut out: Vec<(usize, i64)> = Vec::with_capacity(can_work_in.len());
        for &o in can_work_in {
            out.push((o, went(group_out(g)?, over_node(o)?)));
        }
        for &d in in_donors {
            let mut intake = went(donor_node(d)?, group_in(g)?);
            for (o, left) in &mut out {
                let amount = intake.min(*left);
                if amount <= 0_i64 {
                    continue;
                }
                // Within a group, the pools a person can work in are the group's, so any pairing is a real one.
                intake = intake.checked_sub(amount)?;
                *left = left.checked_sub(amount)?;
                let total = moved.entry((d, *o)).or_insert(0_i64);
                *total = total.checked_add(amount)?;
            }
        }
    }

    let mut suggestions = Vec::with_capacity(moved.len());
    for ((d, o), movable_fte_centi) in moved {
        let (donor, over) = (donors.get(d)?, overs.get(o)?);
        let found = qualified.get(&(d, o))?;
        suggestions.push(ReallocationSuggestion {
            month,
            from_pool_pid: donor.pool_pid,
            from_pool_name: donor.pool_name.clone(),
            to_pool_pid: over.pool_pid,
            to_pool_name: over.pool_name.clone(),
            from_free_fte_centi: donor.free_fte_centi,
            qualified_member_count: found.count,
            qualified_fte_centi: found.fte_centi,
            to_shortfall_centi: over.shortfall_centi,
            movable_fte_centi,
            matched_skills: over.required_skills.clone(),
        });
    }
    Some(suggestions)
}

/// Send as much as can go from `source` to `sink` along the directed edges of `residual` (shortest augmenting paths first),
/// leaving on each edge's reverse what went along it. No edge may be given in both directions. Returns `None` on overflow.
fn push_flow(
    residual: &mut BTreeMap<(usize, usize), i64>,
    source: usize,
    sink: usize,
) -> Option<()> {
    let mut near: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for &(from, to) in residual.keys() {
        near.entry(from).or_default().insert(to);
        near.entry(to).or_default().insert(from);
    }
    loop {
        let mut came: BTreeMap<usize, usize> = BTreeMap::new();
        let mut queue = VecDeque::from([source]);
        while let Some(node) = queue.pop_front() {
            for &to in near.get(&node).into_iter().flatten() {
                if to != source
                    && residual.get(&(node, to)).is_some_and(|c| c.is_positive())
                    && let Entry::Vacant(slot) = came.entry(to)
                {
                    slot.insert(node);
                    queue.push_back(to);
                }
            }
        }
        let mut path = Vec::new();
        let mut node = sink;
        while node != source {
            let Some(&from) = came.get(&node) else {
                return Some(());
            };
            path.push((from, node));
            node = from;
        }
        let amount = path
            .iter()
            .filter_map(|edge| residual.get(edge).copied())
            .min()?;
        for (from, to) in path {
            let forward = residual.entry((from, to)).or_insert(0_i64);
            *forward = forward.checked_sub(amount)?;
            let back = residual.entry((to, from)).or_insert(0_i64);
            *back = back.checked_add(amount)?;
        }
    }
}

/// Kind of external capacity request subject to the internal-first check (WPM-R259, WPM-D210).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExternalRequestKind {
    /// A partner commitment request (WPM-R58).
    PartnerRequest,
    /// A contractor requisition (WPM-R82).
    ContractorRequisition,
}

/// One internal pool matching a partner request or contractor requisition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InternalSlackMatch {
    /// Matching internal pool id.
    pub pool_pid: Uuid,
    /// Matching internal pool name.
    pub pool_name: String,
    /// Month (first day).
    pub month: Date,
    /// Matching internal FTE available (`min(free_fte_centi, qualified_fte_centi)`).
    pub matching_fte_centi: i64,
}

/// Whether an internal-first check found matching slack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InternalStanding {
    /// Matching internal slack exists.
    Slack,
    /// Every pool that could matter was looked at and none has matching slack.
    NoSlack,
    /// None was found, and a pool that could matter has no known standing for the month (WPM-D46).
    Unknown,
}

/// Internal-first evidence shown before proceeding with an external request (WPM-D210).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InternalFirstCheck {
    /// Kind of external request.
    pub kind: ExternalRequestKind,
    /// FTE requested externally, in hundredths.
    pub requested_fte_centi: i64,
    /// What the check found.
    pub standing: InternalStanding,
    /// Matching internal slack across the listed pools, in hundredths, each person counted once (`None` when unknown). It can
    /// be less than the sum of the pools.
    pub total_matching_slack_centi: Option<i64>,
    /// Matching pools in alphabetical order.
    pub matching_pools: Vec<InternalSlackMatch>,
    /// True when matching internal slack exists and proceeding requires a recorded reason.
    pub reason_required: bool,
}

/// The most that `pools` (each a cap) can draw from `people` (each their FTE, and the pools that may use them) without any
/// person's time being counted twice: a maximum flow by shortest augmenting paths.
fn counted_once(caps: &[i64], people: &[(i64, Vec<usize>)]) -> Option<i64> {
    let mut pool_left = caps.to_vec();
    let mut left: Vec<i64> = people.iter().map(|p| p.0).collect();
    let mut flow: BTreeMap<(usize, usize), i64> = BTreeMap::new();
    let mut total = 0_i64;
    loop {
        // Search from people with time left, to a pool with room.
        // Who has been reached: from no pool if the search starts with them.
        let mut from_person: BTreeMap<usize, Option<usize>> = (0..people.len())
            .filter(|&i| left.get(i).is_some_and(|&l| l > 0_i64))
            .map(|i| (i, None))
            .collect();
        let mut from_pool: BTreeMap<usize, usize> = BTreeMap::new();
        let mut queue: VecDeque<usize> = from_person.keys().copied().collect();
        let mut end = None;
        'search: while let Some(person) = queue.pop_front() {
            for &pool in people.get(person).map_or(&[][..], |p| p.1.as_slice()) {
                if from_pool.contains_key(&pool) {
                    continue;
                }
                from_pool.insert(pool, person);
                if pool_left.get(pool).is_some_and(|&l| l > 0_i64) {
                    end = Some(pool);
                    break 'search;
                }
                for (&(other, _), &used) in flow.iter().filter(|((_, p), _)| *p == pool) {
                    if used.is_positive()
                        && let Entry::Vacant(slot) = from_person.entry(other)
                    {
                        slot.insert(Some(pool));
                        queue.push_back(other);
                    }
                }
            }
        }
        let Some(end) = end else {
            return Some(total);
        };
        // Walk back to find the narrowest step, then push that much along the path.
        let mut steps = Vec::new();
        let mut pool = end;
        let mut amount = pool_left.get(end).copied().unwrap_or(0_i64);
        while let Some(&person) = from_pool.get(&pool) {
            steps.push((person, pool, true));
            let Some(&Some(previous)) = from_person.get(&person) else {
                amount = amount.min(left.get(person).copied().unwrap_or(0_i64));
                break;
            };
            amount = amount.min(flow.get(&(person, previous)).copied().unwrap_or(0_i64));
            steps.push((person, previous, false));
            pool = previous;
        }
        if amount <= 0_i64 {
            return Some(total);
        }
        let Some(&(first, ..)) = steps.last() else {
            return Some(total);
        };
        if let Some(l) = left.get_mut(first) {
            *l = l.checked_sub(amount)?;
        }
        if let Some(l) = pool_left.get_mut(end) {
            *l = l.checked_sub(amount)?;
        }
        for (person, pool, forward) in steps {
            let used = flow.entry((person, pool)).or_insert(0_i64);
            *used = if forward {
                used.checked_add(amount)?
            } else {
                used.checked_sub(amount)?
            };
        }
        total = total.checked_add(amount)?;
    }
}

/// Compute internal slack matching a partner request or contractor requisition (WPM-R259, WPM-D210).
///
/// A pool matches by being the target pool (a partner request on a named pool), or by having
/// members who hold the role profile asked for or every one of its `required_skills`.
/// `unknown_pools` are the pools whose standing for the month cannot be said (their free FTE is
/// ignored): if nothing matches and one of them could have, the answer is unknown, not zero.
/// Returns `None` on overflow.
#[must_use]
pub fn check_internal_first(
    kind: ExternalRequestKind,
    month: Date,
    requested_fte_centi: i64,
    target_pool_pid: Option<Uuid>,
    required_skills: &[RequiredSkill],
    slack_pools: &[SlackPoolMonth],
    unknown_pools: &[SlackPoolMonth],
) -> Option<InternalFirstCheck> {
    let qualifies = |member: &MemberSkillProfile| {
        member.holds_role || member_meets_all(member, required_skills)
    };
    let mut matches = Vec::new();
    let mut people: BTreeMap<Uuid, (i64, Vec<usize>)> = BTreeMap::new();
    let mut caps = Vec::new();
    // Slack with no member recorded has no one to share.
    let mut apart = 0_i64;
    let mut ordered: Vec<&SlackPoolMonth> =
        slack_pools.iter().filter(|p| p.month == month).collect();
    ordered.sort_by(|a, b| {
        a.pool_name
            .cmp(&b.pool_name)
            .then_with(|| a.pool_pid.cmp(&b.pool_pid))
    });
    for pool in ordered {
        let target = target_pool_pid == Some(pool.pool_pid);
        let members: Vec<&MemberSkillProfile> = pool
            .members
            .iter()
            .filter(|m| m.fte_centi > 0_i64 && (target || qualifies(m)))
            .collect();
        let matching_fte = if target {
            pool.free_fte_centi
        } else {
            let their_fte = members
                .iter()
                .try_fold(0_i64, |sum, m| sum.checked_add(m.fte_centi))?;
            pool.free_fte_centi.min(their_fte)
        };
        if matching_fte <= 0_i64 {
            continue;
        }
        if members.is_empty() {
            apart = apart.checked_add(matching_fte)?;
        } else {
            for member in members {
                people
                    .entry(member.member)
                    .or_insert_with(|| (member.fte_centi, Vec::new()))
                    .1
                    .push(caps.len());
            }
            caps.push(matching_fte);
        }
        matches.push(InternalSlackMatch {
            pool_pid: pool.pool_pid,
            pool_name: pool.pool_name.clone(),
            month,
            matching_fte_centi: matching_fte,
        });
    }
    let people: Vec<(i64, Vec<usize>)> = people.into_values().collect();
    let total = apart.checked_add(counted_once(&caps, &people)?)?;
    let standing = if total > 0_i64 {
        InternalStanding::Slack
    } else if unknown_pools.iter().any(|p| {
        p.month == month && (target_pool_pid == Some(p.pool_pid) || p.members.iter().any(qualifies))
    }) {
        InternalStanding::Unknown
    } else {
        InternalStanding::NoSlack
    };
    Some(InternalFirstCheck {
        kind,
        requested_fte_centi,
        standing,
        total_matching_slack_centi: (standing != InternalStanding::Unknown).then_some(total),
        matching_pools: matches,
        reason_required: total > 0_i64,
    })
}

/// Validate a decision to proceed with an external request despite internal slack (WPM-D210).
///
/// Never blocks proceeding once a valid reason is given; requires no reason when no internal
/// slack matched.
///
/// # Errors
/// Explains when a reason is missing or too long.
pub fn validate_proceed_reason(
    check: &InternalFirstCheck,
    reason: Option<&str>,
) -> Result<(), &'static str> {
    let trimmed = reason.map(str::trim).filter(|s| !s.is_empty());
    if let Some(text) = trimmed
        && text.chars().count() > MAX_PROCEED_REASON_CHARS
    {
        return Err("proceed reason must be at most 500 characters");
    }
    if check.reason_required && trimmed.is_none() {
        return Err(
            "a recorded reason is required to proceed while matching internal slack exists",
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ym(y: i16, m: i8) -> Date {
        Date::constant(y, m, 1)
    }

    fn member(id: u128, fte_centi: i64, skills: Vec<(Uuid, i32)>) -> MemberSkillProfile {
        MemberSkillProfile {
            member: Uuid::from_u128(id),
            holds_role: false,
            fte_centi,
            skills,
        }
    }

    #[test]
    fn a_person_in_several_pools_is_counted_once() {
        // Every way two pools of free 0..=2 can share two people of FTE 0..=2, against brute force.
        for caps in 0..9_i64 {
            let caps = [caps / 3, caps % 3];
            for people in 0..(12_i64 * 12) {
                let person = |n: i64| {
                    (
                        n % 3,
                        match (n / 3) % 4 {
                            0 => vec![],
                            1 => vec![0],
                            2 => vec![1],
                            _ => vec![0, 1],
                        },
                    )
                };
                let people = [person(people % 12), person(people / 12)];
                let mut best = 0;
                // What the first and second person each give each pool.
                for split in 0..81_i64 {
                    let give = [
                        split % 3,
                        (split / 3) % 3,
                        (split / 9) % 3,
                        (split / 27) % 3,
                    ];
                    let allowed = (0..2).all(|p| {
                        give[p * 2] + give[p * 2 + 1] <= people[p].0
                            && (give[p * 2] == 0 || people[p].1.contains(&0))
                            && (give[p * 2 + 1] == 0 || people[p].1.contains(&1))
                    }) && give[0] + give[2] <= caps[0]
                        && give[1] + give[3] <= caps[1];
                    if allowed {
                        best = best.max(
                            give.iter()
                                .try_fold(0_i64, |a, b| a.checked_add(*b))
                                .expect("small"),
                        );
                    }
                }
                assert_eq!(
                    counted_once(&caps, &people),
                    Some(best),
                    "{caps:?} {people:?}"
                );
            }
        }
    }

    #[test]
    fn suggestions_add_up_and_move_as_much_as_can() {
        // Two over pools of shortfall 0..=2, two donating pools of free 0..=2 (each with one of two people, who may also be in
        // the other), two people of FTE 1..=2 with any of the two skills: against the most that brute force can move.
        let skills = [Uuid::from_u128(100), Uuid::from_u128(101)];
        let pick = |n: u32, base: u32, at: u32| i64::from(n / base.pow(at) % base);
        for case in 0..(3_u32.pow(4) * 2 * 2 * 4 * 4 * 3 * 3) {
            let short = [pick(case, 3, 0), pick(case, 3, 1)];
            let free = [pick(case, 3, 2), pick(case, 3, 3)];
            let rest = case / 81;
            let fte = [1 + i64::from(rest % 2), 1 + i64::from(rest / 2 % 2)];
            let has = [rest / 4 % 4, rest / 16 % 4];
            // Which donating pools each person is in: the first, the second, or both.
            let inside = [rest / 64 % 3, rest / 192 % 3].map(|n| [n != 1, n != 0]);
            let people = [0_usize, 1].map(|p| {
                let holds = [0_usize, 1]
                    .into_iter()
                    .filter(|s| has[p] & (1 << s) != 0)
                    .map(|s| (skills[s], 3))
                    .collect();
                member(u128::try_from(p).expect("small") + 1, fte[p], holds)
            });
            let overs = [0_usize, 1].map(|o| OverPoolMonth {
                pool_pid: Uuid::from_u128(u128::try_from(o).expect("small") + 10),
                pool_name: format!("over {o}"),
                month: ym(2026, 7),
                shortfall_centi: short[o],
                required_skills: vec![RequiredSkill {
                    skill_pid: skills[o],
                    min_proficiency: 3,
                }],
                counted: BTreeSet::new(),
            });
            let donors = [0_usize, 1].map(|d| SlackPoolMonth {
                pool_pid: Uuid::from_u128(u128::try_from(d).expect("small") + 20),
                pool_name: format!("donor {d}"),
                month: ym(2026, 7),
                free_fte_centi: free[d],
                members: [0_usize, 1]
                    .into_iter()
                    .filter(|&p| inside[p][d])
                    .map(|p| people[p].clone())
                    .collect(),
            });
            let suggestions = suggest_reallocations(&overs, &donors).expect("suggestions");
            let total = |keep: &dyn Fn(&ReallocationSuggestion) -> bool| {
                suggestions
                    .iter()
                    .filter(|s| keep(s))
                    .try_fold(0_i64, |sum, s| sum.checked_add(s.movable_fte_centi))
                    .expect("small")
            };
            for d in 0..2 {
                assert!(
                    total(&|s| s.from_pool_pid == donors[d].pool_pid) <= free[d],
                    "case {case}"
                );
                assert!(
                    total(&|s| s.to_pool_pid == overs[d].pool_pid) <= short[d],
                    "case {case}"
                );
            }
            assert!(
                suggestions.iter().all(|s| s.movable_fte_centi > 0),
                "case {case}"
            );

            // The most that can move is the cheapest way to stop anything moving (max flow, min cut), by trying every way:
            // each donating pool, person and over pool is cut or not, at the price of its free FTE, FTE or shortfall.
            let prices = [free[0], free[1], fte[0], fte[1], short[0], short[1]];
            let best = (0..64_u32)
                .filter(|cut| {
                    let is_cut = |n: usize| cut & (1 << n) != 0;
                    (0..8_u32).all(|path| {
                        let [d, p, o] = [0, 1, 2].map(|bit| usize::from(path & (1 << bit) != 0));
                        let open = inside[p][d] && has[p] & (1 << o) != 0;
                        !open || is_cut(d) || is_cut(2 + p) || is_cut(4 + o)
                    })
                })
                .map(|cut| {
                    (0..6)
                        .filter(|n| cut & (1 << n) != 0)
                        .try_fold(0_i64, |sum, n: usize| sum.checked_add(prices[n]))
                        .expect("small")
                })
                .min()
                .expect("cutting everything is a cut");
            assert_eq!(total(&|_| true), best, "case {case}: {suggestions:?}");
        }
    }

    #[test]
    fn a_person_counted_in_an_over_pool_is_not_offered_to_another() {
        let skill = Uuid::from_u128(100);
        let over = |pool: u128, counted: &[u128]| OverPoolMonth {
            pool_pid: Uuid::from_u128(pool),
            pool_name: format!("over {pool}"),
            month: ym(2026, 7),
            shortfall_centi: 100,
            required_skills: vec![RequiredSkill {
                skill_pid: skill,
                min_proficiency: 3,
            }],
            counted: counted.iter().map(|&id| Uuid::from_u128(id)).collect(),
        };
        let donor = SlackPoolMonth {
            pool_pid: Uuid::from_u128(3),
            pool_name: "donor".to_string(),
            month: ym(2026, 7),
            free_fte_centi: 200,
            members: vec![member(7, 100, vec![(skill, 4)])],
        };
        // Person 7 is also counted in the second over pool: moving them to the first would only move the gap.
        assert_eq!(
            suggest_reallocations(&[over(1, &[]), over(2, &[7])], &[donor]),
            Some(Vec::new())
        );
    }

    #[test]
    fn a_floor_keeps_back_what_its_own_service_does_not_claim() {
        let claim = |source: &str, fte_centi| NamedClaim {
            claim_pid: Uuid::from_u128(1),
            source_ref: source.to_string(),
            fte_centi,
        };
        let claims = [claim("programme:a", 100), claim("service:ed", 150)];
        assert_eq!(
            unmet_floor_centi(&[("service:ed", 400)], &claims),
            Some(250)
        );
        assert_eq!(unmet_floor_centi(&[("service:ed", 100)], &claims), Some(0));
        assert_eq!(
            unmet_floor_centi(&[("service:ed", 400), ("service:x", 50)], &claims),
            Some(300)
        );
    }

    #[test]
    fn slack_respects_threshold_and_marks_unrecorded_demand_as_unknown() {
        assert!(validate_slack_threshold_bp(DEFAULT_SLACK_THRESHOLD_BP).is_ok());
        assert!(validate_slack_threshold_bp(0).is_err());
        assert!(validate_slack_threshold_bp(10_001).is_err());

        // No recorded demand -> Unknown, never Slack (WPM-D46).
        assert_eq!(
            evaluate_slack(500, 0, false, true, 8_000),
            Some(SlackStanding::Unknown)
        );
        // Demand unknown (silent peer) -> Unknown.
        assert_eq!(
            evaluate_slack(500, 100, true, false, 8_000),
            Some(SlackStanding::Unknown)
        );
        // 399 / 500 = 79.8% < 80% -> Slack(101).
        assert_eq!(
            evaluate_slack(500, 399, true, true, 8_000),
            Some(SlackStanding::Slack {
                free_fte_centi: 101
            })
        );
        // 400 / 500 = 80.0% -> NoSlack (strictly below threshold).
        assert_eq!(
            evaluate_slack(500, 400, true, true, 8_000),
            Some(SlackStanding::NoSlack)
        );
        // Zero supply -> NoSlack.
        assert_eq!(
            evaluate_slack(0, 0, true, true, 8_000),
            Some(SlackStanding::NoSlack)
        );
    }

    #[test]
    fn critical_conflicts_identify_single_pair_and_multi_claim_breaches_without_people() {
        let c1 = NamedClaim {
            claim_pid: Uuid::from_u128(1),
            source_ref: "programme:alpha".to_string(),
            fte_centi: 200,
        };
        let c2 = NamedClaim {
            claim_pid: Uuid::from_u128(2),
            source_ref: "product:beta".to_string(),
            fte_centi: 200,
        };
        let own = NamedClaim {
            claim_pid: Uuid::from_u128(3),
            source_ref: "service:critical".to_string(),
            fte_centi: 300,
        };

        // Supply 500, minimum 300. Neither c1 (leaves 300) nor c2 (leaves 300) breaches alone,
        // but together (400) they leave 100 -> shortfall 200.
        let pair = find_critical_conflicts(
            "service:critical",
            300,
            500,
            0,
            true,
            false,
            &[c1.clone(), c2.clone(), own.clone()],
        )
        .unwrap();
        assert_eq!(pair.len(), 1);
        assert_eq!(pair[0].claims.len(), 2);
        assert_eq!(pair[0].combined_fte_centi, 400);
        assert_eq!(pair[0].shortfall_centi, Some(200));

        // If 3 claims of 100 each combine to breach (supply 500, minimum 250 -> 500-300=200 < 250,
        // while any pair leaves 300 >= 250), all 3 are reported together.
        let small = [
            NamedClaim {
                claim_pid: Uuid::from_u128(10),
                source_ref: "programme:a".to_string(),
                fte_centi: 100,
            },
            NamedClaim {
                claim_pid: Uuid::from_u128(11),
                source_ref: "programme:b".to_string(),
                fte_centi: 100,
            },
            NamedClaim {
                claim_pid: Uuid::from_u128(12),
                source_ref: "programme:c".to_string(),
                fte_centi: 100,
            },
        ];
        let triple =
            find_critical_conflicts("service:critical", 250, 500, 0, true, false, &small).unwrap();
        assert_eq!(triple.len(), 1);
        assert_eq!(triple[0].claims.len(), 3);
        assert_eq!(triple[0].shortfall_centi, Some(50));
        let waiting =
            find_critical_conflicts("service:critical", 250, 500, 0, true, true, &small).unwrap();
        assert_eq!(waiting[0].standing, FloorStanding::Unknown);
        assert_eq!(waiting[0].shortfall_centi, None);

        // Unknown demand yields no spurious conflict.
        assert_eq!(
            find_critical_conflicts("service:critical", 300, 500, 0, false, false, &[c1, c2]),
            Some(Vec::new())
        );
    }

    #[test]
    fn reallocation_suggestions_match_required_skills_and_cap_movable_fte() {
        let rust = Uuid::from_u128(100);
        let sql = Uuid::from_u128(101);
        let over = OverPoolMonth {
            pool_pid: Uuid::from_u128(1),
            pool_name: "Core Platform".to_string(),
            month: ym(2026, 7),
            shortfall_centi: 150,
            required_skills: vec![
                RequiredSkill {
                    skill_pid: rust,
                    min_proficiency: 3,
                },
                RequiredSkill {
                    skill_pid: sql,
                    min_proficiency: 2,
                },
            ],
            counted: BTreeSet::new(),
        };
        let slack_match = SlackPoolMonth {
            pool_pid: Uuid::from_u128(2),
            pool_name: "Data Services".to_string(),
            month: ym(2026, 7),
            free_fte_centi: 200,
            members: vec![
                // Meets both skills (100 centi-FTE)
                member(1, 100, vec![(rust, 4), (sql, 3)]),
                // Below min proficiency on rust (does NOT qualify)
                member(2, 100, vec![(rust, 2), (sql, 4)]),
            ],
        };
        let slack_wrong_month = SlackPoolMonth {
            month: ym(2026, 8),
            ..slack_match.clone()
        };

        // The one who qualifies is already counted in the receiving pool: nothing to move.
        let already = OverPoolMonth {
            counted: BTreeSet::from([Uuid::from_u128(1)]),
            ..over.clone()
        };
        assert_eq!(
            suggest_reallocations(&[already], std::slice::from_ref(&slack_match)),
            Some(Vec::new())
        );
        let suggestions =
            suggest_reallocations(&[over], &[slack_match, slack_wrong_month]).unwrap();
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].qualified_member_count, 1);
        assert_eq!(suggestions[0].qualified_fte_centi, 100);
        // min(free=200, qualified=100, shortfall=150) = 100
        assert_eq!(suggestions[0].movable_fte_centi, 100);
    }

    #[test]
    fn internal_first_check_shows_matching_slack_and_requires_reason_without_blocking() {
        let skill = Uuid::from_u128(500);
        let pool_a = SlackPoolMonth {
            pool_pid: Uuid::from_u128(10),
            pool_name: "Clinical Systems".to_string(),
            month: ym(2026, 9),
            free_fte_centi: 120,
            members: vec![member(1, 100, vec![(skill, 4)])],
        };

        // Contractor requisition matching by skill finds 100 centi-FTE (min(120, 100)).
        let req_check = check_internal_first(
            ExternalRequestKind::ContractorRequisition,
            ym(2026, 9),
            100,
            None,
            &[RequiredSkill {
                skill_pid: skill,
                min_proficiency: 3,
            }],
            std::slice::from_ref(&pool_a),
            &[],
        )
        .unwrap();
        assert!(req_check.reason_required);
        assert_eq!(req_check.total_matching_slack_centi, Some(100));
        assert!(validate_proceed_reason(&req_check, None).is_err());
        assert!(validate_proceed_reason(&req_check, Some("   ")).is_err());
        assert!(
            validate_proceed_reason(
                &req_check,
                Some("Internal team committed to upcoming cutover window")
            )
            .is_ok()
        );

        // Partner request targeting a different pool with no required skills finds 0 slack.
        let no_slack = check_internal_first(
            ExternalRequestKind::PartnerRequest,
            ym(2026, 9),
            100,
            Some(Uuid::from_u128(99)),
            &[],
            std::slice::from_ref(&pool_a),
            &[],
        )
        .unwrap();
        assert!(!no_slack.reason_required);
        assert_eq!(no_slack.total_matching_slack_centi, Some(0));
        // A target pool whose standing is not known: unknown, never zero.
        let cannot = check_internal_first(
            ExternalRequestKind::PartnerRequest,
            ym(2026, 9),
            100,
            Some(pool_a.pool_pid),
            &[],
            &[],
            &[pool_a],
        )
        .unwrap();
        assert_eq!(cannot.standing, InternalStanding::Unknown);
        assert_eq!(cannot.total_matching_slack_centi, None);
        assert!(validate_proceed_reason(&no_slack, None).is_ok());
    }

    fn claim(id: u128, source: &str, fte_centi: i64) -> NamedClaim {
        NamedClaim {
            claim_pid: Uuid::from_u128(id),
            source_ref: source.to_string(),
            fte_centi,
        }
    }

    #[test]
    fn a_threshold_outside_its_range_gives_no_slack_answer() {
        for bad in [0, FULL_BP + 1] {
            assert!(validate_slack_threshold_bp(bad).is_err());
            assert_eq!(evaluate_slack(100, 0, true, true, bad), None);
        }
    }

    #[test]
    fn a_claim_that_breaches_alone_is_named_alone_and_not_again_in_a_pair() {
        let claims = [
            claim(2, "thing:big", 300),
            claim(1, "thing:big", 100),
            claim(3, "thing:small", 100),
        ];
        let find = |minimum, claims: &[NamedClaim]| {
            find_critical_conflicts("service:a", minimum, 500, 0, true, false, claims)
                .expect("no overflow")
        };
        assert_eq!(find(0, &claims), Vec::<CriticalConflict>::new());
        let conflicts = find(250, &claims);
        let named: Vec<(Vec<u128>, Option<i64>)> = conflicts
            .iter()
            .map(|c| {
                (
                    c.claims.iter().map(|n| n.claim_pid.as_u128()).collect(),
                    c.shortfall_centi,
                )
            })
            .collect();
        // Claim 2 leaves 200 of 250 on its own; 1 and 3 together leave 300, which is enough.
        assert_eq!(named, [(vec![2], Some(50))]);
    }

    #[test]
    fn a_target_pool_with_no_recorded_member_counts_its_slack_and_a_long_reason_is_refused() {
        let pool = |id, name: &str| SlackPoolMonth {
            pool_pid: Uuid::from_u128(id),
            pool_name: name.to_string(),
            month: ym(2026, 7),
            free_fte_centi: 150,
            members: Vec::new(),
        };
        let check = check_internal_first(
            ExternalRequestKind::PartnerRequest,
            ym(2026, 7),
            100,
            Some(Uuid::from_u128(1)),
            &[],
            &[pool(2, "b"), pool(1, "a")],
            &[],
        )
        .expect("check");
        assert_eq!(check.total_matching_slack_centi, Some(150));
        assert_eq!(check.matching_pools.len(), 1);
        assert!(check.reason_required);
        assert!(validate_proceed_reason(&check, None).is_err());
        let long = "x".repeat(MAX_PROCEED_REASON_CHARS + 1);
        assert_eq!(
            validate_proceed_reason(&check, Some(&long)),
            Err("proceed reason must be at most 500 characters")
        );
    }

    #[test]
    fn a_pool_with_recorded_demand_of_zero_has_all_its_supply_free() {
        assert_eq!(
            evaluate_slack(100, 0, true, true, 5_000),
            Some(SlackStanding::Slack {
                free_fte_centi: 100
            })
        );
    }

    #[test]
    fn a_negative_demand_is_not_slack() {
        assert_eq!(
            evaluate_slack(500, -1, true, true, 8_000),
            Some(SlackStanding::NoSlack)
        );
    }

    /// The claim ids of each conflict, with its shortfall.
    fn breaches(minimum: i64, claims: &[NamedClaim]) -> Vec<(Vec<u128>, Option<i64>)> {
        find_critical_conflicts("service:a", minimum, 500, 0, true, false, claims)
            .expect("no overflow")
            .iter()
            .map(|c| {
                (
                    c.claims.iter().map(|n| n.claim_pid.as_u128()).collect(),
                    c.shortfall_centi,
                )
            })
            .collect()
    }

    #[test]
    fn a_claim_of_nothing_is_no_part_of_a_conflict() {
        let claims = [
            claim(1, "a", 100),
            claim(2, "b", 100),
            claim(3, "c", 100),
            claim(4, "d", 0),
        ];
        assert_eq!(breaches(250, &claims), [(vec![1, 2, 3], Some(50))]);
    }

    #[test]
    fn a_claim_that_leaves_exactly_the_minimum_still_pairs_with_another() {
        // Claim 1 leaves the 300 required, wherever it sorts; with either of the others it leaves 200.
        let first = [claim(1, "a", 200), claim(2, "b", 100), claim(3, "c", 100)];
        assert_eq!(
            breaches(300, &first),
            [(vec![1, 2], Some(100)), (vec![1, 3], Some(100))]
        );
        let last = [claim(1, "z", 200), claim(2, "b", 100), claim(3, "c", 100)];
        assert_eq!(
            breaches(300, &last),
            [(vec![2, 1], Some(100)), (vec![3, 1], Some(100))]
        );
    }

    #[test]
    fn pairs_that_leave_exactly_the_minimum_are_not_conflicts() {
        let claims = [claim(1, "a", 100), claim(2, "b", 100), claim(3, "c", 100)];
        assert_eq!(breaches(300, &claims), [(vec![1, 2, 3], Some(100))]);
    }

    #[test]
    fn only_this_month_s_short_and_spare_pools_bear_on_a_suggestion() {
        let skill = Uuid::from_u128(100);
        let over = |pool: u128, month: i8, shortfall_centi, counted: &[u128]| OverPoolMonth {
            pool_pid: Uuid::from_u128(pool),
            pool_name: format!("over {pool}"),
            month: ym(2026, month),
            shortfall_centi,
            required_skills: vec![RequiredSkill {
                skill_pid: skill,
                min_proficiency: 3,
            }],
            counted: counted.iter().map(|&id| Uuid::from_u128(id)).collect(),
        };
        let donor = |pool: u128, month: i8, person: u128| SlackPoolMonth {
            pool_pid: Uuid::from_u128(pool),
            pool_name: format!("donor {pool}"),
            month: ym(2026, month),
            free_fte_centi: 100,
            members: vec![member(person, 100, vec![(skill, 4)])],
        };
        // Neither a pool that is not short nor another month's pool speaks for person 7.
        let suggestions = suggest_reallocations(
            &[
                over(1, 7, 100, &[]),
                over(2, 7, 0, &[7]),
                over(3, 8, 100, &[7]),
            ],
            &[donor(11, 7, 7), donor(12, 9, 8)],
        )
        .expect("suggestions");
        let moves: Vec<(Uuid, Uuid, i64)> = suggestions
            .iter()
            .map(|s| (s.from_pool_pid, s.to_pool_pid, s.movable_fte_centi))
            .collect();
        assert_eq!(moves, [(Uuid::from_u128(11), Uuid::from_u128(1), 100)]);
    }

    fn pool(id: u128, month: i8, members: Vec<MemberSkillProfile>) -> SlackPoolMonth {
        SlackPoolMonth {
            pool_pid: Uuid::from_u128(id),
            pool_name: format!("pool {id}"),
            month: ym(2026, month),
            free_fte_centi: 150,
            members,
        }
    }

    fn check_pool_one(slack: &[SlackPoolMonth], unknown: &[SlackPoolMonth]) -> InternalFirstCheck {
        check_internal_first(
            ExternalRequestKind::PartnerRequest,
            ym(2026, 7),
            100,
            Some(Uuid::from_u128(1)),
            &[],
            slack,
            unknown,
        )
        .expect("check")
    }

    #[test]
    fn a_target_pool_s_slack_counts_even_when_its_members_have_no_time() {
        let check = check_pool_one(&[pool(1, 7, vec![member(1, 0, Vec::new())])], &[]);
        assert_eq!(check.standing, InternalStanding::Slack);
        assert_eq!(check.total_matching_slack_centi, Some(150));
    }

    #[test]
    fn another_month_s_pools_answer_nothing_about_this_one() {
        let check = check_pool_one(&[pool(1, 8, Vec::new())], &[pool(1, 8, Vec::new())]);
        assert_eq!(check.standing, InternalStanding::NoSlack);
        assert_eq!(check.total_matching_slack_centi, Some(0));
    }

    #[test]
    fn a_reason_of_the_longest_length_is_accepted() {
        let check = check_pool_one(&[pool(1, 7, Vec::new())], &[]);
        let longest = "x".repeat(MAX_PROCEED_REASON_CHARS);
        assert_eq!(validate_proceed_reason(&check, Some(&longest)), Ok(()));
    }
}
