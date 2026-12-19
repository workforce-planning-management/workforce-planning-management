//! A deployment pinned to the organizations it serves (WPM-R268, WPM-D215, WPM-T578), DB-free and clock-free.
//!
//! One database can hold several organizations, which is right for one employer's group and wrong for two buyers. A
//! supplier who gives each buyer its own deployment sets `WORKFORCE_PLANNING_MANAGEMENT_ORGANIZATION_ALLOWLIST` to that
//! buyer's organizations, and the service then refuses anything that names another: a token, a request, or a database
//! that already holds another's rows. This module decides what "names another" means; the service applies it.
//!
//! The rule is deliberately blunt. It does not understand a request: it looks for anything shaped like an
//! organization reference (`organization:` and what follows) anywhere in it, and for any `organization_ref` field
//! whatever its value. A request that names an organization for any reason is judged.

use serde_json::Value;

/// The organizations a deployment serves, held in lower case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    organizations: Vec<String>,
}

/// What starts an organization reference.
const PREFIX: &str = "organization:";
/// The longest setting read.
const MAX_SETTING_BYTES: usize = 20_000;

/// Read the setting: organization references separated by commas, each `organization:` and a UUID. Unset or blank is
/// no pin.
///
/// # Errors
///
/// An entry that is not an organization reference, an empty entry, or a setting too long to be one. The message
/// names the rule and never the value. A setting that does not read is never taken as "no pin": the caller stops.
pub fn parse(setting: Option<&str>) -> Result<Option<Pin>, String> {
    const RULE: &str = "the organization allowlist is a comma-separated list of organization references, \
                        each `organization:` followed by a UUID";
    let Some(setting) = setting.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if setting.len() > MAX_SETTING_BYTES {
        return Err(RULE.to_string());
    }
    let mut organizations = Vec::new();
    for entry in setting.split(',') {
        let entry = entry.trim().to_ascii_lowercase();
        let id = entry.strip_prefix(PREFIX).ok_or_else(|| RULE.to_string())?;
        // The hyphenated form only, so the list reads as the references do everywhere else.
        if id.len() != 36 || uuid::Uuid::try_parse(id).is_err() {
            return Err(RULE.to_string());
        }
        if !organizations.contains(&entry) {
            organizations.push(entry);
        }
    }
    Ok(Some(Pin { organizations }))
}

/// Every organization reference a text mentions: `organization:` (in any case) and the run of letters, digits,
/// hyphens, underscores and dots after it. A reference need not be well formed to be found: a malformed one is
/// still the name of something that is not on the list.
#[must_use]
pub fn mentions(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    lower
        .match_indices(PREFIX)
        .filter_map(|(start, _)| lower.get(start..))
        .filter_map(|from_prefix| from_prefix.strip_prefix(PREFIX))
        .map(|after| {
            let id: String = after
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                .collect();
            format!("{PREFIX}{id}")
        })
        .collect()
}

/// One hexadecimal digit's value.
fn hex(byte: u8) -> Option<u8> {
    char::from(byte)
        .to_digit(16)
        .and_then(|digit| u8::try_from(digit).ok())
}

/// The byte two hexadecimal digits write, or nothing when either is missing or is not one.
fn hex_pair(bytes: &mut std::str::Bytes<'_>) -> Option<u8> {
    let high = bytes.next().and_then(hex)?;
    let low = bytes.next().and_then(hex)?;
    high.checked_mul(16)?.checked_add(low)
}

/// A text with its percent-encoded bytes decoded (`%3A` to `:`) and `+` left alone, so a reference in a path or a
/// query is seen as the handler will see it. Bytes that are not text are replaced, never dropped.
#[must_use]
pub fn percent_decoded(text: &str) -> String {
    let mut bytes = text.bytes();
    let mut out = Vec::with_capacity(text.len());
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let mut ahead = bytes.clone();
            if let Some(decoded) = hex_pair(&mut ahead) {
                out.push(decoded);
                bytes = ahead;
                continue;
            }
        }
        out.push(byte);
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl Pin {
    /// The organizations served, in lower case, as the setting listed them.
    #[must_use]
    pub fn organizations(&self) -> &[String] {
        &self.organizations
    }

    /// Whether this deployment serves the organization. Compared without regard to case, since a UUID is written
    /// in either.
    #[must_use]
    pub fn serves(&self, organization_ref: &str) -> bool {
        let wanted = organization_ref.trim().to_ascii_lowercase();
        self.organizations.contains(&wanted)
    }

    /// Whether a text (a path, a query, a body that is not JSON) mentions an organization this deployment does not
    /// serve. The text is judged as written and again with its percent-encoding decoded, twice over, so a reference
    /// encoded once or twice is still seen.
    #[must_use]
    pub fn text_names_another(&self, text: &str) -> bool {
        let once = percent_decoded(text);
        let twice = percent_decoded(&once);
        [text, once.as_str(), twice.as_str()]
            .iter()
            .any(|form| mentions(form).iter().any(|found| !self.serves(found)))
    }

    /// Whether a JSON body names an organization this deployment does not serve: any string (or key) that mentions
    /// one, and any field whose name ends in `organization_ref` whose value is a string, or holds a string, that is not
    /// on the list, whatever its shape. `null` names nothing.
    #[must_use]
    pub fn json_names_another(&self, body: &Value) -> bool {
        self.json_walk(body, false)
    }

    fn json_walk(&self, value: &Value, is_organization_field: bool) -> bool {
        match value {
            Value::String(text) => {
                (is_organization_field && !self.serves(text)) || self.text_names_another(text)
            }
            Value::Array(items) => items
                .iter()
                .any(|item| self.json_walk(item, is_organization_field)),
            Value::Object(fields) => fields.iter().any(|(name, held)| {
                self.text_names_another(name)
                    || self.json_walk(
                        held,
                        is_organization_field
                            || name.to_ascii_lowercase().ends_with("organization_ref")
                            || name.to_ascii_lowercase().ends_with("organization_refs"),
                    )
            }),
            // A number or a boolean in an organization field is not a reference the service would store as one.
            Value::Null | Value::Bool(_) | Value::Number(_) => false,
        }
    }

    /// Whether a token's `organization_ref` values include one this deployment does not serve. A token that states no
    /// organization is not refused by this rule: its reach is decided by memberships, which live in the pinned
    /// database.
    #[must_use]
    pub fn token_names_another(&self, organization_refs: &[String]) -> bool {
        organization_refs.iter().any(|held| !self.serves(held))
    }
}

/// What a refusal says. It names the rule and no organization.
pub const REFUSAL: &str =
    "this deployment serves only the organizations it is pinned to, and the request names another";

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const A: &str = "organization:0c4f1e2a-0000-4000-8000-00000000000a";
    const B: &str = "organization:0c4f1e2a-0000-4000-8000-00000000000b";
    const OTHER: &str = "organization:0c4f1e2a-0000-4000-8000-0000000000ff";

    fn pin() -> Pin {
        parse(Some(&format!(" {A} , {} ,{A}", B.to_ascii_uppercase())))
            .unwrap()
            .unwrap()
    }

    #[test]
    fn unset_or_blank_is_no_pin() {
        assert_eq!(parse(None), Ok(None));
        assert_eq!(parse(Some("")), Ok(None));
        assert_eq!(parse(Some("  ")), Ok(None));
    }

    #[test]
    fn the_list_is_read_in_any_case_without_repeats() {
        assert_eq!(pin().organizations(), [A.to_string(), B.to_string()]);
    }

    #[test]
    fn a_setting_that_does_not_read_is_an_error_that_does_not_quote_it() {
        for bad in [
            "acme",
            "organization:",
            "organization:acme",
            "organization:0c4f1e2a00004000800000000000000a",
            "person:0c4f1e2a-0000-4000-8000-00000000000a",
            "0c4f1e2a-0000-4000-8000-00000000000a",
            "organization:0c4f1e2a-0000-4000-8000-00000000000a,",
            ",organization:0c4f1e2a-0000-4000-8000-00000000000a",
            "organization:0c4f1e2a-0000-4000-8000-00000000000a;organization:0c4f1e2a-0000-4000-8000-00000000000b",
            "organization:0c4f1e2a-0000-4000-8000-00000000000a organization:0c4f1e2a-0000-4000-8000-00000000000b",
            "*",
        ] {
            let message = parse(Some(bad)).unwrap_err();
            // The rule itself says `organization:`; any longer value must not appear in it.
            assert!(
                bad == "organization:" || !message.contains(bad),
                "{message} quotes the value"
            );
        }
        assert!(parse(Some(&format!("{A},").repeat(1_000))).is_err());
    }

    #[test]
    fn a_setting_of_the_greatest_length_is_read_and_one_byte_more_is_not() {
        // Spaces around an entry are allowed, so the length can be set exactly.
        let of_length = |bytes: usize| {
            let spaces = " ".repeat(bytes - A.len() - B.len() - 1);
            format!("{A},{spaces}{B}")
        };
        let longest = of_length(MAX_SETTING_BYTES);
        assert_eq!(longest.len(), MAX_SETTING_BYTES);
        assert_eq!(parse(Some(&longest)), Ok(Some(pin())));
        assert!(parse(Some(&of_length(MAX_SETTING_BYTES + 1))).is_err());
    }

    #[test]
    fn serving_is_by_exact_reference_in_any_case() {
        let pin = pin();
        assert!(pin.serves(A) && pin.serves(B) && pin.serves(&A.to_ascii_uppercase()));
        assert!(pin.serves(&format!(" {A} ")));
        for not in [
            OTHER,
            "",
            "organization:",
            &A[..A.len() - 1],
            &format!("{A}0"),
            &A["organization:".len()..],
            "person:0c4f1e2a-0000-4000-8000-00000000000a",
        ] {
            assert!(!pin.serves(not), "{not}");
        }
    }

    #[test]
    fn mentions_finds_every_reference_however_it_is_wrapped() {
        assert_eq!(
            mentions("nothing here, nor in an organization"),
            Vec::<String>::new()
        );
        assert_eq!(mentions(&format!("/api/organizations/{A}/settings")), [A]);
        assert_eq!(mentions(&format!("x={A}&y={OTHER}")), [A, OTHER]);
        assert_eq!(mentions(&format!("{A},{B}")), [A, B]);
        assert_eq!(mentions(&A.to_ascii_uppercase()), [A]);
        assert_eq!(
            mentions("organization:acme and ORGANIZATION:"),
            ["organization:acme", "organization:"]
        );
        assert_eq!(
            mentions("organization:organization:x"),
            ["organization:organization", "organization:x"]
        );
        assert_eq!(mentions("suborganization:née"), ["organization:n"]);
    }

    #[test]
    fn percent_decoding_reads_what_the_handler_will() {
        assert_eq!(percent_decoded("organization%3Aabc"), "organization:abc");
        assert_eq!(percent_decoded("organization%3aabc"), "organization:abc");
        assert_eq!(percent_decoded("a+b%20c"), "a+b c");
        assert_eq!(percent_decoded("100%"), "100%");
        assert_eq!(percent_decoded("%zz%4"), "%zz%4");
        assert_eq!(percent_decoded("%41"), "A");
        assert_eq!(percent_decoded("é%C3%A9"), "éé");
        assert_eq!(percent_decoded("%ff"), "\u{fffd}");
    }

    #[test]
    fn a_text_names_another_when_any_reference_in_it_is_off_the_list() {
        let pin = pin();
        assert!(!pin.text_names_another("/api/workers?limit=5"));
        assert!(!pin.text_names_another(&format!("/api/plans?organization={A}")));
        assert!(!pin.text_names_another(&format!(
            "/api/plans?organization={}",
            A.replace(':', "%3A")
        )));
        assert!(pin.text_names_another(&format!("/api/plans?organization={OTHER}")));
        assert!(pin.text_names_another(&format!(
            "/api/plans?organization={}",
            OTHER.replace(':', "%3A")
        )));
        assert!(pin.text_names_another(&format!(
            "/api/plans?organization={}",
            OTHER.replace(':', "%253A")
        )));
        assert!(pin.text_names_another(&format!(
            "/api/plans?organization={}",
            OTHER.replace('o', "%6F")
        )));
        assert!(
            pin.text_names_another(&format!("a={A}&b={OTHER}")),
            "one served does not excuse another"
        );
        assert!(
            pin.text_names_another("organization:acme"),
            "a malformed reference is still another's name"
        );
        assert!(
            pin.text_names_another(&format!("{A}0")),
            "a longer id is another id"
        );
        assert!(
            pin.text_names_another(&format!("worker_number,organization_ref\nE-1,{OTHER}\n")),
            "a CSV body"
        );
    }

    #[test]
    fn a_json_body_names_another_by_field_or_by_mention() {
        let pin = pin();
        for served in [
            json!({}),
            json!(null),
            json!({ "organization_ref": A, "display_name": "Test Worker" }),
            json!({ "organization_ref": null }),
            json!({ "parent_organization_ref": A, "child_organization_ref": B }),
            json!({ "organization_refs": [A, B] }),
            json!({ "items": [{ "organization_ref": A.to_ascii_uppercase() }] }),
            json!({ "note": "our organization is reorganizing", "organization_name": "Example Trust" }),
            json!({ "scope": format!("{A},{B}") }),
        ] {
            assert!(!pin.json_names_another(&served), "{served}");
        }
        for another in [
            json!({ "organization_ref": OTHER }),
            json!({ "organization_ref": "acme" }),
            json!({ "organization_ref": "" }),
            json!({ "ORGANIZATION_REF": OTHER }),
            json!({ "parent_organization_ref": A, "child_organization_ref": OTHER }),
            json!({ "organization_refs": [A, OTHER] }),
            json!({ "organization_ref": { "value": OTHER } }),
            json!({ "organization_ref": [[OTHER]] }),
            json!({ "items": [{ "deep": { "organization_ref": OTHER } }] }),
            json!({ "anything": OTHER }),
            json!({ "anything": format!("see {OTHER} for details") }),
            json!({ "scope": format!("{A},{OTHER}") }),
            json!([A, OTHER]),
            json!(OTHER),
            json!({ OTHER: true }),
            json!({ "encoded": OTHER.replace(':', "%3A") }),
        ] {
            assert!(pin.json_names_another(&another), "{another}");
        }
    }

    #[test]
    fn a_token_is_refused_when_any_of_its_organizations_is_off_the_list() {
        let pin = pin();
        let held = |values: &[&str]| values.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert!(
            !pin.token_names_another(&[]),
            "a token that states none is decided by memberships"
        );
        assert!(!pin.token_names_another(&held(&[A])));
        assert!(!pin.token_names_another(&held(&[A, B])));
        assert!(pin.token_names_another(&held(&[OTHER])));
        assert!(
            pin.token_names_another(&held(&[A, OTHER])),
            "one served does not excuse another"
        );
        assert!(pin.token_names_another(&held(&["acme"])));
        assert!(pin.token_names_another(&held(&[""])));
    }

    #[test]
    fn the_refusal_names_no_organization() {
        assert_eq!(mentions(REFUSAL), Vec::<String>::new());
    }
}
