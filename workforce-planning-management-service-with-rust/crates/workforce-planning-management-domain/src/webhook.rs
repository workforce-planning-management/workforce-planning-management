//! Outbound webhooks (WPM-R151, WPM-D106), DB-free and clock-free. Spec: `spec/integrations.md`.
//!
//! An event leaves as a **reference**: its id, its kind, the URN of the record it is about and when it happened. Never a name,
//! a number, a date of birth or any other personal field; a subscriber that needs more reads it through the API under its own
//! access. A hire or an ending also carries `data`, exactly the handoff of [`crate::bridge::handoff_data`] (a `person:` and an
//! `organization:` reference and a date, with `from` and `to` for an ending), so a subscriber can tell *who* by reference (proposed
//! WPM-D145, consistent with WPM-D106 and WPM-D134). The body is signed with HMAC-SHA256 under a per-subscription secret that is held **by reference** (the name of an
//! environment variable), so the secret is never stored or returned.
use jiff::Timestamp;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// The events a subscriber may ask for: `(entity, kind)`. Anything else is not offered.
pub const KINDS: &[(&str, &str)] = &[
    ("worker", "worker_hired"),
    ("worker", "worker_activated"),
    ("worker", "worker_terminated"),
    ("worker", "worker_retired"),
    ("leave_request", "leave_approved"),
];

/// Whether an emitted event is one a subscriber may be told about.
#[must_use]
pub fn offered(entity: &str, kind: &str) -> bool {
    KINDS.iter().any(|(e, k)| *e == entity && *k == kind)
}

/// The kinds, as a subscriber names them.
#[must_use]
pub fn kind_names() -> Vec<&'static str> {
    KINDS.iter().map(|(_, k)| *k).collect()
}

/// The fields every payload has. Adding one is a decision (WPM-D106), and a test holds this list against the payload.
pub const PAYLOAD_FIELDS: [&str; 4] = ["id", "kind", "occurred_at", "subject"];

/// The fields of a payload that carries `data` (a hire or an ending, [`data_keys`]), sorted.
pub const PAYLOAD_FIELDS_WITH_DATA: [&str; 5] = ["data", "id", "kind", "occurred_at", "subject"];

/// The keys of a hire's `data`, sorted: [`crate::bridge::HANDOFF_KEYS`].
pub const HIRED_DATA_KEYS: [&str; 3] = crate::bridge::HANDOFF_KEYS;

/// The keys of an ending's `data`, sorted: the handoff and the status change.
pub const ENDED_DATA_KEYS: [&str; 5] = [
    "effective_on",
    "from",
    "organization_ref",
    "person_ref",
    "to",
];

/// The keys a kind's `data` holds, sorted; empty for a kind that carries no `data` (proposed WPM-D145).
#[must_use]
pub fn data_keys(kind: &str) -> &'static [&'static str] {
    match kind {
        "worker_hired" => &HIRED_DATA_KEYS,
        "worker_terminated" | "worker_retired" => &ENDED_DATA_KEYS,
        _ => &[],
    }
}

/// The top-level fields of a payload of this kind, sorted.
#[must_use]
pub fn payload_fields(kind: &str) -> &'static [&'static str] {
    if data_keys(kind).is_empty() {
        &PAYLOAD_FIELDS
    } else {
        &PAYLOAD_FIELDS_WITH_DATA
    }
}

/// What a delivery of this kind keeps of the event's data: exactly [`data_keys`], or nothing. A kind with no keys keeps nothing
/// whatever the event carried (a status change's `from` and `to` on an activation stay behind), and an event that lacks one of the
/// keys keeps nothing rather than a part, so a subscriber is never handed half a handoff.
#[must_use]
pub fn delivery_data(kind: &str, event_data: Option<&Value>) -> Option<Value> {
    let keys = data_keys(kind);
    let source = event_data?.as_object()?;
    if keys.is_empty() || !keys.iter().all(|k| source.contains_key(*k)) {
        return None;
    }
    Some(Value::Object(
        keys.iter()
            .map(|k| ((*k).to_string(), source[*k].clone()))
            .collect(),
    ))
}

/// The URN of the record an event is about.
#[must_use]
pub fn subject(entity: &str, pid: &str) -> String {
    format!("{entity}:{pid}")
}

/// The payload: a reference and a kind, and for a hire or an ending the handoff `data` the delivery kept ([`delivery_data`]). `data` is
/// sent only for a kind that carries it, so a stray value for another kind is dropped here too.
#[must_use]
pub fn payload(
    event_id: &str,
    kind: &str,
    subject: &str,
    occurred_at: Timestamp,
    data: Option<&Value>,
) -> Value {
    let mut body = json!({
        "id": event_id,
        "kind": kind,
        "subject": subject,
        "occurred_at": crate::dates::rfc3339_seconds(occurred_at),
    });
    if let (Some(data), Some(object)) = (delivery_data(kind, data), body.as_object_mut()) {
        object.insert("data".to_string(), data);
    }
    body
}

const BLOCK: usize = 64;

/// HMAC-SHA256 (RFC 2104).
#[must_use]
pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let hashed;
    let key = if key.len() > BLOCK {
        hashed = Sha256::digest(key);
        hashed.as_slice()
    } else {
        key
    };
    let mut k = [0_u8; BLOCK];
    for (slot, byte) in k.iter_mut().zip(key) {
        *slot = *byte;
    }
    let mut inner = Sha256::new();
    inner.update(k.map(|b| b ^ 0x36));
    inner.update(message);
    let mut outer = Sha256::new();
    outer.update(k.map(|b| b ^ 0x5c));
    outer.update(inner.finalize());
    outer.finalize().into()
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .flat_map(|b| [b >> 4_i32, b & 15])
        .filter_map(|nibble| char::from_digit(u32::from(nibble), 16))
        .collect()
}

/// The `X-WPM-Signature` header: `t=<unix seconds>,v1=<hex HMAC of "<t>.<body>">`. The timestamp is signed, so a captured
/// delivery cannot be replayed later without the subscriber noticing the age.
#[must_use]
pub fn signature(secret: &[u8], timestamp: i64, body: &[u8]) -> String {
    let mut signed = format!("{timestamp}.").into_bytes();
    signed.extend_from_slice(body);
    format!("t={timestamp},v1={}", hex(&hmac_sha256(secret, &signed)))
}

/// What a subscriber does with a delivery: check the signature and the age. Provided so the contract is tested from both ends.
#[must_use]
pub fn verify(secret: &[u8], header: &str, body: &[u8], now: i64, tolerance_seconds: i64) -> bool {
    let mut t = None;
    let mut v1 = None;
    for part in header.split(',') {
        match part.split_once('=') {
            Some(("t", v)) => t = v.parse::<i64>().ok(),
            Some(("v1", v)) => v1 = Some(v),
            _ => {}
        }
    }
    let (Some(t), Some(v1)) = (t, v1) else {
        return false;
    };
    // A negative tolerance admits nothing.
    let Ok(tolerance) = u64::try_from(tolerance_seconds) else {
        return false;
    };
    if now.abs_diff(t) > tolerance {
        return false;
    }
    let expected = signature(secret, t, body);
    let given = format!("t={t},v1={v1}");
    // Compared without stopping at the first difference.
    expected.len() == given.len()
        && expected
            .bytes()
            .zip(given.bytes())
            .fold(0_u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

/// How many tries a delivery gets before it is given up on.
pub const MAX_ATTEMPTS: i32 = 10;

/// Maximum number of given-up deliveries an administrator may select in one replay batch (WPM-R250, WPM-D198).
pub const MAX_REPLAY_BATCH: usize = 100;

/// Header carrying the replay correlation id when a given-up delivery is replayed (WPM-R250).
/// The original event id stays in the payload's `id` field.
pub const REPLAY_HEADER: &str = "x-wpm-replay";

/// The three outcomes of a single outbound send attempt (WPM-D197).
///
/// Anything WPM sends to another system (webhooks, SCIM) is classified into one of these three
/// outcomes before deciding whether to retry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryOutcome {
    /// The receiver accepted it (2xx). Complete.
    Accepted,
    /// The receiver rejected it permanently (e.g. 3xx, 400, 401, 403, 404, 410, 422). Never retried.
    Rejected,
    /// Transient failure (no response, timeout, 408, 429, or 5xx). Retried with a limit.
    Deferred,
}

/// Classify a single HTTP send attempt (`None` when the request did not complete) into
/// [`DeliveryOutcome`] (WPM-D197).
#[must_use]
pub const fn classify_http_status(status: Option<u16>) -> DeliveryOutcome {
    match status {
        Some(200..=299) => DeliveryOutcome::Accepted,
        None | Some(408 | 429 | 500..=599) => DeliveryOutcome::Deferred,
        Some(_) => DeliveryOutcome::Rejected,
    }
}

/// What happens to a delivery after an attempt (WPM-R249, WPM-D197).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Disposition {
    /// Complete: the receiver accepted the delivery.
    Accepted,
    /// Deferred with retries remaining: try again after this many seconds.
    Retry(i64),
    /// Rejected permanently by the receiver (or subscription off): not retried.
    Rejected,
    /// Deferred delivery that ran out of retries (`attempts >= MAX_ATTEMPTS`): given up,
    /// never shown as delivered, and eligible for administrator-chosen batch replay.
    GivenUp,
}

/// Decide the [`Disposition`] from the HTTP status (`None` when the request did not complete)
/// and the number of attempts made so far, this one included (WPM-R249, WPM-D197).
#[must_use]
pub fn classify_attempt(status: Option<u16>, attempts: i32) -> Disposition {
    match classify_http_status(status) {
        DeliveryOutcome::Accepted => Disposition::Accepted,
        DeliveryOutcome::Rejected => Disposition::Rejected,
        DeliveryOutcome::Deferred if attempts < MAX_ATTEMPTS => {
            Disposition::Retry(crate::scim::backoff_seconds(
                attempts
                    .checked_sub(1)
                    .and_then(|n| u32::try_from(n).ok())
                    .unwrap_or(0),
            ))
        }
        DeliveryOutcome::Deferred => Disposition::GivenUp,
    }
}

/// What happens after an attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// Done.
    Delivered,
    /// Try again after this many seconds.
    Retry(i64),
    /// Stop: the subscriber refused it, or the tries are used up.
    GiveUp,
}

/// Decide from the HTTP status (`None` when the request did not complete) and the number of attempts made so far, this one
/// included. A 2xx is delivered; a network failure, 408, 429 and 5xx are retried with back-off; any other answer is the
/// subscriber saying no and is not repeated.
#[must_use]
pub fn after_attempt(status: Option<u16>, attempts: i32) -> Next {
    match classify_attempt(status, attempts) {
        Disposition::Accepted => Next::Delivered,
        Disposition::Retry(wait) => Next::Retry(wait),
        Disposition::Rejected | Disposition::GivenUp => Next::GiveUp,
    }
}

/// How an administrator-chosen replay batch treats one selected delivery (WPM-R250, WPM-D198).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplayDecision {
    /// Currently given up: re-queue for delivery with the original event id and a new replay id.
    Queue,
    /// Already delivered: skip idempotently so re-running a replay batch is safe.
    AlreadyDelivered,
    /// Already queued for delivery: skip idempotently so re-running a replay batch is safe.
    AlreadyPending,
    /// Not eligible for replay (for example, permanently rejected).
    NotEligible,
}

/// Decide how a replay request treats a delivery in `status` (WPM-R250, WPM-D198).
#[must_use]
pub fn replay_decision(status: &str) -> ReplayDecision {
    match status {
        "given_up" => ReplayDecision::Queue,
        "delivered" => ReplayDecision::AlreadyDelivered,
        "pending" => ReplayDecision::AlreadyPending,
        _ => ReplayDecision::NotEligible,
    }
}

/// Check a batch of delivery ids chosen by an administrator for replay (WPM-R250, WPM-D198).
/// The administrator must name at least one delivery (never an automatic "replay all") and at
/// most [`MAX_REPLAY_BATCH`], with no blank or duplicate ids.
///
/// # Errors
///
/// A message naming what is wrong with the selection.
pub fn check_replay_batch(delivery_ids: &[String]) -> Result<(), String> {
    if delivery_ids.is_empty() {
        return Err("choose at least one given-up delivery to replay".to_string());
    }
    if delivery_ids.len() > MAX_REPLAY_BATCH {
        return Err(format!(
            "at most {MAX_REPLAY_BATCH} deliveries may be replayed in one batch"
        ));
    }
    if delivery_ids.iter().any(|id| id.trim().is_empty()) {
        return Err("delivery ids may not be blank".to_string());
    }
    let mut seen: Vec<&str> = delivery_ids.iter().map(String::as_str).collect();
    seen.sort_unstable();
    seen.dedup();
    if seen.len() != delivery_ids.len() {
        return Err("delivery ids may not repeat in a replay batch".to_string());
    }
    Ok(())
}

/// Whether an IPv4 address points inside a private, loopback, link-local, CGNAT, unspecified, or broadcast range.
fn internal_v4(a: std::net::Ipv4Addr) -> bool {
    let [first, second, ..] = a.octets();
    let is_cgnat = first == 100 && (64..=127).contains(&second);
    a.is_loopback()
        || a.is_private()
        || a.is_link_local()
        || a.is_unspecified()
        || a.is_broadcast()
        || is_cgnat
}

/// Whether an IP address points inside a private, loopback, link-local, CGNAT, unspecified, unique-local,
/// broadcast, or IPv4-mapped internal range.
#[must_use]
pub fn is_internal_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(a) => internal_v4(a),
        std::net::IpAddr::V6(a) => {
            a.is_loopback()
                || a.is_unspecified()
                || (a.segments()[0] & 0xfe00) == 0xfc00
                || (a.segments()[0] & 0xffc0) == 0xfe80
                || a.to_ipv4_mapped().is_some_and(internal_v4)
        }
    }
}

/// Whether a host is an address literal that points inside a network: loopback, private, link-local, CGNAT, unspecified, unique-local, or IPv4-mapped IPv6 of any of those.
fn internal_literal(host: &str) -> bool {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    bare.parse::<std::net::IpAddr>().is_ok_and(is_internal_ip)
}

/// Check an endpoint: `https` to a host that is not an internal address literal, or `http` to this machine (a test or a local
/// bridge); no credentials, query or fragment in it (a secret in a URL is stored and logged).
///
/// # Errors
///
/// A message naming what is wrong.
pub fn check_url(url: &str) -> Result<String, String> {
    let url = url.trim();
    if url.contains(['?', '#', '@']) || url.chars().any(char::is_whitespace) {
        return Err("the endpoint has no credentials, query, fragment or spaces".to_string());
    }
    let (scheme, rest) = url.split_once("://").ok_or("the endpoint needs a scheme")?;
    let authority = rest.split('/').next().unwrap_or("");
    let host = if authority.starts_with('[') {
        authority
            .split_once(']')
            .map_or(authority, |(h, _)| h)
            .trim_start_matches('[')
    } else {
        authority.split(':').next().unwrap_or("")
    };
    let local = matches!(host, "localhost" | "127.0.0.1" | "::1");
    match scheme {
        "https" if !host.is_empty() && !internal_literal(host) => Ok(url.to_string()),
        "http" if local => Ok(url.to_string()),
        "https" => Err("the endpoint may not be an internal address".to_string()),
        _ => Err("the endpoint must be https (or http to this machine)".to_string()),
    }
}

/// A secret reference names an environment variable of a fixed shape, so a subscription can never point the service at
/// `DATABASE_URL` or any other setting.
///
/// # Errors
///
/// A message when the name is not of the form `WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_<NAME>`.
pub fn check_secret_ref(name: &str) -> Result<(), String> {
    const PREFIX: &str = "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_";
    let rest = name.strip_prefix(PREFIX).unwrap_or("");
    if !rest.is_empty()
        && rest.len() <= 60
        && rest
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    {
        Ok(())
    } else {
        Err(format!(
            "secret_ref is the name of an environment variable, {PREFIX}<NAME>, in capitals"
        ))
    }
}

/// Check a subscription's name and kinds.
///
/// # Errors
///
/// The problems found.
pub fn check_subscription(name: &str, kinds: &[String]) -> Result<(), Vec<String>> {
    let mut out = Vec::new();
    if !(1..=80).contains(&name.trim().chars().count()) {
        out.push("name is 1 to 80 characters".to_string());
    }
    if kinds.is_empty() {
        out.push("kinds needs at least one event kind".to_string());
    }
    let offered = kind_names();
    for k in kinds {
        if !offered.contains(&k.as_str()) {
            out.push(format!(
                "{k} is not an event kind offered; the kinds are {}",
                offered.join(", ")
            ));
        }
    }
    let mut seen = kinds.to_vec();
    seen.sort();
    seen.dedup();
    if seen.len() != kinds.len() {
        out.push("kinds has a repeat".to_string());
    }
    if out.is_empty() { Ok(()) } else { Err(out) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at() -> Timestamp {
        "2026-10-24T12:00:00Z".parse::<Timestamp>().unwrap()
    }

    #[test]
    fn hmac_matches_the_rfc_4231_vectors() {
        // Test case 1 and test case 6 (a key longer than the block).
        assert_eq!(
            hex(&hmac_sha256(&[0x0b; 20], b"Hi There")),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
        assert_eq!(
            hex(&hmac_sha256(
                &[0xaa; 131],
                b"Test Using Larger Than Block-Size Key - Hash Key First"
            )),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
        assert_eq!(
            hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    fn sorted_keys(v: &Value) -> Vec<&str> {
        let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        keys
    }

    /// What an ending event carries on the transport: the status change and the handoff, and here one field too many.
    fn ending_event_data() -> Value {
        json!({
            "from": "offboarding", "to": "terminated",
            "person_ref": "person:0c4f1e2a-0000-4000-8000-000000000001",
            "organization_ref": "organization:0c4f1e2a-0000-4000-8000-0000000000aa",
            "effective_on": "2026-10-30",
            "display_name": "Never Sent",
        })
    }

    #[test]
    fn a_payload_is_a_reference_and_a_kind_and_nothing_else() {
        let p = payload(
            "e1",
            "worker_activated",
            &subject("worker", "11111111-2222-4333-8444-555555555555"),
            at(),
            Some(&json!({ "from": "pending", "to": "active" })),
        );
        assert_eq!(
            sorted_keys(&p),
            PAYLOAD_FIELDS,
            "a new field is a decision, not an accident; an activation's from and to stay behind"
        );
        assert_eq!(p["subject"], "worker:11111111-2222-4333-8444-555555555555");
        assert_eq!(p["occurred_at"], "2026-10-24T12:00:00Z");
        let leave = payload("e2", "leave_approved", "leave_request:x", at(), None);
        assert_eq!(sorted_keys(&leave), PAYLOAD_FIELDS);
    }

    #[test]
    fn the_key_sets_are_pinned_per_kind() {
        assert_eq!(
            data_keys("worker_hired"),
            ["effective_on", "organization_ref", "person_ref"]
        );
        assert_eq!(data_keys("worker_hired"), crate::bridge::HANDOFF_KEYS);
        for kind in ["worker_terminated", "worker_retired"] {
            assert_eq!(
                data_keys(kind),
                [
                    "effective_on",
                    "from",
                    "organization_ref",
                    "person_ref",
                    "to"
                ]
            );
            assert_eq!(
                payload_fields(kind),
                ["data", "id", "kind", "occurred_at", "subject"]
            );
        }
        for kind in ["worker_activated", "leave_approved", "updated"] {
            assert_eq!(data_keys(kind), [] as [&str; 0]);
            assert_eq!(payload_fields(kind), PAYLOAD_FIELDS);
        }
        // Every offered kind is covered by one of the two shapes.
        for kind in kind_names() {
            assert!(
                payload_fields(kind) == PAYLOAD_FIELDS
                    || payload_fields(kind) == PAYLOAD_FIELDS_WITH_DATA
            );
        }
    }

    #[test]
    fn a_hire_and_an_ending_carry_exactly_the_handoff_and_nothing_else() {
        let handoff = crate::bridge::handoff_data(
            "person:0c4f1e2a-0000-4000-8000-000000000001",
            "organization:0c4f1e2a-0000-4000-8000-0000000000aa",
            crate::dates::ymd(2026, 10, 30).unwrap(),
        );
        let hired = payload("e1", "worker_hired", "worker:x", at(), Some(&handoff));
        assert_eq!(sorted_keys(&hired), PAYLOAD_FIELDS_WITH_DATA);
        assert_eq!(sorted_keys(&hired["data"]), HIRED_DATA_KEYS);
        assert_eq!(hired["data"], handoff);
        for kind in ["worker_terminated", "worker_retired"] {
            let ended = payload("e2", kind, "worker:x", at(), Some(&ending_event_data()));
            assert_eq!(sorted_keys(&ended), PAYLOAD_FIELDS_WITH_DATA);
            assert_eq!(
                sorted_keys(&ended["data"]),
                ENDED_DATA_KEYS,
                "the extra field is dropped"
            );
            assert!(!ended.to_string().contains("Never Sent"));
        }
    }

    #[test]
    fn half_a_handoff_is_not_sent() {
        assert_eq!(delivery_data("worker_hired", None), None);
        assert_eq!(
            delivery_data("worker_hired", Some(&json!({ "person_ref": "person:x" }))),
            None
        );
        assert_eq!(delivery_data("worker_hired", Some(&json!("text"))), None);
        let p = payload(
            "e1",
            "worker_hired",
            "worker:x",
            at(),
            Some(&json!({ "person_ref": "person:x" })),
        );
        assert_eq!(
            sorted_keys(&p),
            PAYLOAD_FIELDS,
            "no data rather than part of it"
        );
        assert_eq!(
            delivery_data("worker_activated", Some(&ending_event_data())),
            None,
            "not a kind that carries data"
        );
    }

    #[test]
    fn only_the_offered_events_are_offered() {
        assert!(offered("worker", "worker_hired"));
        assert!(offered("leave_request", "leave_approved"));
        assert!(
            !offered("worker", "updated"),
            "an update carries a changed field and is not offered"
        );
        assert!(!offered("payslip", "worker_hired"));
        assert!(!offered("leave_request", "leave_rejected"));
    }

    #[test]
    fn a_signature_verifies_and_fails_on_any_change() {
        let body = br#"{"kind":"worker_hired"}"#;
        let header = signature(b"s3cret", 1_800_000_000, body);
        assert!(header.starts_with("t=1800000000,v1="));
        assert!(verify(b"s3cret", &header, body, 1_800_000_010, 300));
        assert!(
            !verify(b"other", &header, body, 1_800_000_010, 300),
            "another secret"
        );
        assert!(
            !verify(
                b"s3cret",
                &header,
                br#"{"kind":"worker_fired"}"#,
                1_800_000_010,
                300
            ),
            "another body"
        );
        assert!(
            !verify(b"s3cret", &header, body, 1_800_000_400, 300),
            "too old"
        );
        assert!(
            !verify(b"s3cret", &header, body, 1_799_999_000, 300),
            "from the future"
        );
        assert!(
            !verify(b"s3cret", "v1=abc", body, 1_800_000_010, 300),
            "no timestamp"
        );
        assert!(!verify(b"s3cret", "garbage", body, 1_800_000_010, 300));
        let moved = header.replace("t=1800000000", "t=1800000100");
        assert!(
            !verify(b"s3cret", &moved, body, 1_800_000_100, 300),
            "the timestamp is signed"
        );
    }

    #[test]
    fn retries_back_off_and_a_refusal_is_not_repeated() {
        assert_eq!(after_attempt(Some(204), 1), Next::Delivered);
        assert_eq!(after_attempt(Some(503), 1), Next::Retry(60));
        assert_eq!(after_attempt(Some(503), 3), Next::Retry(240));
        assert_eq!(after_attempt(None, 2), Next::Retry(120));
        assert_eq!(after_attempt(Some(429), 1), Next::Retry(60));
        assert_eq!(after_attempt(Some(408), 1), Next::Retry(60));
        assert_eq!(after_attempt(Some(400), 1), Next::GiveUp);
        assert_eq!(after_attempt(Some(410), 1), Next::GiveUp);
        assert_eq!(
            after_attempt(Some(301), 1),
            Next::GiveUp,
            "redirects are not followed"
        );
        assert_eq!(
            after_attempt(Some(503), MAX_ATTEMPTS),
            Next::GiveUp,
            "the tries are used up"
        );
    }

    #[test]
    fn an_endpoint_is_https_and_not_inside_a_network() {
        assert!(check_url("https://hooks.example/wpm").is_ok());
        assert!(check_url("http://127.0.0.1:9000/hook").is_ok());
        assert!(check_url("http://localhost/hook").is_ok());
        for bad in [
            "http://hooks.example/wpm",
            "https://169.254.169.254/latest",
            "https://10.0.0.5/hook",
            "https://192.168.1.1/hook",
            "https://127.0.0.1/hook",
            "https://[::1]/hook",
            "https://[fd00::1]/hook",
            "https://0.0.0.0/hook",
            "https://user:pw@hooks.example/wpm",
            "https://hooks.example/wpm?token=abc",
            "https://hooks.example/wpm#frag",
            "https://hooks.example/a b",
            "hooks.example",
            "ftp://hooks.example",
            "https://",
        ] {
            assert!(check_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_secret_reference_cannot_name_another_setting() {
        assert!(check_secret_ref("WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_PAYROLL").is_ok());
        for bad in [
            "DATABASE_URL",
            "WORKFORCE_PLANNING_MANAGEMENT_SCIM_TOKEN",
            "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_",
            "wpm_webhook_secret_x",
            "WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_A-B",
            "",
            "PATH",
        ] {
            assert!(check_secret_ref(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_subscription_names_offered_kinds_once() {
        let ok = vec!["worker_hired".to_string(), "leave_approved".to_string()];
        assert!(check_subscription("Payroll", &ok).is_ok());
        assert!(check_subscription("", &ok).is_err());
        assert!(check_subscription("x", &[]).is_err());
        assert!(check_subscription("x", &["updated".to_string()]).is_err());
        assert!(
            check_subscription(
                "x",
                &["worker_hired".to_string(), "worker_hired".to_string()]
            )
            .is_err()
        );
    }

    #[test]
    fn broadcast_and_link_local_literals_are_internal() {
        assert!(internal_literal("255.255.255.255"));
        assert!(internal_literal("fe80::1"));
        assert!(internal_literal("100.64.0.1"));
        assert!(internal_literal("::ffff:127.0.0.1"));
        assert!(internal_literal("::ffff:169.254.169.254"));
        assert!(internal_literal("::ffff:10.0.0.1"));
        assert!(check_url("https://[::ffff:169.254.169.254]/latest").is_err());
        assert!(!internal_literal("93.184.216.34"));
    }

    #[test]
    fn a_negative_tolerance_admits_nothing_and_a_minimum_attempt_count_backs_off_least() {
        assert!(!verify(b"s", "t=1,v1=x", b"", 1, -1));
        assert!(!verify(b"s", "t=0,v1=x", b"", i64::MAX, i64::MAX - 1));
        assert_eq!(
            after_attempt(None, i32::MIN),
            Next::Retry(crate::scim::backoff_seconds(0))
        );
    }

    #[test]
    fn three_outcomes_distinguish_accepted_rejected_and_deferred_to_given_up() {
        // WPM-R249, WPM-D197: accepted, rejected (never retried), deferred (retried up to MAX_ATTEMPTS, then given up).
        assert_eq!(classify_http_status(Some(200)), DeliveryOutcome::Accepted);
        assert_eq!(classify_http_status(Some(204)), DeliveryOutcome::Accepted);
        assert_eq!(classify_http_status(Some(400)), DeliveryOutcome::Rejected);
        assert_eq!(classify_http_status(Some(401)), DeliveryOutcome::Rejected);
        assert_eq!(classify_http_status(Some(403)), DeliveryOutcome::Rejected);
        assert_eq!(classify_http_status(Some(404)), DeliveryOutcome::Rejected);
        assert_eq!(classify_http_status(Some(422)), DeliveryOutcome::Rejected);
        assert_eq!(classify_http_status(Some(302)), DeliveryOutcome::Rejected);
        assert_eq!(classify_http_status(Some(408)), DeliveryOutcome::Deferred);
        assert_eq!(classify_http_status(Some(429)), DeliveryOutcome::Deferred);
        assert_eq!(classify_http_status(Some(500)), DeliveryOutcome::Deferred);
        assert_eq!(classify_http_status(Some(503)), DeliveryOutcome::Deferred);
        assert_eq!(classify_http_status(None), DeliveryOutcome::Deferred);

        assert_eq!(classify_attempt(Some(200), 1), Disposition::Accepted);
        assert_eq!(classify_attempt(Some(400), 1), Disposition::Rejected);
        assert_eq!(classify_attempt(Some(422), 1), Disposition::Rejected);
        assert_eq!(classify_attempt(Some(503), 1), Disposition::Retry(60));
        assert_eq!(
            classify_attempt(Some(503), MAX_ATTEMPTS - 1),
            Disposition::Retry(crate::scim::backoff_seconds(8))
        );
        assert_eq!(
            classify_attempt(Some(503), MAX_ATTEMPTS),
            Disposition::GivenUp
        );
        assert_eq!(classify_attempt(None, MAX_ATTEMPTS), Disposition::GivenUp);
    }

    #[test]
    fn replay_batch_requires_explicit_selection_and_is_idempotent_by_status() {
        // WPM-R250, WPM-D198: administrator chooses the batch; re-running is safe; rejected is not replayed.
        assert!(check_replay_batch(&[]).is_err());
        assert!(check_replay_batch(&[" ".to_string()]).is_err());
        assert!(check_replay_batch(&["a".to_string(), "a".to_string()]).is_err());
        let too_many: Vec<String> = (0..=MAX_REPLAY_BATCH).map(|i| format!("id-{i}")).collect();
        assert!(check_replay_batch(&too_many).is_err());
        let valid: Vec<String> = (0..MAX_REPLAY_BATCH).map(|i| format!("id-{i}")).collect();
        assert!(check_replay_batch(&valid).is_ok());

        assert_eq!(replay_decision("given_up"), ReplayDecision::Queue);
        assert_eq!(
            replay_decision("delivered"),
            ReplayDecision::AlreadyDelivered
        );
        assert_eq!(replay_decision("pending"), ReplayDecision::AlreadyPending);
        assert_eq!(replay_decision("rejected"), ReplayDecision::NotEligible);
        assert_eq!(replay_decision("unknown"), ReplayDecision::NotEligible);
    }
}
