//! Verifiable credentials out (WPM-R157, WPM-D109): a verified CPD entry issued as an Open Badges 3.0 credential, signed as a
//! `vc+jwt` (`EdDSA`), with a `Bitstring Status List` a verifier can read. WPM keeps the **issuance record only**: the credential is
//! returned once and not stored, and it names no person. The signing key is held outside the database (`WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY`).
//! The issuer's public key and the status list are public by necessity (a verifier has no account here) and hold no personal data.
//! Spec: `spec/skills-and-training.md`.

use crate::sql_time::SqlTimestamp;
use axa::extract::{Json, Path};
use axa::prelude::*;
use jiff::Timestamp;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use super::me::me_worker;
use super::unprocessable;
use crate::auth::MaybeAuthUser;
use crate::db::{self, pool};
use crate::models::_entities::credential_issuances;
use crate::rules::credential as rules;
use crate::rules::webhook::check_url;

/// How the issuer is set up: its URL, name, active signing key, and published verification keys (active first, optional retiring key second).
struct Issuer {
    id: String,
    name: String,
    signing: rules::SigningKeyMaterial,
    public_keys: Vec<rules::VerifyingKeyMaterial>,
    list_url: String,
}

fn issuer_from_lookup(get: impl Fn(&str) -> Option<String>) -> std::result::Result<Issuer, String> {
    let off = "credential issuing is not set up on this deployment (WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_ISSUER and WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY)";
    let id =
        get("WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_ISSUER").ok_or_else(|| off.to_string())?;
    let id = check_url(&id)
        .map_err(|e| format!("WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_ISSUER: {e}"))?;
    let id = id.trim_end_matches('/').to_string();
    let alg_name = get("WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_ALGORITHM")
        .unwrap_or_else(|| rules::SignatureAlgorithm::EdDsa.as_str().to_string());
    let alg = rules::SignatureAlgorithm::parse(&alg_name)
        .map_err(|e| format!("WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_ALGORITHM: {e}"))?;
    let kid = match get("WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY_ID") {
        Some(raw) => {
            let trimmed = raw.trim().to_string();
            if trimmed.is_empty() {
                return Err(
                    "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY_ID: must not be blank"
                        .to_string(),
                );
            }
            trimmed
        }
        None => format!("{id}#key-1"),
    };
    let secret = get("WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY")
        .ok_or_else(|| off.to_string())?;
    let signing = rules::SigningKeyMaterial::from_base64url(alg, kid, &secret)
        .map_err(|e| format!("WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY: {e}"))?;
    let mut public_keys = vec![signing.public_key()];

    let prev_key = get("WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_PUBLIC_KEY");
    let prev_kid = get("WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_KEY_ID");
    match (prev_key, prev_kid) {
        (Some(raw_key), Some(raw_kid)) => {
            let prev_kid = raw_kid.trim().to_string();
            if prev_kid.is_empty() {
                return Err(
                    "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_KEY_ID: must not be blank"
                        .to_string(),
                );
            }
            if prev_kid == signing.kid() {
                return Err(
                    "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_KEY_ID: must differ from the active key id"
                        .to_string(),
                );
            }
            let prev_alg_name = get("WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_ALGORITHM")
                .unwrap_or_else(|| rules::SignatureAlgorithm::EdDsa.as_str().to_string());
            let prev_alg = rules::SignatureAlgorithm::parse(&prev_alg_name).map_err(|e| {
                format!("WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_ALGORITHM: {e}")
            })?;
            let previous = rules::VerifyingKeyMaterial::from_base64url(
                prev_alg, prev_kid, &raw_key,
            )
            .map_err(|e| {
                format!("WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_PUBLIC_KEY: {e}")
            })?;
            public_keys.push(previous);
        }
        (Some(_), None) | (None, Some(_)) => {
            return Err(
                "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_PUBLIC_KEY and WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_KEY_ID must be set together"
                    .to_string(),
            );
        }
        (None, None) => {}
    }

    let name =
        get("WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_ISSUER_NAME").unwrap_or_else(|| id.clone());
    Ok(Issuer {
        list_url: format!("{id}/api/credentials/status-list"),
        id,
        name,
        signing,
        public_keys,
    })
}

fn issuer() -> Result<Issuer> {
    let secret = crate::compat::secret_var("WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY")
        .map_err(|e| unprocessable(&e))?;
    issuer_from_lookup(|name| {
        if name == "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY" {
            secret.clone()
        } else {
            crate::compat::env_var(name)
        }
    })
    .map_err(|e| unprocessable(&e))
}

fn stamp(at: Timestamp) -> String {
    crate::dates::rfc3339_seconds(at)
}

/// The position of an issuance in the revocation list: its row id counted from zero.
fn status_index(id: i32) -> Option<usize> {
    usize::try_from(id.checked_sub(1)?).ok()
}

fn row(i: &credential_issuances::Model) -> serde_json::Value {
    json!({
        "pid": i.pid, "kind": i.kind, "source_pid": i.source_pid, "issued_at": i.issued_at,
        "revoked_at": i.revoked_at, "status_index": status_index(i.id),
    })
}

#[derive(Debug, Deserialize)]
pub(crate) struct IssuePayload {
    cpd_entry_pid: Uuid,
}

/// `POST /api/me/credentials` — issue a credential for one of the caller's own CPD entries. Only on the worker's request, only for an
/// entry that exists, is theirs and is verified, and once while it is live. The signed credential is returned here and nowhere else.
#[debug_handler]
#[expect(
    clippy::too_many_lines,
    reason = "one transaction read top to bottom: check, claim a place, build, sign, record, audit"
)]
pub(crate) async fn issue(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<IssuePayload>,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    let issuer = issuer()?;
    let entry = sqlx::query!(
        "SELECT pid, verified_on, category, skill_pid, activity FROM cpd_entries
         WHERE pid = $1 AND worker_pid = $2 AND deleted_at IS NULL",
        payload.cpd_entry_pid,
        worker.pid,
    )
    .fetch_optional(pool(&ctx))
    .await?
    .ok_or(Error::NotFound)?;
    let Some(verified_on) = entry.verified_on else {
        return Err(unprocessable(
            "only a verified CPD entry can be issued as a credential",
        ));
    };
    let live = sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM credential_issuances
               WHERE kind = 'cpd_entry' AND source_pid = $1 AND revoked_at IS NULL
           ) AS "live!""#,
        entry.pid,
    )
    .fetch_one(pool(&ctx))
    .await?;
    if live {
        return Err(unprocessable(
            "a credential for this entry is already live; revoke it to issue another",
        ));
    }
    let now = Timestamp::now();
    let pid = Uuid::new_v4();
    let mut tx = pool(&ctx).begin().await?;
    let id = sqlx::query_scalar!(
        "INSERT INTO credential_issuances (pid, worker_pid, kind, source_pid, issued_at, sha256)
         VALUES ($1, $2, 'cpd_entry', $3, $4, $5) RETURNING id",
        pid,
        worker.pid,
        entry.pid,
        SqlTimestamp(now),
        "0".repeat(64),
    )
    .fetch_one(&mut *tx)
    .await?;
    // An index that does not fit a `usize` is past the list, so the list is full (declared: spec/figure-declarations.md, `status_index`).
    let index = status_index(id).unwrap_or(usize::MAX);
    if index >= rules::STATUS_BITS {
        return Err(unprocessable(
            "the revocation list is full; a new list is needed before more can be issued",
        ));
    }
    let description = format!(
        "A continuing professional development activity ({}).",
        entry.category
    );
    let criteria = format!("Recorded by the person and verified by the employer on {verified_on}.");
    // (Read through the open transaction: with a pool of one connection a second one would wait for it for ever.)
    // The skill the entry names, if it names one, with every reference the catalogue holds for it (ESCO first, then SFIA, then the rest).
    let mut refs = sqlx::query!(
        "SELECT framework_slug, ref AS reference, label FROM skill_external_refs WHERE skill_pid = $1",
        entry.skill_pid,
    )
    .fetch_all(&mut *tx)
    .await?;
    refs.sort_by_key(|r| {
        (
            match r.framework_slug.as_str() {
                "esco" => 0_i32,
                "sfia" => 1_i32,
                _ => 2_i32,
            },
            r.framework_slug.clone(),
            r.reference.clone(),
        )
    });
    let skill_name = sqlx::query_scalar!("SELECT name FROM skills WHERE pid = $1", entry.skill_pid)
        .fetch_optional(&mut *tx)
        .await?;
    let names: Vec<String> = refs
        .iter()
        .map(|r| rules::framework_name(&r.framework_slug))
        .collect();
    let alignments: Vec<rules::Alignment<'_>> = refs
        .iter()
        .zip(&names)
        .map(|(r, framework)| rules::Alignment {
            framework,
            code: &r.reference,
            label: r
                .label
                .as_deref()
                .or(skill_name.as_deref())
                .unwrap_or(&entry.activity),
        })
        .collect();
    let credential = rules::badge(&rules::Badge {
        issuer_id: &issuer.id,
        issuer_name: &issuer.name,
        issuance: pid,
        name: &entry.activity,
        description: &description,
        criteria: &criteria,
        valid_from: &stamp(now),
        status_list_url: &issuer.list_url,
        status_index: index,
        alignments: &alignments,
    });
    let token = rules::sign_with(&issuer.signing, &credential);
    sqlx::query!(
        "UPDATE credential_issuances SET sha256 = $2 WHERE id = $1",
        id,
        rules::sha256_hex(&token),
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "credential",
        pid,
        "credential_issued",
        caller.actor(),
        Some(json!({ "kind": "cpd_entry" })),
    )
    .await?;
    tx.commit().await?;
    format::json(
        json!({ "pid": pid, "status_index": index, "format": "vc+jwt", "credential": token }),
    )
}

/// `GET /api/me/credentials` — the caller's issuances: that each was issued, and whether it is revoked. Not the credentials.
#[debug_handler]
pub(crate) async fn mine(State(ctx): State<AppContext>, caller: MaybeAuthUser) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    let rows = sqlx::query_as!(
        credential_issuances::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, kind, source_pid,
                  issued_at AS "issued_at: _", revoked_at AS "revoked_at: _", revoked_by, sha256
           FROM credential_issuances WHERE worker_pid = $1 ORDER BY id DESC"#,
        worker.pid,
    )
    .fetch_all(pool(&ctx))
    .await?;
    format::json(json!({ "credentials": rows.iter().map(row).collect::<Vec<_>>() }))
}

async fn revoke_row(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    found: credential_issuances::Model,
) -> Result<Response> {
    if found.revoked_at.is_some() {
        return Err(unprocessable("this credential is already revoked"));
    }
    let pid = found.pid;
    let mut tx = pool(ctx).begin().await?;
    sqlx::query!(
        "UPDATE credential_issuances SET revoked_at = $2, revoked_by = $3 WHERE id = $1",
        found.id,
        SqlTimestamp(Timestamp::now()),
        caller.actor(),
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "credential",
        pid,
        "credential_revoked",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(json!({ "pid": pid, "revoked": true }))
}

async fn find(ctx: &AppContext, pid: Uuid) -> Result<credential_issuances::Model> {
    sqlx::query_as!(
        credential_issuances::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, worker_pid, kind, source_pid,
                  issued_at AS "issued_at: _", revoked_at AS "revoked_at: _", revoked_by, sha256
           FROM credential_issuances WHERE pid = $1"#,
        pid,
    )
    .fetch_optional(pool(ctx))
    .await?
    .ok_or(Error::NotFound)
}

/// `POST /api/me/credentials/{pid}/revoke` — the worker withdraws one of their own credentials.
#[debug_handler]
pub(crate) async fn revoke_mine(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<Uuid>,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    let found = find(&ctx, pid).await?;
    if found.worker_pid != worker.pid {
        return Err(Error::NotFound);
    }
    revoke_row(&ctx, &caller, found).await
}

/// `POST /api/credentials/{pid}/revoke` — HR (or an administrator) revokes a credential, for instance when its CPD entry is withdrawn.
#[debug_handler]
async fn revoke(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<Uuid>,
) -> Result<Response> {
    let found = find(&ctx, pid).await?;
    revoke_row(&ctx, &caller, found).await
}

/// `GET /api/credentials/issuer` — who issues, and the public key to check a credential against. Public; no personal data.
#[debug_handler]
async fn issuer_key() -> Result<Response> {
    let issuer = issuer()?;
    format::json(json!({
        "issuer": issuer.id,
        "name": issuer.name,
        "alg": issuer.signing.algorithm().as_str(),
        "kid": issuer.signing.kid(),
        "jwk": issuer.signing.jwk(),
        "jwks": rules::jwks(&issuer.public_keys),
        "status_list": issuer.list_url,
        "formats": ["vc+jwt"], "credential_kind": "OpenBadgeCredential",
        "specifications": { "open_badges": rules::OB_CONTEXT, "verifiable_credentials": rules::VC_CONTEXT, "status_list": "Bitstring Status List v1.0" },
    }))
}

/// `GET /api/credentials/status-list` — the revocation list, as a signed credential. Public; a list of positions and nothing else.
#[debug_handler]
async fn status_list(State(ctx): State<AppContext>) -> Result<Response> {
    let issuer = issuer()?;
    let revoked: Vec<usize> =
        sqlx::query_scalar!("SELECT id FROM credential_issuances WHERE revoked_at IS NOT NULL")
            .fetch_all(pool(&ctx))
            .await?
            .into_iter()
            .filter_map(status_index)
            .collect();
    let encoded = rules::encoded_list(&revoked).map_err(|e| unprocessable(&e))?;
    let credential = rules::status_list(
        &issuer.id,
        &issuer.list_url,
        &stamp(Timestamp::now()),
        &encoded,
    );
    let token = rules::sign_with(&issuer.signing, &credential);
    format::json(json!({ "credential": credential, "jwt": token }))
}

/// The routes.
pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/credentials/{pid}/revoke", post(revoke))
        .add("/credentials/issuer", get(issuer_key))
        .add("/credentials/status-list", get(status_list))
}

#[cfg(test)]
mod status_index_tests {
    use super::{issuer_from_lookup, status_index};
    use crate::rules::credential as rules;
    use std::collections::HashMap;

    const SEED_A: &str = "nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A";
    const SEED_B: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

    fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        move |k| map.get(k).cloned()
    }

    #[test]
    fn the_first_row_is_position_zero_and_an_impossible_id_has_none() {
        assert_eq!(status_index(1), Some(0));
        assert_eq!(status_index(i32::MAX), Some(2_147_483_646));
        assert_eq!(status_index(0), None);
        assert_eq!(status_index(i32::MIN), None);
    }

    #[test]
    fn issuer_supports_default_single_key_and_two_key_rotation() {
        let single = issuer_from_lookup(lookup(&[
            (
                "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_ISSUER",
                "https://hr.example.org/",
            ),
            (
                "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY",
                SEED_B,
            ),
        ]))
        .unwrap();
        assert_eq!(single.signing.kid(), "https://hr.example.org#key-1");
        assert_eq!(single.signing.algorithm(), rules::SignatureAlgorithm::EdDsa);
        assert_eq!(single.public_keys.len(), 1);

        let old_key = rules::SigningKeyMaterial::from_base64url(
            rules::SignatureAlgorithm::EdDsa,
            "https://hr.example.org#key-1",
            SEED_A,
        )
        .unwrap();
        let old_pub = old_key.jwk()["x"].as_str().unwrap().to_string();

        let rotated = issuer_from_lookup(lookup(&[
            (
                "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_ISSUER",
                "https://hr.example.org",
            ),
            (
                "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY",
                SEED_B,
            ),
            (
                "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY_ID",
                "https://hr.example.org#key-2",
            ),
            (
                "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_ALGORITHM",
                "EdDSA",
            ),
            (
                "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_PUBLIC_KEY",
                &old_pub,
            ),
            (
                "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_KEY_ID",
                "https://hr.example.org#key-1",
            ),
        ]))
        .unwrap();
        assert_eq!(rotated.signing.kid(), "https://hr.example.org#key-2");
        assert_eq!(rotated.public_keys.len(), 2);
        assert_eq!(rotated.public_keys[0].kid(), "https://hr.example.org#key-2");
        assert_eq!(rotated.public_keys[1].kid(), "https://hr.example.org#key-1");
    }

    #[test]
    fn issuer_refuses_invalid_algorithm_and_blank_key_id() {
        assert!(
            issuer_from_lookup(lookup(&[
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_ISSUER",
                    "https://hr.example.org"
                ),
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY",
                    SEED_B
                ),
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_ALGORITHM",
                    "ML-DSA-65"
                ),
            ]))
            .is_err()
        );

        assert!(
            issuer_from_lookup(lookup(&[
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_ISSUER",
                    "https://hr.example.org"
                ),
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY",
                    SEED_B
                ),
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY_ID",
                    "   "
                ),
            ]))
            .is_err()
        );
    }

    #[test]
    fn issuer_refuses_half_rotation_and_colliding_kid() {
        let old_key = rules::SigningKeyMaterial::from_base64url(
            rules::SignatureAlgorithm::EdDsa,
            "old",
            SEED_A,
        )
        .unwrap();
        let old_pub = old_key.jwk()["x"].as_str().unwrap().to_string();

        for extra in [
            vec![(
                "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_PUBLIC_KEY",
                old_pub.as_str(),
            )],
            vec![(
                "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_KEY_ID",
                "https://hr.example.org#key-0",
            )],
            vec![
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_PUBLIC_KEY",
                    old_pub.as_str(),
                ),
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_KEY_ID",
                    "https://hr.example.org#key-1",
                ),
            ],
            vec![
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_PUBLIC_KEY",
                    old_pub.as_str(),
                ),
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_KEY_ID",
                    "https://hr.example.org#key-0",
                ),
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_ALGORITHM",
                    "none",
                ),
            ],
        ] {
            let mut vars = vec![
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_ISSUER",
                    "https://hr.example.org",
                ),
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY",
                    SEED_B,
                ),
            ];
            vars.extend(extra);
            assert!(issuer_from_lookup(lookup(&vars)).is_err());
        }
    }
}
