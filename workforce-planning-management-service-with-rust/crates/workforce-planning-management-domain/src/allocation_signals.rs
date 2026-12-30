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

use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::capacity::FULL_BP;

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
        let free_fte_centi = supply_centi.checked_sub(committed_demand_centi)?;
        if free_fte_centi > 0_i64 {
            return Some(SlackStanding::Slack { free_fte_centi });
        }
    }
    Some(SlackStanding::NoSlack)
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
    /// Resulting shortfall below `minimum_fte_centi` in hundredths.
    pub shortfall_centi: i64,
}

/// Find conflicts among active claims against one critical service minimum (WPM-R259).
///
/// Returns an empty list if total firm supply after all other active claims still covers
/// `minimum_fte_centi`, or if `demand_known` is false. Returns `None` on arithmetic overflow.
#[must_use]
pub fn find_critical_conflicts(
    service_ref: &str,
    minimum_fte_centi: i64,
    supply_centi: i64,
    firm_partner_centi: i64,
    demand_known: bool,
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
                shortfall_centi: shortfall,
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
                    shortfall_centi: shortfall,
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
            shortfall_centi: shortfall,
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

/// An anonymous member's declared skills and FTE inside a slack pool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberSkillProfile {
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

/// Suggest reallocations from `slack_pools` to `over_pools` in the same month (WPM-R259).
///
/// Only pools whose members hold **every** required skill of the over pool at or above its
/// minimum proficiency are suggested. Results are ordered alphabetically by receiving then
/// donating pool name (never ranked or scored). Returns `None` on overflow.
#[must_use]
pub fn suggest_reallocations(
    over_pools: &[OverPoolMonth],
    slack_pools: &[SlackPoolMonth],
) -> Option<Vec<ReallocationSuggestion>> {
    let mut suggestions = Vec::new();
    for over in over_pools {
        if over.shortfall_centi <= 0_i64 || over.required_skills.is_empty() {
            continue;
        }
        for slack in slack_pools {
            if slack.pool_pid == over.pool_pid
                || slack.month != over.month
                || slack.free_fte_centi <= 0_i64
            {
                continue;
            }
            let mut qualified_count = 0_usize;
            let mut qualified_fte = 0_i64;
            for member in &slack.members {
                if member_meets_all(member, &over.required_skills) {
                    qualified_count = qualified_count.checked_add(1_usize)?;
                    qualified_fte = qualified_fte.checked_add(member.fte_centi)?;
                }
            }
            if qualified_fte <= 0_i64 {
                continue;
            }
            let movable = slack
                .free_fte_centi
                .min(qualified_fte)
                .min(over.shortfall_centi);
            if movable <= 0_i64 {
                continue;
            }
            suggestions.push(ReallocationSuggestion {
                month: over.month,
                from_pool_pid: slack.pool_pid,
                from_pool_name: slack.pool_name.clone(),
                to_pool_pid: over.pool_pid,
                to_pool_name: over.pool_name.clone(),
                from_free_fte_centi: slack.free_fte_centi,
                qualified_member_count: qualified_count,
                qualified_fte_centi: qualified_fte,
                to_shortfall_centi: over.shortfall_centi,
                movable_fte_centi: movable,
                matched_skills: over.required_skills.clone(),
            });
        }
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

/// Internal-first evidence shown before proceeding with an external request (WPM-D210).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InternalFirstCheck {
    /// Kind of external request.
    pub kind: ExternalRequestKind,
    /// FTE requested externally, in hundredths.
    pub requested_fte_centi: i64,
    /// Total matching internal slack across listed pools, in hundredths.
    pub total_matching_slack_centi: i64,
    /// Matching pools in alphabetical order.
    pub matching_pools: Vec<InternalSlackMatch>,
    /// True when matching internal slack exists and proceeding requires a recorded reason.
    pub reason_required: bool,
}

/// Compute internal slack matching a partner request or contractor requisition (WPM-R259, WPM-D210).
///
/// Matches either by direct `target_pool_pid` (for a partner request on a named pool) or by
/// `required_skills` (for a contractor requisition against a role profile's skills). Returns
/// `None` on overflow.
#[must_use]
pub fn check_internal_first(
    kind: ExternalRequestKind,
    month: Date,
    requested_fte_centi: i64,
    target_pool_pid: Option<Uuid>,
    required_skills: &[RequiredSkill],
    slack_pools: &[SlackPoolMonth],
) -> Option<InternalFirstCheck> {
    let mut matches = Vec::new();
    let mut total = 0_i64;
    for pool in slack_pools {
        if pool.month != month || pool.free_fte_centi <= 0_i64 {
            continue;
        }
        let matching_fte = if target_pool_pid == Some(pool.pool_pid) {
            pool.free_fte_centi
        } else if !required_skills.is_empty() {
            let mut qualified_fte = 0_i64;
            for member in &pool.members {
                if member_meets_all(member, required_skills) {
                    qualified_fte = qualified_fte.checked_add(member.fte_centi)?;
                }
            }
            pool.free_fte_centi.min(qualified_fte)
        } else {
            0_i64
        };
        if matching_fte > 0_i64 {
            total = total.checked_add(matching_fte)?;
            matches.push(InternalSlackMatch {
                pool_pid: pool.pool_pid,
                pool_name: pool.pool_name.clone(),
                month,
                matching_fte_centi: matching_fte,
            });
        }
    }
    matches.sort_by(|a, b| {
        a.pool_name
            .cmp(&b.pool_name)
            .then_with(|| a.pool_pid.cmp(&b.pool_pid))
    });
    Some(InternalFirstCheck {
        kind,
        requested_fte_centi,
        total_matching_slack_centi: total,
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
        return Err("a recorded reason is required to proceed while matching internal slack exists");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ym(y: i16, m: i8) -> Date {
        Date::constant(y, m, 1)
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
            &[c1.clone(), c2.clone(), own.clone()],
        )
        .unwrap();
        assert_eq!(pair.len(), 1);
        assert_eq!(pair[0].claims.len(), 2);
        assert_eq!(pair[0].combined_fte_centi, 400);
        assert_eq!(pair[0].shortfall_centi, 200);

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
            find_critical_conflicts("service:critical", 250, 500, 0, true, &small).unwrap();
        assert_eq!(triple.len(), 1);
        assert_eq!(triple[0].claims.len(), 3);
        assert_eq!(triple[0].shortfall_centi, 50);

        // Unknown demand yields no spurious conflict.
        assert_eq!(
            find_critical_conflicts("service:critical", 300, 500, 0, false, &[c1, c2]),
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
        };
        let slack_match = SlackPoolMonth {
            pool_pid: Uuid::from_u128(2),
            pool_name: "Data Services".to_string(),
            month: ym(2026, 7),
            free_fte_centi: 200,
            members: vec![
                // Meets both skills (100 centi-FTE)
                MemberSkillProfile {
                    fte_centi: 100,
                    skills: vec![(rust, 4), (sql, 3)],
                },
                // Below min proficiency on rust (does NOT qualify)
                MemberSkillProfile {
                    fte_centi: 100,
                    skills: vec![(rust, 2), (sql, 4)],
                },
            ],
        };
        let slack_wrong_month = SlackPoolMonth {
            month: ym(2026, 8),
            ..slack_match.clone()
        };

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
            members: vec![MemberSkillProfile {
                fte_centi: 100,
                skills: vec![(skill, 4)],
            }],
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
        )
        .unwrap();
        assert!(req_check.reason_required);
        assert_eq!(req_check.total_matching_slack_centi, 100);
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
            &[pool_a],
        )
        .unwrap();
        assert!(!no_slack.reason_required);
        assert_eq!(no_slack.total_matching_slack_centi, 0);
        assert!(validate_proceed_reason(&no_slack, None).is_ok());
    }
}
