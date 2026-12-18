//! One deployment, one database (WPM-R277, WPM-D220, WPM-T603), DB-free and clock-free.
//!
//! When each buyer has its own database, the only thing that links a running service to its database is the
//! connection string. A copied configuration or a typo then starts one buyer's service against another's database.
//! So a deployment has a name, the database it serves remembers that name, and a service whose name is not the
//! database's does not start. This module validates a name and decides what a start does; the service reads the
//! setting and the stored row, and acts.

/// What a name must be, in words. A refusal quotes this and never the value.
pub const NAME_RULE: &str = "a deployment name is 1 to 64 characters from lower-case letters, digits and hyphens, \
                             starting with a letter";

/// Whether a name is one: 1 to 64 characters from `a-z`, `0-9` and `-`, starting with a letter.
///
/// # Errors
///
/// [`NAME_RULE`], which does not quote the value.
pub fn validate_name(name: &str) -> Result<(), &'static str> {
    let mut characters = name.chars();
    let starts_with_a_letter = characters
        .next()
        .is_some_and(|first| first.is_ascii_lowercase());
    let rest_is_plain =
        characters.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if starts_with_a_letter && rest_is_plain && name.len() <= 64 {
        Ok(())
    } else {
        Err(NAME_RULE)
    }
}

/// What a start does, given the name the service is configured with and the name the database holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// The first start with a name against a database that has none: write the name, then start.
    Bind,
    /// The names are equal: start.
    Start,
    /// The names differ: this is another deployment's database. Do not start, and do not migrate.
    RefuseMismatch,
    /// The database is some deployment's and the service has no name, so it cannot show that it is that one. Do not
    /// start, in any environment.
    RefuseUnnamedOverBound,
    /// Production with no name, against a database with none: do not start, as without sign-in.
    RefuseUnnamedInProduction,
    /// No name anywhere, outside production: start, and say once that nothing ties this service to its database.
    Warn,
}

impl Decision {
    /// Whether the service may go on.
    #[must_use]
    pub const fn starts(self) -> bool {
        matches!(self, Self::Bind | Self::Start | Self::Warn)
    }
}

/// Decide a start. `configured` and `stored` are compared exactly: a name is not trimmed or folded here, since a
/// valid name has nothing to trim or fold, and a stored name that is not valid is still not the configured one.
#[must_use]
pub fn decide(configured: Option<&str>, stored: Option<&str>, production: bool) -> Decision {
    match (configured, stored) {
        (Some(_), None) => Decision::Bind,
        (Some(mine), Some(held)) if mine == held => Decision::Start,
        (Some(_), Some(_)) => Decision::RefuseMismatch,
        (None, Some(_)) => Decision::RefuseUnnamedOverBound,
        (None, None) if production => Decision::RefuseUnnamedInProduction,
        (None, None) => Decision::Warn,
    }
}

/// Whether a rename may rewrite the stored name: only when `from` is exactly what the database holds, and `to` is a
/// name. A database with no name is bound by a first start, never by a rename.
///
/// # Errors
///
/// Why not, without quoting `from` or `to` when they are not names.
pub fn check_rename(stored: Option<&str>, from: &str, to: &str) -> Result<(), String> {
    validate_name(to).map_err(|rule| format!("--to: {rule}"))?;
    match stored {
        None => Err(
            "this database is bound to no deployment; the first start with a name binds it"
                .to_string(),
        ),
        Some(held) if held == from => Ok(()),
        Some(_) => {
            Err("--from is not the name this database is bound to; nothing was changed".to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_lower_case_letters_digits_and_hyphens_starting_with_a_letter() {
        let longest = format!("a{}", "b".repeat(63));
        for good in [
            "a",
            "acme-example",
            "health-board-01",
            "a1",
            "a-",
            "a--b",
            longest.as_str(),
        ] {
            assert_eq!(validate_name(good), Ok(()), "{good}");
        }
        let too_long = format!("a{}", "b".repeat(64));
        for bad in [
            "",
            " ",
            "1acme",
            "-acme",
            "Acme",
            "acme_example",
            "acme example",
            " acme",
            "acme ",
            "acme.example",
            "acme/example",
            "acmé",
            "acme\n",
            "postgres://user:secret@host/db",
            too_long.as_str(),
        ] {
            let rule = validate_name(bad).unwrap_err();
            assert!(
                bad.is_empty() || bad == " " || !rule.contains(bad),
                "the rule quotes {bad:?}"
            );
        }
    }

    #[test]
    fn every_case_of_a_start_is_decided() {
        use Decision::{
            Bind, RefuseMismatch, RefuseUnnamedInProduction, RefuseUnnamedOverBound, Start, Warn,
        };
        for production in [false, true] {
            assert_eq!(decide(Some("a"), None, production), Bind);
            assert_eq!(decide(Some("a"), Some("a"), production), Start);
            assert_eq!(decide(Some("a"), Some("b"), production), RefuseMismatch);
            assert_eq!(
                decide(Some("a"), Some("A"), production),
                RefuseMismatch,
                "exact"
            );
            assert_eq!(
                decide(Some("a"), Some("a "), production),
                RefuseMismatch,
                "exact"
            );
            assert_eq!(
                decide(Some("a"), Some(""), production),
                RefuseMismatch,
                "an empty stored name is a name"
            );
            assert_eq!(decide(None, Some("a"), production), RefuseUnnamedOverBound);
        }
        assert_eq!(decide(None, None, true), RefuseUnnamedInProduction);
        assert_eq!(decide(None, None, false), Warn);
        for (decision, starts) in [
            (Bind, true),
            (Start, true),
            (Warn, true),
            (RefuseMismatch, false),
            (RefuseUnnamedOverBound, false),
            (RefuseUnnamedInProduction, false),
        ] {
            assert_eq!(decision.starts(), starts, "{decision:?}");
        }
    }

    #[test]
    fn a_rename_needs_the_old_name_exactly_and_a_new_name_that_is_one() {
        assert_eq!(check_rename(Some("old"), "old", "new"), Ok(()));
        assert_eq!(
            check_rename(Some("old"), "old", "old"),
            Ok(()),
            "a rename to itself changes nothing and is allowed"
        );
        assert!(
            check_rename(Some("old"), "other", "new")
                .unwrap_err()
                .contains("--from")
        );
        assert!(check_rename(Some("old"), "OLD", "new").is_err());
        assert!(check_rename(Some("old"), "", "new").is_err());
        assert!(
            check_rename(None, "old", "new")
                .unwrap_err()
                .contains("no deployment")
        );
        assert!(
            check_rename(None, "", "new").is_err(),
            "an unbound database is not renamed into being bound"
        );
        let refused = check_rename(Some("old"), "old", "Not A Name").unwrap_err();
        assert!(
            refused.contains("--to") && !refused.contains("Not A Name"),
            "{refused}"
        );
    }
}
