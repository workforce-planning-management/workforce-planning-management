//! What a sign-in must show before its token is accepted (WPM-R269, WPM-T579), DB-free and clock-free.
//!
//! A buyer may need WPM itself to refuse a token that did not come from a multi-factor sign-in, and not only trust
//! the identity provider's own rule. The provider says how the person signed in through two standard claims: `amr`
//! (the methods used, RFC 8176, such as `mfa`, `otp`, `hwk`) and `acr` (the assurance class the sign-in reached, a name the
//! provider and the deployer agree). The setting lists the values that are enough; a token that shows none of them is
//! refused. Values are compared exactly, case included, as the claims are defined.
//!
//! The rule cannot know whether a provider tells the truth, or what a provider means by a value: `mfa` from one
//! provider and `acr` `2` from another are the deployer's to check against that provider's documents.

/// What a token must show: any one of the listed `amr` values, or any one of the listed `acr` values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requirement {
    amr: Vec<String>,
    acr: Vec<String>,
}

/// The longest setting read; a longer one is a mistake, not a requirement.
const MAX_SETTING_BYTES: usize = 2_000;

/// Read the setting: entries separated by commas, each `amr:VALUE` or `acr:VALUE` (an `acr` value may itself hold
/// colons, as a URN does). Unset or blank is no requirement.
///
/// # Errors
///
/// An entry that is not `amr:` or `acr:`, an empty value, a value with white space or a control character in it, or a
/// setting too long to be one. A setting that does not read is never taken as "no requirement": the caller stops.
pub fn parse(setting: Option<&str>) -> Result<Option<Requirement>, String> {
    let Some(setting) = setting.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if setting.len() > MAX_SETTING_BYTES {
        return Err("the authentication context setting is too long".to_string());
    }
    let mut requirement = Requirement {
        amr: Vec::new(),
        acr: Vec::new(),
    };
    for entry in setting.split(',') {
        let entry = entry.trim();
        let (kind, value) = entry
            .split_once(':')
            .ok_or_else(|| format!("`{entry}` is not amr:VALUE or acr:VALUE"))?;
        if value.is_empty() || value.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(format!(
                "`{entry}` has no value, or a value with a space in it"
            ));
        }
        let list = match kind {
            "amr" => &mut requirement.amr,
            "acr" => &mut requirement.acr,
            _ => return Err(format!("`{entry}` is not amr:VALUE or acr:VALUE")),
        };
        if !list.iter().any(|held| held == value) {
            list.push(value.to_string());
        }
    }
    Ok(Some(requirement))
}

impl Requirement {
    /// A requirement nothing meets: what a setting that did not read becomes if it is ever asked, so a mistake refuses
    /// every token and never admits one.
    #[must_use]
    pub const fn unsatisfiable() -> Self {
        Self {
            amr: Vec::new(),
            acr: Vec::new(),
        }
    }

    /// Whether a token showing these `amr` values and this `acr` meets the requirement. A token that shows neither
    /// claim meets nothing: an absent claim is unknown, never "enough".
    #[must_use]
    pub fn satisfied_by(&self, amr: &[String], acr: Option<&str>) -> bool {
        amr.iter().any(|shown| self.amr.contains(shown))
            || acr.is_some_and(|shown| self.acr.iter().any(|wanted| wanted == shown))
    }

    /// The requirement in words, for the refusal and the start-up log. It names the setting's values, never a token's.
    #[must_use]
    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        if !self.amr.is_empty() {
            parts.push(format!("an amr of {}", self.amr.join(" or ")));
        }
        if !self.acr.is_empty() {
            parts.push(format!("an acr of {}", self.acr.join(" or ")));
        }
        if parts.is_empty() {
            "a setting that could not be read, so nothing is accepted".to_string()
        } else {
            parts.join(", or ")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(values: &[&str]) -> Vec<String> {
        values.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn unset_or_blank_is_no_requirement() {
        assert_eq!(parse(None), Ok(None));
        assert_eq!(parse(Some("")), Ok(None));
        assert_eq!(parse(Some("   ")), Ok(None));
    }

    #[test]
    fn a_setting_that_does_not_read_is_an_error_never_no_requirement() {
        for bad in [
            "mfa",
            "amr",
            "amr:",
            "acr:",
            "amr:mfa,",
            ",amr:mfa",
            "amr:mfa,,acr:2",
            "mfa:amr",
            "AMR:mfa",
            "amr:m fa",
            "amr:mfa;acr:2 extra",
            "amr=mfa",
            "amr:mfa\u{0}",
        ] {
            assert!(parse(Some(bad)).is_err(), "{bad:?} must not read");
        }
        assert!(parse(Some(&"amr:x,".repeat(500))).is_err(), "too long");
    }

    #[test]
    fn a_setting_of_the_greatest_length_is_read_and_a_longer_one_is_not() {
        // One well-formed entry, so only its length can refuse it.
        let of_length = |bytes: usize| format!("acr:{}", "x".repeat(bytes - "acr:".len()));
        assert!(parse(Some(&of_length(MAX_SETTING_BYTES))).is_ok());
        assert!(parse(Some(&of_length(MAX_SETTING_BYTES + 1))).is_err());
        assert!(parse(Some(&of_length(MAX_SETTING_BYTES + 2))).is_err());
    }

    #[test]
    fn any_listed_amr_or_any_listed_acr_is_enough() {
        let requirement = parse(Some(" amr:mfa , amr:hwk, acr:urn:example:loa:2 , amr:mfa "))
            .unwrap()
            .unwrap();
        assert!(requirement.satisfied_by(&shown(&["pwd", "mfa"]), None));
        assert!(requirement.satisfied_by(&shown(&["hwk"]), Some("0")));
        assert!(requirement.satisfied_by(&[], Some("urn:example:loa:2")));
        assert!(requirement.satisfied_by(&shown(&["pwd"]), Some("urn:example:loa:2")));
        // Password only, another class, a longer or shorter value, another case: not enough.
        assert!(!requirement.satisfied_by(&shown(&["pwd"]), None));
        assert!(!requirement.satisfied_by(&shown(&["pwd"]), Some("urn:example:loa:1")));
        assert!(!requirement.satisfied_by(&shown(&["mfa2", "mf", "MFA", " mfa"]), None));
        assert!(!requirement.satisfied_by(&[], Some("urn:example:loa:22")));
        assert!(!requirement.satisfied_by(&[], Some("URN:EXAMPLE:LOA:2")));
        // A value of one claim is not read as the other's.
        assert!(!requirement.satisfied_by(&shown(&["urn:example:loa:2"]), Some("mfa")));
        assert_eq!(
            requirement.describe(),
            "an amr of mfa or hwk, or an acr of urn:example:loa:2"
        );
    }

    #[test]
    fn a_token_that_shows_neither_claim_meets_nothing() {
        let requirement = parse(Some("amr:mfa")).unwrap().unwrap();
        assert!(!requirement.satisfied_by(&[], None));
        assert!(!requirement.satisfied_by(&[], Some("")));
        assert!(!requirement.satisfied_by(&shown(&[""]), None));
        let acr_only = parse(Some("acr:2")).unwrap().unwrap();
        assert!(
            !acr_only.satisfied_by(&shown(&["mfa", "2"]), None),
            "amr is not acr"
        );
        assert!(acr_only.satisfied_by(&[], Some("2")));
        assert_eq!(acr_only.describe(), "an acr of 2");
    }

    #[test]
    fn the_unsatisfiable_requirement_admits_no_one() {
        let never = Requirement::unsatisfiable();
        assert!(!never.satisfied_by(&shown(&["mfa", "hwk", "otp"]), Some("2")));
        assert!(!never.satisfied_by(&[], None));
        assert!(never.describe().contains("nothing is accepted"));
    }
}
