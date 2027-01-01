//! Payload validation → `422` (family convention). Bounded-input
//! rules (security invariant 3) plus the token vocabularies from
//! [`crate::rules::tokens`] and `EntityRef` URN shape checks.

use std::str::FromStr;

use entity_ref::{EntityRef, EntityType, ParseEntityRefError};

/// Maximum length of any free-text field (security invariant 3).
pub const MAX_TEXT_LEN: usize = 1024;
/// Maximum entries in any list field (e.g. deduction labels).
pub const MAX_ARRAY_LEN: usize = 256;
/// Maximum length of one list entry.
pub const MAX_ITEM_LEN: usize = 512;

/// Accumulates human-readable validation problems.
#[derive(Debug, Default)]
pub struct Problems(Vec<String>);

impl Problems {
    /// Start an empty problem list.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a problem.
    pub fn push(&mut self, problem: impl Into<String>) {
        self.0.push(problem.into());
    }

    /// `field` must be non-blank and within [`MAX_TEXT_LEN`].
    pub fn require_text(&mut self, field: &str, value: &str) {
        if value.trim().is_empty() {
            self.push(format!("{field} is required"));
        }
        self.cap_text(field, value);
    }

    /// `field`, when present, must be within [`MAX_TEXT_LEN`] Unicode scalar values.
    pub fn cap_text(&mut self, field: &str, value: &str) {
        if value.chars().nth(MAX_TEXT_LEN).is_some() {
            self.push(format!("{field} exceeds {MAX_TEXT_LEN} characters"));
        }
    }

    /// Optional variant of [`Self::cap_text`].
    pub fn cap_opt(&mut self, field: &str, value: Option<&str>) {
        if let Some(v) = value {
            self.cap_text(field, v);
        }
    }

    /// `field` must be a member of the closed token `set`.
    pub fn require_token(&mut self, field: &str, set: &[&str], value: &str) {
        if !crate::rules::tokens::is_token(set, value) {
            // The allowed values are said; what was sent is not repeated back.
            self.push(format!("{field} must be one of {set:?}"));
        }
    }

    /// Optional variant of [`Self::require_token`].
    pub fn token_opt(&mut self, field: &str, set: &[&str], value: Option<&str>) {
        if let Some(v) = value {
            self.require_token(field, set, v);
        }
    }

    /// `field` must be a well-formed `EntityRef` URN of `expected` type.
    pub fn require_ref(&mut self, field: &str, expected: EntityType, value: &str) {
        match EntityRef::from_str(value) {
            Ok(r) if r.entity_type == expected => {}
            Ok(r) => self.push(format!(
                "{field} must reference a {expected:?}, got {:?}",
                r.entity_type
            )),
            // Fixed text: the parser's error quotes what was sent, which may be a name or a note.
            Err(ParseEntityRefError::Malformed(_)) => {
                self.push(format!(
                    "{field} is not an EntityRef URN (`entity_type:uuid`)"
                ));
            }
            Err(ParseEntityRefError::UnknownType(_)) => {
                self.push(format!("{field} names an unknown entity type"));
            }
            Err(ParseEntityRefError::BadId(_)) => {
                self.push(format!("{field} does not end in a UUID"));
            }
        }
    }

    /// Optional variant of [`Self::require_ref`].
    pub fn ref_opt(&mut self, field: &str, expected: EntityType, value: Option<&str>) {
        if let Some(v) = value {
            self.require_ref(field, expected, v);
        }
    }

    /// `field` must be an ISO 4217 code in [`crate::rules::currency::MINOR_UNITS`], so the amount it
    /// goes with has a known minor unit (WPM-T400).
    pub fn require_currency(&mut self, field: &str, value: &str) {
        if let Err(reason) = crate::rules::currency::check(value) {
            self.push(format!("{field}: {reason}"));
        }
    }

    /// Optional variant of [`Self::require_currency`].
    pub fn currency_opt(&mut self, field: &str, value: Option<&str>) {
        if let Some(v) = value {
            self.require_currency(field, v);
        }
    }

    /// The figures of an employment, by one rule wherever a worker is created, hired or changed (WPM-R324): FTE from 1 to 100, a
    /// salary that is not negative, and a currency beside it. A figure left out is not judged.
    pub fn employment_figures(
        &mut self,
        fte_percent: Option<i32>,
        salary_minor: Option<i64>,
        salary_currency: Option<&str>,
    ) {
        if let Some(fte) = fte_percent
            && !(1_i32..=100_i32).contains(&fte)
        {
            self.push(format!("fte_percent {fte} out of range 1-100"));
        }
        if salary_minor.is_some_and(|s| s < 0) {
            self.push("salary_minor must be non-negative");
        }
        match salary_currency {
            Some(code) if !code.trim().is_empty() => {
                self.require_currency("salary_currency", code);
            }
            _ if salary_minor.is_some() => {
                self.push("salary_currency is required with salary_minor");
            }
            _ => {}
        }
    }

    /// A string list must respect the array and per-item caps, with no
    /// blank entries.
    pub fn cap_list(&mut self, field: &str, values: &[String]) {
        if values.len() > MAX_ARRAY_LEN {
            self.push(format!("{field} exceeds {MAX_ARRAY_LEN} entries"));
        }
        for v in values {
            if v.trim().is_empty() {
                self.push(format!("{field} entries must be non-blank"));
            }
            if v.chars().nth(MAX_ITEM_LEN).is_some() {
                self.push(format!("{field} entry exceeds {MAX_ITEM_LEN} characters"));
            }
        }
    }

    /// The collected problems (empty ⇒ valid).
    #[must_use]
    pub fn into_vec(self) -> Vec<String> {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn currency_rules() {
        let mut p = Problems::new();
        p.require_currency("currency", "HUF");
        p.currency_opt("salary_currency", Some("JPY"));
        p.currency_opt("salary_currency", None);
        assert_eq!(p.into_vec(), Vec::<String>::new());
        let mut p = Problems::new();
        p.require_currency("currency", "ZZZ");
        p.currency_opt("salary_currency", Some("jpy"));
        let v = p.into_vec();
        assert_eq!(v.len(), 2);
        assert!(v[0].starts_with("currency: ZZZ is not an ISO 4217"));
        assert!(v[1].starts_with("salary_currency: a currency is an ISO 4217 code"));
    }

    #[test]
    fn text_rules() {
        let mut p = Problems::new();
        p.require_text("name", "Ward 7");
        assert_eq!(p.into_vec().len(), 0);
        let mut p = Problems::new();
        p.require_text("name", "   ");
        p.cap_text("note", &"x".repeat(MAX_TEXT_LEN + 1));
        let v = p.into_vec();
        assert_eq!(v.len(), 2);
        assert!(v[0].contains("required"));
        assert!(v[1].contains("exceeds"));

        let mut p = Problems::new();
        p.cap_text("note", &"界".repeat(MAX_TEXT_LEN));
        p.cap_list("alerts", &[("界").repeat(MAX_ITEM_LEN)]);
        assert_eq!(p.into_vec(), Vec::<String>::new());

        let mut p = Problems::new();
        p.cap_text("note", &"界".repeat(MAX_TEXT_LEN + 1));
        p.cap_list("alerts", &[("界").repeat(MAX_ITEM_LEN + 1)]);
        let v = p.into_vec();
        assert_eq!(v.len(), 2);
        assert!(v[0].contains("1024 characters"));
        assert!(v[1].contains("512 characters"));
    }

    #[test]
    fn token_rules() {
        let mut p = Problems::new();
        p.require_token("status", crate::rules::tokens::WORKER_STATUSES, "active");
        p.token_opt("kind", crate::rules::tokens::LEAVE_KINDS, None);
        assert_eq!(p.into_vec().len(), 0);
        let mut p = Problems::new();
        p.require_token("status", crate::rules::tokens::WORKER_STATUSES, "hired");
        let refused = p.into_vec();
        assert_eq!(refused.len(), 1);
        assert!(
            refused[0].starts_with("status must be one of ["),
            "{refused:?}"
        );
        assert!(!refused[0].contains("hired"), "{refused:?}");
    }

    #[test]
    fn ref_rules() {
        let good = format!("person:{}", uuid::Uuid::new_v4());
        let mut p = Problems::new();
        p.require_ref("person_ref", EntityType::Person, &good);
        assert_eq!(p.into_vec().len(), 0);
        // Wrong type, malformed, and bad uuid each fail.
        let mut p = Problems::new();
        p.require_ref(
            "person_ref",
            EntityType::Person,
            &format!("worker:{}", uuid::Uuid::new_v4()),
        );
        p.require_ref("person_ref", EntityType::Person, "not-a-urn");
        p.require_ref("person_ref", EntityType::Person, "person:nope");
        assert_eq!(p.into_vec().len(), 3);
    }

    /// What was sent is not repeated back: a reference field may have been given a name or a note.
    #[test]
    fn a_bad_reference_is_not_repeated_back() {
        for sent in ["Jane Example", "jane:123", "person:Jane Example", ""] {
            let mut p = Problems::new();
            p.require_ref("person_ref", EntityType::Person, sent);
            let said = p.into_vec().join(" ");
            assert!(said.starts_with("person_ref "), "{said}");
            assert!(
                !said.contains("ane") && !said.contains("123"),
                "{sent}: {said}"
            );
        }
    }

    /// WPM-T37: `require_ref` exercises the wrong-type-detected branch for
    /// `Worker`, `Organization`, and `Course` too, not just `Person` — the
    /// controllers (`hr_core.rs`, `acquisition.rs`, `development.rs`,
    /// `payroll.rs`, `talent.rs`) pass all five accepted types, but this
    /// module's own tests previously only ever checked `Person`.
    #[test]
    fn ref_rules_wrong_type_worker_organization_and_course() {
        // Worker: a well-formed ref of the *wrong* type is rejected...
        let mut p = Problems::new();
        p.require_ref(
            "upstream_worker_ref",
            EntityType::Worker,
            &format!("person:{}", uuid::Uuid::new_v4()),
        );
        let v = p.into_vec();
        assert_eq!(v.len(), 1);
        assert!(v[0].contains("must reference a Worker"));
        // ...but the matching type is accepted.
        let mut p = Problems::new();
        p.require_ref(
            "upstream_worker_ref",
            EntityType::Worker,
            &format!("worker:{}", uuid::Uuid::new_v4()),
        );
        assert_eq!(p.into_vec().len(), 0);

        // Organization: same pattern.
        let mut p = Problems::new();
        p.require_ref(
            "employer_ref",
            EntityType::Organization,
            &format!("person:{}", uuid::Uuid::new_v4()),
        );
        let v = p.into_vec();
        assert_eq!(v.len(), 1);
        assert!(v[0].contains("must reference a Organization"));
        let mut p = Problems::new();
        p.require_ref(
            "employer_ref",
            EntityType::Organization,
            &format!("organization:{}", uuid::Uuid::new_v4()),
        );
        assert_eq!(p.into_vec().len(), 0);

        // Course: same pattern.
        let mut p = Problems::new();
        p.require_ref(
            "course_ref",
            EntityType::Course,
            &format!("person:{}", uuid::Uuid::new_v4()),
        );
        let v = p.into_vec();
        assert_eq!(v.len(), 1);
        assert!(v[0].contains("must reference a Course"));
        let mut p = Problems::new();
        p.require_ref(
            "course_ref",
            EntityType::Course,
            &format!("course:{}", uuid::Uuid::new_v4()),
        );
        assert_eq!(p.into_vec().len(), 0);
    }

    #[test]
    fn list_rules() {
        let mut p = Problems::new();
        p.cap_list("alerts", &["falls risk".to_string()]);
        assert_eq!(p.into_vec().len(), 0);
        let mut p = Problems::new();
        p.cap_list("alerts", &[String::new()]);
        assert_eq!(p.into_vec().len(), 1);
        let mut p = Problems::new();
        let too_many = vec!["ok".to_string(); MAX_ARRAY_LEN + 1];
        p.cap_list("alerts", &too_many);
        p.cap_list("alerts", &["x".repeat(MAX_ITEM_LEN + 1)]);
        let errs = p.into_vec();
        assert_eq!(errs.len(), 2);
        assert!(errs[0].contains("entries"));
        assert!(errs[1].contains("characters"));
    }

    #[test]
    fn optional_helpers_validate_when_present_and_skip_when_absent() {
        let mut p = Problems::new();
        p.cap_opt("note", None);
        p.cap_opt("note", Some("ok"));
        p.token_opt(
            "status",
            crate::rules::tokens::WORKER_STATUSES,
            Some("active"),
        );
        let good_person = format!("person:{}", uuid::Uuid::new_v4());
        p.ref_opt("person_ref", EntityType::Person, None);
        p.ref_opt("person_ref", EntityType::Person, Some(&good_person));
        assert_eq!(p.into_vec(), Vec::<String>::new());

        let mut p = Problems::new();
        p.cap_opt("note", Some(&"x".repeat(MAX_TEXT_LEN + 1)));
        p.token_opt(
            "status",
            crate::rules::tokens::WORKER_STATUSES,
            Some("bogus"),
        );
        p.ref_opt("person_ref", EntityType::Person, Some("not-a-urn"));
        assert_eq!(p.into_vec().len(), 3);
    }
}
