//! The `keycloak` backend: this service verifies a Keycloak-issued JWT
//! directly against the realm's JWKS — no PASETO, no sibling
//! authentication service in this request path. Everything downstream
//! of a verified [`Claims`] — the ABAC engine, masking,
//! `AuthUser`/`MaybeAuthUser` — lives in the parent [`super`] module
//! and is shared with the `paseto` backend; this module owns only "how
//! do we turn a bearer header into `Claims`", plus the realm-claim →
//! ABAC `attrs` mapping below.
//!
//! This is a *different* Keycloak integration point from the one in
//! `spec/auth.md`'s "Keycloak as the identity provider" runbook: that
//! runbook covers pointing the *sibling authentication service* at
//! Keycloak as its own upstream `IdP` (via that service's own
//! `AUTH_OIDC_*` config), after which it keeps minting PASETO for this
//! crate's `paseto` backend to verify, unchanged. This module instead
//! lets this service skip that service entirely and verify a
//! Keycloak-issued JWT itself.
//!
//! ## Key source
//!
//! The process-wide [`verifier`] is seeded once at boot ([`init`] is
//! called from `App::after_routes`) and built from the environment:
//!
//! - `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_URL` — the realm's JWKS endpoint (Keycloak:
//!   `<issuer>/protocol/openid-connect/certs`). Set (non-blank) ⇒
//!   fetched over HTTP **once at boot**; on failure, or with the URL
//!   unset/blank, the verifier keeps an empty JWKS — every token is
//!   rejected, but the service still boots, matching the `paseto`
//!   backend's fail-safe posture for an unset `WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS`. The
//!   JWKS is then **re-fetched periodically** ([`spawn_key_refresh`])
//!   so a key rotation is picked up without a restart (interval
//!   `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_REFRESH_SECS`, default 1 h; `0` disables).
//! - `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_ISSUER` — expected `iss` (the realm issuer URL,
//!   e.g. `https://keycloak.example/realms/wpm`).
//! - `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_AUDIENCE` — expected `aud` (the confidential client
//!   id registered for this deployment). Keycloak may emit `aud` as a
//!   bare string or an array; both are accepted.
//!
//! `iss`/`aud` are checked explicitly in [`bearer_claims`] rather than
//! through `jsonwebtoken`'s own issuer/audience validation, so the
//! check is visible here and independent of that crate's exact
//! validation semantics. The algorithm allow-list ([`Validation`]) is
//! fixed to `RS256`/`ES256` regardless of the token's own `alg` header,
//! guarding against an algorithm-confusion downgrade.
//!
//! ## Claim mapping
//!
//! Realm-mapper configuration a deployment sets up in Keycloak, and
//! the WPM ABAC `attrs` key each produces (mirrors, and should stay in
//! sync with, the table in `spec/auth.md`):
//!
//! | WPM `attrs` key | Keycloak source |
//! |---|---|
//! | `hr` | realm role `wpm-hr` present ⇒ `["true"]` |
//! | `payroll` | realm role `wpm-payroll` present ⇒ `["true"]` |
//! | `resource_manager` | realm role `wpm-resource-manager` present ⇒ `["true"]` (WPM-R276) |
//! | `payroll_compliance_inspector` | realm role `wpm-payroll-compliance-inspector` present ⇒ `["true"]` (WPM-R316); with `hr`, `payroll`, `svc` or `access=admin` beside it the token is that persona, not an inspector |
//! | `svc` | realm role `wpm-svc` present ⇒ `["true"]` (service-account callers only) |
//! | `access` | realm role `wpm-admin` ⇒ `["admin"]`; else `wpm-hr` ⇒ `["write"]`; else absent |
//! | `department` | `groups` claim (group-membership mapper): each path's leaf segment |
//! | `organization_ref` | `organization_ref` claim (custom user/group attribute mapper): verbatim, multi-valued |
//!
//! `resource.person = $sub` self-rules need no mapper: `$sub` is
//! Keycloak's own `sub` claim, relayed as-is.
//!
//! ## Microsoft Entra ID (WPM-R93)
//!
//! The same backend verifies an **Entra ID v2 access token** (set
//! `requestedAccessTokenVersion` to `2` in the application manifest):
//!
//! | Setting | Entra value |
//! |---|---|
//! | `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_URL` | `https://login.microsoftonline.com/<tenant>/discovery/v2.0/keys` |
//! | `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_ISSUER` | `https://login.microsoftonline.com/<tenant>/v2.0` |
//! | `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_AUDIENCE` | the application (client) id |
//! | `WORKFORCE_PLANNING_MANAGEMENT_OIDC_SUBJECT_CLAIM` | `oid` (see below) |
//!
//! Differences from Keycloak, all handled here: app roles arrive in a
//! **top-level `roles`** claim (read as well as `realm_access.roles`, so the
//! personas `wpm-hr`, `wpm-payroll`, `wpm-svc` and `wpm-admin` work the same);
//! `sub` is **different for every application**, so `WORKFORCE_PLANNING_MANAGEMENT_OIDC_SUBJECT_CLAIM=oid`
//! takes the subject from the tenant-wide object id instead (a token with no
//! `oid` is then refused); and `groups` holds group **object ids**, not names,
//! so the `department` attribute is a GUID there (use app roles for personas).
//! See `spec/operations/entra-sign-in.md`.

use super::{
    BTreeMap, Claims, ENTITY, Method, OnceLock, Policy, StatusCode, derive_action, env_or,
    is_public_path,
};
use crate::absent::AbsentIsEmpty as _;
use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;
use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{Algorithm, DecodingKey, Header as JwtHeader, Validation};

/// The raw claims of a Keycloak-issued JWT — only the fields the claim
/// mapping above reads. Deserialized once per request, then folded
/// into this crate's backend-agnostic [`Claims`] by [`bearer_claims`].
#[derive(serde::Deserialize)]
struct KeycloakClaims {
    sub: String,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    preferred_username: Option<String>,
    iss: String,
    /// Keycloak emits either a bare string or an array here depending
    /// on realm/client configuration; checked against the configured
    /// audience in [`bearer_claims`] without assuming a shape.
    aud: serde_json::Value,
    exp: i64,
    iat: i64,
    #[serde(default)]
    nbf: Option<i64>,
    #[serde(default)]
    sid: Option<String>,
    #[serde(default)]
    realm_access: Option<RealmAccess>,
    /// Entra ID app roles: a top-level array (Keycloak uses `realm_access`).
    #[serde(default)]
    roles: Option<Vec<String>>,
    /// Entra object id: the user's id across the whole tenant (unlike `sub`,
    /// which is different for every application).
    #[serde(default)]
    oid: Option<String>,
    #[serde(default)]
    groups: Option<Vec<String>>,
    #[serde(default)]
    organization_ref: Option<Vec<String>>,
    /// How the person signed in (RFC 8176): an array of method names; some providers send one string. Read only to
    /// check [`KeyMaterial::auth_context`] (WPM-R269); never stored or logged.
    #[serde(default)]
    amr: Option<serde_json::Value>,
    /// The assurance class the sign-in reached, as the provider names it.
    #[serde(default)]
    acr: Option<serde_json::Value>,
}

/// The `realm_access` claim's shape (a Keycloak default protocol
/// mapper): the caller's realm roles.
#[derive(serde::Deserialize)]
struct RealmAccess {
    #[serde(default)]
    roles: Vec<String>,
}

impl KeycloakClaims {
    /// Every role the token carries: Keycloak's `realm_access.roles` and
    /// Entra's top-level `roles`, once each.
    fn all_roles(&self) -> Vec<String> {
        let mut roles: Vec<String> = self
            .realm_access
            .as_ref()
            .map_or_else(Vec::new, |r| r.roles.clone());
        for role in self.roles.iter().flatten() {
            if !roles.contains(role) {
                roles.push(role.clone());
            }
        }
        roles
    }

    /// The `amr` values the token shows: the strings of an array, or one string. Anything else shows nothing.
    fn amr_values(&self) -> Vec<String> {
        match &self.amr {
            Some(serde_json::Value::Array(values)) => values
                .iter()
                .filter_map(|v| v.as_str().map(ToString::to_string))
                .collect(),
            Some(serde_json::Value::String(one)) => vec![one.clone()],
            _ => Vec::new(),
        }
    }

    /// The `acr` the token shows, if it is a string.
    fn acr_value(&self) -> Option<&str> {
        self.acr.as_ref().and_then(serde_json::Value::as_str)
    }

    /// The subject: `sub`, or the claim named by `selector` (`oid`).
    /// `None` when the selected claim is missing.
    fn subject(&self, selector: &str) -> Option<String> {
        match selector {
            "oid" => self.oid.clone().filter(|v| !v.is_empty()),
            _ => Some(self.sub.clone()),
        }
    }
}

/// The realm role (Keycloak) or app role (Entra) of an external payroll compliance inspector (WPM-R316).
const INSPECTOR_ROLE: &str = "wpm-payroll-compliance-inspector";

/// Map a verified Keycloak JWT's claims to the ABAC `attrs` this
/// crate's policy engine already reads. See the module docs' claim
/// mapping table for the realm-mapper configuration this expects.
fn attrs_from_keycloak_claims(claims: &KeycloakClaims) -> BTreeMap<String, Vec<String>> {
    let mut attrs = BTreeMap::new();
    let roles = claims.all_roles();
    let has_role = |role: &str| roles.iter().any(|r| r == role);
    if has_role("wpm-hr") {
        attrs.insert("hr".to_string(), vec!["true".to_string()]);
    }
    if has_role("wpm-payroll") {
        attrs.insert("payroll".to_string(), vec!["true".to_string()]);
    }
    if has_role("wpm-resource-manager") {
        attrs.insert("resource_manager".to_string(), vec!["true".to_string()]);
    }
    if has_role("wpm-svc") {
        attrs.insert("svc".to_string(), vec!["true".to_string()]);
    }
    // An external payroll compliance inspector (WPM-R316). The role alone grants the two aggregate reads and nothing
    // else, and no access level (WPM-T746: the mapping was documented and not made, so no Keycloak or Entra sign-in
    // could be an inspector).
    if has_role(INSPECTOR_ROLE) {
        attrs.insert(
            crate::rules::access::PAYROLL_COMPLIANCE_INSPECTOR.to_string(),
            vec!["true".to_string()],
        );
    }
    // The access level follows a role. Signing in alone grants none: a person's own writes go through the self-service
    // routes, which do not read it.
    let access = if has_role("wpm-admin") {
        Some("admin")
    } else if has_role("wpm-hr") {
        Some("write")
    } else {
        None
    };
    if let Some(access) = access {
        attrs.insert("access".to_string(), vec![access.to_string()]);
    }
    if let Some(groups) = &claims.groups {
        let departments: Vec<String> = groups
            .iter()
            .filter_map(|g| g.rsplit('/').next())
            .filter(|leaf| !leaf.is_empty())
            .map(ToString::to_string)
            .collect();
        if !departments.is_empty() {
            attrs.insert("department".to_string(), departments);
        }
    }
    if let Some(org_refs) = &claims.organization_ref
        && !org_refs.is_empty()
    {
        attrs.insert("organization_ref".to_string(), org_refs.clone());
    }
    attrs
}

/// This backend's hot-reloadable key material: the realm's JWKS plus
/// the issuer/audience every token is checked against.
/// `authentication-verifier` has no JWKS concept, so this is a small
/// local equivalent of its `Verifier`.
#[derive(Clone)]
pub struct KeyMaterial {
    jwks: std::sync::Arc<JwkSet>,
    issuer: String,
    audience: String,
    /// Which claim is the subject: `sub` (default) or `oid` (Entra ID).
    subject_claim: String,
    /// What a token must show of its sign-in (`amr`, `acr`), if the deployer requires it (WPM-R269).
    auth_context: Option<crate::rules::auth_context::Requirement>,
}

/// A minimal hot-swappable holder, mirroring
/// `authentication_verifier::ReloadableVerifier`'s `.current()`/
/// `.store()` shape so `src/app.rs` needs no `#[cfg]` to call whichever
/// backend is active.
pub struct Reloadable<T>(std::sync::Mutex<std::sync::Arc<T>>);

impl<T: Clone> Reloadable<T> {
    /// Wrap an initial value.
    fn new(value: T) -> Self {
        Self(std::sync::Mutex::new(std::sync::Arc::new(value)))
    }

    /// A cheap clone of the current value.
    #[must_use]
    pub fn current(&self) -> T {
        (**self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner))
        .clone()
    }

    /// Swap in a new value; a caller already holding a snapshot from
    /// [`Reloadable::current`] keeps using theirs.
    pub fn store(&self, value: T) {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = std::sync::Arc::new(value);
    }
}

/// An empty JWKS: rejects every token until a real key set is fetched.
/// Built by deserializing rather than a struct literal, since
/// `jsonwebtoken::jwk::Jwk`/`JwkSet` are meant to be built from wire
/// JSON, not constructed directly.
fn empty_jwks() -> JwkSet {
    JwkSet { keys: Vec::new() }
}

/// Build the process-wide [`KeyMaterial`] from the environment: issuer,
/// audience, and an empty JWKS (populated by [`init`]'s boot fetch).
fn build_from_env() -> KeyMaterial {
    KeyMaterial {
        jwks: std::sync::Arc::new(empty_jwks()),
        issuer: env_or("WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_ISSUER", ""),
        audience: env_or("WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_AUDIENCE", ""),
        subject_claim: env_or("WORKFORCE_PLANNING_MANAGEMENT_OIDC_SUBJECT_CLAIM", "sub"),
        // The start refuses a setting that does not read (`check_auth_context`). If one is ever read here all the same,
        // it admits no one.
        auth_context: auth_context_from_env()
            .unwrap_or_else(|_| Some(crate::rules::auth_context::Requirement::unsatisfiable())),
    }
}

/// The setting that says what a token must show of its sign-in (WPM-R269).
pub const AUTH_CONTEXT_SETTING: &str = "WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH_CONTEXT";

fn auth_context_from_env() -> Result<Option<crate::rules::auth_context::Requirement>, String> {
    crate::rules::auth_context::parse(crate::compat::env_var(AUTH_CONTEXT_SETTING).as_deref())
}

/// Read the authentication-context setting at start, so one that does not read stops the service and is never taken
/// as "no requirement" (WPM-R269). Says in the log what is required, once.
///
/// # Errors
///
/// The setting does not read.
pub fn check_auth_context() -> Result<(), String> {
    match auth_context_from_env() {
        Ok(None) => Ok(()),
        Ok(Some(requirement)) => {
            tracing::info!(
                requires = %requirement.describe(),
                "a token is accepted only if its sign-in shows the required authentication context"
            );
            Ok(())
        }
        Err(problem) => Err(format!("{AUTH_CONTEXT_SETTING}: {problem}")),
    }
}

/// The process-wide **hot-reloadable** key material. Lazily built from
/// the environment on first use ([`build_from_env`]); [`init`] swaps in
/// the boot-time fetched JWKS, and [`spawn_key_refresh`] swaps in a
/// re-fetched JWKS periodically (**key rotation without a restart**).
static KEY_MATERIAL: OnceLock<Reloadable<KeyMaterial>> = OnceLock::new();

/// The process-wide reloadable key material. Read the active snapshot
/// with `verifier().current()` per request; it is swapped by [`init`]
/// (boot fetch) and [`spawn_key_refresh`] (periodic re-fetch).
#[must_use]
pub fn verifier() -> &'static Reloadable<KeyMaterial> {
    KEY_MATERIAL.get_or_init(|| Reloadable::new(build_from_env()))
}

/// Fetch the JWKS at `url`; `None` (warn-logged) on any network or
/// parse failure, so the caller can fall back to whatever key material
/// it already has. Short timeout, no redirects — the same SSRF
/// posture as this crate's other upstream fetch
/// (`clients::reqwest_get_json`, security invariant 7).
async fn fetch_jwks(url: &str) -> Option<JwkSet> {
    // reqwest has no rustls provider of its own: choose `ring` before building a client, whatever ran first (idempotent).
    crate::shared_cache::install_tls_provider();
    let Ok(client) = reqwest::Client::builder()
        .timeout(super::key_refetch::FETCH_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
    else {
        return None;
    };
    let response = match client.get(url).send().await {
        Ok(response) => response,
        Err(error) => {
            tracing::warn!(url, %error, "Keycloak JWKS fetch failed");
            return None;
        }
    };
    if !response.status().is_success() {
        tracing::warn!(
            url,
            status = %response.status(),
            "Keycloak JWKS fetch returned a non-success status"
        );
        return None;
    }
    match response.json::<JwkSet>().await {
        Ok(jwks) => {
            tracing::info!(
                url,
                keys = jwks.keys.len(),
                "Keycloak JWKS fetched over HTTP"
            );
            Some(jwks)
        }
        Err(error) => {
            tracing::warn!(url, %error, "Keycloak JWKS response unparsable");
            None
        }
    }
}

/// Seed the process-wide [`verifier`] before the app serves traffic
/// (called from `App::after_routes`). A no-op when
/// `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_URL` is unset/blank; on a failed fetch the
/// env-built (empty) JWKS stands, so the service always boots.
pub async fn init() {
    let Some(url) = crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_URL")
        .filter(|s| !s.trim().is_empty())
    else {
        return;
    };
    if let Some(jwks) = fetch_jwks(url.trim()).await {
        let current = verifier().current();
        verifier().store(KeyMaterial {
            jwks: std::sync::Arc::new(jwks),
            ..current
        });
    }
}

/// The refusal for a token whose `kid` is not in the key set held. The refetch (WPM-R300) recognises it by this text.
const UNKNOWN_KEY: &str = "unknown signing key";

/// Whether a `401` message says the token's `kid` is not held, so a refetch may find it (WPM-R300).
#[must_use]
pub fn is_unknown_key(message: &str) -> bool {
    message == UNKNOWN_KEY
}

/// Store a fetched key set over the live one, unless it is empty: an empty set must never replace a good one (WPM-R300).
fn store_keys(jwks: JwkSet) -> bool {
    if jwks.keys.is_empty() {
        return false;
    }
    let current = verifier().current();
    verifier().store(KeyMaterial {
        jwks: std::sync::Arc::new(jwks),
        ..current
    });
    true
}

/// Fetch the key set once, now, and keep what is held if the fetch fails (WPM-R300). The gate decides whether this runs.
pub async fn refetch_keys() {
    let Some(url) = crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_URL")
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty())
    else {
        return;
    };
    if fetch_jwks(&url).await.is_some_and(store_keys) {
        tracing::info!("refetched Keycloak JWKS for an unknown kid");
    } else {
        tracing::warn!("Keycloak JWKS refetch failed or was empty; keeping current keys");
    }
}

/// Default JWKS refresh interval (seconds) when
/// `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_REFRESH_SECS` is unset — mirrors the `paseto`
/// backend's own default.
const KEY_REFRESH_DEFAULT_SECS: u64 = 3600;

/// Spawn a background task that periodically re-fetches the realm's
/// JWKS from `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_URL` and swaps it into the live
/// [`verifier`], so a **key rotation** at Keycloak is picked up
/// **without restarting** this service. On a failed fetch it keeps the
/// current JWKS. Interval from `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_REFRESH_SECS`
/// (default [`KEY_REFRESH_DEFAULT_SECS`]); **`0` disables** the loop.
///
/// A no-op when `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_URL` is unset. Call once at boot
/// (`app.rs::after_routes`).
///
/// # Errors
///
/// A refresh interval that is set but is not a whole number of seconds (RCA-IN-4).
pub fn spawn_key_refresh() -> Result<(), String> {
    let Some(url) = crate::compat::env_var("WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_URL")
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty())
    else {
        return Ok(());
    };
    let secs = crate::settings::refresh_secs(
        "WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_REFRESH_SECS",
        KEY_REFRESH_DEFAULT_SECS,
    )?;
    if secs == 0 {
        return Ok(()); // explicitly disabled
    }
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(secs));
        ticker.tick().await; // the first tick is immediate — skip it
        loop {
            ticker.tick().await;
            if let Some(jwks) = fetch_jwks(&url).await
                && store_keys(jwks)
            {
                tracing::info!("refreshed Keycloak JWKS");
            } else {
                tracing::warn!("Keycloak JWKS refresh failed; keeping current keys");
            }
        }
    });
    tracing::info!(
        secs,
        "polling WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_URL for key rotation"
    );
    Ok(())
}

/// Extract and verify the bearer token from request headers, mapping
/// it to this crate's backend-agnostic [`Claims`]. Pure (the key
/// material is passed in), so it is unit-testable without the global.
///
/// # Errors
///
/// `401` when the `Authorization` header is missing, is not a bearer
/// token, the token is malformed, its `kid` is not in `key_material`'s
/// JWKS, its signature/expiry/not-before fails, or its `iss`/`aud`
/// does not match `key_material`.
pub fn bearer_claims(
    headers: &HeaderMap,
    key_material: &KeyMaterial,
) -> Result<Claims, (StatusCode, String)> {
    let unauthorized = |msg: &str| (StatusCode::UNAUTHORIZED, msg.to_string());

    let header = headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| unauthorized("missing authorization header"))?;
    let token = header
        .strip_prefix("Bearer ")
        .or_else(|| header.strip_prefix("bearer "))
        .ok_or_else(|| unauthorized("expected bearer token"))?
        .trim();

    let jwt_header: JwtHeader =
        jsonwebtoken::decode_header(token).map_err(|_| unauthorized("malformed token header"))?;
    let kid = jwt_header
        .kid
        .as_deref()
        .ok_or_else(|| unauthorized("token header missing kid"))?;
    let jwk = key_material
        .jwks
        .find(kid)
        .ok_or_else(|| unauthorized(UNKNOWN_KEY))?;
    let decoding_key =
        DecodingKey::from_jwk(jwk).map_err(|_| unauthorized("unusable signing key"))?;

    // The algorithm allow-list is fixed here, independent of the
    // token's own (attacker-controlled) `alg` header, guarding against
    // an algorithm-confusion downgrade.
    // `jsonwebtoken` refuses a validation list that mixes key families
    // (RS256 + ES256) with `InvalidAlgorithm`, so the single algorithm
    // checked is the header's — but only if it is on the allow-list.
    let algorithm = [Algorithm::RS256, Algorithm::ES256]
        .into_iter()
        .find(|allowed| *allowed == jwt_header.alg)
        .ok_or_else(|| unauthorized("unsupported signing algorithm"))?;
    let mut validation = Validation::new(algorithm);
    // `iss`/`aud` are checked explicitly below instead.
    validation.validate_aud = false;
    validation.validate_nbf = true;

    let data = jsonwebtoken::decode::<KeycloakClaims>(token, &decoding_key, &validation)
        .map_err(|error| unauthorized(&error.to_string()))?;
    let claims = data.claims;

    if claims.iss != key_material.issuer {
        return Err(unauthorized("unexpected issuer"));
    }
    let audience_matches = match &claims.aud {
        serde_json::Value::String(aud) => *aud == key_material.audience,
        serde_json::Value::Array(values) => values
            .iter()
            .any(|v| v.as_str() == Some(key_material.audience.as_str())),
        _ => false,
    };
    if !audience_matches {
        return Err(unauthorized("unexpected audience"));
    }

    // The deployer's rule on how the person signed in (WPM-R269): after the signature, issuer and audience, so only a
    // genuine token is told what is missing. The refusal names the requirement and nothing of the token.
    if let Some(requirement) = &key_material.auth_context
        && !requirement.satisfied_by(&claims.amr_values(), claims.acr_value())
    {
        return Err(unauthorized(&format!(
            "this service accepts only a sign-in that shows {}",
            requirement.describe()
        )));
    }

    // Derived before the fields move below: they borrow the whole struct.
    let attrs = attrs_from_keycloak_claims(&claims);
    let roles = claims.all_roles();
    let sub = claims
        .subject(&key_material.subject_claim)
        .ok_or_else(|| unauthorized("token has no subject claim"))?;
    super::within_lifetime(Claims {
        sub,
        email: claims.email.or_empty(),
        name: claims.name.or(claims.preferred_username).or_empty(),
        iss: key_material.issuer.clone(),
        aud: key_material.audience.clone(),
        exp: claims.exp,
        iat: claims.iat,
        nbf: claims.nbf,
        sid: claims.sid.or_empty(),
        scope: Vec::new(),
        roles,
        attrs,
    })
}

/// The blanket-enforcement decision: authentication, then ABAC
/// authorization. `Ok(())` ⇒ let the request through; `Err((401|403,
/// msg))` ⇒ reject. Pure: the caller passes the flag, method, path,
/// headers, key material and policy, so it is fully unit-testable
/// without booting the app or a database. Mirrors the `paseto`
/// backend's `enforce` exactly, aside from the key-material type.
///
/// # Errors
///
/// `401` when enforcement is on, the path is not public, and the
/// request carries no valid bearer token. `403` when the token is
/// valid but the ABAC policy denies the derived action (the message
/// names the deciding rule, per `authorization-attributes.md` §5).
pub fn enforce(
    require_auth: bool,
    method: &Method,
    path: &str,
    headers: &HeaderMap,
    key_material: &KeyMaterial,
    policy: &Policy,
) -> Result<(), (StatusCode, String)> {
    if !require_auth || is_public_path(path) {
        return Ok(());
    }
    let claims = bearer_claims(headers, key_material)?;
    let decision = policy.evaluate(&claims, derive_action(method, path), ENTITY);
    if decision.allowed {
        Ok(())
    } else {
        Err((StatusCode::FORBIDDEN, decision.reason))
    }
}

/// Pins for the claim-to-`attrs` mapping (pure, no crypto) and the
/// token-verification round trip (an in-process ES256 keypair signs
/// test tokens and a matching JWKS verifies them — the JWKS/JWT
/// equivalent of `paseto`'s in-process Ed25519 pins). This module is
/// new and, unlike `paseto`'s, has never been exercised against a real
/// Keycloak realm or compiled in this environment — treat it as a
/// starting point for review, not a finished, field-proven path.
#[cfg(test)]
mod tests {
    use super::*;
    use aws_lc_rs::signature::KeyPair;
    use base64::Engine;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;

    const ISSUER: &str = "https://keycloak.example/realms/wpm";
    const AUDIENCE: &str = "wpm-service";

    /// Claim-mapping pins, no crypto: build a [`KeycloakClaims`]
    /// directly and check the derived `attrs`.
    fn claims(roles: &[&str], groups: &[&str], organization_ref: &[&str]) -> KeycloakClaims {
        KeycloakClaims {
            sub: "11111111-1111-1111-1111-111111111111".to_string(),
            email: Some("alice@example.com".to_string()),
            name: Some("Alice".to_string()),
            preferred_username: None,
            iss: ISSUER.to_string(),
            aud: serde_json::json!(AUDIENCE),
            exp: 2_000_000_000,
            iat: 1_999_996_400,
            nbf: None,
            sid: Some("test-sid".to_string()),
            realm_access: Some(RealmAccess {
                roles: roles.iter().map(ToString::to_string).collect(),
            }),
            roles: None,
            oid: None,
            groups: (!groups.is_empty()).then(|| groups.iter().map(ToString::to_string).collect()),
            organization_ref: (!organization_ref.is_empty())
                .then(|| organization_ref.iter().map(ToString::to_string).collect()),
            amr: None,
            acr: None,
        }
    }

    #[test]
    fn plain_authenticated_human_gets_no_access_level() {
        let attrs = attrs_from_keycloak_claims(&claims(&[], &[], &[]));
        assert!(!attrs.contains_key("access"));
        assert!(!attrs.contains_key("hr"));
        assert!(!attrs.contains_key("payroll"));
        assert!(!attrs.contains_key("svc"));
    }

    #[test]
    fn realm_roles_map_to_hr_payroll_svc_and_admin() {
        let attrs = attrs_from_keycloak_claims(&claims(&["wpm-hr"], &[], &[]));
        assert_eq!(attrs["hr"], vec!["true".to_string()]);
        assert_eq!(attrs["access"], vec!["write".to_string()]);

        let attrs = attrs_from_keycloak_claims(&claims(&["wpm-payroll"], &[], &[]));
        assert_eq!(attrs["payroll"], vec!["true".to_string()]);
        assert!(
            !attrs.contains_key("access"),
            "payroll reads; it does not write"
        );

        let attrs = attrs_from_keycloak_claims(&claims(&["wpm-svc"], &[], &[]));
        assert_eq!(attrs["svc"], vec!["true".to_string()]);

        let attrs = attrs_from_keycloak_claims(&claims(&["wpm-resource-manager"], &[], &[]));
        assert_eq!(attrs["resource_manager"], vec!["true".to_string()]);
        assert!(!attrs.contains_key("access"), "no general write");
        assert!(!attrs.contains_key("hr") && !attrs.contains_key("payroll"));

        let attrs = attrs_from_keycloak_claims(&claims(&["wpm-admin"], &[], &[]));
        assert_eq!(attrs["access"], vec!["admin".to_string()]);
    }

    /// WPM-T746: the inspector's role maps to its attribute and to nothing else; a near-miss name maps to nothing.
    #[test]
    fn the_inspector_role_maps_to_its_attribute_alone() {
        let attrs =
            attrs_from_keycloak_claims(&claims(&["wpm-payroll-compliance-inspector"], &[], &[]));
        assert_eq!(
            attrs["payroll_compliance_inspector"],
            vec!["true".to_string()]
        );
        assert_eq!(
            attrs.len(),
            1,
            "no access level, no other persona: {attrs:?}"
        );
        for near in [
            "wpm-payroll-compliance",
            "wpm-payroll-compliance-inspectors",
            "payroll-compliance-inspector",
        ] {
            let attrs = attrs_from_keycloak_claims(&claims(&[near], &[], &[]));
            assert!(attrs.is_empty(), "{near}: {attrs:?}");
        }
        // The payroll role is not the inspector's, and the inspector's is not payroll's.
        let attrs = attrs_from_keycloak_claims(&claims(&["wpm-payroll"], &[], &[]));
        assert!(!attrs.contains_key("payroll_compliance_inspector"));
    }

    #[test]
    fn group_paths_map_to_department_leaf_segments() {
        let attrs =
            attrs_from_keycloak_claims(&claims(&[], &["/org/engineering", "/org/finance"], &[]));
        let mut department = attrs["department"].clone();
        department.sort();
        assert_eq!(
            department,
            vec!["engineering".to_string(), "finance".to_string()]
        );
    }

    #[test]
    fn organization_ref_is_relayed_verbatim_and_multi_valued() {
        let attrs = attrs_from_keycloak_claims(&claims(
            &[],
            &[],
            &[
                "organization:11111111-1111-1111-1111-111111111111",
                "organization:2",
            ],
        ));
        assert_eq!(
            attrs["organization_ref"],
            vec![
                "organization:11111111-1111-1111-1111-111111111111".to_string(),
                "organization:2".to_string(),
            ]
        );
    }

    /// Generate a throwaway ES256 (P-256) keypair for signing test
    /// tokens, returning the PKCS8 DER (for `EncodingKey::from_ec_der`)
    /// and the base64url `x`/`y` coordinates (for the matching JWKS
    /// entry `DecodingKey::from_jwk` verifies against).
    fn generate_es256_test_key() -> (Vec<u8>, String, String) {
        let rng = aws_lc_rs::rand::SystemRandom::new();
        let pkcs8 = aws_lc_rs::signature::EcdsaKeyPair::generate_pkcs8(
            &aws_lc_rs::signature::ECDSA_P256_SHA256_FIXED_SIGNING,
            &rng,
        )
        .expect("generate EC keypair");
        let key_pair = aws_lc_rs::signature::EcdsaKeyPair::from_pkcs8(
            &aws_lc_rs::signature::ECDSA_P256_SHA256_FIXED_SIGNING,
            pkcs8.as_ref(),
        )
        .expect("parse generated keypair");
        let public = key_pair.public_key().as_ref();
        assert_eq!(
            public.len(),
            65,
            "uncompressed P-256 point (0x04 || X || Y)"
        );
        let x = URL_SAFE_NO_PAD.encode(&public[1..33]);
        let y = URL_SAFE_NO_PAD.encode(&public[33..65]);
        (pkcs8.as_ref().to_vec(), x, y)
    }

    /// The [`KeyMaterial`] a test verifies against: a JWKS holding one
    /// EC key at `kid`, plus the configured issuer/audience.
    fn key_material(kid: &str, x: &str, y: &str, issuer: &str, audience: &str) -> KeyMaterial {
        let jwks_json = format!(
            r#"{{"keys":[{{"kty":"EC","crv":"P-256","kid":"{kid}","x":"{x}","y":"{y}","use":"sig","alg":"ES256"}}]}}"#
        );
        KeyMaterial {
            jwks: std::sync::Arc::new(serde_json::from_str(&jwks_json).expect("jwks parses")),
            issuer: issuer.to_string(),
            audience: audience.to_string(),
            subject_claim: "sub".to_string(),
            auth_context: None,
        }
    }

    /// Sign `claims` (already the wire-shape JSON, so a test can bend
    /// any field — issuer, audience, expiry — independent of
    /// `KeycloakClaims`'s own `Deserialize` impl) as an ES256 JWT with
    /// `kid` in the header.
    fn sign(pkcs8_der: &[u8], kid: &str, claims: &serde_json::Value) -> String {
        let mut header = JwtHeader::new(Algorithm::ES256);
        header.kid = Some(kid.to_string());
        let key = jsonwebtoken::EncodingKey::from_ec_der(pkcs8_der);
        jsonwebtoken::encode(&header, claims, &key).expect("sign JWT")
    }

    /// A default well-formed claims payload, overridable per test.
    fn default_claims_json() -> serde_json::Value {
        serde_json::json!({
            "sub": "11111111-1111-1111-1111-111111111111",
            "email": "alice@example.com",
            "iss": ISSUER,
            "aud": AUDIENCE,
            "exp": 2_000_000_000,
            "iat": 1_999_996_400,
        })
    }

    fn bearer(token: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(AUTHORIZATION, format!("Bearer {token}").parse().unwrap());
        h
    }

    /// WPM-R269, WPM-T579: with a requirement set, a genuine token is accepted only if its sign-in shows it.
    #[test]
    fn a_token_must_show_the_required_authentication_context() {
        let (pkcs8, x, y) = generate_es256_test_key();
        let requiring = |setting: &str| KeyMaterial {
            auth_context: crate::rules::auth_context::parse(Some(setting)).unwrap(),
            ..key_material("test-key", &x, &y, ISSUER, AUDIENCE)
        };
        let token_with = |amr: Option<serde_json::Value>, acr: Option<serde_json::Value>| {
            let mut claims = default_claims_json();
            if let Some(amr) = amr {
                claims["amr"] = amr;
            }
            if let Some(acr) = acr {
                claims["acr"] = acr;
            }
            sign(&pkcs8, "test-key", &claims)
        };
        let verdict = |material: &KeyMaterial, token: &str| bearer_claims(&bearer(token), material);
        let mfa = requiring("amr:mfa,acr:urn:example:loa:2");

        // Shown as an array, as one string, or by the class: accepted.
        for token in [
            token_with(Some(serde_json::json!(["pwd", "mfa"])), None),
            token_with(Some(serde_json::json!("mfa")), None),
            token_with(None, Some(serde_json::json!("urn:example:loa:2"))),
            token_with(
                Some(serde_json::json!(["pwd"])),
                Some(serde_json::json!("urn:example:loa:2")),
            ),
        ] {
            assert!(verdict(&mfa, &token).is_ok());
        }
        // Not shown, a password only, another class, or a claim of the wrong shape: 401, and the refusal names the
        // requirement, never what the token held.
        for token in [
            token_with(None, None),
            token_with(
                Some(serde_json::json!(["pwd"])),
                Some(serde_json::json!("1")),
            ),
            token_with(Some(serde_json::json!(["secret-method-name"])), None),
            token_with(Some(serde_json::json!({ "mfa": true })), None),
            token_with(Some(serde_json::json!([["mfa"]])), None),
            token_with(Some(serde_json::json!(true)), Some(serde_json::json!(2))),
            token_with(Some(serde_json::json!(["MFA"])), None),
        ] {
            let (status, message) = verdict(&mfa, &token).unwrap_err();
            assert_eq!(status, StatusCode::UNAUTHORIZED);
            assert!(
                message.contains("an amr of mfa, or an acr of urn:example:loa:2"),
                "{message}"
            );
            assert!(
                !message.contains("secret-method-name") && !message.contains("pwd"),
                "{message}"
            );
        }
        // With no requirement the same tokens are accepted, as before.
        let open = key_material("test-key", &x, &y, ISSUER, AUDIENCE);
        assert!(verdict(&open, &token_with(None, None)).is_ok());
        assert!(verdict(&open, &token_with(Some(serde_json::json!(["pwd"])), None)).is_ok());
        // A forged token learns nothing about the requirement: its signature fails first.
        let (other, _, _) = generate_es256_test_key();
        let mut forged = default_claims_json();
        forged["amr"] = serde_json::json!(["mfa"]);
        let (status, message) = verdict(&mfa, &sign(&other, "test-key", &forged)).unwrap_err();
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(!message.contains("amr"), "{message}");
        // A setting that did not read admits no one.
        let broken = KeyMaterial {
            auth_context: Some(crate::rules::auth_context::Requirement::unsatisfiable()),
            ..key_material("test-key", &x, &y, ISSUER, AUDIENCE)
        };
        assert!(verdict(&broken, &token_with(Some(serde_json::json!(["mfa"])), None)).is_err());
    }

    #[test]
    fn valid_token_yields_claims() {
        let (pkcs8, x, y) = generate_es256_test_key();
        let material = key_material("test-key", &x, &y, ISSUER, AUDIENCE);
        let token = sign(&pkcs8, "test-key", &default_claims_json());
        let claims = bearer_claims(&bearer(&token), &material).expect("valid token verifies");
        assert_eq!(claims.sub, "11111111-1111-1111-1111-111111111111");
        assert_eq!(claims.email, "alice@example.com");
        assert_eq!(claims.iss, ISSUER);
        assert_eq!(claims.aud, AUDIENCE);
    }

    #[test]
    fn missing_header_is_401() {
        let material = key_material("test-key", "", "", ISSUER, AUDIENCE);
        assert_eq!(
            bearer_claims(&HeaderMap::new(), &material).unwrap_err().0,
            StatusCode::UNAUTHORIZED
        );
    }

    #[test]
    fn non_bearer_header_is_401() {
        let material = key_material("test-key", "", "", ISSUER, AUDIENCE);
        let mut h = HeaderMap::new();
        h.insert(AUTHORIZATION, "Basic abc123".parse().unwrap());
        assert_eq!(
            bearer_claims(&h, &material).unwrap_err().0,
            StatusCode::UNAUTHORIZED
        );
    }

    #[test]
    fn unknown_kid_is_401() {
        let (pkcs8, x, y) = generate_es256_test_key();
        // The JWKS is keyed under a different `kid` than the token uses.
        let material = key_material("other-key", &x, &y, ISSUER, AUDIENCE);
        let token = sign(&pkcs8, "test-key", &default_claims_json());
        let refusal = bearer_claims(&bearer(&token), &material).unwrap_err();
        assert_eq!(refusal.0, StatusCode::UNAUTHORIZED);
        // The refetch (WPM-R300) recognises this refusal by its text, so the text is pinned here.
        assert!(is_unknown_key(&refusal.1));
    }

    #[test]
    fn only_an_unknown_kid_is_a_reason_to_refetch() {
        let (pkcs8, x, y) = generate_es256_test_key();
        let material = key_material("test-key", &x, &y, ISSUER, AUDIENCE);
        let mut claims = default_claims_json();
        claims["iss"] = "someone-else".into();
        let wrong_issuer =
            bearer_claims(&bearer(&sign(&pkcs8, "test-key", &claims)), &material).unwrap_err();
        assert!(!is_unknown_key(&wrong_issuer.1));
        assert!(!is_unknown_key(
            &bearer_claims(&HeaderMap::new(), &material).unwrap_err().1
        ));
    }

    #[test]
    fn an_empty_key_set_is_never_stored_over_a_good_one() {
        assert!(!store_keys(empty_jwks()));
    }

    #[test]
    fn wrong_issuer_is_401() {
        let (pkcs8, x, y) = generate_es256_test_key();
        let material = key_material("test-key", &x, &y, ISSUER, AUDIENCE);
        let mut claims = default_claims_json();
        claims["iss"] = serde_json::json!("https://not-the-configured-realm.example");
        let token = sign(&pkcs8, "test-key", &claims);
        assert_eq!(
            bearer_claims(&bearer(&token), &material).unwrap_err().0,
            StatusCode::UNAUTHORIZED
        );
    }

    #[test]
    fn wrong_audience_is_401() {
        let (pkcs8, x, y) = generate_es256_test_key();
        let material = key_material("test-key", &x, &y, ISSUER, AUDIENCE);
        let mut claims = default_claims_json();
        claims["aud"] = serde_json::json!("some-other-client");
        let token = sign(&pkcs8, "test-key", &claims);
        assert_eq!(
            bearer_claims(&bearer(&token), &material).unwrap_err().0,
            StatusCode::UNAUTHORIZED
        );
    }

    #[test]
    fn audience_as_array_matches_when_configured_audience_is_a_member() {
        let (pkcs8, x, y) = generate_es256_test_key();
        let material = key_material("test-key", &x, &y, ISSUER, AUDIENCE);
        let mut claims = default_claims_json();
        claims["aud"] = serde_json::json!(["some-other-client", AUDIENCE]);
        let token = sign(&pkcs8, "test-key", &claims);
        assert!(bearer_claims(&bearer(&token), &material).is_ok());
    }

    #[test]
    fn expired_token_is_401() {
        let (pkcs8, x, y) = generate_es256_test_key();
        let material = key_material("test-key", &x, &y, ISSUER, AUDIENCE);
        let mut claims = default_claims_json();
        claims["exp"] = serde_json::json!(1_000);
        claims["iat"] = serde_json::json!(500);
        let token = sign(&pkcs8, "test-key", &claims);
        assert_eq!(
            bearer_claims(&bearer(&token), &material).unwrap_err().0,
            StatusCode::UNAUTHORIZED
        );
    }

    #[test]
    fn a_token_that_outlives_the_maximum_lifetime_is_refused() {
        let (pkcs8, x, y) = generate_es256_test_key();
        let material = key_material("test-key", &x, &y, ISSUER, AUDIENCE);
        let mut claims = default_claims_json();
        // not expired, correctly signed, but meant to live for ten years
        claims["iat"] = serde_json::json!(1_999_996_400_i64 - 315_360_000);
        let token = sign(&pkcs8, "test-key", &claims);
        let rejected = bearer_claims(&bearer(&token), &material).unwrap_err();
        assert_eq!(rejected.0, StatusCode::UNAUTHORIZED);
        assert_eq!(rejected.1, "token lifetime exceeds the maximum");
    }

    #[test]
    fn tampered_signature_is_401() {
        let (pkcs8, x, y) = generate_es256_test_key();
        let material = key_material("test-key", &x, &y, ISSUER, AUDIENCE);
        let mut token = sign(&pkcs8, "test-key", &default_claims_json());
        let last = token.pop().unwrap();
        token.push(if last == 'a' { 'b' } else { 'a' });
        assert_eq!(
            bearer_claims(&bearer(&token), &material).unwrap_err().0,
            StatusCode::UNAUTHORIZED
        );
    }

    #[test]
    fn realm_roles_carry_through_to_the_abac_decision() {
        let (pkcs8, x, y) = generate_es256_test_key();
        let material = key_material("test-key", &x, &y, ISSUER, AUDIENCE);
        let mut claims = default_claims_json();
        claims["realm_access"] = serde_json::json!({"roles": ["wpm-hr"]});
        let token = sign(&pkcs8, "test-key", &claims);
        let verified = bearer_claims(&bearer(&token), &material).expect("valid token verifies");
        assert_eq!(verified.attrs["hr"], vec!["true".to_string()]);
    }

    #[test]
    fn enforce_off_allows_without_token() {
        let material = key_material("test-key", "", "", ISSUER, AUDIENCE);
        let policy = Policy::default_policy();
        assert!(
            enforce(
                false,
                &Method::GET,
                "/api/workers",
                &HeaderMap::new(),
                &material,
                &policy
            )
            .is_ok()
        );
    }

    #[test]
    fn enforce_on_protected_without_token_is_401() {
        let material = key_material("test-key", "", "", ISSUER, AUDIENCE);
        let policy = Policy::default_policy();
        let err = enforce(
            true,
            &Method::GET,
            "/api/workers",
            &HeaderMap::new(),
            &material,
            &policy,
        )
        .unwrap_err();
        assert_eq!(err.0, StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn enforce_on_protected_with_valid_token_is_ok() {
        let (pkcs8, x, y) = generate_es256_test_key();
        let material = key_material("test-key", &x, &y, ISSUER, AUDIENCE);
        let policy = Policy::default_policy();
        let token = sign(&pkcs8, "test-key", &default_claims_json());
        assert!(
            enforce(
                true,
                &Method::GET,
                "/api/workers",
                &bearer(&token),
                &material,
                &policy
            )
            .is_ok()
        );
    }

    // ── Microsoft Entra ID (WPM-R93): app roles in a top-level `roles` claim, and a
    // tenant-wide `oid` as the subject.

    /// An Entra v2 access token's relevant claims.
    fn entra_claims_json(roles: &[&str]) -> serde_json::Value {
        serde_json::json!({
            "sub": "pairwise-subject-for-this-application",
            "oid": "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee",
            "tid": "99999999-9999-4999-8999-999999999999",
            "ver": "2.0",
            "name": "Entra User",
            "preferred_username": "entra.user@example.test",
            "roles": roles,
            "iss": ISSUER,
            "aud": AUDIENCE,
            "exp": 2_000_000_000,
            "iat": 1_999_996_400,
            "nbf": 1_700_000_000,
        })
    }

    #[test]
    fn entra_app_roles_map_to_the_same_personas_as_realm_roles() {
        let (pkcs8, x, y) = generate_es256_test_key();
        let material = key_material("entra-key", &x, &y, ISSUER, AUDIENCE);
        let token = sign(
            &pkcs8,
            "entra-key",
            &entra_claims_json(&["wpm-hr", "wpm-payroll"]),
        );
        let claims = bearer_claims(&bearer(&token), &material).expect("an Entra token verifies");
        assert_eq!(claims.attrs["hr"], vec!["true".to_string()]);
        assert_eq!(claims.attrs["payroll"], vec!["true".to_string()]);
        assert_eq!(claims.attrs["access"], vec!["write".to_string()]);
        assert_eq!(
            claims.roles,
            vec!["wpm-hr".to_string(), "wpm-payroll".to_string()]
        );
        assert_eq!(claims.name, "Entra User");
        // No roles at all is an ordinary authenticated caller, never an elevated one.
        let plain = sign(&pkcs8, "entra-key", &entra_claims_json(&[]));
        let claims = bearer_claims(&bearer(&plain), &material).unwrap();
        assert!(!claims.attrs.contains_key("hr") && !claims.attrs.contains_key("payroll"));
        // Nor does it write, even under the built-in default policy.
        assert!(!claims.attrs.contains_key("access"));
        let default_policy = Policy::default_policy();
        assert!(
            enforce(
                true,
                &Method::POST,
                "/api/workers",
                &bearer(&plain),
                &material,
                &default_policy
            )
            .is_err()
        );
        // An unknown role confers nothing.
        let other = sign(
            &pkcs8,
            "entra-key",
            &entra_claims_json(&["Reader", "wpm-hrx"]),
        );
        let claims = bearer_claims(&bearer(&other), &material).unwrap();
        assert!(!claims.attrs.contains_key("hr"));
    }

    #[test]
    fn roles_from_both_claims_are_combined_once() {
        let mut c = claims(&["wpm-hr"], &[], &[]);
        c.roles = Some(vec!["wpm-hr".to_string(), "wpm-admin".to_string()]);
        assert_eq!(
            c.all_roles(),
            vec!["wpm-hr".to_string(), "wpm-admin".to_string()]
        );
        let attrs = attrs_from_keycloak_claims(&c);
        assert_eq!(attrs["access"], vec!["admin".to_string()]);
    }

    #[test]
    fn the_subject_is_sub_by_default_and_oid_when_selected() {
        let (pkcs8, x, y) = generate_es256_test_key();
        let mut material = key_material("entra-key", &x, &y, ISSUER, AUDIENCE);
        let token = sign(&pkcs8, "entra-key", &entra_claims_json(&[]));
        let by_sub = bearer_claims(&bearer(&token), &material).unwrap();
        assert_eq!(by_sub.sub, "pairwise-subject-for-this-application");
        material.subject_claim = "oid".to_string();
        let by_oid = bearer_claims(&bearer(&token), &material).unwrap();
        assert_eq!(by_oid.sub, "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee");
        // Asking for `oid` of a token that has none is a refusal, not a fallback to `sub`.
        let no_oid = sign(&pkcs8, "entra-key", &default_claims_json());
        let (status, message) = bearer_claims(&bearer(&no_oid), &material).unwrap_err();
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(message.contains("no subject"), "{message}");
    }

    #[test]
    fn enforce_on_allows_public_paths_without_token() {
        let material = key_material("test-key", "", "", ISSUER, AUDIENCE);
        let policy = Policy::default_policy();
        assert!(
            enforce(
                true,
                &Method::GET,
                "/_health/live",
                &HeaderMap::new(),
                &material,
                &policy
            )
            .is_ok()
        );
    }

    #[test]
    fn reloadable_holder_and_remaining_bearer_and_policy_refusals() {
        let (pkcs8, x, y) = generate_es256_test_key();
        let initial = key_material("k1", &x, &y, ISSUER, AUDIENCE);
        let holder = Reloadable::new(initial.clone());
        assert_eq!(holder.current().issuer, ISSUER);
        holder.store(key_material(
            "k2",
            &x,
            &y,
            "https://other.example",
            AUDIENCE,
        ));
        assert_eq!(holder.current().issuer, "https://other.example");
        let _ = verifier().current();

        // Missing `kid` header -> 401.
        let no_kid = jsonwebtoken::encode(
            &jsonwebtoken::Header::new(Algorithm::ES256),
            &default_claims_json(),
            &jsonwebtoken::EncodingKey::from_ec_der(&pkcs8),
        )
        .unwrap();
        let (status, msg) = bearer_claims(&bearer(&no_kid), &initial).unwrap_err();
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(msg.contains("kid"), "{msg}");

        // Disallowed algorithm (`HS256`) even when `kid` exists in JWKS -> 401.
        let mut hs_header = jsonwebtoken::Header::new(Algorithm::HS256);
        hs_header.kid = Some("k1".to_string());
        let hs_tok = jsonwebtoken::encode(
            &hs_header,
            &default_claims_json(),
            &jsonwebtoken::EncodingKey::from_secret(b"shared-secret").unwrap(),
        )
        .unwrap();
        let (status, msg) = bearer_claims(&bearer(&hs_tok), &initial).unwrap_err();
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(msg.contains("unsupported signing algorithm"), "{msg}");

        // Non-string/non-array `aud` (e.g. number) -> 401 unexpected audience.
        let mut bad_aud = default_claims_json();
        bad_aud["aud"] = serde_json::json!(42);
        let bad_aud_tok = sign(&pkcs8, "k1", &bad_aud);
        let (status, msg) = bearer_claims(&bearer(&bad_aud_tok), &initial).unwrap_err();
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(msg.contains("unexpected audience"), "{msg}");

        // Valid non-admin token denied on destructive action by default ABAC policy -> 403 Forbidden.
        let good_tok = sign(&pkcs8, "k1", &default_claims_json());
        let (status, _) = enforce(
            true,
            &Method::POST,
            "/api/retention/sweep",
            &bearer(&good_tok),
            &initial,
            &Policy::default_policy(),
        )
        .unwrap_err();
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
}
