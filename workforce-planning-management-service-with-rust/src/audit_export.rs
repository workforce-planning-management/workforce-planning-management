//! One audit entry as one line of JSON for a security monitoring system (WPM-R122).
//!
//! The line carries what a monitor needs to see who did what to which record and when, and to prove nothing was
//! removed (the chain hashes). It does **not** carry the `snapshot`: that holds record content (a department, a status,
//! sometimes more) and has no place in a second system with its own access rules.

use serde_json::json;

use crate::models::_entities::audit_logs::Model;

/// The entry as a JSON object followed by a newline.
///
/// Carries `support_grant_id` when recorded on a support read (WPM-R267, WPM-R271),
/// while never leaking `snapshot` itself and never recording an IP address (WPM-D218).
#[must_use]
pub fn line(entry: &Model) -> String {
    let mut obj = serde_json::Map::new();
    obj.insert("chain_seq".into(), json!(entry.chain_seq));
    obj.insert("at".into(), json!(entry.created_at.to_string()));
    obj.insert("entity".into(), json!(entry.entity));
    obj.insert("entity_pid".into(), json!(entry.entity_pid));
    obj.insert("action".into(), json!(entry.action));
    obj.insert("actor".into(), json!(entry.actor));
    obj.insert("prev_hash".into(), json!(entry.prev_hash));
    obj.insert("entry_hash".into(), json!(entry.entry_hash));
    if let Some(grant_id) = entry
        .snapshot
        .as_ref()
        .and_then(|s| s.get("support_grant_id"))
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        obj.insert("support_grant_id".into(), json!(grant_id));
    }
    let mut text = serde_json::Value::Object(obj).to_string();
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::Timestamp;

    fn entry() -> Model {
        Model {
            created_at: "2026-10-20T09:30:00+00:00"
                .parse::<Timestamp>()
                .unwrap()
                .into(),
            updated_at: "2026-10-20T09:30:00+00:00"
                .parse::<Timestamp>()
                .unwrap()
                .into(),
            id: 7,
            entity: "worker".into(),
            entity_pid: uuid::Uuid::nil(),
            action: "created".into(),
            actor: Some("user-1".into()),
            snapshot: Some(serde_json::json!({ "department": "secret-department" })),
            chain_seq: 3,
            prev_hash: "a".repeat(64),
            entry_hash: "b".repeat(64),
        }
    }

    #[test]
    fn a_line_is_one_json_object_ending_in_a_newline() {
        let text = line(&entry());
        assert!(text.ends_with('\n') && text.matches('\n').count() == 1);
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["chain_seq"], 3);
        assert_eq!(value["action"], "created");
        assert_eq!(value["actor"], "user-1");
        assert_eq!(value["at"], "2026-10-20T09:30:00Z");
    }

    #[test]
    fn the_snapshot_never_leaves() {
        let text = line(&entry());
        assert!(!text.contains("snapshot") && !text.contains("secret-department"));
    }

    #[test]
    fn a_missing_actor_is_null_not_an_empty_string() {
        let mut e = entry();
        e.actor = None;
        let value: serde_json::Value = serde_json::from_str(&line(&e)).unwrap();
        assert_eq!(value["actor"], serde_json::Value::Null);
    }

    /// The line is exactly the monitor's fields: a new column on the audit row
    /// does not leak into the export until someone adds it here on purpose.
    #[test]
    fn the_line_carries_exactly_the_agreed_keys() {
        let value: serde_json::Value = serde_json::from_str(&line(&entry())).unwrap();
        let mut keys: Vec<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "action",
                "actor",
                "at",
                "chain_seq",
                "entity",
                "entity_pid",
                "entry_hash",
                "prev_hash"
            ]
        );
        assert_eq!(value["entity_pid"], "00000000-0000-0000-0000-000000000000");
    }

    #[test]
    fn a_non_utc_time_is_written_as_the_same_instant_in_utc() {
        let mut e = entry();
        e.created_at = "2026-10-20T09:30:00+02:00"
            .parse::<Timestamp>()
            .unwrap()
            .into();
        let value: serde_json::Value = serde_json::from_str(&line(&e)).unwrap();
        assert_eq!(value["at"], "2026-10-20T07:30:00Z");
    }

    #[test]
    fn a_support_read_carries_its_grant_id_without_leaking_snapshot_content() {
        let mut e = entry();
        e.snapshot = Some(serde_json::json!({
            "support_grant_id": "11111111-2222-4333-8444-555555555555",
            "department": "secret-department",
            "ip": "203.0.113.10"
        }));
        let text = line(&e);
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            value["support_grant_id"],
            "11111111-2222-4333-8444-555555555555"
        );
        assert!(!text.contains("secret-department"));
        assert!(!text.contains("203.0.113.10"));
        assert!(!text.contains("snapshot"));
    }
}
