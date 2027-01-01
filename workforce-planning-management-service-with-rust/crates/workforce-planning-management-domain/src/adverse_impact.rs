//! **Adverse-impact check** (WPM-R100), DB-free and clock-free.
//!
//! Computes favourable-outcome rates per deployer-supplied group and the ratio of
//! each group's rate to the highest-rate (best-treated) eligible group, withholding
//! small groups via [`crate::suppression::visible`] and keeping unrecorded/missing
//! groups strictly separate as `unknown` (never included as the reference group).
//!
//! Stores nothing — this module only transforms an in-memory set of observations
//! supplied at runtime to produce evidence for section 6 of an equality impact
//! assessment.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::suppression;

/// Default small-group suppression threshold.
pub const DEFAULT_MIN_GROUP: usize = 10_usize;
/// Maximum observations accepted in a single check call.
pub const MAX_OBSERVATIONS: usize = 100_000_usize;
/// Maximum length of a group label.
pub const MAX_GROUP_LABEL_CHARS: usize = 120_usize;

/// One deployer-supplied observation for an adverse-impact check (WPM-R100).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observation {
    /// Group label supplied by the deployer (`None` or blank means `unknown`).
    pub group: Option<String>,
    /// Whether this observation received the favourable outcome.
    pub favourable: bool,
}

/// Visibility wrapper for a group's rate and ratio.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum GroupOutcome {
    /// Group reached the suppression threshold and has at least one observation.
    Shown {
        /// Total observations in this group.
        total: usize,
        /// Favourable observations in this group.
        favourable: usize,
        /// Favourable-outcome rate in `[0.0, 1.0]`, rounded to 4 decimal places.
        favourable_rate: f64,
        /// Ratio to the best-treated shown group (`None` when the best-treated rate is 0 or unavailable).
        impact_ratio: Option<f64>,
    },
    /// Group is non-empty and below the small-group threshold; counts and rates are withheld.
    Withheld,
    /// Group has zero observations (empty): rate and ratio are unknown, never 0.
    Empty,
}

/// Per-group row returned by [`evaluate_adverse_impact`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GroupReport {
    /// Group label (or `"unknown"` for missing/blank group input).
    pub group: String,
    /// True when this row collects missing/blank group inputs (`unknown`).
    pub is_unknown_group: bool,
    /// Outcome summary for the group.
    pub outcome: GroupOutcome,
}

/// Complete adverse-impact report (WPM-R100).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AdverseImpactReport {
    /// Small-group threshold applied.
    pub min_group: usize,
    /// Total observations evaluated.
    pub total_observations: usize,
    /// Best-treated (highest favourable-rate) shown known group, if any.
    pub reference_group: Option<String>,
    /// Favourable-outcome rate of the reference group, if any.
    pub reference_rate: Option<f64>,
    /// Per-group results in deterministic order (`unknown` last, if present).
    pub groups: Vec<GroupReport>,
}

/// Validate inputs for an adverse-impact check.
///
/// # Errors
/// Returns every validation problem found.
pub fn validate_input(observations: &[Observation], min_group: usize) -> Result<(), Vec<String>> {
    let mut problems = Vec::new();
    if observations.is_empty() {
        problems.push("at least one observation is required".to_string());
    }
    if observations.len() > MAX_OBSERVATIONS {
        problems.push(format!(
            "at most {MAX_OBSERVATIONS} observations are allowed"
        ));
    }
    if min_group == 0_usize {
        problems.push("min_group must be at least 1".to_string());
    }
    for obs in observations {
        if let Some(label) = &obs.group
            && label.trim().chars().count() > MAX_GROUP_LABEL_CHARS
        {
            problems.push(format!(
                "group label must be at most {MAX_GROUP_LABEL_CHARS} characters"
            ));
            break;
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

fn round_four(value: f64) -> f64 {
    (value * 10_000.0_f64).round() / 10_000.0_f64
}

fn rate_of(favourable: usize, total: usize) -> Option<f64> {
    if total == 0_usize {
        return None;
    }
    let fav_i64 = i64::try_from(favourable).ok()?;
    let tot_i64 = i64::try_from(total).ok()?;
    let num = crate::exact_float::from_i64(fav_i64)?;
    let den = crate::exact_float::from_i64(tot_i64)?;
    Some(num / den)
}

fn build_outcome(
    total: usize,
    fav: usize,
    min_group: usize,
    positive_ref: Option<f64>,
) -> GroupOutcome {
    if total == 0_usize {
        GroupOutcome::Empty
    } else if !suppression::visible(total, min_group) {
        GroupOutcome::Withheld
    } else if let Some(raw) = rate_of(fav, total) {
        let ratio = positive_ref.map(|best| round_four(raw / best));
        GroupOutcome::Shown {
            total,
            favourable: fav,
            favourable_rate: round_four(raw),
            impact_ratio: ratio,
        }
    } else {
        GroupOutcome::Empty
    }
}

/// Evaluate favourable-outcome rates and impact ratios across deployer-supplied groups (WPM-R100).
///
/// Also accepts optional `declared_groups` so an expected group with zero observations is reported
/// explicitly as [`GroupOutcome::Empty`] rather than silently omitted.
///
/// # Errors
/// Returns validation errors or overflow.
pub fn evaluate_adverse_impact(
    observations: &[Observation],
    declared_groups: &[String],
    min_group: usize,
) -> Result<AdverseImpactReport, Vec<String>> {
    validate_input(observations, min_group)?;

    let mut counts: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for declared in declared_groups {
        let trimmed = declared.trim();
        if !trimmed.is_empty() && trimmed.chars().count() <= MAX_GROUP_LABEL_CHARS {
            counts
                .entry(trimmed.to_string())
                .or_insert((0_usize, 0_usize));
        }
    }

    let mut unknown_total = 0_usize;
    let mut unknown_fav = 0_usize;

    for obs in observations {
        let clean = obs
            .group
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(label) = clean {
            let entry = counts
                .entry(label.to_string())
                .or_insert((0_usize, 0_usize));
            entry.0 = entry
                .0
                .checked_add(1_usize)
                .ok_or_else(|| vec!["group observation count overflow".to_string()])?;
            if obs.favourable {
                entry.1 = entry
                    .1
                    .checked_add(1_usize)
                    .ok_or_else(|| vec!["group favourable count overflow".to_string()])?;
            }
        } else {
            unknown_total = unknown_total
                .checked_add(1_usize)
                .ok_or_else(|| vec!["unknown observation count overflow".to_string()])?;
            if obs.favourable {
                unknown_fav = unknown_fav
                    .checked_add(1_usize)
                    .ok_or_else(|| vec!["unknown favourable count overflow".to_string()])?;
            }
        }
    }

    // Determine best-treated shown known group (never from a withheld group or the unknown bucket).
    let mut best_group: Option<String> = None;
    let mut best_raw_rate: Option<f64> = None;
    for (label, &(total, fav)) in &counts {
        if total == 0_usize || !suppression::visible(total, min_group) {
            continue;
        }
        if let Some(raw) = rate_of(fav, total)
            && best_raw_rate.is_none_or(|cur| raw > cur)
        {
            best_raw_rate = Some(raw);
            best_group = Some(label.clone());
        }
    }

    let positive_ref = best_raw_rate.filter(|r| *r > 0.0_f64);
    let mut groups = Vec::with_capacity(counts.len());
    for (label, (total, fav)) in counts {
        groups.push(GroupReport {
            group: label,
            is_unknown_group: false,
            outcome: build_outcome(total, fav, min_group, positive_ref),
        });
    }

    if unknown_total > 0_usize {
        groups.push(GroupReport {
            group: "unknown".to_string(),
            is_unknown_group: true,
            outcome: build_outcome(unknown_total, unknown_fav, min_group, positive_ref),
        });
    }

    Ok(AdverseImpactReport {
        min_group,
        total_observations: observations.len(),
        reference_group: best_group,
        reference_rate: best_raw_rate.map(round_four),
        groups,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn batch(group: Option<&str>, total: usize, favourable: usize) -> Vec<Observation> {
        (0..total)
            .map(|i| Observation {
                group: group.map(ToString::to_string),
                favourable: i < favourable,
            })
            .collect()
    }

    #[test]
    fn clear_gap_reports_rates_and_ratio_against_best_treated_group() {
        let mut obs = batch(Some("group_a"), 20, 16); // 0.80
        obs.extend(batch(Some("group_b"), 20, 10)); // 0.50 -> ratio 0.625

        let report = evaluate_adverse_impact(&obs, &[], 10).expect("report");
        assert_eq!(report.reference_group.as_deref(), Some("group_a"));
        assert_eq!(report.reference_rate, Some(0.8));
        assert_eq!(
            report.groups[0].outcome,
            GroupOutcome::Shown {
                total: 20,
                favourable: 16,
                favourable_rate: 0.8,
                impact_ratio: Some(1.0),
            }
        );
        assert_eq!(
            report.groups[1].outcome,
            GroupOutcome::Shown {
                total: 20,
                favourable: 10,
                favourable_rate: 0.5,
                impact_ratio: Some(0.625),
            }
        );
    }

    #[test]
    fn equal_rates_give_ratio_one_for_both_groups() {
        let mut obs = batch(Some("group_a"), 10, 7);
        obs.extend(batch(Some("group_b"), 20, 14));

        let report = evaluate_adverse_impact(&obs, &[], 10).expect("report");
        assert_eq!(report.reference_rate, Some(0.7));
        for g in &report.groups {
            assert!(matches!(
                g.outcome,
                GroupOutcome::Shown {
                    favourable_rate,
                    impact_ratio: Some(ratio),
                    ..
                } if (favourable_rate - 0.7).abs() < 1e-9 && (ratio - 1.0).abs() < 1e-9
            ));
        }
    }

    #[test]
    fn small_group_is_withheld_and_cannot_become_reference_even_with_higher_rate() {
        let mut obs = batch(Some("small_group"), 5, 5); // 100%, but below floor 10
        obs.extend(batch(Some("large_a"), 10, 6)); // 60%
        obs.extend(batch(Some("large_b"), 10, 3)); // 30%

        let report = evaluate_adverse_impact(&obs, &[], 10).expect("report");
        assert_eq!(report.reference_group.as_deref(), Some("large_a"));
        assert_eq!(report.reference_rate, Some(0.6));
        let small = report
            .groups
            .iter()
            .find(|g| g.group == "small_group")
            .expect("small group present");
        assert_eq!(small.outcome, GroupOutcome::Withheld);
    }

    #[test]
    fn empty_declared_group_and_missing_unknown_inputs_stay_distinct() {
        let mut obs = batch(Some("known"), 10, 5);
        obs.extend(batch(None, 12, 12)); // 100% unknown -> must NOT become reference group
        obs.extend(batch(Some("   "), 2, 0)); // blank also folds into unknown (14 total)

        let declared = vec!["known".to_string(), "empty_group".to_string()];
        let report = evaluate_adverse_impact(&obs, &declared, 10).expect("report");
        assert_eq!(report.reference_group.as_deref(), Some("known"));

        let empty = report
            .groups
            .iter()
            .find(|g| g.group == "empty_group")
            .expect("empty group");
        assert_eq!(empty.outcome, GroupOutcome::Empty);

        let unk = report.groups.last().expect("unknown last");
        assert!(unk.is_unknown_group);
        assert_eq!(unk.group, "unknown");
        assert!(matches!(unk.outcome, GroupOutcome::Shown { total: 14, .. }));
    }

    #[test]
    fn validation_rejects_empty_observations_and_zero_floor() {
        let errs = evaluate_adverse_impact(&[], &[], 0).unwrap_err();
        assert_eq!(errs.len(), 2);
    }

    #[test]
    fn every_input_problem_is_reported_together() {
        assert_eq!(
            validate_input(&[], 0),
            Err(vec![
                "at least one observation is required".to_string(),
                "min_group must be at least 1".to_string(),
            ])
        );
        let too_many = batch(Some("a"), MAX_OBSERVATIONS + 1, 0);
        let problems = validate_input(&too_many, 10).unwrap_err();
        assert!(problems[0].contains("observations are allowed"));
        let long = "x".repeat(MAX_GROUP_LABEL_CHARS + 1);
        let problems = validate_input(&batch(Some(&long), 2, 0), 10).unwrap_err();
        assert_eq!(problems.len(), 1, "reported once: {problems:?}");
        assert!(problems[0].contains("group label"));
    }

    #[test]
    fn the_largest_accepted_input_and_label_are_accepted() {
        assert_eq!(
            validate_input(&batch(Some("a"), MAX_OBSERVATIONS, 0), 10),
            Ok(())
        );
        let longest = "x".repeat(MAX_GROUP_LABEL_CHARS);
        assert_eq!(validate_input(&batch(Some(&longest), 2, 0), 10), Ok(()));
    }

    #[test]
    fn a_blank_or_over_long_declared_group_gets_no_row() {
        let declared = ["  ".to_string(), "x".repeat(MAX_GROUP_LABEL_CHARS + 1)];
        let report =
            evaluate_adverse_impact(&batch(Some("a"), 10, 5), &declared, 10).expect("report");
        let named: Vec<&str> = report.groups.iter().map(|g| g.group.as_str()).collect();
        assert_eq!(named, ["a"]);
    }

    #[test]
    fn the_reference_is_the_highest_rate_and_the_first_by_name_on_a_tie() {
        let mut obs = batch(Some("a"), 10, 4);
        obs.extend(batch(Some("b"), 10, 8));
        obs.extend(batch(Some("c"), 10, 8));
        let report = evaluate_adverse_impact(&obs, &[], 10).expect("report");
        assert_eq!(report.reference_group.as_deref(), Some("b"));
        assert_eq!(report.reference_rate, Some(0.8));
    }

    #[test]
    fn a_best_rate_of_nothing_gives_no_ratio() {
        let report = evaluate_adverse_impact(&batch(Some("a"), 10, 0), &[], 10).expect("report");
        assert_eq!(
            report.groups[0].outcome,
            GroupOutcome::Shown {
                total: 10,
                favourable: 0,
                favourable_rate: 0.0,
                impact_ratio: None,
            }
        );
    }
}
