//! What a writer says they have read (WPM-D271). DB-free and clock-free.
//!
//! Two people write one record, so each write names the **revision** its writer read: a hash of the content itself, which no table
//! holds. A write that names another revision is refused, so nobody replaces, signs or agrees words they have not seen. Two readings
//! of the same content have the same revision, whichever order a store gives an object's keys in.

use serde_json::Value;
use sha2::{Digest, Sha256};

/// The revision of `content`: the SHA-256 of its canonical text, as 64 lower-case hex characters.
#[must_use]
pub fn of(content: &Value) -> String {
    let mut text = String::new();
    canonical(content, &mut text);
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::with_capacity(64), |mut s, b| {
            use std::fmt::Write;
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// JSON text with every object's keys in order.
fn canonical(value: &Value, out: &mut String) {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            entries.sort_by(|a, b| a.0.cmp(b.0));
            out.push('{');
            for (index, (key, item)) in entries.into_iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String(key.clone()).to_string());
                out.push(':');
                canonical(item, out);
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                canonical(item, out);
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// Whether the writer read what is there now.
///
/// # Errors
/// A sentence saying that it changed.
pub fn check(read: &str, current: &str) -> Result<(), &'static str> {
    if read == current {
        Ok(())
    } else {
        Err("this changed after you read it; read it again")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_same_content_has_one_revision_whatever_its_key_order() {
        let a: Value =
            serde_json::from_str(r#"{"b":[{"y":1,"x":null}],"a":"text"}"#).expect("json");
        let b: Value =
            serde_json::from_str(r#"{"a":"text","b":[{"x":null,"y":1}]}"#).expect("json");
        assert_eq!(of(&a), of(&b));
        assert_eq!(of(&a).len(), 64);
        assert!(
            of(&a)
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        );
    }

    #[test]
    fn any_change_is_another_revision() {
        let base = json!({ "summary": "a", "needs": ["x", "y"], "offered": null });
        for other in [
            json!({ "summary": "b", "needs": ["x", "y"], "offered": null }),
            json!({ "summary": "a", "needs": ["y", "x"], "offered": null }),
            json!({ "summary": "a", "needs": ["x,y"], "offered": null }),
            // An unknown is not a no, and a missing key is not an unknown.
            json!({ "summary": "a", "needs": ["x", "y"], "offered": false }),
            json!({ "summary": "a", "needs": ["x", "y"] }),
        ] {
            assert_ne!(of(&base), of(&other), "{other}");
        }
        // Text that looks like structure is still text.
        assert_ne!(
            of(&json!({ "a": "1\",\"b\":\"2" })),
            of(&json!({ "a": "1", "b": "2" }))
        );
    }

    #[test]
    fn the_canonical_text_is_json_with_its_keys_in_order() {
        let mut text = String::new();
        canonical(
            &json!({ "c": [1, "x", null], "a": { "z": true, "b": "\"" }, "b": [], "d": {} }),
            &mut text,
        );
        assert_eq!(
            text,
            r#"{"a":{"b":"\"","z":true},"b":[],"c":[1,"x",null],"d":{}}"#
        );
    }

    #[test]
    fn a_write_names_what_is_there_now() {
        let now = of(&json!({ "title": "x" }));
        assert_eq!(check(&now, &now), Ok(()));
        assert!(check(&of(&json!({ "title": "y" })), &now).is_err());
        assert!(check("", &now).is_err());
    }
}
