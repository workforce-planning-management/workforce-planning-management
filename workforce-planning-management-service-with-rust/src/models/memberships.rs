//! Multi-organization membership scoping (WPM-Rxx): resolves a caller
//! to the set of organizations they currently belong to, for read
//! endpoints to filter by (§3 of the design) and for the grant/revoke
//! admin surface to gate against (§2 Step C). A WPM-local second pass
//! layered on top of the blanket ABAC guard — not a policy-engine
//! change, since the engine can't compare a resource attribute
//! against a dynamic, multi-valued subject claim today, and the
//! token-minting crate is an external sibling this deployment doesn't
//! own.

use authentication_verifier::Claims;
use axa::prelude::*;
use jiff::civil::Date;

use super::_entities::organization_memberships;

/// Today, as a plain date — memberships are windowed by
/// `starts_on`/`ends_on`, checked in Rust rather than SQL (the row
/// count per person is small; this matches the family's existing
/// date-window pattern elsewhere in this crate, e.g. the candidate
/// consent-expiry filter in `controllers::acquisition`).
fn is_live(row: &organization_memberships::Model, today: Date) -> bool {
    row.deleted_at.is_none() && row.starts_on <= today && row.ends_on.is_none_or(|end| end >= today)
}

/// This caller's live memberships, oldest first — the full rows, for
/// `GET /api/me/organizations` and for the grant/revoke gate below.
/// Empty (never an error) when `claims` is `None`.
///
/// # Errors
///
/// Any query error.
pub async fn caller_memberships(
    ctx: &AppContext,
    claims: Option<&Claims>,
) -> Result<Vec<organization_memberships::Model>> {
    let Some(claims) = claims else {
        return Ok(Vec::new());
    };
    let person_ref = format!("person:{}", claims.sub);
    let today = crate::dates::today();
    let rows = sqlx::query_as!(
        organization_memberships::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, person_ref,
                  organization_ref, worker_pid, role, starts_on, ends_on, deleted_at AS "deleted_at: _"
             FROM organization_memberships
            WHERE person_ref = $1 AND deleted_at IS NULL
            ORDER BY id"#,
        person_ref,
    )
    .fetch_all(crate::db::pool(ctx))
    .await?;
    Ok(rows.into_iter().filter(|r| is_live(r, today)).collect())
}

tokio::task_local! {
    /// Set by the need-to-know guard around a read that a role in an organization alone opened: only the memberships that
    /// hold one of these roles make up the caller's scope while the request runs (WPM-R302).
    pub(crate) static SCOPE_ROLES: &'static [&'static str];
}

/// This caller's live memberships' organizations, **expanded through
/// confederation**: each membership's own `organization_ref` plus
/// every transitive descendant org
/// ([`crate::rules::org_access::descendants_of`]) — a membership in a
/// parent confederation reads as membership in the whole tree beneath
/// it. Unconditional, not gated by `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH` (unlike
/// [`scope_organization_refs`]), for the caller-facing "what can I
/// see" surface (`GET /api/me/organizations/scope`) as well as
/// internal use by that function. Empty when `claims` is `None` or the
/// caller has no live memberships.
///
/// # Errors
///
/// Any query error.
pub async fn caller_scope_refs(ctx: &AppContext, claims: Option<&Claims>) -> Result<Vec<String>> {
    let mut memberships = caller_memberships(ctx, claims).await?;
    if let Ok(roles) = SCOPE_ROLES.try_with(|roles| *roles) {
        memberships.retain(|m| roles.contains(&m.role.as_str()));
    }
    if memberships.is_empty() {
        return Ok(Vec::new());
    }
    let edges = crate::models::confederations::live_edges(ctx).await?;
    let mut refs: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for m in &memberships {
        refs.insert(m.organization_ref.clone());
        refs.extend(crate::rules::org_access::descendants_of(
            &edges,
            &m.organization_ref,
        ));
    }
    Ok(refs.into_iter().collect())
}

/// The organization scope to filter a list/read query by: `None` when
/// blanket enforcement is off (today's demo default) — behave exactly
/// as before this feature existed, unscoped — `Some(refs)` otherwise,
/// which may be an **empty** vec for a signed-in caller with no live
/// memberships (correctly seeing nothing, not everything). See
/// [`caller_scope_refs`] for the confederation expansion this wraps.
///
/// # Errors
///
/// Any query error.
pub async fn scope_organization_refs(
    ctx: &AppContext,
    claims: Option<&Claims>,
) -> Result<Option<Vec<String>>> {
    if !crate::auth::require_auth() {
        return Ok(None);
    }
    Ok(Some(caller_scope_refs(ctx, claims).await?))
}

/// Whether any of this caller's live memberships in `organization_ref`
/// carries one of `roles` — the grant/revoke admin gate (§2 Step C):
/// "is the caller privileged enough, *in this org*, to act on someone
/// else's membership in it".
///
/// # Errors
///
/// Any query error.
pub async fn has_role_in(
    ctx: &AppContext,
    claims: Option<&Claims>,
    organization_ref: &str,
    roles: &[&str],
) -> Result<bool> {
    let memberships = caller_memberships(ctx, claims).await?;
    Ok(memberships
        .iter()
        .any(|m| m.organization_ref == organization_ref && roles.contains(&m.role.as_str())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::Timestamp;

    fn a_membership(
        organization_ref: &str,
        role: &str,
        starts_on: Date,
        ends_on: Option<Date>,
        deleted_at: Option<Timestamp>,
    ) -> organization_memberships::Model {
        organization_memberships::Model {
            created_at: Timestamp::now().into(),
            updated_at: Timestamp::now().into(),
            id: 1,
            pid: uuid::Uuid::new_v4(),
            person_ref: "person:11111111-1111-1111-1111-111111111111".to_string(),
            organization_ref: organization_ref.to_string(),
            worker_pid: None,
            role: role.to_string(),
            starts_on: starts_on.into(),
            ends_on: ends_on.map(Into::into),
            deleted_at: deleted_at.map(Into::into),
        }
    }

    #[test]
    fn is_live_windows_on_dates_and_deletion() {
        let today = crate::dates::ymd(2026, 6, 15).unwrap();
        let past_start = crate::dates::ymd(2026, 1, 1).unwrap();
        let future_start = crate::dates::ymd(2026, 12, 1).unwrap();
        let past_end = crate::dates::ymd(2026, 2, 1).unwrap();

        assert!(is_live(
            &a_membership("organization:a", "member", past_start, None, None),
            today
        ));
        assert!(
            !is_live(
                &a_membership("organization:a", "member", future_start, None, None),
                today
            ),
            "not started yet"
        );
        assert!(
            !is_live(
                &a_membership("organization:a", "member", past_start, Some(past_end), None),
                today
            ),
            "already ended"
        );
        assert!(
            !is_live(
                &a_membership(
                    "organization:a",
                    "member",
                    past_start,
                    None,
                    Some(Timestamp::now())
                ),
                today
            ),
            "soft-deleted"
        );
    }
}
