//! Closed token vocabularies for the string-typed domain columns.
//!
//! Each `const` slice is the closed set the validators accept; the
//! database stores the token verbatim (WPM-D2 keeps the schema plain
//! strings so a vocabulary can grow by data migration, not DDL).

/// Worker statuses (lifecycle in [`crate::lifecycle`]).
pub const WORKER_STATUSES: &[&str] = &[
    "onboarding",
    "active",
    "on_leave",
    "offboarding",
    "terminated",
    "retired",
];

/// Employment types.
pub const EMPLOYMENT_TYPES: &[&str] = &["permanent", "fixed_term", "contractor", "intern"];

/// Requisition statuses (WPM-R1, WPM-R292).
pub const REQUISITION_STATUSES: &[&str] = &[
    "draft",
    "proposed",
    "funded",
    "open",
    "interviewing",
    "evaluating",
    "offer",
    "accepted",
    "filled",
    "cancelled",
];

/// Candidate sources.
pub const CANDIDATE_SOURCES: &[&str] = &["web", "referral", "event", "import", "agency", "other"];

/// Application stages.
pub const APPLICATION_STAGES: &[&str] = &[
    "received",
    "screened",
    "interviewing",
    "offer",
    "hired",
    "rejected",
    "withdrawn",
];

/// Interview outcomes.
pub const INTERVIEW_OUTCOMES: &[&str] = &["pending", "advance", "reject"];

/// Onboarding item statuses.
pub const ONBOARDING_STATUSES: &[&str] = &["pending", "complete", "waived"];

/// Time entry kinds. Overtime is **derived** (WPM-R4); the `overtime`
/// kind exists for explicitly-agreed extra time.
pub const TIME_KINDS: &[&str] = &["regular", "overtime", "on_call"];

/// Time entry statuses.
pub const TIME_STATUSES: &[&str] = &["recorded", "approved"];

/// Leave kinds. Annual leave enforces the balance; sick may go
/// negative but is flagged (WPM-R5).
pub const LEAVE_KINDS: &[&str] = &[
    "annual",
    "public_holiday",
    "sick",
    "parental",
    "unpaid",
    "other",
];

/// Leave request statuses.
pub const LEAVE_STATUSES: &[&str] = &["requested", "approved", "rejected", "cancelled"];

/// Benefit plan kinds.
pub const BENEFIT_KINDS: &[&str] = &["health", "pension", "dental", "life", "wellness", "other"];

/// Review cycle statuses.
pub const CYCLE_STATUSES: &[&str] = &["open", "closed"];

/// Review statuses (lifecycle in [`crate::lifecycle`]).
pub const REVIEW_STATUSES: &[&str] = &["draft", "submitted", "calibrated", "shared"];

/// Goal statuses.
pub const GOAL_STATUSES: &[&str] = &["open", "met", "missed"];

/// Training enrollment statuses.
pub const TRAINING_STATUSES: &[&str] = &["enrolled", "in_progress", "completed", "failed"];

/// Succession readiness ratings.
pub const READINESS: &[&str] = &["ready_now", "ready_1y", "ready_2y"];

/// Payroll run statuses (lifecycle in [`crate::lifecycle`]).
pub const PAYROLL_STATUSES: &[&str] = &["draft", "calculated", "approved", "paid"];

/// Organization membership roles — covers both employment-linked
/// membership (paired with a `worker_pid`; ordinarily `member`) and
/// staff/admin-only privilege grants (no `worker_pid`) in one closed
/// vocabulary, so a role reliably maps to what it grants in
/// `rules::org_access`.
pub const ORGANIZATION_ROLES: &[&str] = &[
    "member",
    "hr_admin",
    "payroll_admin",
    "org_admin",
    "viewer",
    "partner",
    "resource_manager",
];

/// Whether `value` is a member of the closed set `set`.
#[must_use]
pub fn is_token(set: &[&str], value: &str) -> bool {
    set.contains(&value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn membership_is_exact_and_case_sensitive() {
        assert!(is_token(WORKER_STATUSES, "onboarding"));
        assert!(!is_token(WORKER_STATUSES, "Onboarding"));
        assert!(!is_token(WORKER_STATUSES, "hired"));
        assert!(is_token(LEAVE_KINDS, "sick"));
        assert!(!is_token(LEAVE_KINDS, ""));
        assert!(is_token(ORGANIZATION_ROLES, "org_admin"));
        assert!(!is_token(ORGANIZATION_ROLES, "Org_Admin"));
        assert!(!is_token(ORGANIZATION_ROLES, "superadmin"));
    }

    /// Every vocabulary is non-empty, has no repeats, and holds only lower-case
    /// `snake_case` tokens (the database stores them verbatim).
    #[test]
    fn every_vocabulary_is_a_clean_closed_set() {
        let all: &[(&str, &[&str])] = &[
            ("WORKER_STATUSES", WORKER_STATUSES),
            ("EMPLOYMENT_TYPES", EMPLOYMENT_TYPES),
            ("REQUISITION_STATUSES", REQUISITION_STATUSES),
            ("CANDIDATE_SOURCES", CANDIDATE_SOURCES),
            ("APPLICATION_STAGES", APPLICATION_STAGES),
            ("INTERVIEW_OUTCOMES", INTERVIEW_OUTCOMES),
            ("ONBOARDING_STATUSES", ONBOARDING_STATUSES),
            ("TIME_KINDS", TIME_KINDS),
            ("TIME_STATUSES", TIME_STATUSES),
            ("LEAVE_KINDS", LEAVE_KINDS),
            ("LEAVE_STATUSES", LEAVE_STATUSES),
            ("BENEFIT_KINDS", BENEFIT_KINDS),
            ("CYCLE_STATUSES", CYCLE_STATUSES),
            ("REVIEW_STATUSES", REVIEW_STATUSES),
            ("GOAL_STATUSES", GOAL_STATUSES),
            ("TRAINING_STATUSES", TRAINING_STATUSES),
            ("READINESS", READINESS),
            ("PAYROLL_STATUSES", PAYROLL_STATUSES),
            ("ORGANIZATION_ROLES", ORGANIZATION_ROLES),
        ];
        for (name, set) in all {
            assert!(!set.is_empty(), "{name} is empty");
            let mut seen = std::collections::BTreeSet::new();
            for token in *set {
                assert!(seen.insert(*token), "{name} repeats {token}");
                assert!(
                    !token.is_empty()
                        && token
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                    "{name}: {token:?} is not snake_case"
                );
            }
        }
    }

    #[test]
    fn a_token_is_not_matched_by_prefix_or_padding() {
        assert!(!is_token(WORKER_STATUSES, "activ"));
        assert!(!is_token(WORKER_STATUSES, "active "));
        assert!(!is_token(&[], "active"));
    }
}
