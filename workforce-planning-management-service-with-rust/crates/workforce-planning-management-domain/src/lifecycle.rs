//! Lifecycle state machines (WPM-D3): one transition table per
//! pipeline, all funnelled through [`check`] so every controller gives
//! the same `422`-shaped answer ("cannot move X from `a` to `b`").
//!
//! Tables are `(from, to)` pairs — small, explicit, and exhaustively
//! unit-tested below. Terminal states simply have no outgoing pairs.

use jiff::civil::Date;

/// The legal worker status transitions (WPM-R7).
/// `onboarding → active` additionally requires the onboarding gate
/// ([`crate::workforce`] has no say here — the controller checks
/// item completion; this table is the shape). `offboarding → active` is notice taken back (WPM-T820): the
/// controller refuses it while an accepted resignation stands.
pub const WORKER: &[(&str, &str)] = &[
    ("onboarding", "active"),
    ("active", "on_leave"),
    ("on_leave", "active"),
    ("active", "offboarding"),
    ("on_leave", "offboarding"),
    ("offboarding", "active"), // the notice was withdrawn, or set aside by agreement
    ("offboarding", "terminated"),
    ("offboarding", "retired"),
    ("onboarding", "terminated"), // failed pre-start (e.g. right-to-work)
];

/// The legal requisition transitions when optional stages (`proposed`, `funded`, `evaluating`) are off (WPM-R1, WPM-R292).
pub const REQUISITION: &[(&str, &str)] = &[
    ("draft", "open"),
    ("open", "interviewing"),
    ("open", "draft"),
    ("interviewing", "open"),
    ("interviewing", "offer"),
    ("offer", "accepted"),
    ("offer", "filled"),
    ("offer", "interviewing"), // offer declined, back to the panel
    ("accepted", "filled"),
    ("accepted", "offer"),
    ("draft", "cancelled"),
    ("open", "cancelled"),
    ("interviewing", "cancelled"),
    ("offer", "cancelled"),
    ("accepted", "cancelled"),
];

/// The legal requisition transitions when optional stages (`proposed`, `funded`, `evaluating`) are on (WPM-R292).
/// A requisition cannot reach `open` without passing `proposed` and `funded`, and passes `evaluating` between
/// `interviewing` and `offer`.
pub const REQUISITION_EXTENDED: &[(&str, &str)] = &[
    ("draft", "proposed"),
    ("proposed", "funded"),
    ("proposed", "draft"),
    ("funded", "open"),
    ("funded", "proposed"),
    ("open", "interviewing"),
    ("open", "funded"),
    ("interviewing", "evaluating"),
    ("interviewing", "open"),
    ("evaluating", "offer"),
    ("evaluating", "interviewing"),
    ("offer", "accepted"),
    ("offer", "filled"),
    ("offer", "evaluating"),
    ("offer", "interviewing"),
    ("accepted", "filled"),
    ("accepted", "offer"),
    ("draft", "cancelled"),
    ("proposed", "cancelled"),
    ("funded", "cancelled"),
    ("open", "cancelled"),
    ("interviewing", "cancelled"),
    ("evaluating", "cancelled"),
    ("offer", "cancelled"),
    ("accepted", "cancelled"),
];

/// Select the legal requisition transition table for whether optional stages are enabled (WPM-R292).
#[must_use]
pub const fn requisition_transitions(
    optional_stages: bool,
) -> &'static [(&'static str, &'static str)] {
    if optional_stages {
        REQUISITION_EXTENDED
    } else {
        REQUISITION
    }
}

/// Stage rank for detecting backward returns in the requisition pipeline (WPM-R292).
fn requisition_stage_rank(status: &str) -> Option<u8> {
    match status {
        "draft" => Some(0),
        "proposed" => Some(1),
        "funded" => Some(2),
        "open" => Some(3),
        "interviewing" => Some(4),
        "evaluating" => Some(5),
        "offer" => Some(6),
        "accepted" => Some(7),
        "filled" => Some(8),
        _ => None,
    }
}

/// Whether moving a requisition from `from` to `to` is a backward return to an earlier stage (WPM-R292).
#[must_use]
pub fn is_requisition_return(from: &str, to: &str) -> bool {
    matches!(
        (requisition_stage_rank(from), requisition_stage_rank(to)),
        (Some(a), Some(b)) if b < a
    )
}

/// The requisition states in which people apply and are hired (WPM-R324, WPM-R292): it has been opened, and is neither filled nor cancelled.
pub const HIRING: &[&str] = &["open", "interviewing", "evaluating", "offer", "accepted"];

/// Whether one more person can be hired against a requisition, given its state, its headcount and how many are hired
/// already (WPM-R324).
///
/// # Errors
///
/// A human-readable refusal when the requisition is not hiring, or its headcount is used.
pub fn check_hire(status: &str, headcount: i32, hired: i64) -> Result<(), String> {
    if !HIRING.contains(&status) {
        return Err(format!("the requisition is {status} and is not hiring"));
    }
    if hired >= i64::from(headcount) {
        return Err(format!(
            "the requisition's headcount is used: {hired} hired of {headcount}"
        ));
    }
    Ok(())
}

/// The legal application stage transitions (WPM-R2). `rejected` and
/// `withdrawn` are reachable from every non-terminal stage.
pub const APPLICATION: &[(&str, &str)] = &[
    ("received", "screened"),
    ("screened", "interviewing"),
    ("interviewing", "offer"),
    ("offer", "hired"),
    ("received", "rejected"),
    ("screened", "rejected"),
    ("interviewing", "rejected"),
    ("offer", "rejected"),
    ("received", "withdrawn"),
    ("screened", "withdrawn"),
    ("interviewing", "withdrawn"),
    ("offer", "withdrawn"),
];

/// The legal leave request transitions (WPM-R5).
pub const LEAVE: &[(&str, &str)] = &[
    ("requested", "approved"),
    ("requested", "rejected"),
    ("requested", "cancelled"),
    ("approved", "cancelled"), // pre-start cancellation restores balance
];

/// The legal review transitions (WPM-R10).
pub const REVIEW: &[(&str, &str)] = &[
    ("draft", "submitted"),
    ("submitted", "calibrated"),
    ("submitted", "draft"), // returned to the author by calibration
    ("calibrated", "shared"),
];

/// The legal payroll run transitions (WPM-R13). `calculated → draft`
/// is the re-open for re-calculation; `approved` is immutable except
/// the `paid` stamp.
pub const PAYROLL: &[(&str, &str)] = &[
    ("draft", "calculated"),
    ("calculated", "draft"),
    ("calculated", "approved"),
    ("approved", "paid"),
];

/// Whether `table` permits moving `from → to`.
#[must_use]
pub fn permits(table: &[(&str, &str)], from: &str, to: &str) -> bool {
    table.iter().any(|(f, t)| *f == from && *t == to)
}

/// Check a transition, yielding the family `422` message on refusal:
/// the message names the record kind and the **current** state.
///
/// # Errors
///
/// A human-readable refusal when the transition is not in the table.
pub fn check(kind: &str, table: &[(&str, &str)], from: &str, to: &str) -> Result<(), String> {
    if permits(table, from, to) {
        Ok(())
    } else {
        Err(format!("cannot move {kind} from {from:?} to {to:?}"))
    }
}

/// Whether a worker's state ends their employment.
#[must_use]
pub fn is_ended(status: &str) -> bool {
    matches!(status, "terminated" | "retired")
}

/// The first day out of work of somebody whose employment ends (WPM-R323): the day after their last day. The last day is the one
/// `stated`, else the one on the leaver record. With neither, somebody who `never_started` is out from their first day, so has no
/// day of employment, and anybody else from `today`.
///
/// # Errors
///
/// A human-readable refusal when the last day is before the first (`hired_on`), or after `today`: until then the person is employed, and
/// paid, so their record stays in `offboarding`.
pub fn first_day_out(
    stated: Option<Date>,
    leaver_record: Option<Date>,
    hired_on: Date,
    today: Date,
    never_started: bool,
) -> Result<Date, String> {
    let Some(last_day) = stated.or(leaver_record) else {
        return Ok(if never_started { hired_on } else { today });
    };
    if last_day < hired_on {
        return Err(format!(
            "the last day {last_day} is before the first day {hired_on}"
        ));
    }
    if last_day > today {
        return Err(format!(
            "the last day {last_day} is still to come: the person is employed until then, so leave the record in offboarding, or state another last_day"
        ));
    }
    last_day
        .tomorrow()
        .map_err(|_| "the last day is the end of the calendar".to_string())
}

/// A last day nobody stated is not believed over work recorded after it (WPM-R323): `out_from` is the first day out of work it
/// gives, and `latest_worked` the newest day with time recorded.
///
/// # Errors
///
/// A human-readable refusal, asking for the last day, when time is recorded on or after `out_from`.
pub fn check_implied_last_day(out_from: Date, latest_worked: Option<Date>) -> Result<(), String> {
    match latest_worked {
        Some(worked) if worked >= out_from => Err(format!(
            "time is recorded on {worked}, after the last day the record gives: state last_day"
        )),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens;

    #[test]
    fn employment_ends_after_the_stated_last_day_else_the_leaver_records_else_today() {
        let day = |d| crate::dates::ymd(2026, 7, d).unwrap();
        let (hired, today) = (day(1), day(20));
        let out = |stated, record| first_day_out(stated, record, hired, today, false);
        assert_eq!(out(Some(day(10)), Some(day(15))), Ok(day(11)));
        assert_eq!(out(None, Some(day(15))), Ok(day(16)));
        assert_eq!(out(None, None), Ok(today));
        // The first and the last day it may be: a job of one day, and a last day of today.
        assert_eq!(out(Some(hired), None), Ok(day(2)));
        assert_eq!(out(Some(today), None), Ok(day(21)));
        let before = first_day_out(Some(day(1)), None, day(2), today, false).unwrap_err();
        assert!(before.contains("before the first day"), "{before}");
        for refused in [out(Some(day(21)), None), out(None, Some(day(21)))] {
            assert!(refused.unwrap_err().contains("still to come"));
        }
        // Somebody who never started was employed on no day, and their hire date may be in the future.
        for hire in [hired, day(25)] {
            assert_eq!(first_day_out(None, None, hire, today, true), Ok(hire));
        }
        // A day somebody states, or a leaver record gives, still stands.
        assert_eq!(
            first_day_out(Some(day(3)), None, hired, today, true),
            Ok(day(4))
        );
        assert!(first_day_out(Some(Date::MAX), None, hired, Date::MAX, false).is_err());
    }

    #[test]
    fn an_unstated_last_day_is_refused_when_time_is_recorded_after_it() {
        let day = |d| crate::dates::ymd(2026, 7, d).unwrap();
        assert_eq!(check_implied_last_day(day(11), None), Ok(()));
        assert_eq!(check_implied_last_day(day(11), Some(day(10))), Ok(()));
        for worked in [day(11), day(12)] {
            let refused = check_implied_last_day(day(11), Some(worked)).unwrap_err();
            assert!(refused.contains("state last_day"), "{refused}");
        }
    }

    #[test]
    fn only_terminated_and_retired_end_employment() {
        for status in tokens::WORKER_STATUSES {
            assert_eq!(
                is_ended(status),
                matches!(*status, "terminated" | "retired"),
                "{status}"
            );
        }
    }

    /// Every `(from, to)` pair in every table uses tokens from the
    /// matching vocabulary — a typo in a table is a test failure.
    #[test]
    fn tables_use_vocabulary_tokens_only() {
        type Case = (
            &'static [(&'static str, &'static str)],
            &'static [&'static str],
        );
        let cases: &[Case] = &[
            (WORKER, tokens::WORKER_STATUSES),
            (REQUISITION, tokens::REQUISITION_STATUSES),
            (APPLICATION, tokens::APPLICATION_STAGES),
            (LEAVE, tokens::LEAVE_STATUSES),
            (REVIEW, tokens::REVIEW_STATUSES),
            (PAYROLL, tokens::PAYROLL_STATUSES),
        ];
        for (table, vocab) in cases {
            for (from, to) in *table {
                assert!(tokens::is_token(vocab, from), "unknown token {from}");
                assert!(tokens::is_token(vocab, to), "unknown token {to}");
            }
        }
    }

    #[test]
    fn a_hire_needs_a_hiring_requisition_with_headcount_left() {
        for status in tokens::REQUISITION_STATUSES {
            let hiring = matches!(
                *status,
                "open" | "interviewing" | "evaluating" | "offer" | "accepted"
            );
            assert_eq!(check_hire(status, 1, 0).is_ok(), hiring, "{status}");
        }
        assert!(check_hire("open", 2, 1).is_ok());
        for hired in [2, 3] {
            let refused = check_hire("open", 2, hired).unwrap_err();
            assert!(
                refused.contains(&format!("{hired} hired of 2")),
                "{refused}"
            );
        }
    }

    /// The worker lifecycle: the happy path is legal, terminal states
    /// are terminal, and skips are refused.
    #[test]
    fn worker_matrix() {
        for (from, to) in [
            ("onboarding", "active"),
            ("active", "on_leave"),
            ("on_leave", "active"),
            ("active", "offboarding"),
            ("offboarding", "terminated"),
            ("offboarding", "retired"),
            ("offboarding", "active"), // notice taken back
        ] {
            assert!(permits(WORKER, from, to), "{from}->{to} must be legal");
        }
        for (from, to) in [
            ("onboarding", "on_leave"),
            ("active", "terminated"), // must pass through offboarding
            ("terminated", "active"),
            ("retired", "active"),
            ("active", "active"),
        ] {
            assert!(!permits(WORKER, from, to), "{from}->{to} must be illegal");
        }
    }

    /// Requisitions: cancel from any non-terminal state; `filled` and
    /// `cancelled` are terminal; a declined offer returns to
    /// interviewing.
    #[test]
    fn requisition_matrix() {
        assert!(permits(REQUISITION, "draft", "open"));
        assert!(permits(REQUISITION, "offer", "interviewing"));
        assert!(permits(REQUISITION, "offer", "filled"));
        assert!(!permits(REQUISITION, "filled", "open"));
        assert!(!permits(REQUISITION, "cancelled", "open"));
        assert!(!permits(REQUISITION, "draft", "filled"));
    }

    /// Applications: reject/withdraw from every live stage; `hired`,
    /// `rejected`, `withdrawn` are terminal; no stage skipping.
    #[test]
    fn application_matrix() {
        for from in ["received", "screened", "interviewing", "offer"] {
            assert!(permits(APPLICATION, from, "rejected"));
            assert!(permits(APPLICATION, from, "withdrawn"));
        }
        assert!(permits(APPLICATION, "offer", "hired"));
        assert!(!permits(APPLICATION, "received", "offer"));
        assert!(!permits(APPLICATION, "hired", "rejected"));
        assert!(!permits(APPLICATION, "rejected", "screened"));
    }

    /// Leave: decisions only from `requested`; an approved request can
    /// still be cancelled; decisions are terminal otherwise.
    #[test]
    fn leave_matrix() {
        assert!(permits(LEAVE, "requested", "approved"));
        assert!(permits(LEAVE, "requested", "rejected"));
        assert!(permits(LEAVE, "approved", "cancelled"));
        assert!(!permits(LEAVE, "rejected", "approved"));
        assert!(!permits(LEAVE, "cancelled", "requested"));
        assert!(!permits(LEAVE, "approved", "rejected"));
    }

    /// Reviews: draft → submitted → calibrated → shared, with the
    /// calibration return-to-draft; `shared` is terminal.
    #[test]
    fn review_matrix() {
        assert!(permits(REVIEW, "draft", "submitted"));
        assert!(permits(REVIEW, "submitted", "draft"));
        assert!(permits(REVIEW, "calibrated", "shared"));
        assert!(!permits(REVIEW, "draft", "shared"));
        assert!(!permits(REVIEW, "shared", "draft"));
    }

    /// Payroll: draft ⇄ calculated, approve only from calculated, pay
    /// only from approved; `paid` is terminal; approved never returns
    /// to draft (immutability, WPM-R13).
    #[test]
    fn payroll_matrix() {
        assert!(permits(PAYROLL, "draft", "calculated"));
        assert!(permits(PAYROLL, "calculated", "draft"));
        assert!(permits(PAYROLL, "calculated", "approved"));
        assert!(permits(PAYROLL, "approved", "paid"));
        assert!(!permits(PAYROLL, "draft", "approved"));
        assert!(!permits(PAYROLL, "approved", "draft"));
        assert!(!permits(PAYROLL, "approved", "calculated"));
        assert!(!permits(PAYROLL, "paid", "draft"));
    }

    /// The `check` wrapper names the kind and the current state.
    #[test]
    fn check_message_names_kind_and_state() {
        let err = check("payroll run", PAYROLL, "approved", "draft").unwrap_err();
        assert!(err.contains("payroll run"));
        assert!(err.contains("approved"));
        assert!(check("payroll run", PAYROLL, "draft", "calculated").is_ok());
    }

    #[test]
    fn a_return_is_a_move_to_any_earlier_requisition_stage() {
        let stages = [
            "draft",
            "proposed",
            "funded",
            "open",
            "interviewing",
            "evaluating",
            "offer",
            "accepted",
            "filled",
        ];
        for (a, from) in stages.iter().enumerate() {
            for (b, to) in stages.iter().enumerate() {
                assert_eq!(is_requisition_return(from, to), b < a, "{from} to {to}");
            }
        }
    }
}
