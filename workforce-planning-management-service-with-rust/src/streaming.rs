//! Event streaming — the canonical versioned [`Envelope`] behind the
//! transport seam (`agents/share/event-bus.md`).
//!
//! Every mutation emits one envelope. The transport is selected by
//! `WORKFORCE_PLANNING_MANAGEMENT_EVENT_TRANSPORT` (default `memory`):
//!
//! - `memory` — an in-process ring buffer ([`InMemoryPublisher`]),
//!   served by `GET /api/events/recent`. Lost on restart; Phase 1.
//! - `outbox` — a row in `event_outbox` written **on the caller's
//!   transaction** ([`crate::models::event_outbox::OutboxInsert`]), so
//!   no committed change lacks its event (Phase 2). A Phase-3 relay to
//!   Fluvio is roadmap, family-wide.
//!
//! Unlike the single-entity registries, WPM emits for several record
//! kinds, so `entity` and `kind` are `String`s: `worker` /
//! `requisition` / `application` / `leave_request` / `payroll_run` /
//! … × `created` / `updated` / `deleted` / `worker_hired` /
//! `worker_activated` / `worker_terminated` / `leave_approved` /
//! `payroll_run_calculated` / `review_shared` / … (the full kind list
//! is spec `audit.md`).

use crate::absent::AbsentIsEmpty as _;
use jiff::Timestamp;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::event_outbox::OutboxInsert;

/// Version stamp carried by every envelope.
pub const SCHEMA_VERSION: u32 = 1;

/// The canonical event envelope (`event-bus.md` §4).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Envelope {
    /// Consumer dedup key.
    pub event_id: Uuid,
    /// Envelope schema version ([`SCHEMA_VERSION`]).
    pub schema_version: u32,
    /// The record kind: `worker`, `requisition`, `payroll_run`, ….
    pub entity: String,
    /// The change kind: `created`, `bed_state_changed`, ….
    pub kind: String,
    /// The record's public id.
    pub pid: String,
    /// Process-local monotonic sequence.
    pub seq: u64,
    /// The acting user's pid, when a verified token was presented.
    pub actor: Option<String>,
    /// Human-oriented label (worker number, requisition title — already
    /// subject to masking rules at the read surface).
    pub name: String,
    /// Kind-specific detail (old/new state, edge fields, …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

/// The flat operator projection served by `/api/events/recent`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventView {
    /// The change kind token.
    pub kind: String,
    /// The record pid.
    pub pid: String,
    /// The envelope's display label.
    pub name: String,
    /// The envelope sequence.
    pub seq: u64,
}

impl From<&Envelope> for EventView {
    fn from(env: &Envelope) -> Self {
        Self {
            kind: env.kind.clone(),
            pid: env.pid.clone(),
            name: env.name.clone(),
            seq: env.seq,
        }
    }
}

/// Ring-buffer capacity of the in-memory publisher.
const MEMORY_CAPACITY: usize = 1024;

/// The in-process ring buffer (Phase 1 transport).
struct InMemoryPublisher {
    events: Mutex<Vec<Envelope>>,
}

/// Process-wide publisher + sequence counter.
static PUBLISHER: OnceLock<InMemoryPublisher> = OnceLock::new();
static SEQ: AtomicU64 = AtomicU64::new(0);

fn publisher() -> &'static InMemoryPublisher {
    PUBLISHER.get_or_init(|| InMemoryPublisher {
        events: Mutex::new(Vec::new()),
    })
}

/// Next process-local sequence number.
fn next_seq() -> u64 {
    SEQ.fetch_add(1, Ordering::Relaxed)
}

/// Build an envelope (fresh `event_id` + next `seq`).
#[must_use]
pub fn envelope(
    entity: &str,
    kind: &str,
    pid: &str,
    name: &str,
    actor: Option<&str>,
    data: Option<serde_json::Value>,
) -> Envelope {
    Envelope {
        event_id: Uuid::new_v4(),
        schema_version: SCHEMA_VERSION,
        entity: entity.to_string(),
        kind: kind.to_string(),
        pid: pid.to_string(),
        seq: next_seq(),
        actor: actor.map(ToString::to_string),
        name: name.to_string(),
        data,
    }
}

/// The selected event transport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventTransport {
    /// In-process ring buffer (default).
    Memory,
    /// Transactional `event_outbox` rows.
    Outbox,
}

impl EventTransport {
    /// Parse a transport token, in any case; empty is the default, `Memory`.
    ///
    /// # Errors
    ///
    /// A word that is neither: taken for `memory` it would lose the events at a restart, and nobody would know (WPM-T823).
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "" | "memory" => Ok(Self::Memory),
            "outbox" => Ok(Self::Outbox),
            other => Err(format!(
                "WORKFORCE_PLANNING_MANAGEMENT_EVENT_TRANSPORT is `memory` or `outbox`, not `{other}`"
            )),
        }
    }

    /// The transport the environment asks for.
    ///
    /// # Errors
    ///
    /// As [`Self::parse`]. The service does not start on it.
    pub fn from_env() -> Result<Self, String> {
        Self::parse(
            &crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_EVENT_TRANSPORT").or_empty(),
        )
    }

    /// Whether this transport writes outbox rows.
    #[must_use]
    pub const fn is_outbox(self) -> bool {
        matches!(self, Self::Outbox)
    }
}

/// The process-wide transport, read once from
/// `WORKFORCE_PLANNING_MANAGEMENT_EVENT_TRANSPORT` (default `memory`).
#[must_use]
pub fn transport() -> EventTransport {
    static TRANSPORT: OnceLock<EventTransport> = OnceLock::new();
    // An unknown word stopped the service at its start (`App`); a task that got this far keeps its events in the safer place.
    *TRANSPORT.get_or_init(|| EventTransport::from_env().unwrap_or(EventTransport::Outbox))
}

/// Emit one event **on the given connection** under the active transport: `outbox` inserts the `event_outbox` row on
/// `connection` (pass the mutation's transaction: one commit boundary); `memory` pushes to the in-process ring buffer.
///
/// Either way, a delivery is queued for every active subscription that asked for this event, on the same connection, so a
/// change that rolls back tells nobody and a change that commits is never missed. Only the event id, the kind and the URN of
/// the record are written, and for a hire or an ending the handoff references and date the event carried
/// (`rules::webhook::delivery_data`): no body and no name (WPM-D106, proposed WPM-D145).
///
/// # Errors
///
/// When an insert fails (the `memory` path is infallible).
pub async fn emit_in(
    connection: &mut sqlx::PgConnection,
    entity: &str,
    kind: &str,
    pid: &str,
    name: &str,
    actor: Option<&str>,
    data: Option<serde_json::Value>,
) -> axa::Result<()> {
    let env = envelope(entity, kind, pid, name, actor, data);
    if transport().is_outbox() {
        let row = OutboxInsert::from_envelope(&env, Timestamp::now()).map_err(axa::Error::Model)?;
        sqlx::query!(
            "INSERT INTO event_outbox (event_id, entity, entity_pid, kind, occurred_at, actor, schema_version, payload)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            row.event_id,
            row.entity,
            row.entity_pid,
            row.kind,
            crate::sql_time::SqlTimestamp(row.occurred_at),
            row.actor,
            row.schema_version,
            row.payload,
        )
        .execute(&mut *connection)
        .await
        .map_err(|e| axa::Error::Message(e.to_string()))?;
    } else {
        let mut events = publisher()
            .events
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if events.len() >= MEMORY_CAPACITY {
            events.remove(0);
        }
        events.push(env.clone());
    }
    if crate::rules::webhook::offered(&env.entity, &env.kind) {
        sqlx::query!(
            "INSERT INTO webhook_deliveries (pid, subscription_pid, event_id, kind, subject, data, occurred_at, next_attempt_at)
             SELECT gen_random_uuid(), s.pid, $1, $2::text, $3, $4, now(), now()
               FROM webhook_subscriptions s WHERE s.active AND $2::text = ANY (s.kinds)
             ON CONFLICT (subscription_pid, event_id) DO NOTHING",
            env.event_id,
            env.kind,
            crate::rules::webhook::subject(&env.entity, &env.pid),
            crate::rules::webhook::delivery_data(&env.kind, env.data.as_ref()),
        )
        .execute(&mut *connection)
        .await
        .map_err(|e| axa::Error::Message(e.to_string()))?;
    }
    Ok(())
}

/// Remove an erased worker from this process's in-memory events (WPM-D22): events about them go, and an event labelled with their
/// employee number keeps its reference and loses the label. Another process keeps its own until it restarts or they age out.
pub fn forget(worker: Uuid, worker_number: &str) {
    let pid = worker.to_string();
    let mut events = publisher()
        .events
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    events.retain(|e| !(e.entity == "worker" && e.pid == pid));
    for event in events
        .iter_mut()
        .filter(|e| WORKER_LABELLED.contains(&e.entity.as_str()) && e.name == worker_number)
    {
        event.name.clear();
    }
}

/// The records whose events are labelled with the employee number of the worker they belong to.
const WORKER_LABELLED: [&str; 4] = [
    "development_plan",
    "time_entry",
    "leave_request",
    "shift_assignment",
];

/// The most recent in-memory events, newest first, capped at `limit`.
/// (Under the `outbox` transport, `/events/recent` reads the outbox
/// table instead — see the controller.)
#[must_use]
pub fn recent(limit: usize) -> Vec<EventView> {
    let events = publisher()
        .events
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    events
        .iter()
        .rev()
        .take(limit)
        .map(EventView::from)
        .collect()
}

/// The most recent in-memory envelopes with their data, newest first, capped at `limit`. For tests that pin what an event carries
/// to another app; the operator projection ([`recent`]) leaves the data out on purpose.
#[must_use]
pub fn recent_envelopes(limit: usize) -> Vec<Envelope> {
    let events = publisher()
        .events
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    events.iter().rev().take(limit).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unknown/blank transport tokens default to `memory`; `outbox`
    /// (any case) selects the outbox.
    #[test]
    fn transport_parse_defaults_to_memory() {
        for (word, transport) in [
            ("", EventTransport::Memory),
            ("memory", EventTransport::Memory),
            ("outbox", EventTransport::Outbox),
            (" OUTBOX ", EventTransport::Outbox),
        ] {
            assert_eq!(EventTransport::parse(word), Ok(transport), "{word:?}");
        }
        for word in ["junk", "outbx", "postgres"] {
            assert!(
                EventTransport::parse(word).unwrap_err().contains(word),
                "a word that is neither is refused, never taken for memory"
            );
        }
        assert!(EventTransport::Outbox.is_outbox());
        assert!(!EventTransport::Memory.is_outbox());
    }

    /// An erased worker's events go and the labels that carry their number are cleared; nobody else's change.
    #[test]
    fn an_erased_worker_leaves_the_in_memory_events() {
        let (gone, other) = (Uuid::new_v4(), Uuid::new_v4());
        let (number, theirs) = (format!("N-{gone}"), format!("N-{other}"));
        let (leave, their_leave) = (Uuid::new_v4().to_string(), Uuid::new_v4().to_string());
        for (entity, pid, name) in [
            ("worker", gone.to_string(), &number),
            ("leave_request", leave.clone(), &number),
            ("worker", other.to_string(), &theirs),
            ("leave_request", their_leave.clone(), &theirs),
        ] {
            let event = envelope(entity, "created", &pid, name, None, None);
            publisher().events.lock().unwrap().push(event);
        }
        forget(gone, &number);
        let held = recent_envelopes(MEMORY_CAPACITY);
        let name_of = |pid: &str| held.iter().find(|e| e.pid == pid).map(|e| e.name.as_str());
        assert_eq!(name_of(&gone.to_string()), None);
        assert_eq!(name_of(&leave), Some(""));
        assert_eq!(name_of(&other.to_string()), Some(theirs.as_str()));
        assert_eq!(name_of(&their_leave), Some(theirs.as_str()));
    }

    /// Envelopes carry the schema version, a fresh event id, and a
    /// monotonic sequence; the view projection is faithful.
    #[test]
    fn envelope_and_view_shape() {
        let a = envelope(
            "worker",
            "worker_hired",
            "pid-1",
            "E-1001",
            Some("u1"),
            None,
        );
        let b = envelope("worker", "worker_hired", "pid-1", "E-1001", None, None);
        assert_eq!(a.schema_version, SCHEMA_VERSION);
        assert_ne!(a.event_id, b.event_id);
        assert!(b.seq > a.seq);
        let view = EventView::from(&a);
        assert_eq!(view.kind, "worker_hired");
        assert_eq!(view.pid, "pid-1");
        assert_eq!(view.seq, a.seq);

        assert_eq!(transport(), EventTransport::Memory);
        {
            let mut events = publisher()
                .events
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            events.push(a.clone());
            events.push(b.clone());
        }
        assert!(recent(2).len() <= 2);
        assert!(recent_envelopes(2).len() <= 2);
    }
}
