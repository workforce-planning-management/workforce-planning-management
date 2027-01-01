//! **Requisition status history and pipeline measures** (WPM-R292, WPM-R1, WPM-D234, WPM-D235),
//! DB-free and clock-free.
//!
//! Every status change of a requisition is appended to a history and never edited. From that
//! history we compute calendar days spent in each stage, total calendar days from `draft` to
//! `filled`, funded-and-unfilled waiting counts by stage, proposed-and-waiting counts, returns by
//! stage and reason, and cancelled counts beside them (WPM-D235). A requisition whose stage began
//! before the history existed has `start_known == false` and yields `None` (`stage start unknown`),
//! never zero (WPM-D234). No person is named anywhere in this module (WPM-D231).

use std::collections::BTreeMap;

use jiff::civil::Date;
use serde::Serialize;

use crate::lifecycle;

/// Closed list of reasons for returning a requisition to an earlier stage or cancelling it (WPM-R292).
pub const MOVE_REASONS: &[&str] = &[
    "offer_declined",
    "budget_change",
    "scope_change",
    "candidate_withdrew",
    "panel_reopen",
    "role_not_needed",
    "other",
];

/// Maximum character length for a role or funding confirmer label.
pub const MAX_ROLE: usize = 80;

/// Validation inputs for a requisition status move (WPM-R292).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveCheck<'a> {
    /// Current status.
    pub from: &'a str,
    /// Target status.
    pub to: &'a str,
    /// Optional role that made the decision (never a person's name).
    pub role: Option<&'a str>,
    /// Reason on a return or cancellation (from [`MOVE_REASONS`]).
    pub reason: Option<&'a str>,
    /// Optional target decision date when moving to `proposed`.
    pub decide_by: Option<Date>,
    /// Who confirmed funding when moving to `funded` without a linked post.
    pub funding_confirmed_by: Option<&'a str>,
    /// Whether this requisition is linked to a post (`positions.requisition_pid`).
    pub has_linked_post: bool,
    /// Whether the linked post has funding recorded (`positions.funding_kind` present).
    pub post_has_funding: bool,
}

/// Validate a requisition status transition and its WPM-R292 fields.
///
/// With `optional_stages == false` (the default for existing deployments), `draft -> open` and
/// `interviewing -> offer` remain legal and reasons on cancellation/return are accepted if given
/// (from [`MOVE_REASONS`]) without breaking existing callers. With `optional_stages == true`,
/// `draft -> open` is refused until `proposed` and `funded` have passed, and returns and
/// cancellations require a reason from [`MOVE_REASONS`].
///
/// # Errors
///
/// Every validation problem found.
pub fn check_move(
    input: &MoveCheck<'_>,
    today: Date,
    optional_stages: bool,
) -> Result<(), Vec<String>> {
    let mut out = Vec::new();
    // A requisition already in an optional stage still moves by the longer pipeline after the stages are turned off.
    let extended = optional_stages || matches!(input.from, "proposed" | "funded" | "evaluating");
    if let Err(err) = lifecycle::check(
        "requisition",
        lifecycle::requisition_transitions(extended),
        input.from,
        input.to,
    ) {
        out.push(err);
    }

    if let Some(role) = input.role {
        let len = role.trim().chars().count();
        if !(1..=MAX_ROLE).contains(&len) {
            out.push(format!("role must be 1 to {MAX_ROLE} characters"));
        }
    }

    let is_return_or_cancel =
        lifecycle::is_requisition_return(input.from, input.to) || input.to == "cancelled";
    match input.reason {
        Some(r) if !MOVE_REASONS.contains(&r) => {
            out.push(format!("reason must be one of {}", MOVE_REASONS.join(", ")));
        }
        None if optional_stages && is_return_or_cancel => {
            out.push(format!(
                "a return or cancellation needs a reason: one of {}",
                MOVE_REASONS.join(", ")
            ));
        }
        _ => {}
    }

    if let Some(d) = input.decide_by {
        if input.to != "proposed" {
            out.push("decide_by is only recorded when moving to proposed".to_string());
        } else if d < today {
            out.push("decide_by cannot be in the past".to_string());
        }
    }

    if input.to == "funded" {
        if input.has_linked_post {
            if !input.post_has_funding {
                out.push("the linked post has no funding recorded".to_string());
            }
        } else {
            let valid_confirmer = input
                .funding_confirmed_by
                .map(str::trim)
                .is_some_and(|s| (1..=MAX_ROLE).contains(&s.chars().count()));
            if !valid_confirmer {
                out.push(format!(
                    "a requisition with no linked post needs funding_confirmed_by (1 to {MAX_ROLE} characters)"
                ));
            }
        }
    }

    if out.is_empty() { Ok(()) } else { Err(out) }
}

/// One recorded status move of a requisition, ordered oldest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    /// Previous status (`None` on initial creation or backfill).
    pub from_state: Option<String>,
    /// Status entered on `moved_on`.
    pub to_state: String,
    /// Calendar date of the move.
    pub moved_on: Date,
    /// Whether `moved_on` is the true start of `to_state` (`false` for backfilled rows, WPM-D234).
    pub start_known: bool,
    /// Return or cancellation reason, if recorded.
    pub reason: Option<String>,
    /// Target decision date when entering `proposed`, if recorded.
    pub decide_by: Option<Date>,
}

/// Calendar days spent in a single stage (WPM-R292, WPM-D234).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StageDuration {
    /// Calendar days spent in this stage, or `None` when the stage start is unknown (`WPM-D234`).
    pub calendar_days: Option<i64>,
    /// True when at least one visit to this stage had `start_known == false`.
    pub start_unknown: bool,
}

/// Time spent in each stage and total time for one requisition (WPM-R292).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RequisitionTiming {
    /// Unit of all durations (`"calendar_days"`).
    pub unit: &'static str,
    /// Calendar days spent in each non-terminal stage entered so far.
    pub by_stage: BTreeMap<String, StageDuration>,
    /// Total calendar days across all non-terminal stages (equals the sum of `by_stage` when all
    /// starts are known; `None` if any stage start is unknown, WPM-D234).
    pub total_calendar_days: Option<i64>,
}

/// Compute calendar days in each non-terminal stage and the total across them (WPM-R292, WPM-D234).
///
/// The time in each stage adds up to `total_calendar_days` whenever every stage start is known;
/// if any stage began before history tracking (`start_known == false`), that stage reports
/// `calendar_days: None, start_unknown: true` and `total_calendar_days` is `None` (never zero).
#[must_use]
pub fn stage_durations(moves: &[Move], today: Date) -> RequisitionTiming {
    let mut by_stage: BTreeMap<String, StageDuration> = BTreeMap::new();

    // A history that begins with a move out of a stage does not say when that stage began (WPM-D234).
    if let Some(from) = moves.first().and_then(|m| m.from_state.as_deref())
        && !matches!(from, "filled" | "cancelled")
    {
        by_stage.insert(
            from.to_string(),
            StageDuration {
                calendar_days: None,
                start_unknown: true,
            },
        );
    }

    for (idx, mv) in moves.iter().enumerate() {
        if matches!(mv.to_state.as_str(), "filled" | "cancelled") {
            continue;
        }
        let end_date = idx
            .checked_add(1)
            .and_then(|next_idx| moves.get(next_idx))
            .map_or(today, |next| next.moved_on);
        let entry = by_stage
            .entry(mv.to_state.clone())
            .or_insert(StageDuration {
                calendar_days: Some(0),
                start_unknown: false,
            });
        if !mv.start_known {
            entry.start_unknown = true;
            entry.calendar_days = None;
        } else if !entry.start_unknown {
            let span = crate::dates::days_between(mv.moved_on, end_date).max(0);
            entry.calendar_days = entry.calendar_days.and_then(|acc| acc.checked_add(span));
        }
    }

    let total_calendar_days = if by_stage.is_empty() {
        None
    } else {
        by_stage.values().try_fold(0_i64, |acc, d| {
            d.calendar_days.and_then(|days| acc.checked_add(days))
        })
    };

    RequisitionTiming {
        unit: "calendar_days",
        by_stage,
        total_calendar_days,
    }
}

/// One requisition's summary input for pipeline measures (no person names, WPM-D231).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineRequisition {
    /// Current status token.
    pub status: String,
    /// Headcount requested.
    pub headcount: i32,
    /// Append-only status moves, oldest first.
    pub moves: Vec<Move>,
}

/// Waiting counts for one stage of funded, unfilled requisitions (WPM-R292).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct StageWaiting {
    /// Number of requisitions currently in this stage.
    pub requisitions: usize,
    /// Total headcount across those requisitions.
    pub headcount: i64,
    /// Sum of calendar days spent in this stage for requisitions with a known start.
    pub known_calendar_days_total: i64,
    /// Number of requisitions in this stage whose start is unknown (`WPM-D234`).
    pub start_unknown: usize,
}

/// Waiting counts for proposed requisitions awaiting a decision (WPM-R292).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct ProposedWaiting {
    /// Number of requisitions currently in `proposed`.
    pub requisitions: usize,
    /// Total headcount across proposed requisitions.
    pub headcount: i64,
    /// Number of proposed requisitions whose `decide_by` date is before `today`.
    pub overdue_decide_by: usize,
    /// Sum of calendar days spent in `proposed` for requisitions with a known start.
    pub known_calendar_days_total: i64,
    /// Number of proposed requisitions whose start is unknown (`WPM-D234`).
    pub start_unknown: usize,
}

/// Aggregate pipeline measures for WPM-R292 with the cancelled opposite beside funded time (WPM-D235).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PipelineMeasures {
    /// Unit of all day figures (`"calendar_days"`).
    pub unit: &'static str,
    /// Funded, unfilled, and waiting requisitions grouped by current stage
    /// (`funded`, `open`, `interviewing`, `evaluating`, `offer`, `accepted`).
    pub funded_unfilled_by_stage: BTreeMap<String, StageWaiting>,
    /// Unfilled requisitions past the funding stage for which no funding is on record (opened without passing `funded`, or from
    /// before the history): whether they are funded is not known, so they are counted apart.
    pub funding_unknown_by_stage: BTreeMap<String, StageWaiting>,
    /// Proposed requisitions waiting for a decision.
    pub proposed_waiting: ProposedWaiting,
    /// Backward returns grouped by source stage and reason.
    pub returns_by_stage: BTreeMap<String, BTreeMap<String, usize>>,
    /// Opposite measure beside funded time (WPM-D235): total cancelled requisitions.
    pub cancelled: usize,
    /// Opposite measure beside funded time (WPM-D235): requisitions cancelled directly from `funded`.
    pub cancelled_from_funded: usize,
}

const FUNDED_UNFILLED_STAGES: &[&str] = &[
    "funded",
    "open",
    "interviewing",
    "evaluating",
    "offer",
    "accepted",
];

fn bump_usize(slot: &mut usize) {
    if let Some(next) = slot.checked_add(1) {
        *slot = next;
    }
}

fn add_i64(slot: &mut i64, delta: i64) {
    if let Some(next) = slot.checked_add(delta) {
        *slot = next;
    }
}

/// Whether funding is on record and still stands: in `funded` now, or moved there and not since returned to before it.
fn is_funded(req: &PipelineRequisition) -> bool {
    req.status == "funded"
        || req
            .moves
            .iter()
            .rev()
            .find_map(|m| match m.to_state.as_str() {
                "funded" => Some(true),
                "draft" | "proposed" => Some(false),
                _ => None,
            })
            .unwrap_or(false)
}

/// Summarize WPM-R292 pipeline measures across a set of requisitions.
#[must_use]
pub fn summarize_pipeline(requisitions: &[PipelineRequisition], today: Date) -> PipelineMeasures {
    let mut funded_unfilled_by_stage: BTreeMap<String, StageWaiting> = BTreeMap::new();
    let mut funding_unknown_by_stage: BTreeMap<String, StageWaiting> = BTreeMap::new();
    let mut proposed_waiting = ProposedWaiting::default();
    let mut returns_by_stage: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    let mut cancelled = 0_usize;
    let mut cancelled_from_funded = 0_usize;

    for req in requisitions {
        // Count every backward return in history, grouped by source stage and reason.
        for mv in &req.moves {
            if let Some(from) = mv.from_state.as_deref()
                && lifecycle::is_requisition_return(from, &mv.to_state)
            {
                let reason = mv.reason.as_deref().unwrap_or("unspecified").to_string();
                let by_reason = returns_by_stage.entry(from.to_string()).or_default();
                let count = by_reason.entry(reason).or_insert(0);
                bump_usize(count);
            }
        }

        if req.status == "cancelled" {
            bump_usize(&mut cancelled);
            if req.moves.last().and_then(|m| m.from_state.as_deref()) == Some("funded") {
                bump_usize(&mut cancelled_from_funded);
            }
            continue;
        }

        let current_move = req.moves.last();
        let current_days = current_move.and_then(|m| {
            if m.start_known {
                Some(crate::dates::days_between(m.moved_on, today).max(0))
            } else {
                None
            }
        });

        if req.status == "proposed" {
            bump_usize(&mut proposed_waiting.requisitions);
            add_i64(&mut proposed_waiting.headcount, i64::from(req.headcount));
            if current_move
                .and_then(|m| m.decide_by)
                .is_some_and(|d| d < today)
            {
                bump_usize(&mut proposed_waiting.overdue_decide_by);
            }
            match current_days {
                Some(days) => add_i64(&mut proposed_waiting.known_calendar_days_total, days),
                None => bump_usize(&mut proposed_waiting.start_unknown),
            }
        } else if FUNDED_UNFILLED_STAGES.contains(&req.status.as_str()) {
            let by_stage = if is_funded(req) {
                &mut funded_unfilled_by_stage
            } else {
                &mut funding_unknown_by_stage
            };
            let bucket = by_stage.entry(req.status.clone()).or_default();
            bump_usize(&mut bucket.requisitions);
            add_i64(&mut bucket.headcount, i64::from(req.headcount));
            match current_days {
                Some(days) => add_i64(&mut bucket.known_calendar_days_total, days),
                None => bump_usize(&mut bucket.start_unknown),
            }
        }
    }

    PipelineMeasures {
        unit: "calendar_days",
        funded_unfilled_by_stage,
        funding_unknown_by_stage,
        proposed_waiting,
        returns_by_stage,
        cancelled,
        cancelled_from_funded,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> Date {
        crate::dates::ymd(y, m, day).unwrap()
    }

    fn base_check<'a>(from: &'a str, to: &'a str) -> MoveCheck<'a> {
        MoveCheck {
            from,
            to,
            role: None,
            reason: None,
            decide_by: None,
            funding_confirmed_by: None,
            has_linked_post: false,
            post_has_funding: false,
        }
    }

    #[test]
    fn optional_stages_off_keeps_legacy_transitions_and_on_enforces_proposed_funded_evaluating() {
        // WPM-R292: optional stages off keeps draft -> open and interviewing -> offer legal.
        assert!(check_move(&base_check("draft", "open"), d(2026, 12, 1), false).is_ok());
        assert!(check_move(&base_check("interviewing", "offer"), d(2026, 12, 1), false).is_ok());
        assert!(check_move(&base_check("offer", "accepted"), d(2026, 12, 1), false).is_ok());
        assert!(check_move(&base_check("accepted", "filled"), d(2026, 12, 1), false).is_ok());

        // WPM-R292: optional stages on refuses jumping over proposed/funded/evaluating.
        let jump_open = check_move(&base_check("draft", "open"), d(2026, 12, 1), true);
        assert!(jump_open.is_err());
        assert!(jump_open.unwrap_err()[0].contains("draft"));
        assert!(check_move(&base_check("interviewing", "offer"), d(2026, 12, 1), true).is_err());
        assert!(check_move(&base_check("draft", "proposed"), d(2026, 12, 1), true).is_ok());
        assert!(
            check_move(
                &base_check("interviewing", "evaluating"),
                d(2026, 12, 1),
                true
            )
            .is_ok()
        );
        assert!(check_move(&base_check("evaluating", "offer"), d(2026, 12, 1), true).is_ok());
    }

    #[test]
    fn funded_requires_post_funding_or_confirmer_and_returns_require_closed_reason() {
        // WPM-R292: funded with linked post needs post funding; without post needs funding_confirmed_by.
        let mut with_unfunded_post = base_check("proposed", "funded");
        with_unfunded_post.has_linked_post = true;
        with_unfunded_post.post_has_funding = false;
        assert!(check_move(&with_unfunded_post, d(2026, 12, 1), true).is_err());

        with_unfunded_post.post_has_funding = true;
        assert!(check_move(&with_unfunded_post, d(2026, 12, 1), true).is_ok());

        let mut no_post = base_check("proposed", "funded");
        assert!(check_move(&no_post, d(2026, 12, 1), true).is_err());
        no_post.funding_confirmed_by = Some("Finance Director");
        assert!(check_move(&no_post, d(2026, 12, 1), true).is_ok());

        // Returns and cancellations require a closed-list reason when optional stages are on.
        assert!(check_move(&base_check("proposed", "draft"), d(2026, 12, 1), true).is_err());
        let mut ret = base_check("proposed", "draft");
        ret.reason = Some("bogus");
        assert!(check_move(&ret, d(2026, 12, 1), true).is_err());
        ret.reason = Some("scope_change");
        assert!(check_move(&ret, d(2026, 12, 1), true).is_ok());
    }

    #[test]
    fn stage_durations_sum_to_total_and_unknown_start_is_never_zero() {
        // WPM-R292, WPM-D234: stage days add up to total; unknown start stays None, never 0.
        let moves = vec![
            Move {
                from_state: None,
                to_state: "draft".into(),
                moved_on: d(2026, 11, 1),
                start_known: true,
                reason: None,
                decide_by: None,
            },
            Move {
                from_state: Some("draft".into()),
                to_state: "proposed".into(),
                moved_on: d(2026, 11, 6),
                start_known: true,
                reason: None,
                decide_by: Some(d(2026, 11, 20)),
            },
            Move {
                from_state: Some("proposed".into()),
                to_state: "funded".into(),
                moved_on: d(2026, 11, 16),
                start_known: true,
                reason: None,
                decide_by: None,
            },
            Move {
                from_state: Some("funded".into()),
                to_state: "filled".into(),
                moved_on: d(2026, 11, 26),
                start_known: true,
                reason: None,
                decide_by: None,
            },
        ];
        let timing = stage_durations(&moves, d(2026, 12, 1));
        assert_eq!(timing.unit, "calendar_days");
        assert_eq!(timing.by_stage["draft"].calendar_days, Some(5));
        assert_eq!(timing.by_stage["proposed"].calendar_days, Some(10));
        assert_eq!(timing.by_stage["funded"].calendar_days, Some(10));
        assert_eq!(timing.total_calendar_days, Some(25));

        let backfilled = vec![Move {
            from_state: None,
            to_state: "open".into(),
            moved_on: d(2026, 11, 1),
            start_known: false,
            reason: None,
            decide_by: None,
        }];
        let unknown = stage_durations(&backfilled, d(2026, 12, 1));
        assert_eq!(unknown.by_stage["open"].calendar_days, None);
        assert!(unknown.by_stage["open"].start_unknown);
        assert_eq!(unknown.total_calendar_days, None);
    }

    #[test]
    fn pipeline_measures_report_funded_waiting_proposed_returns_and_cancelled_opposite() {
        // WPM-R292, WPM-D234, WPM-D235.
        let reqs = vec![
            PipelineRequisition {
                status: "funded".into(),
                headcount: 2,
                moves: vec![Move {
                    from_state: Some("proposed".into()),
                    to_state: "funded".into(),
                    moved_on: d(2026, 11, 21),
                    start_known: true,
                    reason: None,
                    decide_by: None,
                }],
            },
            PipelineRequisition {
                status: "proposed".into(),
                headcount: 1,
                moves: vec![Move {
                    from_state: Some("draft".into()),
                    to_state: "proposed".into(),
                    moved_on: d(2026, 11, 11),
                    start_known: true,
                    reason: None,
                    decide_by: Some(d(2026, 11, 25)),
                }],
            },
            PipelineRequisition {
                status: "cancelled".into(),
                headcount: 1,
                moves: vec![
                    Move {
                        from_state: Some("offer".into()),
                        to_state: "interviewing".into(),
                        moved_on: d(2026, 11, 15),
                        start_known: true,
                        reason: Some("offer_declined".into()),
                        decide_by: None,
                    },
                    Move {
                        from_state: Some("funded".into()),
                        to_state: "cancelled".into(),
                        moved_on: d(2026, 11, 20),
                        start_known: true,
                        reason: Some("budget_change".into()),
                        decide_by: None,
                    },
                ],
            },
        ];
        let m = summarize_pipeline(&reqs, d(2026, 12, 1));
        assert_eq!(m.funded_unfilled_by_stage["funded"].requisitions, 1);
        assert_eq!(m.funded_unfilled_by_stage["funded"].headcount, 2);
        assert_eq!(
            m.funded_unfilled_by_stage["funded"].known_calendar_days_total,
            10
        );
        assert_eq!(m.proposed_waiting.requisitions, 1);
        assert_eq!(m.proposed_waiting.overdue_decide_by, 1);
        assert_eq!(m.proposed_waiting.known_calendar_days_total, 20);
        assert_eq!(m.returns_by_stage["offer"]["offer_declined"], 1);
        assert_eq!(m.cancelled, 1);
        assert_eq!(m.cancelled_from_funded, 1);
    }

    #[test]
    fn covers_role_decide_by_empty_and_unknown_start_branches() {
        // Invalid role, decide_by on wrong stage, decide_by in the past.
        let mut bad_role = base_check("draft", "proposed");
        bad_role.role = Some("   ");
        bad_role.decide_by = Some(d(2026, 11, 30));
        let errs = check_move(&bad_role, d(2026, 12, 1), true).unwrap_err();
        assert_eq!(errs.len(), 2);

        let mut wrong_stage = base_check("draft", "open");
        wrong_stage.decide_by = Some(d(2026, 12, 10));
        assert!(check_move(&wrong_stage, d(2026, 12, 1), false).is_err());

        // Empty moves -> None total.
        let empty = stage_durations(&[], d(2026, 12, 1));
        assert_eq!(empty.total_calendar_days, None);
        assert!(empty.by_stage.is_empty());

        // Unknown starts in proposed and funded, plus cancellation not from funded.
        let reqs = vec![
            PipelineRequisition {
                status: "proposed".into(),
                headcount: 1,
                moves: vec![Move {
                    from_state: None,
                    to_state: "proposed".into(),
                    moved_on: d(2026, 11, 1),
                    start_known: false,
                    reason: None,
                    decide_by: None,
                }],
            },
            PipelineRequisition {
                status: "open".into(),
                headcount: 1,
                moves: vec![Move {
                    from_state: None,
                    to_state: "open".into(),
                    moved_on: d(2026, 11, 1),
                    start_known: false,
                    reason: None,
                    decide_by: None,
                }],
            },
            PipelineRequisition {
                status: "cancelled".into(),
                headcount: 1,
                moves: vec![Move {
                    from_state: Some("draft".into()),
                    to_state: "cancelled".into(),
                    moved_on: d(2026, 11, 5),
                    start_known: true,
                    reason: Some("role_not_needed".into()),
                    decide_by: None,
                }],
            },
        ];
        let m = summarize_pipeline(&reqs, d(2026, 12, 1));
        assert_eq!(m.proposed_waiting.start_unknown, 1);
        // Backfilled rows say nothing about funding.
        assert_eq!(m.funding_unknown_by_stage["open"].start_unknown, 1);
        assert!(m.funded_unfilled_by_stage.is_empty());
        assert_eq!(m.cancelled, 1);
        assert_eq!(m.cancelled_from_funded, 0);
    }

    #[test]
    fn a_requisition_in_an_optional_stage_can_move_on_after_the_stages_are_turned_off() {
        // WPM-R292, WPM-T879.
        let mut funded = base_check("proposed", "funded");
        funded.funding_confirmed_by = Some("Finance");
        assert_eq!(check_move(&funded, d(2026, 12, 1), false), Ok(()));
        for (from, to) in [
            ("funded", "open"),
            ("evaluating", "offer"),
            ("evaluating", "cancelled"),
            ("proposed", "draft"),
        ] {
            assert_eq!(
                check_move(&base_check(from, to), d(2026, 12, 1), false),
                Ok(()),
                "{from} to {to}"
            );
        }
        assert!(check_move(&base_check("draft", "proposed"), d(2026, 12, 1), false).is_err());
        assert!(
            check_move(
                &base_check("interviewing", "evaluating"),
                d(2026, 12, 1),
                false
            )
            .is_err()
        );
    }

    fn moved(from: Option<&str>, to: &str) -> Move {
        Move {
            from_state: from.map(str::to_string),
            to_state: to.to_string(),
            moved_on: d(2026, 11, 1),
            start_known: true,
            reason: None,
            decide_by: None,
        }
    }

    #[test]
    fn a_history_that_starts_part_way_has_no_total() {
        // WPM-D234, WPM-T879: the time before the first recorded move is not nothing.
        let timing = stage_durations(&[moved(Some("draft"), "open")], d(2026, 12, 1));
        assert_eq!(timing.total_calendar_days, None);
        assert!(timing.by_stage["draft"].start_unknown);
        assert_eq!(timing.by_stage["open"].calendar_days, Some(30));
    }

    #[test]
    fn a_requisition_with_no_record_of_funding_is_not_counted_as_funded() {
        // WPM-R292, WPM-T878.
        let measures = summarize_pipeline(
            &[PipelineRequisition {
                status: "open".to_string(),
                headcount: 1,
                moves: vec![moved(None, "draft"), moved(Some("draft"), "open")],
            }],
            d(2026, 12, 1),
        );
        assert!(measures.funded_unfilled_by_stage.is_empty(), "{measures:?}");
    }

    #[test]
    fn a_decision_due_today_is_neither_in_the_past_nor_overdue() {
        let today = d(2026, 12, 1);
        let mut to_propose = base_check("draft", "proposed");
        to_propose.decide_by = Some(today);
        assert!(check_move(&to_propose, today, true).is_ok());

        let measures = summarize_pipeline(
            &[PipelineRequisition {
                status: "proposed".to_string(),
                headcount: 1,
                moves: vec![Move {
                    from_state: Some("draft".into()),
                    to_state: "proposed".into(),
                    moved_on: today,
                    start_known: true,
                    reason: None,
                    decide_by: Some(today),
                }],
            }],
            today,
        );
        assert_eq!(measures.proposed_waiting.overdue_decide_by, 0);
    }

    #[test]
    fn funding_stands_from_the_funded_move_until_a_return_to_before_it() {
        let req = |status: &str, states: &[&str]| PipelineRequisition {
            status: status.to_string(),
            headcount: 1,
            moves: states
                .windows(2)
                .map(|pair| moved(Some(pair[0]), pair[1]))
                .collect(),
        };
        assert!(is_funded(&req("funded", &[])));
        assert!(is_funded(&req("open", &["proposed", "funded", "open"])));
        for back in ["draft", "proposed"] {
            assert!(
                !is_funded(&req("open", &["proposed", "funded", back, "open"])),
                "{back}"
            );
        }
    }
}
