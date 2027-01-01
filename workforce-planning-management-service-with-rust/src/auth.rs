//! Bearer-token authentication for the workforce-planning-management API.
//!
//! Exactly one token-verification **backend** is compiled in, chosen at
//! build time by Cargo feature (see `Cargo.toml`'s `[features]` table);
//! mixing both, or neither, is a compile error below. Both backends
//! verify a bearer token into the *same* [`Claims`] type (from the
//! `authentication-verifier` crate) and hand it to the *same*
//! downstream code in this module — the ABAC policy engine
//! ([`policy`], [`authorize_record`]), masking ([`mask_worker`],
//! [`payslip_view`]), and the [`AuthUser`]/[`MaybeAuthUser`] extractors
//! — so no controller, and nothing below this point in the file, knows
//! or cares which backend is active.
//!
//! - **`paseto`** (default; [`paseto`] submodule) — offline PASETO
//!   `v4.public` (Ed25519) verification against the sibling
//!   [authentication-service](../../../authentication/authentication-service-with-loco)'s
//!   published key set. See that submodule's docs for
//!   `WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS*` / `WORKFORCE_PLANNING_MANAGEMENT_TOKEN_*`.
//! - **`keycloak`** ([`keycloak`] submodule) — this service verifies a
//!   Keycloak-issued JWT directly against the realm's JWKS; no PASETO,
//!   no sibling authentication service in this request path. See that
//!   submodule's docs for `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_*` and the realm-claim → ABAC
//!   `attrs` mapping (also documented in `spec/auth.md`'s "Keycloak as
//!   the identity provider" runbook, which additionally covers the
//!   *other*, independent way Keycloak enters this family: as the
//!   sibling authentication service's own upstream `IdP` via its
//!   `AUTH_OIDC_*` config — a different integration point from this
//!   one, and usable without ever enabling this crate's `keycloak`
//!   feature).
//!
//! [`AuthUser`] is an Axum extractor that requires a valid bearer
//! token and yields the verified [`Claims`]; a handler that wants the
//! caller identity *when present* (e.g. to stamp an audit `actor`)
//! takes [`MaybeAuthUser`] instead. Both backends verify statelessly
//! and offline — no database hit, no introspection call per request.
//!
//! ## Blanket enforcement
//!
//! Enforcement is **on by default** (WPM-D52). Unless `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH`
//! is explicitly falsy (`0`/`false`/`no`/`off`, case-insensitive), the
//! active backend's `enforce` decision — wired as an Axum middleware
//! layer in `src/app.rs` — requires a valid bearer token on every route
//! except the public health/ping and OpenAPI/Swagger paths (see
//! [`is_public_path`]). Unset, blank or junk values leave it **on**.
//! Turning it off is an explicit, logged act that is refused outright in
//! the production environment ([`startup_check`]); see `spec/auth.md`.
//!
//! ## Authorization (ABAC)
//!
//! Inside the same guard — so it applies only while enforcement is on — a verified token is further checked against an
//! **attribute-based access control** policy per
//! `agents/share/authorization-attributes.md`: the request's action is
//! derived from the HTTP method plus this crate's destructive named
//! POSTs ([`DESTRUCTIVE_POST_SUFFIXES`]), and the shared engine in the
//! `authentication-verifier` crate evaluates the policy over the
//! token's `attrs` claim — populated identically regardless of which
//! backend produced it. The policy is read once per process
//! ([`policy`], built by [`policy_from_env`]) from `WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY`
//! (inline JSON) or `WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE` (path); unset or unparsable
//! ⇒ the built-in default policy (`svc=true` ⇒ everything;
//! `access=admin` ⇒ destructive+write; `access=write` ⇒ write;
//! otherwise read-only) — the service always boots. **401** =
//! missing/bad credential; **403** = valid credential, policy denied
//! (body carries the deciding rule). Employment data is personal data:
//! deployments can express e.g. department or purpose-of-use scoping
//! as configured policy rules over the same `attrs` claim, no code
//! change required.

use jiff::Timestamp;
use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::models::_entities::workers;
use authentication_verifier::{Action, Claims, Policy, ReloadablePolicy};
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};

#[cfg(all(feature = "paseto", feature = "keycloak"))]
compile_error!(
    "enable exactly one of the \"paseto\" or \"keycloak\" Cargo features, not both (see Cargo.toml's [features] table)"
);
#[cfg(not(any(feature = "paseto", feature = "keycloak")))]
compile_error!(
    "enable exactly one of the \"paseto\" or \"keycloak\" Cargo features (see Cargo.toml's [features] table)"
);

mod key_refetch;

#[cfg(feature = "paseto")]
mod paseto;
#[cfg(feature = "paseto")]
pub use paseto::*;

#[cfg(feature = "keycloak")]
mod keycloak;
#[cfg(feature = "keycloak")]
pub use keycloak::*;

/// The resource entity this crate guards, as seen by ABAC policies
/// (the `entity` pseudo-attribute in rule `when` clauses).
pub const ENTITY: &str = "wpm";

/// Path suffixes of this crate's **destructive named POSTs** (per
/// `authorization-attributes.md` §2): the family-wide trio — record
/// merge, batch deduplicate, bulk import (listed ahead of the
/// corresponding features so the guard is already correct when they
/// land) — plus WPM's subject-rights operations (WPM-R30): worker
/// **erasure** and the retention **sweep**, both of which destroy or
/// irreversibly anonymise data and so must require `access=admin`.
/// A POST whose path ends with one of these derives
/// [`Action::Destructive`] instead of [`Action::Write`].
pub const DESTRUCTIVE_POST_SUFFIXES: [&str; 5] =
    ["/merge", "/deduplicate", "/import", "/erase", "/sweep"];

/// Whether blanket `/api/*` enforcement is on, read once from
/// `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH` and cached. **On by default** — see the module docs
/// and [`parse_require_auth`]. Mirrors [`verifier`]: a process-wide
/// `OnceLock` built from the environment.
#[must_use]
pub fn require_auth() -> bool {
    static REQUIRE_AUTH: OnceLock<bool> = OnceLock::new();
    *REQUIRE_AUTH.get_or_init(|| {
        parse_require_auth(
            crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH").as_deref(),
        )
    })
}

/// The longest token lifetime (`exp` minus `iat`) accepted when `WORKFORCE_PLANNING_MANAGEMENT_MAX_TOKEN_LIFETIME_SECONDS` is unset: 24 hours.
/// It admits what the usual identity providers issue (Keycloak minutes, Entra about an hour) and refuses a token
/// meant to live for weeks, which could not be called back once stolen. WPM verifies tokens statelessly and keeps no
/// revocation list (WPM-R72, WPM-T200), so the lifetime is the bound on how long a stolen token works.
pub const DEFAULT_MAX_TOKEN_LIFETIME_SECONDS: i64 = 86_400;

/// The configured limit: a positive number of seconds, or `None` (no limit) for `0`/`off`. An absent setting is the default.
///
/// # Errors
///
/// A setting that is supplied but is neither a positive number of seconds nor `0`/`off`/`false`/`no` (RCA-IN-2, RCA-IN-4).
pub fn parse_max_token_lifetime(value: Option<&str>) -> Result<Option<i64>, String> {
    let Some(text) = value else {
        return Ok(Some(DEFAULT_MAX_TOKEN_LIFETIME_SECONDS));
    };
    match text.trim().to_ascii_lowercase().as_str() {
        "0" | "off" | "false" | "no" => Ok(None),
        v => match v.parse::<i64>() {
            Ok(n) if n > 0 => Ok(Some(n)),
            _ => Err(format!(
                "WORKFORCE_PLANNING_MANAGEMENT_MAX_TOKEN_LIFETIME_SECONDS must be a positive number of seconds, or off, not {text:?}"
            )),
        },
    }
}

/// The setting, checked once at start (RCA-IN-4).
///
/// # Errors
///
/// A setting that is supplied but invalid.
pub fn max_token_lifetime_setting() -> Result<(), String> {
    parse_max_token_lifetime(
        crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_MAX_TOKEN_LIFETIME_SECONDS")
            .as_deref(),
    )
    .map(|_| ())
}

/// `WORKFORCE_PLANNING_MANAGEMENT_MAX_TOKEN_LIFETIME_SECONDS`, read once.
#[must_use]
pub fn max_token_lifetime() -> Option<i64> {
    static MAX: OnceLock<Option<i64>> = OnceLock::new();
    *MAX.get_or_init(|| {
        parse_max_token_lifetime(
            crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_MAX_TOKEN_LIFETIME_SECONDS")
                .as_deref(),
        )
        // Refused at start (`max_token_lifetime_setting`), so not reached in a running service. If it is, the check stays on: a
        // token limit that cannot be read must not become "no limit".
        .unwrap_or_else(|why| {
            tracing::error!("{why}");
            Some(DEFAULT_MAX_TOKEN_LIFETIME_SECONDS)
        })
    })
}

/// Whether a token issued at `iat` and expiring at `exp` is within `max` seconds. A token with no issue time
/// (`iat` of zero) cannot be measured and is refused when a limit is set.
///
/// # Errors
///
/// The reason, for the `401` body.
pub fn check_token_lifetime(iat: i64, exp: i64, max: Option<i64>) -> Result<(), &'static str> {
    let Some(max) = max else { return Ok(()) };
    if iat <= 0 {
        return Err("token has no issue time");
    }
    // `iat` is positive, so a difference that does not fit is below `i64::MIN`: a lifetime far under any maximum, not over it.
    if exp.checked_sub(iat).is_some_and(|lifetime| lifetime > max) {
        return Err("token lifetime exceeds the maximum");
    }
    Ok(())
}

/// Apply [`check_token_lifetime`] to verified claims (both token backends call this last).
///
/// # Errors
///
/// `401` when the lifetime is over the limit.
pub fn within_lifetime(claims: Claims) -> Result<Claims, (StatusCode, String)> {
    check_token_lifetime(claims.iat, claims.exp, max_token_lifetime())
        .map(|()| claims)
        .map_err(|reason| (StatusCode::UNAUTHORIZED, reason.to_string()))
}

/// Secure by default (WPM-D52): enforcement is on unless the value is an
/// explicit `0`/`false`/`no`/`off` (case-insensitive, whitespace
/// ignored). Unset, empty and unrecognized values — including a typo —
/// keep it **on**, so a mistake can only make the service stricter.
#[must_use]
pub fn parse_require_auth(value: Option<&str>) -> bool {
    !matches!(
        value.map(|v| v.trim().to_ascii_lowercase()).as_deref(),
        Some("0" | "false" | "no" | "off")
    )
}

/// Whether any token key source for the compiled backend is configured: PASETO keys
/// (inline or by URL) under `paseto`, or a Keycloak/OIDC JWKS URL under `keycloak`.
#[must_use]
pub fn key_source_configured() -> bool {
    #[cfg(feature = "paseto")]
    const NAMES: &[&str] = &[
        "WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS",
        "WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS_FILE",
        "WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS_URL",
    ];
    #[cfg(feature = "keycloak")]
    const NAMES: &[&str] = &["WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_URL"];
    NAMES
        .iter()
        .any(|name| crate::compat::env_var(name).is_some_and(|value| !value.trim().is_empty()))
}

/// Under the `keycloak` build, production requires both `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_ISSUER`
/// and `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_AUDIENCE` so tokens from another issuer or audience are never accepted.
///
/// # Errors
///
/// A refusal to start when either setting is absent or blank in production.
pub fn validate_keycloak_setting(production: bool) -> Result<(), String> {
    #[cfg(feature = "keycloak")]
    {
        if production {
            let issuer = crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_ISSUER")
                .is_some_and(|v| !v.trim().is_empty());
            let audience =
                crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_AUDIENCE")
                    .is_some_and(|v| !v.trim().is_empty());
            if !issuer || !audience {
                return Err(
                    "WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_ISSUER and WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_AUDIENCE \
                     must both be set in production under the keycloak feature"
                        .to_string(),
                );
            }
        }
    }
    #[cfg(not(feature = "keycloak"))]
    let _ = production;
    Ok(())
}

/// The boot-time posture check (WPM-D52), pure so it can be tested.
///
/// # Errors
///
/// A refusal to start: enforcement is off in production, or it is on in
/// production with no key source (every request would be a `401`).
pub fn startup_check(require_auth: bool, production: bool, key_source: bool) -> Result<(), String> {
    if production && !require_auth {
        return Err(
            "WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH is off in the production environment; sign-in enforcement may \
             not be disabled in production"
                .to_string(),
        );
    }
    if production && !key_source {
        return Err(
            "no token key source is configured in the production environment; set \
             WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS, WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS_URL or WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_URL"
                .to_string(),
        );
    }
    Ok(())
}

/// Lenient boolean parse: `1`/`true`/`yes`/`on` (case-insensitive,
/// surrounding whitespace ignored) ⇒ `true`; everything else
/// (incl. empty) ⇒ `false`.
#[must_use]
pub fn parse_bool(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

/// Paths that stay public even when enforcement is on: the three health probes (axa 0.11, WPM-T482), the
/// posture probe, and the `OpenAPI` doc + Swagger UI. Everything else,
/// including `/metrics.prom` (a scraper presents a bearer token), requires a
/// valid bearer token.
pub(crate) fn is_public_path(path: &str) -> bool {
    path == axa::health::LIVE
        || path == axa::health::READY
        || path == axa::health::STARTUP
        || path == "/_posture"
        || path == "/api-docs/openapi.json"
        // A verifier has no account here: the issuer's public key and the revocation list (WPM-R157, WPM-D109).
        || path == "/api/credentials/issuer"
        || path == "/api/credentials/status-list"
        // The MCP endpoint's OAuth protected-resource metadata (RFC 9728): where tokens come from, no person (WPM-T304).
        || path == "/.well-known/oauth-protected-resource"
        || path == "/.well-known/oauth-protected-resource/mcp"
        || path.starts_with("/swagger-ui")
}

/// `POST`s that only read: they take a query too long for a URL and change nothing. They derive [`Action::Read`], so a caller
/// who may read but not write can ask; the handler says who may (WPM-R256, WPM-D287).
pub const READ_ONLY_POSTS: [&str; 1] = ["/api/analysis/workforce"];

/// Derive the request's ABAC action from its HTTP method and path (per
/// `authorization-attributes.md` §2): `GET`/`HEAD`/`OPTIONS` ⇒ `Read`;
/// `DELETE` ⇒ `Delete`; a `POST` whose path ends with a
/// [`DESTRUCTIVE_POST_SUFFIXES`] entry ⇒ `Destructive`; every other
/// `POST`/`PUT`/`PATCH` (and any unrecognised method) ⇒ `Write`.
#[must_use]
pub fn derive_action(method: &Method, path: &str) -> Action {
    // SEC-G6: normalise a trailing slash before the destructive-suffix
    // check, so `POST /api/wards/merge/` (and `//`) is still classified as
    // `Destructive` rather than silently downgraded to `Write` — which would
    // let an `access=write` (non-admin) caller reach a destructive op.
    let path = path.trim_end_matches('/');
    match *method {
        Method::GET | Method::HEAD | Method::OPTIONS => Action::Read,
        Method::DELETE => Action::Delete,
        Method::POST if READ_ONLY_POSTS.contains(&path) => Action::Read,
        Method::POST
            if DESTRUCTIVE_POST_SUFFIXES
                .iter()
                .any(|suffix| path.ends_with(suffix)) =>
        {
            Action::Destructive
        }
        _ => Action::Write,
    }
}

/// Load the configured ABAC policy without silently falling back to the
/// permissive default on read/parse error. Returns `Ok(None)` when neither
/// `WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY` nor
/// `WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE` is set.
///
/// # Errors
///
/// The configured policy file is unreadable or the policy JSON is invalid.
pub fn try_policy_from_env() -> Result<Option<Policy>, String> {
    let source = if let Some(inline) =
        crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY")
            .filter(|v| !v.trim().is_empty())
    {
        Some(inline)
    } else if let Some(path) =
        crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE")
            .filter(|v| !v.trim().is_empty())
    {
        let contents = std::fs::read_to_string(path.trim())
            .map_err(|error| format!("ABAC policy file {path:?} could not be read: {error}"))?;
        Some(contents)
    } else {
        None
    };
    let Some(json) = source else {
        return Ok(None);
    };
    parse_policy_strict(&json).map(Some)
}

/// Boot-time ABAC policy check: a configured policy that cannot be read or
/// parsed stops start-up rather than silently degrading to the built-in
/// default policy. Under the `keycloak` backend, production also requires an
/// explicit policy: the built-in default is not the reference policy.
///
/// # Errors
///
/// An unreadable/invalid configured policy, or an absent policy in production
/// under the `keycloak` backend.
pub fn validate_policy_setting(production: bool) -> Result<(), String> {
    let configured = try_policy_from_env()?;
    if production && cfg!(feature = "keycloak") && configured.is_none() {
        return Err(
            "production under the keycloak/OIDC backend requires WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY or \
             WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE: the built-in default policy is not meant for production"
                .to_string(),
        );
    }
    Ok(())
}

/// Load the ABAC policy: `WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY` (inline JSON) wins, then
/// `WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE` (path to a JSON file), else the built-in
/// default policy. Start-up validates configured policies via [`validate_policy_setting`].
#[must_use]
pub fn policy_from_env() -> Policy {
    match try_policy_from_env() {
        Ok(Some(policy)) => policy,
        Ok(None) => Policy::default_policy(),
        Err(why) => {
            tracing::warn!(%why, "using the built-in default policy");
            Policy::default_policy()
        }
    }
}

/// Parse a mounted ABAC policy, first migrating any pre-rename
/// `entity: "hcm"` condition to the current entity name
/// ([`crate::compat::migrate_policy_entity`]).
fn parse_policy_strict(json: &str) -> Result<Policy, String> {
    let migrated = match serde_json::from_str::<serde_json::Value>(json) {
        Ok(mut value) => {
            crate::compat::migrate_policy_entity(&mut value);
            serde_json::to_string(&value).unwrap_or_else(|_| json.to_string())
        }
        Err(_) => json.to_string(),
    };
    Policy::from_json(&migrated).map_err(|error| format!("ABAC policy JSON invalid: {error}"))
}

/// The process-wide **hot-reloadable** ABAC policy, initialised from
/// `WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY` / `WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE` (else the built-in
/// default). Read the active snapshot with `policy().current()` per
/// request; swap it at runtime with [`reload_policy`] (e.g. from the
/// policy-file watcher in `app.rs`) — **no restart needed**.
#[must_use]
pub fn policy() -> &'static ReloadablePolicy {
    static POLICY: OnceLock<ReloadablePolicy> = OnceLock::new();
    POLICY.get_or_init(|| ReloadablePolicy::new(policy_from_env()))
}

/// Re-read the ABAC policy from the environment and swap it into the live
/// [`policy`] holder. On any read or parse error the **existing live policy
/// is kept** (fail-closed: a typo or transient rotation error never downgrades
/// a stricter policy to the permissive built-in default).
pub fn reload_policy() {
    match try_policy_from_env() {
        Ok(Some(next)) => {
            policy().store(next);
            tracing::info!("ABAC policy reloaded");
        }
        Ok(None) => {
            policy().store(Policy::default_policy());
            tracing::info!("ABAC policy reloaded (built-in default)");
        }
        Err(why) => {
            tracing::error!(
                %why,
                "ABAC policy reload failed; keeping currently loaded policy"
            );
        }
    }
}

/// How often the policy-file watcher polls for a change (seconds).
const POLICY_WATCH_SECS: u64 = 15;

/// Spawn a background task that hot-reloads the ABAC policy when the
/// `WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE` changes on disk — so operators can edit the
/// policy file and have it take effect without a restart. It polls the
/// file's mtime every [`POLICY_WATCH_SECS`] and calls [`reload_policy`]
/// on a change (mtime-poll, not an OS notify, to stay dependency-light).
///
/// A no-op when `WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE` is unset — an inline
/// `WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY` (or the built-in default) has nothing to watch,
/// and env vars do not change at runtime. Call once at boot
/// (`app.rs::after_routes`).
pub fn spawn_policy_watcher() {
    let Some(path) = crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE")
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
    else {
        return;
    };
    tokio::spawn(async move {
        let mut last = file_mtime(&path);
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(POLICY_WATCH_SECS));
        // The first tick fires immediately; skip it so we react only to
        // subsequent changes, not the initial state we already loaded.
        ticker.tick().await;
        loop {
            ticker.tick().await;
            let now = file_mtime(&path);
            if now != last {
                last = now;
                reload_policy();
            }
        }
    });
    tracing::info!(
        secs = POLICY_WATCH_SECS,
        "watching WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE for changes"
    );
}

/// The last-modified time of `path`, or `None` if it cannot be read
/// (missing file, permission error, or a platform without mtime).
fn file_mtime(path: &str) -> Option<std::time::SystemTime> {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
}

/// Derive the **record-level resource attributes** of a stored
/// worker for the ABAC decision (`authorization-attributes.md` §9).
/// Keys a policy matches with `resource.<key>`:
///
/// | Resource key | From | Example tokens |
/// |---|---|---|
/// | `resource.person` | `Worker::person_ref` | the bare person uuid (enables `$sub` self-rules) |
/// | `resource.person_ref` | `Worker::person_ref` | the full `person:` URN |
/// | `resource.department` | `Worker::department` | `engineering`, `cardiology`, … |
/// | `resource.status` | `Worker::status` | `onboarding`, `active`, `terminated`, … |
/// | `resource.manager` | `Worker::manager_pid` | the manager's worker pid |
/// | `resource.organization_ref` | `Worker::organization_ref` | the full `organization:` URN |
///
/// A deployment can then write e.g. "allow read only when
/// `resource.department` is one of the caller's `dept` attributes",
/// "allow when `resource.person = $sub`" (self-service, WPM-R8), or
/// "allow a **masked** read otherwise" (an `allow` rule with the
/// `mask` obligation) — entirely as policy, no code change.
#[must_use]
pub fn worker_resource_attrs(worker: &workers::Model) -> BTreeMap<String, Vec<String>> {
    record_attrs(&RecordFacts {
        person_ref: &worker.person_ref,
        department: &worker.department,
        status: &worker.status,
        organization_ref: &worker.organization_ref,
        manager_pid: worker.manager_pid,
    })
}

/// The worker columns a per-record decision reads, for a query that
/// selects only them rather than the whole row.
#[derive(Debug, Clone, Copy)]
pub struct RecordFacts<'a> {
    /// `workers.person_ref`, the full `person:` URN.
    pub person_ref: &'a str,
    /// `workers.department`.
    pub department: &'a str,
    /// `workers.status`.
    pub status: &'a str,
    /// `workers.organization_ref`.
    pub organization_ref: &'a str,
    /// `workers.manager_pid`.
    pub manager_pid: Option<uuid::Uuid>,
}

/// [`worker_resource_attrs`] from the columns alone.
#[must_use]
pub fn record_attrs(facts: &RecordFacts<'_>) -> BTreeMap<String, Vec<String>> {
    let mut attrs = BTreeMap::new();
    let person = facts
        .person_ref
        .split_once(':')
        .map_or(facts.person_ref, |(_, id)| id);
    attrs.insert("person".to_string(), vec![person.to_string()]);
    attrs.insert("person_ref".to_string(), vec![facts.person_ref.to_string()]);
    attrs.insert("department".to_string(), vec![facts.department.to_string()]);
    attrs.insert("status".to_string(), vec![facts.status.to_string()]);
    attrs.insert(
        "organization_ref".to_string(),
        vec![facts.organization_ref.to_string()],
    );
    if let Some(manager_pid) = facts.manager_pid {
        attrs.insert("manager".to_string(), vec![manager_pid.to_string()]);
    }
    attrs
}

/// The placeholder shown for a redacted text field under the `mask`
/// obligation (spec `auth.md`).
pub const MASKED: &str = "\u{2022}\u{2022}\u{2022}";

/// Apply the `mask` obligation to a worker: redact the salary
/// (amount **and** currency). Employment facts — title, department,
/// dates, status — remain visible (WPM-R15: structure stays, money
/// goes).
#[must_use]
pub fn mask_worker(mut worker: workers::Model) -> workers::Model {
    worker.salary_minor = None;
    worker.salary_currency = None;
    worker
}

/// The payslip fields the `mask` obligation withholds: the four amounts and the two lists of lines.
pub const WITHHELD_PAYSLIP_FIELDS: [&str; 6] = [
    "gross_minor",
    "net_minor",
    "statutory_overtime_minor",
    "employer_cost_minor",
    "deductions",
    "employer_costs",
];

/// A payslip as a reader is answered, from its serialized row. Every payslip says whether it is `withheld`. Under the
/// `mask` obligation each amount and each list of lines is `null`, never `0` or an empty list: a masked caller can
/// see that a payslip *exists*, not what it pays, and cannot mistake a hidden amount for pay of nothing (WPM-D260).
/// The run and worker linkage and the currency stay.
#[must_use]
pub fn payslip_view(mut payslip: serde_json::Value, masked: bool) -> serde_json::Value {
    if let Some(fields) = payslip.as_object_mut() {
        if masked {
            for field in WITHHELD_PAYSLIP_FIELDS {
                fields.insert(field.to_string(), serde_json::Value::Null);
            }
        }
        fields.insert("withheld".to_string(), serde_json::Value::Bool(masked));
    }
    payslip
}

/// Environment attributes for the current request, for the `env.*`
/// policy namespace (`authorization-attributes.md` §10). Derived here —
/// not in the pure engine — so the clock stays at the service edge and
/// the engine stays deterministic:
///
/// | Env key | Meaning |
/// |---|---|
/// | `env.hour` | Current UTC hour, `0`–`23`. |
/// | `env.after_hours` | `true` outside 08:00–17:59 UTC, else `false`. |
///
/// A deployment can then write e.g. "deny write when
/// `env.after_hours=true` unless `access=admin`". With no `env.*` rule
/// these attributes are inert.
#[must_use]
pub fn request_env_attrs() -> BTreeMap<String, Vec<String>> {
    let hour = Timestamp::now()
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .hour();
    env_attrs_at(hour.unsigned_abs().into())
}

/// Pure derivation of the environment attributes for a given UTC `hour`
/// (`0`–`23`), split out of [`request_env_attrs`] so it is unit-testable
/// without a clock.
#[must_use]
fn env_attrs_at(hour: u32) -> BTreeMap<String, Vec<String>> {
    let after_hours = !(8..18).contains(&hour);
    let mut env = BTreeMap::new();
    env.insert("hour".to_string(), vec![hour.to_string()]);
    env.insert("after_hours".to_string(), vec![after_hours.to_string()]);
    env
}

/// **Record-level** authorization for a handler that has loaded the
/// target record: evaluate the policy with the record's resource
/// attributes ([`stay_resource_attrs`] / [`ward_resource_attrs`]) and
/// the request's environment attributes
/// ([`request_env_attrs`]). A finer, second pass on top of the coarse
/// blanket guard — the guard already required a valid token and a
/// coarse (entity-level) allow before the handler ran; this refines the
/// decision with attributes of the *specific* record and the request
/// context.
///
/// Gated on the same `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH` flag as the blanket guard:
/// when enforcement is **off** this is a no-op (behaviour-neutral, no
/// authn/authz); when **on**, the blanket guard guarantees a token, so
/// absent claims here are a `401` fail-safe.
///
/// # Errors
///
/// `401` if enforcement is on but no verified claims are present (should
/// not happen behind the blanket guard — fail safe). `403` if the policy
/// denies the action given the record's / request's attributes (the
/// message names the deciding rule).
/// On an **allow**, returns the decision's **obligations** — advisory
/// instructions the handler must honour, e.g. `["mask"]` (return the
/// masked view). When enforcement is off the vec is empty (no authz).
pub fn authorize_record(
    caller: &MaybeAuthUser,
    action: Action,
    resource: &BTreeMap<String, Vec<String>>,
) -> Result<Vec<String>, (StatusCode, String)> {
    if !require_auth() {
        return Ok(Vec::new());
    }
    let claims = caller
        .claims()
        .ok_or_else(|| (StatusCode::UNAUTHORIZED, "missing bearer token".to_string()))?;
    let decision = policy().current().evaluate_with_context(
        claims,
        action,
        ENTITY,
        resource,
        &request_env_attrs(),
    );
    if decision.allowed {
        Ok(decision.obligations)
    } else {
        Err((StatusCode::FORBIDDEN, decision.reason))
    }
}

/// Whether the caller is acting **on someone else's behalf** for a worker's
/// record — HR setting a role for a worker, say — as opposed to the person
/// themselves. Always `false` when enforcement is off (no identity to compare).
#[must_use]
pub fn acting_for_other(caller: &MaybeAuthUser, person_ref: &str) -> bool {
    require_auth()
        && caller
            .claims()
            .is_some_and(|c| !crate::rules::career::is_self(&c.sub, person_ref))
}

/// Read env var `name`, treating unset/blank as absent and falling back
/// to `default`. Used by both backends for issuer/audience-style
/// config so a blank value doesn't override the sensible default. Goes
/// through [`crate::compat::env_var`], so a deployment still setting
/// the pre-rename `HCM_*` spelling keeps working (with a deprecation
/// warning) instead of silently reverting to the default.
pub(crate) fn env_or(name: &str, default: &str) -> String {
    crate::compat::env_var(name).unwrap_or_else(|| default.to_string())
}

/// The one gate for the key refetch (WPM-R300). `None` when the setting turns it off.
static REFETCH_GATE: OnceLock<Option<key_refetch::RefetchGate>> = OnceLock::new();

/// Read `WORKFORCE_PLANNING_MANAGEMENT_KEY_REFETCH_COOLDOWN_SECS` (default 60; `0` turns the refetch off). Call once at boot.
///
/// # Errors
///
/// A value that is not a whole number of seconds.
pub fn init_key_refetch() -> Result<(), String> {
    let secs = crate::settings::refresh_secs(
        "WORKFORCE_PLANNING_MANAGEMENT_KEY_REFETCH_COOLDOWN_SECS",
        key_refetch::DEFAULT_COOLDOWN_SECS,
    )?;
    let gate =
        (secs > 0).then(|| key_refetch::RefetchGate::new(std::time::Duration::from_secs(secs)));
    drop(REFETCH_GATE.set(gate));
    Ok(())
}

/// Milliseconds on a clock that only moves forward, from the first call.
fn monotonic_ms() -> u64 {
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    u64::try_from(
        START
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_millis(),
    )
    .unwrap_or(u64::MAX)
}

/// Whether a refusal says the token's `kid` is not held. If so, [`refetch_keys_once`] may find it.
#[must_use]
pub fn refusal_is_unknown_key(refusal: &(StatusCode, String)) -> bool {
    refusal.0 == StatusCode::UNAUTHORIZED && is_unknown_key(&refusal.1)
}

/// Fetch the provider's key set again, at most once per cooldown and shared by every caller waiting, then return; the caller
/// verifies again against the keys now held. A fetch that fails, is slow or comes back empty leaves the keys as they were
/// (WPM-R300, WPM-D239).
pub async fn refetch_keys_once() {
    let Some(Some(gate)) = REFETCH_GATE.get() else {
        return;
    };
    gate.run(monotonic_ms, refetch_keys_with_timeout).await;
}

/// One fetch, given up after the timeout.
async fn refetch_keys_with_timeout() {
    if tokio::time::timeout(key_refetch::FETCH_TIMEOUT, refetch_keys())
        .await
        .is_err()
    {
        tracing::warn!("key refetch timed out; keeping current keys");
    }
}

/// [`bearer_claims`] against the live keys, and once more after a refetch when the token's `kid` was not held.
///
/// # Errors
///
/// `401` as [`bearer_claims`].
pub async fn bearer_claims_refetching(
    headers: &axum::http::HeaderMap,
) -> Result<Claims, (StatusCode, String)> {
    key_refetch::verify_after_refetch(
        REFETCH_GATE.get().and_then(Option::as_ref),
        monotonic_ms,
        || bearer_claims(headers, &verifier().current()),
        refusal_is_unknown_key,
        refetch_keys_with_timeout,
    )
    .await
}

/// Verified [`Claims`] cached in request extensions by `require_auth_mw` so
/// downstream middleware (`need_to_know_mw`, `idempotency_mw`) and handler
/// extractors (`AuthUser`, `MaybeAuthUser`) reuse the already-verified claims
/// instead of re-verifying the token signature on every layer.
#[derive(Clone)]
pub struct CachedClaims(pub Claims);

/// Evaluate the blanket ABAC policy for an already-verified token.
///
/// # Errors
///
/// `403` when the ABAC policy denies the derived action (the message names
/// the deciding rule).
pub(crate) fn authorize_request(
    claims: &Claims,
    method: &Method,
    path: &str,
    policy: &Policy,
) -> Result<(), (StatusCode, String)> {
    let decision = policy.evaluate(claims, derive_action(method, path), ENTITY);
    if decision.allowed {
        Ok(())
    } else {
        Err((StatusCode::FORBIDDEN, decision.reason))
    }
}

/// A request whose bearer token passed the active backend's signature /
/// issuer / audience / expiry verification (PASETO or Keycloak JWT, per
/// the `paseto`/`keycloak` feature). The wrapped [`Claims`] identify the
/// caller (`sub` is the user id). Taking this argument makes a handler
/// require authentication.
pub struct AuthUser(pub Claims);

/// Extracting an [`AuthUser`] verifies the request's bearer token against
/// the active backend's process-wide [`verifier`]; a missing/invalid
/// token rejects with `401` before the handler runs, so the type is the
/// "require auth" gate.
impl<S: Send + Sync> FromRequestParts<S> for AuthUser {
    type Rejection = (StatusCode, String);

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        if let Some(CachedClaims(claims)) = parts.extensions.get::<CachedClaims>() {
            return Ok(Self(claims.clone()));
        }
        // Snapshot the current (hot-reloadable) verifier for this request.
        bearer_claims_refetching(&parts.headers).await.map(AuthUser)
    }
}

/// Like [`AuthUser`], but never rejects: yields `Some(claims)` when a
/// valid bearer token is present and `None` otherwise. Handlers use it to
/// stamp the caller identity (e.g. the audit `actor`) without requiring
/// authentication on the route.
///
/// Under `/api/me` it also carries which of the caller's own worker records the request names (`?worker={pid}`, WPM-D269), as
/// written: `controllers::me::me_worker` checks it.
pub struct MaybeAuthUser(pub Option<Claims>, Option<String>);

/// The worker record a request under `/api/me` names in `?worker=`, as written; `None` anywhere else.
fn named_record(uri: &axum::http::Uri) -> Option<String> {
    if !uri.path().starts_with("/api/me/") {
        return None;
    }
    uri.query()?
        .split('&')
        .find_map(|pair| pair.strip_prefix("worker="))
        .map(ToString::to_string)
}

impl MaybeAuthUser {
    /// A caller who names no record of their own.
    #[must_use]
    pub fn of(claims: Option<Claims>) -> Self {
        Self(claims, None)
    }

    /// Which of their own worker records the caller named, as written and unchecked.
    #[must_use]
    pub fn named_record(&self) -> Option<&str> {
        self.1.as_deref()
    }

    /// The caller's `sub` (user `pid`) if a valid token was presented.
    #[must_use]
    pub fn actor(&self) -> Option<&str> {
        self.0.as_ref().map(|c| c.sub.as_str())
    }

    /// The verified [`Claims`] if a valid token was presented, for the
    /// record-level authorization pass ([`authorize_record`]).
    #[must_use]
    pub fn claims(&self) -> Option<&Claims> {
        self.0.as_ref()
    }
}

/// Extracting a [`MaybeAuthUser`] never rejects: a valid token yields
/// `Some(claims)`, anything else `None`. Handlers use it to opportunistically
/// stamp the caller identity without requiring authentication.
impl<S: Send + Sync> FromRequestParts<S> for MaybeAuthUser {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let record = named_record(&parts.uri);
        if let Some(CachedClaims(claims)) = parts.extensions.get::<CachedClaims>() {
            return Ok(Self(Some(claims.clone()), record));
        }
        Ok(Self(
            bearer_claims_refetching(&parts.headers).await.ok(),
            record,
        ))
    }
}

/// Backend-agnostic pins: ABAC-policy evaluation, resource-attribute
/// derivation, masking, and the `env.*`/`derive_action`/`parse_bool`
/// helpers — none of which touch token verification, so these run
/// identically regardless of which of `paseto`/`keycloak` is compiled
/// in. Each backend's own token-verification round trip (signing,
/// `bearer_claims`, `enforce`) is pinned in that backend's own test
/// module instead (`src/auth/paseto.rs`, `src/auth/keycloak.rs`).
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_is_named_only_under_me() {
        let named = |uri: &str| named_record(&uri.parse().unwrap());
        assert_eq!(named("/api/me/skills?worker=abc").as_deref(), Some("abc"));
        assert_eq!(
            named("/api/me/time-off?year=2026&worker=abc").as_deref(),
            Some("abc")
        );
        assert_eq!(
            named("/api/me/skills?worker=").as_deref(),
            Some(""),
            "empty is named, and refused later"
        );
        for uri in [
            "/api/me/skills",
            "/api/me/skills?coworker=abc",
            "/api/workers/x/skills?worker=abc",
            "/api/mentors?worker=abc",
        ] {
            assert_eq!(named(uri), None, "{uri}");
        }
    }

    /// `parse_bool` accepts the documented truthy set and rejects the
    /// rest (including empty, `0`, and junk).
    #[test]
    fn require_auth_is_on_unless_explicitly_off() {
        for on in [
            None,
            Some(""),
            Some(" "),
            Some("1"),
            Some("true"),
            Some("junk"),
            Some("2"),
        ] {
            assert!(parse_require_auth(on), "{on:?} must leave enforcement on");
        }
        for off in ["0", "false", "FALSE", "no", "Off", " off "] {
            assert!(!parse_require_auth(Some(off)), "{off:?} turns it off");
        }
    }

    #[test]
    fn production_refuses_an_open_or_keyless_start() {
        assert!(startup_check(true, true, true).is_ok());
        assert!(
            startup_check(false, true, true).is_err(),
            "off in production"
        );
        assert!(
            startup_check(true, true, false).is_err(),
            "no key source in production"
        );
        assert!(
            startup_check(false, false, false).is_ok(),
            "development may opt out"
        );
        assert!(
            startup_check(true, false, false).is_ok(),
            "development may lack keys"
        );
    }

    #[test]
    fn the_token_lifetime_limit_parses_and_a_typo_is_refused() {
        assert_eq!(parse_max_token_lifetime(None), Ok(Some(86_400)));
        assert_eq!(parse_max_token_lifetime(Some("900")), Ok(Some(900)));
        assert_eq!(parse_max_token_lifetime(Some(" 3600 ")), Ok(Some(3600)));
        assert_eq!(parse_max_token_lifetime(Some("0")), Ok(None));
        assert_eq!(parse_max_token_lifetime(Some("OFF")), Ok(None));
        for bad in ["", "-5", "an hour", "1.5"] {
            let error = parse_max_token_lifetime(Some(bad)).unwrap_err();
            assert!(
                error.contains("MAX_TOKEN_LIFETIME_SECONDS"),
                "{bad:?}: {error}"
            );
        }
    }

    #[test]
    fn a_token_that_lives_too_long_or_has_no_issue_time_is_refused() {
        let max = Some(3600);
        assert!(
            check_token_lifetime(1_000, 1_000 + 3600, max).is_ok(),
            "exactly the limit is allowed"
        );
        assert_eq!(
            check_token_lifetime(1_000, 1_000 + 3601, max),
            Err("token lifetime exceeds the maximum")
        );
        assert_eq!(
            check_token_lifetime(0, 5_000, max),
            Err("token has no issue time")
        );
        assert!(
            check_token_lifetime(0, 5_000_000_000, None).is_ok(),
            "no limit, no check"
        );
        assert!(
            check_token_lifetime(i64::MIN + 1, i64::MAX, Some(1)).is_err(),
            "no overflow panic"
        );
        assert!(
            check_token_lifetime(5, i64::MIN, Some(1)).is_ok(),
            "a lifetime below i64::MIN is far under the maximum, not over it"
        );
    }

    #[test]
    fn parse_bool_truthy_and_falsy() {
        for t in ["1", "true", "TRUE", "Yes", "on", " on ", "ON"] {
            assert!(parse_bool(t), "{t:?} should parse true");
        }
        for f in ["", " ", "0", "false", "no", "off", "junk", "2"] {
            assert!(!parse_bool(f), "{f:?} should parse false");
        }
    }

    /// Action derivation (`authorization-attributes.md` §2): safe
    /// methods read; DELETE deletes; the crate's destructive named
    /// POSTs (merge / deduplicate / import) are destructive, not
    /// write; every other POST/PUT/PATCH writes.
    #[test]
    fn derive_action_matrix() {
        for method in [Method::GET, Method::HEAD, Method::OPTIONS] {
            assert_eq!(derive_action(&method, "/api/wards"), Action::Read);
        }
        assert_eq!(
            derive_action(&Method::DELETE, "/api/wards/1"),
            Action::Delete
        );
        for path in [
            "/api/wards/merge",
            "/api/wards/deduplicate",
            "/api/wards/import",
            "/api/workers/0c4f1e2a-0000-4000-8000-000000000001/erase",
            "/api/retention/sweep",
        ] {
            assert_eq!(derive_action(&Method::POST, path), Action::Destructive);
        }
        assert_eq!(derive_action(&Method::POST, "/api/wards"), Action::Write);
        assert_eq!(
            derive_action(&Method::POST, "/api/analysis/workforce/"),
            Action::Read
        );
        assert_eq!(
            derive_action(&Method::PUT, "/api/analysis/workforce"),
            Action::Write
        );
        assert_eq!(
            derive_action(&Method::POST, "/api/wards/check-duplicates"),
            Action::Write
        );
        assert_eq!(derive_action(&Method::PUT, "/api/wards/1"), Action::Write);
        assert_eq!(derive_action(&Method::PATCH, "/api/wards/1"), Action::Write);
        // GET on a destructive-suffixed path is still a read — only
        // POST consults the suffix list.
        assert_eq!(
            derive_action(&Method::GET, "/api/wards/merge"),
            Action::Read
        );
        // SEC-G6: a trailing slash must NOT downgrade a destructive POST to
        // Write (a non-admin `access=write` caller must not reach merge).
        for path in [
            "/api/wards/merge/",
            "/api/wards/merge//",
            "/api/wards/deduplicate/",
            "/api/wards/import/",
        ] {
            assert_eq!(
                derive_action(&Method::POST, path),
                Action::Destructive,
                "{path} must stay Destructive"
            );
        }
    }

    /// `policy_from_env` never breaks boot: bad policy JSON falls back
    /// to the built-in default policy (the pure fallback path
    /// `policy_from_env` takes on parse failure).
    #[test]
    fn policy_bad_json_falls_back_to_default() {
        assert!(Policy::from_json("{ not json").is_err());
        assert_eq!(
            Policy::from_json("{ not json").unwrap_or_else(|_| Policy::default_policy()),
            Policy::default_policy()
        );
    }

    /// Build `Claims` with the given subject attributes for the
    /// record-level decision tests (no signing needed).
    fn claims_with_attrs(attrs: &[(&str, &[&str])]) -> Claims {
        Claims {
            sub: "11111111-1111-1111-1111-111111111111".into(),
            email: "alice@example.com".into(),
            name: "Alice".into(),
            iss: "authentication-service".into(),
            aud: "main-x-service".into(),
            exp: 2_000_000_000,
            iat: 1_900_000_000,
            nbf: None,
            sid: "test-sid".into(),
            scope: Vec::new(),
            roles: Vec::new(),
            attrs: attrs
                .iter()
                .map(|(key, values)| {
                    (
                        (*key).to_string(),
                        values.iter().map(ToString::to_string).collect(),
                    )
                })
                .collect(),
        }
    }

    /// The environment-attribute derivation flags working vs after
    /// hours from a UTC hour (`authorization-attributes.md` §10).
    #[test]
    fn env_attrs_at_flags_after_hours() {
        for hour in 8..18 {
            let env = env_attrs_at(hour);
            assert_eq!(
                env["after_hours"],
                vec!["false".to_string()],
                "{hour}:00 is working hours"
            );
            assert_eq!(env["hour"], vec![hour.to_string()]);
        }
        for hour in [0, 7, 18, 22, 23] {
            assert_eq!(
                env_attrs_at(hour)["after_hours"],
                vec!["true".to_string()],
                "{hour}:00 is after hours"
            );
        }
    }

    /// A worker model for the resource-attribute tests.
    fn an_worker(
        person: uuid::Uuid,
        department: &str,
        status: &str,
    ) -> crate::models::_entities::workers::Model {
        crate::models::_entities::workers::Model {
            location: None,
            work_jurisdiction: None,
            created_at: Timestamp::now().into(),
            updated_at: Timestamp::now().into(),
            id: 1,
            pid: uuid::Uuid::new_v4(),
            person_ref: format!("person:{person}"),
            upstream_worker_ref: None,
            organization_ref: format!("organization:{}", uuid::Uuid::new_v4()),
            worker_number: "E-1001".to_string(),
            display_name: "Ada Lovelace".to_string(),
            status: status.to_string(),
            employment_type: "permanent".to_string(),
            fte_percent: 100,
            department: department.to_string(),
            job_title: "Engineer".to_string(),
            manager_pid: None,
            salary_minor: Some(3_600_000),
            salary_currency: Some("GBP".to_string()),
            hired_on: crate::dates::ymd(2026, 1, 5).unwrap().into(),
            terminated_on: None,
            engagement_ends_on: None,
            deleted_at: None,
        }
    }

    /// The record-level resource-attribute derivation maps an
    /// worker's person / department / status to the `resource.*`
    /// tokens a policy matches (`authorization-attributes.md` §9).
    #[test]
    fn worker_resource_attrs_maps_person_department_status() {
        let person = uuid::Uuid::new_v4();
        let attrs = worker_resource_attrs(&an_worker(person, "engineering", "active"));
        assert_eq!(attrs["person"], vec![person.to_string()]);
        assert_eq!(attrs["person_ref"], vec![format!("person:{person}")]);
        assert_eq!(attrs["department"], vec!["engineering".to_string()]);
        assert_eq!(attrs["status"], vec!["active".to_string()]);
        assert!(!attrs.contains_key("manager"), "no manager ⇒ no key");
    }

    /// `resource.organization_ref` (multi-organization, WPM-Rxx) is
    /// the worker's own organization URN verbatim, enabling an
    /// org-scoped policy rule the same way `resource.department`
    /// already does for department scoping.
    #[test]
    fn worker_resource_attrs_maps_organization_ref() {
        let worker = an_worker(uuid::Uuid::new_v4(), "engineering", "active");
        let org = worker.organization_ref.clone();
        let attrs = worker_resource_attrs(&worker);
        assert_eq!(attrs["organization_ref"], vec![org]);
    }

    /// The attributes drive the persona decisions through the shared
    /// engine: a `$sub` self-rule lets a worker read their own
    /// record, a department-scoped HR rule reads the department, and
    /// the mask-obligation fallback yields a masked read for others.
    #[test]
    fn worker_resource_attrs_drive_self_dept_and_masking() {
        let me = uuid::Uuid::new_v4();
        let policy = Policy::from_json(
            r#"{ "rules": [
                { "effect": "allow", "actions": ["read"], "when": { "resource.person": ["$sub"] } },
                { "effect": "allow", "actions": ["read"], "when": { "hr": ["true"], "resource.department": ["engineering"] } },
                { "effect": "allow", "actions": ["read"], "when": {}, "obligations": ["mask"] }
            ] }"#,
        )
        .expect("policy parses");
        // Self-read: the caller's sub equals the worker's person id.
        let mut own = claims_with_attrs(&[]);
        own.sub = me.to_string();
        let self_read = policy.evaluate_with_resource(
            &own,
            Action::Read,
            ENTITY,
            &worker_resource_attrs(&an_worker(me, "engineering", "active")),
        );
        assert!(self_read.allowed);
        assert_eq!(self_read.obligations.len(), 0);
        // Department-scoped HR read.
        let hr = claims_with_attrs(&[("hr", &["true"])]);
        let dept_read = policy.evaluate_with_resource(
            &hr,
            Action::Read,
            ENTITY,
            &worker_resource_attrs(&an_worker(uuid::Uuid::new_v4(), "engineering", "active")),
        );
        assert!(dept_read.allowed);
        assert_eq!(dept_read.obligations.len(), 0);
        // Anyone else falls through to the masked-read rule.
        let other = claims_with_attrs(&[]);
        let masked_read = policy.evaluate_with_resource(
            &other,
            Action::Read,
            ENTITY,
            &worker_resource_attrs(&an_worker(me, "finance", "active")),
        );
        assert!(masked_read.allowed, "falls through to the masked-read rule");
        assert!(masked_read.requires("mask"));
    }

    /// `mask_worker` redacts the salary and keeps employment facts;
    /// `payslip_view` withholds the money and the lines as `null`, never as zero, and says so.
    #[test]
    fn mask_redacts_money_and_keeps_structure() {
        let masked = mask_worker(an_worker(uuid::Uuid::new_v4(), "engineering", "active"));
        assert!(masked.salary_minor.is_none());
        assert!(masked.salary_currency.is_none());
        assert_eq!(masked.department, "engineering");
        assert_eq!(masked.job_title, "Engineer");
        let slip = crate::models::_entities::payslips::Model {
            created_at: Timestamp::now().into(),
            updated_at: Timestamp::now().into(),
            id: 1,
            pid: uuid::Uuid::new_v4(),
            run_pid: uuid::Uuid::new_v4(),
            worker_pid: uuid::Uuid::new_v4(),
            currency: "GBP".to_string(),
            gross_minor: 300_000,
            deductions: serde_json::json!([{"label": "tax", "amount_minor": 39_050}]),
            net_minor: 260_950,
            statutory_overtime_minor: 0,
            employer_cost_minor: 0,
            employer_costs: serde_json::json!([]),
            deleted_at: None,
        };
        let row = serde_json::to_value(&slip).unwrap();
        let masked = payslip_view(row.clone(), true);
        for field in WITHHELD_PAYSLIP_FIELDS {
            assert!(masked[field].is_null(), "{field} is withheld, not zero");
        }
        assert_eq!(masked["withheld"], true);
        assert_eq!(masked["currency"], "GBP");
        assert_eq!(masked["run_pid"], row["run_pid"]);
        assert_eq!(masked["worker_pid"], row["worker_pid"]);
        // Unmasked: every field as stored, a real zero included, and the flag says it is not withheld.
        let open = payslip_view(row.clone(), false);
        assert_eq!(open["withheld"], false);
        assert_eq!(open["gross_minor"], 300_000);
        assert_eq!(open["statutory_overtime_minor"], 0);
        for (field, value) in row.as_object().unwrap() {
            assert_eq!(&open[field], value, "{field}");
        }
    }

    #[tokio::test]
    async fn cached_claims_are_reused_by_extractors_without_reverification() {
        let mut claims = claims_with_attrs(&[("hr", &["true"])]);
        claims.sub = "person-cached-1".to_string();
        let mut req = axum::http::Request::builder()
            .uri("/api/workers")
            .body(())
            .unwrap();
        req.extensions_mut().insert(CachedClaims(claims));
        let (mut parts, ()) = req.into_parts();

        let auth_user = AuthUser::from_request_parts(&mut parts, &())
            .await
            .expect("AuthUser reuses CachedClaims");
        assert_eq!(auth_user.0.sub, "person-cached-1");

        let maybe_user = MaybeAuthUser::from_request_parts(&mut parts, &())
            .await
            .expect("infallible");
        assert_eq!(maybe_user.actor(), Some("person-cached-1"));
        assert_eq!(
            maybe_user.claims().map(|c| c.sub.as_str()),
            Some("person-cached-1")
        );

        // Without CachedClaims or a valid bearer header, AuthUser fails 401 and MaybeAuthUser yields None.
        let (mut empty_parts, ()) = axum::http::Request::builder()
            .uri("/api/workers")
            .body(())
            .unwrap()
            .into_parts();
        assert_eq!(
            AuthUser::from_request_parts(&mut empty_parts, &())
                .await
                .err()
                .map(|(s, _)| s),
            Some(StatusCode::UNAUTHORIZED)
        );
        let anon = MaybeAuthUser::from_request_parts(&mut empty_parts, &())
            .await
            .expect("infallible");
        assert!(anon.claims().is_none());
        assert!(anon.actor().is_none());
    }

    #[tokio::test]
    async fn policy_helpers_record_authorization_and_refetch_paths_work_without_env() {
        assert!(require_auth());
        assert_eq!(max_token_lifetime_setting(), Ok(()));
        assert!(!key_source_configured());
        assert_eq!(validate_keycloak_setting(false), Ok(()));
        #[cfg(feature = "keycloak")]
        assert!(validate_keycloak_setting(true).is_err());
        #[cfg(feature = "paseto")]
        assert_eq!(validate_keycloak_setting(true), Ok(()));

        assert!(try_policy_from_env().unwrap().is_none());
        assert_eq!(validate_policy_setting(false), Ok(()));
        #[cfg(feature = "keycloak")]
        assert!(validate_policy_setting(true).is_err());
        #[cfg(feature = "paseto")]
        assert_eq!(validate_policy_setting(true), Ok(()));

        let _ = policy_from_env();
        let _ = policy().current();
        reload_policy();
        spawn_policy_watcher();
        assert!(file_mtime("/definitely/missing/policy.json").is_none());
        assert!(file_mtime(env!("CARGO_MANIFEST_DIR")).is_some());

        // `parse_policy_strict` migrates legacy `hcm` entity and rejects invalid JSON.
        let legacy = r#"{"rules":[{"id":"r1","effect":"allow","actions":["read"],"when":{"entity":["hcm"]}}]}"#;
        let parsed = parse_policy_strict(legacy).expect("legacy policy parses");
        let reader = claims_with_attrs(&[]);
        assert!(authorize_request(&reader, &Method::GET, "/api/workers", &parsed).is_ok());
        assert!(parse_policy_strict("{not valid json").is_err());

        // `authorize_request` denies destructive action for a non-admin under default policy.
        let default_pol = Policy::default_policy();
        assert!(authorize_request(&reader, &Method::GET, "/api/workers", &default_pol).is_ok());
        assert_eq!(
            authorize_request(&reader, &Method::POST, "/api/retention/sweep", &default_pol)
                .unwrap_err()
                .0,
            StatusCode::FORBIDDEN
        );

        // `record_attrs` with a manager_pid and `request_env_attrs`.
        let mgr = uuid::Uuid::new_v4();
        let attrs = record_attrs(&RecordFacts {
            person_ref: "person:00000000-0000-0000-0000-000000000001",
            department: "clinical",
            status: "active",
            organization_ref: "organization:00000000-0000-0000-0000-000000000002",
            manager_pid: Some(mgr),
        });
        assert_eq!(attrs["manager"], vec![mgr.to_string()]);
        let env_attrs = request_env_attrs();
        assert!(env_attrs.contains_key("hour") && env_attrs.contains_key("after_hours"));

        // `authorize_record` and `acting_for_other`.
        assert_eq!(
            authorize_record(&MaybeAuthUser::of(None), Action::Read, &attrs)
                .unwrap_err()
                .0,
            StatusCode::UNAUTHORIZED
        );
        let mut user = claims_with_attrs(&[("access", &["write"])]);
        user.sub = "00000000-0000-0000-0000-000000000001".to_string();
        assert!(
            authorize_record(&MaybeAuthUser::of(Some(user.clone())), Action::Read, &attrs).is_ok()
        );
        assert_eq!(
            authorize_record(
                &MaybeAuthUser::of(Some(user.clone())),
                Action::Destructive,
                &attrs
            )
            .unwrap_err()
            .0,
            StatusCode::FORBIDDEN
        );
        assert!(!acting_for_other(
            &MaybeAuthUser::of(Some(user.clone())),
            "person:00000000-0000-0000-0000-000000000001"
        ));
        assert!(acting_for_other(
            &MaybeAuthUser::of(Some(user)),
            "person:00000000-0000-0000-0000-000000000099"
        ));
        assert!(!acting_for_other(
            &MaybeAuthUser::of(None),
            "person:00000000-0000-0000-0000-000000000099"
        ));

        // `env_or`, `monotonic_ms`, `refusal_is_unknown_key`, and refetch helpers.
        assert_eq!(
            env_or("WORKFORCE_PLANNING_MANAGEMENT_AUTH_TEST_ABSENT_999", "def"),
            "def"
        );
        assert!(monotonic_ms() < u64::MAX);
        assert!(!refusal_is_unknown_key(&(
            StatusCode::FORBIDDEN,
            "unknown key".to_string()
        )));
        assert_eq!(init_key_refetch(), Ok(()));
        refetch_keys_once().await;
    }
}
