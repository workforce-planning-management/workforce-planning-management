//! Upstream service clients (WPM-D11): **stub-first** display-name
//! resolution for `person:` / `worker:` `EntityRefs`.
//!
//! WPM references identities by URN and needs only display labels.
//! Lookups are read-only, cached, best-effort, and **never block
//! writes**: an unreachable upstream degrades a view to showing the
//! URN.
//!
//! Selection is per-process via `WORKFORCE_PLANNING_MANAGEMENT_UPSTREAM_MODE`:
//! - `stub` (default) — no network; returns `None` so callers fall
//!   back to the caller-supplied or URN-derived label.
//! - `http` — `GET {base}/api/<plural>/{pid}` against
//!   `WORKFORCE_PLANNING_MANAGEMENT_PERSON_SERVICE_URL` / `WORKFORCE_PLANNING_MANAGEMENT_WORKER_SERVICE_URL` /
//!   `WORKFORCE_PLANNING_MANAGEMENT_ORGANIZATION_SERVICE_URL` / `WORKFORCE_PLANNING_MANAGEMENT_COURSE_SERVICE_URL`,
//!   reading a best-effort `name`-ish field. (Thin by design; the
//!   family front-ends do the rich rendering.)

use crate::absent::AbsentIsEmpty as _;
use jiff::civil::Date;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use entity_ref::EntityRef;

/// Client mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// No network; every lookup misses (default).
    Stub,
    /// HTTP lookups against the sibling services.
    Http,
}

/// The process-wide mode, from `WORKFORCE_PLANNING_MANAGEMENT_UPSTREAM_MODE`.
#[must_use]
pub fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| {
        match crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_UPSTREAM_MODE")
            .or_empty()
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "http" => Mode::Http,
            _ => Mode::Stub,
        }
    })
}

/// Process-wide display-name cache (URN → name).
fn cache() -> &'static Mutex<HashMap<String, String>> {
    static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Resolve a display name for `entity_ref`, best-effort: the cache,
/// then (in `http` mode) the owning service, else `None`. Failures
/// are logged at debug and swallowed — upstream reads never fail an
/// WPM request.
pub async fn display_name(entity_ref: &EntityRef) -> Option<String> {
    let urn = entity_ref.to_string();
    if let Some(hit) = cache()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&urn)
    {
        return Some(hit.clone());
    }
    // Organization and course names are not personal: the cache every instance shares may hold them
    // (WPM-D78). A person's or worker's name is never put there.
    let shared = shared_namespace(entity_ref);
    if let Some(ns) = shared
        && let Some(hit) = crate::shared_cache::get(ns, &urn).await
    {
        return Some(hit);
    }
    if mode() != Mode::Http {
        return None;
    }
    let fetched = fetch_display_name(entity_ref).await;
    if let (Some(ns), Some(name)) = (shared, &fetched) {
        crate::shared_cache::put(ns, &urn, name).await;
    }
    if let Some(name) = &fetched {
        cache()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(urn, name.clone());
    }
    fetched
}

/// The shared-cache namespace for a lookup, only for kinds of thing whose names are not personal.
fn shared_namespace(entity_ref: &EntityRef) -> Option<crate::shared_cache::Namespace> {
    use crate::shared_cache::Namespace;
    match entity_ref.entity_type {
        entity_ref::EntityType::Organization => Some(Namespace::OrganizationName),
        entity_ref::EntityType::Course => Some(Namespace::CourseName),
        _ => None,
    }
}

/// Seed the cache (used by tests and the seed task).
pub fn prime(urn: &str, name: &str) {
    cache()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(urn.to_string(), name.to_string());
}

/// Process-wide birth-date cache (person URN → date). Separate from
/// the display-name cache; used by the wellbeing age-band evaluation
/// (WPM-R25). The date is read, used for the whole-year age, and never
/// stored in a WPM table.
fn birth_date_cache() -> &'static Mutex<HashMap<String, Date>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Date>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Resolve a birth date for a `person:` ref, best-effort: the cache,
/// then (in `http` mode) the person service, else `None`. `None`
/// degrades honestly — an age-banded rule simply does not match
/// (unknown is not a match; `rules::wellbeing`).
pub async fn birth_date(entity_ref: &EntityRef) -> Option<Date> {
    let urn = entity_ref.to_string();
    if let Some(hit) = birth_date_cache()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&urn)
    {
        return Some(*hit);
    }
    if mode() != Mode::Http {
        return None;
    }
    let base = std::env::var(base_url_var(entity_ref)).ok()?;
    let url = format!(
        "{}/api/{}s/{}",
        base.trim_end_matches('/'),
        entity_ref.entity_type.as_str(),
        entity_ref.id
    );
    let body: serde_json::Value = reqwest_get_json(&url).await?;
    let fetched = ["birth_date", "birthDate", "date_of_birth"]
        .iter()
        .find_map(|k| body.get(k).and_then(serde_json::Value::as_str))
        .and_then(|s| s.parse::<Date>().ok());
    if let Some(date) = fetched {
        birth_date_cache()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(urn, date);
    }
    fetched
}

/// Seed the birth-date cache (used by tests).
pub fn prime_birth_date(urn: &str, date: Date) {
    birth_date_cache()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(urn.to_string(), date);
}

/// The env var naming the base URL for an entity type's service.
fn base_url_var(entity_ref: &EntityRef) -> String {
    format!(
        "WORKFORCE_PLANNING_MANAGEMENT_{}_SERVICE_URL",
        entity_ref.entity_type.as_str().to_ascii_uppercase()
    )
}

/// One HTTP lookup against the owning service (`http` mode only).
async fn fetch_display_name(entity_ref: &EntityRef) -> Option<String> {
    let base = std::env::var(base_url_var(entity_ref)).ok()?;
    let url = format!(
        "{}/api/{}s/{}",
        base.trim_end_matches('/'),
        entity_ref.entity_type.as_str(),
        entity_ref.id
    );
    let body: serde_json::Value = reqwest_get_json(&url).await?;
    // Best-effort name extraction across the family's DTO shapes.
    ["display_name", "name", "title"]
        .iter()
        .find_map(|k| body.get(k).and_then(serde_json::Value::as_str))
        .map(ToString::to_string)
}

/// A failed lookup as it may be logged.
fn loggable(error: reqwest::Error) -> String {
    error.without_url().to_string()
}

/// Minimal GET-JSON helper: short timeout, no redirects (SSRF posture,
/// security invariant 7). Errors ⇒ `None` (best-effort).
async fn reqwest_get_json(url: &str) -> Option<serde_json::Value> {
    // reqwest has no rustls provider of its own: choose `ring` before building a client, whatever ran first (idempotent).
    crate::shared_cache::install_tls_provider();
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(3))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()?;
    match client.get(url).send().await {
        Ok(response) => response.json().await.ok(),
        Err(error) => {
            let error = loggable(error);
            tracing::debug!(%error, "upstream lookup failed; degrading to URN");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    /// A lookup's address ends in the person's id, so a logged failure must not carry the address (WPM-R122).
    #[tokio::test]
    async fn a_failed_lookup_is_logged_without_its_address() {
        crate::shared_cache::install_tls_provider();
        let id = uuid::Uuid::new_v4().to_string();
        // Port 0 cannot be connected to, so the send fails without any network.
        let error = reqwest::Client::new()
            .get(format!("http://127.0.0.1:0/api/persons/{id}"))
            .send()
            .await
            .expect_err("nothing listens on port 0");
        let logged = loggable(error);
        assert!(!logged.contains(&id), "{logged}");
    }

    /// Only the names of things that are not people may enter the cache every instance shares
    /// (WPM-D78): a person's or worker's name stays in this process.
    #[test]
    fn only_non_personal_names_are_shared() {
        use crate::shared_cache::Namespace;
        let of = |kind: &str| {
            shared_namespace(
                &EntityRef::from_str(&format!("{kind}:{}", uuid::Uuid::new_v4())).unwrap(),
            )
        };
        assert_eq!(of("organization"), Some(Namespace::OrganizationName));
        assert_eq!(of("course"), Some(Namespace::CourseName));
        for personal in ["person", "worker", "courseinstance"] {
            assert_eq!(of(personal), None, "{personal} must not be shared");
        }
    }

    /// Stub mode misses; a primed cache hits regardless of mode.
    #[tokio::test]
    async fn stub_mode_misses_and_cache_hits() {
        let urn = format!("person:{}", uuid::Uuid::new_v4());
        let entity_ref = EntityRef::from_str(&urn).unwrap();
        assert_eq!(display_name(&entity_ref).await, None);
        prime(&urn, "Ada Lovelace");
        assert_eq!(
            display_name(&entity_ref).await.as_deref(),
            Some("Ada Lovelace")
        );
    }
}
