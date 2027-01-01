//! **Support access grants** (WPM-R267, WPM-D214, WPM-T576): pure, database-free and clock-free.
//!
//! A supplier's support engineer has **no access to personal or operational records by default**.
//! Access requires a time-limited, scoped grant requested by the support engineer (with a reason
//! and ticket reference) and approved by a **buyer administrator** (never the requester, never a
//! supplier). Grants expire after at most 8 hours; opt-in break-glass self-grants expire after at
//! most 1 hour and require post-incident review by a buyer administrator.
//!
//! Sensitive categories (`pay`, `payslips`, `sickness_leave`, `adjustments`, `injury_record`,
//! `equality_data`, `review_content`) are excluded unless named explicitly one by one, and masked
//! fields remain masked unless `unmasked` is explicitly granted. An expired or revoked grant is
//! refused on the very next request.

use jiff::Timestamp;
use serde::Serialize;
use uuid::Uuid;

/// Maximum duration of a standard buyer-approved support grant: 8 hours (in seconds).
pub const MAX_GRANT_SECONDS: i64 = 8_i64 * 3_600_i64;
/// Maximum duration of a break-glass self-grant: 1 hour (in seconds).
pub const MAX_BREAK_GLASS_SECONDS: i64 = 3_600_i64;
/// Maximum length of a grant reason or ticket reference.
pub const MAX_TEXT_LEN: usize = 200_usize;

/// Sensitive categories that stay outside any grant unless named explicitly one by one (WPM-R267).
pub const SENSITIVE_CATEGORIES: &[&str] = &[
    "pay",
    "payslips",
    "sickness_leave",
    "adjustments",
    "injury_record",
    "equality_data",
    "review_content",
];

/// Lifecycle state of a support access grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GrantState {
    /// Requested by a support engineer; awaiting buyer administrator approval.
    Requested,
    /// Approved by a buyer administrator, scheduled to start in the future (`now < starts_at`).
    Approved,
    /// Currently active (`starts_at <= now < expires_at`) and not revoked.
    Live,
    /// Past its expiry (`now >= expires_at`); refused immediately on the next request.
    Expired,
    /// Explicitly ended by a buyer administrator; refused immediately.
    Revoked,
}

/// What a support grant permits reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantScope {
    /// Organization the grant covers (`organization:<uuid>`).
    pub organization_ref: String,
    /// Optional department filter; `None` covers all departments of the organization.
    pub department: Option<String>,
    /// Optional single record filter; `None` covers all matching records.
    pub record_pid: Option<Uuid>,
    /// Record kinds permitted (e.g. `worker`, `shift`, `requisition`). Must be non-empty.
    pub record_kinds: Vec<String>,
    /// Sensitive categories explicitly opted into, one by one. Empty by default.
    pub sensitive_categories: Vec<String>,
    /// Whether masked fields are unmasked. `false` by default.
    pub unmasked: bool,
}

/// A support access grant record evaluated against an injected clock `now`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    /// Unique identifier of the grant (written to every support read audit entry).
    pub pid: Uuid,
    /// Identity of the support engineer who requested access.
    pub requester: String,
    /// Identity of the buyer administrator who approved it (`None` while requested or break-glass).
    pub approver: Option<String>,
    /// Whether this grant was self-issued via break-glass.
    pub break_glass: bool,
    /// Buyer administrator who reviewed a break-glass grant afterwards (`None` while review is due).
    pub reviewed_by: Option<String>,
    /// Reason stated for the grant.
    pub reason: String,
    /// Ticket or incident reference.
    pub ticket_ref: String,
    /// Scope of records this grant covers.
    pub scope: GrantScope,
    /// When access begins (once approved or break-glass).
    pub starts_at: Option<Timestamp>,
    /// When access ends (exclusive: `now >= expires_at` is expired).
    pub expires_at: Option<Timestamp>,
    /// When a buyer administrator revoked the grant, if revoked.
    pub revoked_at: Option<Timestamp>,
}

/// One read request being checked against a support grant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadTarget<'a> {
    /// Organization of the target record.
    pub organization_ref: &'a str,
    /// Department of the target record, when known.
    pub department: Option<&'a str>,
    /// Record pid, when targeting a specific record.
    pub record_pid: Option<Uuid>,
    /// Record kind (e.g. `worker`, `leave_request`).
    pub record_kind: &'a str,
    /// Sensitive category accessed, if any (must be in `SENSITIVE_CATEGORIES`).
    pub sensitive_category: Option<&'a str>,
    /// Whether the caller asks for unmasked fields.
    pub wants_unmasked: bool,
}

/// Whether `category` is one of the named sensitive categories.
#[must_use]
pub fn is_sensitive_category(category: &str) -> bool {
    SENSITIVE_CATEGORIES.contains(&category)
}

/// Validate a grant request's fields and requested duration (up to 8 hours, or 1 hour for break-glass).
///
/// # Errors
/// Describes the first invalid field.
pub fn validate_request(
    requester: &str,
    reason: &str,
    ticket_ref: &str,
    scope: &GrantScope,
    duration_seconds: i64,
    break_glass: bool,
    break_glass_enabled: bool,
) -> Result<(), String> {
    if requester.trim().is_empty() {
        return Err("requester must not be blank".to_string());
    }
    let reason = reason.trim();
    if reason.is_empty() || reason.chars().count() > MAX_TEXT_LEN {
        return Err(format!(
            "reason is required and must be at most {MAX_TEXT_LEN} characters"
        ));
    }
    let ticket = ticket_ref.trim();
    if ticket.is_empty() || ticket.chars().count() > MAX_TEXT_LEN {
        return Err(format!(
            "ticket_ref is required and must be at most {MAX_TEXT_LEN} characters"
        ));
    }
    if !scope.organization_ref.starts_with("organization:")
        || scope.organization_ref.len() <= "organization:".len()
    {
        return Err("scope.organization_ref must be an organization EntityRef".to_string());
    }
    if scope.record_kinds.is_empty() || scope.record_kinds.iter().any(|k| k.trim().is_empty()) {
        return Err("scope.record_kinds must contain at least one non-blank kind".to_string());
    }
    for cat in &scope.sensitive_categories {
        if !is_sensitive_category(cat) {
            return Err(format!("unknown sensitive category: {cat}"));
        }
    }
    if break_glass && !break_glass_enabled {
        return Err("break-glass support access is disabled for this deployment".to_string());
    }
    let max = if break_glass {
        MAX_BREAK_GLASS_SECONDS
    } else {
        MAX_GRANT_SECONDS
    };
    if duration_seconds <= 0_i64 || duration_seconds > max {
        return Err(format!(
            "grant duration must be between 1 and {max} seconds"
        ));
    }
    Ok(())
}

/// Check whether `approver` may approve `grant` (must be a buyer administrator and must differ from requester).
///
/// # Errors
/// Explains why approval is refused.
pub fn check_approval(
    grant: &Grant,
    approver: &str,
    approver_is_buyer_admin: bool,
    approver_is_supplier: bool,
    now: Timestamp,
) -> Result<(), String> {
    if grant.break_glass {
        return Err(
            "a break-glass grant does not take pre-approval; record a post-incident review"
                .to_string(),
        );
    }
    if state_of(grant, now) != GrantState::Requested {
        return Err("only a requested grant may be approved".to_string());
    }
    if approver.trim().is_empty() {
        return Err("approver must not be blank".to_string());
    }
    if approver_is_supplier || !approver_is_buyer_admin {
        return Err("only a buyer administrator may approve a support access grant".to_string());
    }
    if approver.trim() == grant.requester.trim() {
        return Err("the approver must differ from the requester".to_string());
    }
    Ok(())
}

/// Check whether a buyer administrator may record a post-incident review on a break-glass grant.
///
/// # Errors
/// Explains why review is refused.
pub fn check_break_glass_review(
    grant: &Grant,
    reviewer: &str,
    reviewer_is_buyer_admin: bool,
    reviewer_is_supplier: bool,
) -> Result<(), String> {
    if !grant.break_glass {
        return Err("only break-glass grants require post-incident review".to_string());
    }
    if grant.reviewed_by.is_some() {
        return Err("this break-glass grant has already been reviewed".to_string());
    }
    if reviewer.trim().is_empty() || reviewer_is_supplier || !reviewer_is_buyer_admin {
        return Err("only a buyer administrator may review a break-glass grant".to_string());
    }
    if reviewer.trim() == grant.requester.trim() {
        return Err("the reviewer must differ from the requester".to_string());
    }
    Ok(())
}

/// Derive the lifecycle state of `grant` at instant `now`.
#[must_use]
pub fn state_of(grant: &Grant, now: Timestamp) -> GrantState {
    if grant.revoked_at.is_some() {
        return GrantState::Revoked;
    }
    let (Some(starts_at), Some(expires_at)) = (grant.starts_at, grant.expires_at) else {
        return GrantState::Requested;
    };
    if !grant.break_glass && grant.approver.is_none() {
        return GrantState::Requested;
    }
    if now < starts_at {
        GrantState::Approved
    } else if now < expires_at {
        GrantState::Live
    } else {
        GrantState::Expired
    }
}

/// Whether a break-glass grant still awaits post-incident review by a buyer administrator.
#[must_use]
pub const fn review_due(grant: &Grant) -> bool {
    grant.break_glass && grant.reviewed_by.is_none()
}

/// Evaluate whether `grant` authorises `target` at instant `now`.
///
/// # Errors
/// Returns a machine-readable refusal reason (`grant_not_live`, `organization_out_of_scope`,
/// `department_out_of_scope`, `record_out_of_scope`, `record_kind_out_of_scope`,
/// `sensitive_category_not_granted`, or `unmasked_not_granted`).
pub fn allows_read(
    grant: &Grant,
    target: &ReadTarget<'_>,
    now: Timestamp,
) -> Result<(), &'static str> {
    if state_of(grant, now) != GrantState::Live {
        return Err("grant_not_live");
    }
    if grant.scope.organization_ref != target.organization_ref {
        return Err("organization_out_of_scope");
    }
    if let Some(allowed_dept) = grant.scope.department.as_deref()
        && target.department != Some(allowed_dept)
    {
        return Err("department_out_of_scope");
    }
    if let Some(allowed_pid) = grant.scope.record_pid
        && target.record_pid != Some(allowed_pid)
    {
        return Err("record_out_of_scope");
    }
    if !grant
        .scope
        .record_kinds
        .iter()
        .any(|k| k == target.record_kind)
    {
        return Err("record_kind_out_of_scope");
    }
    if let Some(cat) = target.sensitive_category
        && !grant.scope.sensitive_categories.iter().any(|c| c == cat)
    {
        return Err("sensitive_category_not_granted");
    }
    if target.wants_unmasked && !grant.scope.unmasked {
        return Err("unmasked_not_granted");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(h: u32, m: u32) -> Timestamp {
        crate::dates::utc(2026, 6, 15, h, m, 0).unwrap()
    }

    fn base_scope() -> GrantScope {
        GrantScope {
            organization_ref: "organization:00000000-0000-4000-8000-0000000000aa".to_string(),
            department: Some("wards".to_string()),
            record_pid: None,
            record_kinds: vec!["worker".to_string(), "shift".to_string()],
            sensitive_categories: Vec::new(),
            unmasked: false,
        }
    }

    fn live_grant() -> Grant {
        Grant {
            pid: Uuid::from_u128(1),
            requester: "support:eng-1".to_string(),
            approver: Some("buyer:admin-1".to_string()),
            break_glass: false,
            reviewed_by: None,
            reason: "Investigate sync timeout".to_string(),
            ticket_ref: "INC-402".to_string(),
            scope: base_scope(),
            starts_at: Some(ts(9, 0)),
            expires_at: Some(ts(17, 0)),
            revoked_at: None,
        }
    }

    #[test]
    fn request_validation_enforces_caps_break_glass_and_sensitive_categories() {
        let scope = base_scope();
        assert!(
            validate_request(
                "sup-1",
                "triage",
                "INC-1",
                &scope,
                MAX_GRANT_SECONDS,
                false,
                false
            )
            .is_ok()
        );
        assert!(
            validate_request(
                "sup-1",
                "triage",
                "INC-1",
                &scope,
                MAX_GRANT_SECONDS + 1,
                false,
                false
            )
            .is_err()
        );
        assert!(validate_request("sup-1", "triage", "INC-1", &scope, 0, false, false).is_err());
        assert!(
            validate_request("sup-1", "triage", "INC-1", &scope, 1800, true, false).is_err(),
            "break-glass off by default"
        );
        assert!(
            validate_request(
                "sup-1",
                "triage",
                "INC-1",
                &scope,
                MAX_BREAK_GLASS_SECONDS,
                true,
                true
            )
            .is_ok()
        );
        assert!(
            validate_request(
                "sup-1",
                "triage",
                "INC-1",
                &scope,
                MAX_BREAK_GLASS_SECONDS + 1,
                true,
                true
            )
            .is_err()
        );

        let mut bad_cat = base_scope();
        bad_cat.sensitive_categories = vec!["everything".to_string()];
        assert!(
            validate_request("sup-1", "triage", "INC-1", &bad_cat, 3600, false, false).is_err()
        );

        let mut bad_org = base_scope();
        bad_org.organization_ref = "worker:123".to_string();
        assert!(
            validate_request("sup-1", "triage", "INC-1", &bad_org, 3600, false, false).is_err()
        );
    }

    #[test]
    fn approval_requires_distinct_buyer_admin_and_tracks_all_five_states() {
        let mut g = live_grant();
        g.approver = None;
        g.starts_at = None;
        g.expires_at = None;

        assert_eq!(state_of(&g, ts(8, 0)), GrantState::Requested);
        assert!(
            check_approval(&g, "support:eng-1", true, false, ts(8, 0)).is_err(),
            "cannot self-approve"
        );
        assert!(
            check_approval(&g, "supplier:admin", true, true, ts(8, 0)).is_err(),
            "supplier cannot approve"
        );
        assert!(
            check_approval(&g, "buyer:user", false, false, ts(8, 0)).is_err(),
            "non-admin cannot approve"
        );
        assert!(check_approval(&g, "buyer:admin-1", true, false, ts(8, 0)).is_ok());

        g.approver = Some("buyer:admin-1".to_string());
        g.starts_at = Some(ts(9, 0));
        g.expires_at = Some(ts(17, 0));
        assert_eq!(state_of(&g, ts(8, 59)), GrantState::Approved);
        assert_eq!(state_of(&g, ts(9, 0)), GrantState::Live);
        assert_eq!(state_of(&g, ts(16, 59)), GrantState::Live);
        assert_eq!(
            state_of(&g, ts(17, 0)),
            GrantState::Expired,
            "expiry boundary is immediate"
        );

        g.revoked_at = Some(ts(10, 0));
        assert_eq!(state_of(&g, ts(10, 1)), GrantState::Revoked);
    }

    #[test]
    fn scope_matching_enforces_org_department_record_kind_sensitive_categories_and_masking() {
        let mut g = live_grant();
        let target = ReadTarget {
            organization_ref: "organization:00000000-0000-4000-8000-0000000000aa",
            department: Some("wards"),
            record_pid: Some(Uuid::from_u128(42)),
            record_kind: "worker",
            sensitive_category: None,
            wants_unmasked: false,
        };
        assert_eq!(allows_read(&g, &target, ts(10, 0)), Ok(()));
        assert_eq!(allows_read(&g, &target, ts(17, 0)), Err("grant_not_live"));

        let wrong_org = ReadTarget {
            organization_ref: "organization:other",
            ..target
        };
        assert_eq!(
            allows_read(&g, &wrong_org, ts(10, 0)),
            Err("organization_out_of_scope")
        );

        let wrong_dept = ReadTarget {
            department: Some("finance"),
            ..target
        };
        assert_eq!(
            allows_read(&g, &wrong_dept, ts(10, 0)),
            Err("department_out_of_scope")
        );

        let wrong_kind = ReadTarget {
            record_kind: "payroll_run",
            ..target
        };
        assert_eq!(
            allows_read(&g, &wrong_kind, ts(10, 0)),
            Err("record_kind_out_of_scope")
        );

        let unmasked = ReadTarget {
            wants_unmasked: true,
            ..target
        };
        assert_eq!(
            allows_read(&g, &unmasked, ts(10, 0)),
            Err("unmasked_not_granted")
        );

        for &cat in SENSITIVE_CATEGORIES {
            let sens = ReadTarget {
                sensitive_category: Some(cat),
                ..target
            };
            assert_eq!(
                allows_read(&g, &sens, ts(10, 0)),
                Err("sensitive_category_not_granted"),
                "{cat}"
            );
        }

        // Naming one sensitive category grants only that one, not others.
        g.scope.sensitive_categories = vec!["pay".to_string()];
        g.scope.record_pid = Some(Uuid::from_u128(42));
        g.scope.unmasked = true;
        let pay_read = ReadTarget {
            sensitive_category: Some("pay"),
            wants_unmasked: true,
            ..target
        };
        assert_eq!(allows_read(&g, &pay_read, ts(10, 0)), Ok(()));
        let sick_read = ReadTarget {
            sensitive_category: Some("sickness_leave"),
            ..target
        };
        assert_eq!(
            allows_read(&g, &sick_read, ts(10, 0)),
            Err("sensitive_category_not_granted")
        );
        let other_rec = ReadTarget {
            record_pid: Some(Uuid::from_u128(99)),
            ..target
        };
        assert_eq!(
            allows_read(&g, &other_rec, ts(10, 0)),
            Err("record_out_of_scope")
        );
    }

    #[test]
    fn break_glass_is_live_without_pre_approval_and_requires_buyer_admin_review() {
        let mut g = live_grant();
        g.break_glass = true;
        g.approver = None;
        g.starts_at = Some(ts(10, 0));
        g.expires_at = Some(ts(11, 0));

        assert_eq!(state_of(&g, ts(10, 30)), GrantState::Live);
        assert!(review_due(&g));
        assert!(check_break_glass_review(&g, "support:eng-1", true, false).is_err());
        assert!(check_break_glass_review(&g, "supplier:admin", true, true).is_err());
        assert!(check_break_glass_review(&g, "buyer:admin-1", true, false).is_ok());

        g.reviewed_by = Some("buyer:admin-1".to_string());
        assert!(!review_due(&g));
        assert!(check_break_glass_review(&g, "buyer:admin-2", true, false).is_err());
    }

    #[test]
    fn each_blank_or_overlong_request_field_is_refused_by_name() {
        let scope = base_scope();
        let long = "x".repeat(MAX_TEXT_LEN + 1);
        let refused = |requester: &str, reason: &str, ticket: &str, scope: &GrantScope| {
            validate_request(requester, reason, ticket, scope, 60, false, false).unwrap_err()
        };
        assert!(refused(" ", "r", "t", &scope).contains("requester"));
        assert!(refused("s", " ", "t", &scope).contains("reason"));
        assert!(refused("s", &long, "t", &scope).contains("reason"));
        assert!(refused("s", "r", " ", &scope).contains("ticket_ref"));
        assert!(refused("s", "r", &long, &scope).contains("ticket_ref"));
        let mut no_kinds = base_scope();
        no_kinds.record_kinds = vec![" ".to_string()];
        assert!(refused("s", "r", "t", &no_kinds).contains("record_kinds"));
    }

    #[test]
    fn approval_and_review_are_refused_where_they_do_not_apply() {
        let mut requested = live_grant();
        requested.approver = None;
        // Dates without an approver do not make a grant live.
        assert_eq!(state_of(&requested, ts(10, 0)), GrantState::Requested);
        assert!(
            check_approval(&requested, " ", true, false, ts(10, 0))
                .unwrap_err()
                .contains("approver")
        );
        assert!(
            check_approval(&live_grant(), "buyer:admin-2", true, false, ts(10, 0))
                .unwrap_err()
                .contains("only a requested grant")
        );
        let mut urgent = live_grant();
        urgent.break_glass = true;
        assert!(
            check_approval(&urgent, "buyer:admin-2", true, false, ts(10, 0))
                .unwrap_err()
                .contains("break-glass")
        );
        assert!(
            check_break_glass_review(&live_grant(), "buyer:admin-2", true, false)
                .unwrap_err()
                .contains("only break-glass")
        );
    }

    #[test]
    fn a_request_at_the_limits_is_accepted_and_a_bare_organization_is_not() {
        assert_eq!(MAX_GRANT_SECONDS, 28_800);
        let longest = "x".repeat(MAX_TEXT_LEN);
        let mut scope = base_scope();
        scope.sensitive_categories = vec!["pay".to_string()];
        let check = |scope: &GrantScope, text: &str| {
            validate_request("sup-1", text, text, scope, 60, false, false)
        };
        assert_eq!(check(&scope, &longest), Ok(()));
        assert!(check(&scope, &format!("{longest}x")).is_err());
        for bad in [
            "organization:",
            "department:00000000-0000-4000-8000-0000000000aa",
        ] {
            scope.organization_ref = bad.to_string();
            assert!(check(&scope, "triage").is_err(), "{bad}");
        }
    }
}
