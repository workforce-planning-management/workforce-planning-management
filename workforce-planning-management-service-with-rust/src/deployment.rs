//! One deployment, one database (WPM-R277, WPM-D220, WPM-T603): the setting, the row the database keeps, and what a start
//! does about the two. The decision itself is the pure rule in [`crate::rules::deployment`].
//!
//! The check reads one row and nothing else, and it runs before any migration, so a service pointed at another
//! deployment's database neither changes it nor serves from it. The queries here are not checked at build time on
//! purpose: they must run against a database that has not been migrated yet, where the table does not exist.

use sqlx::PgPool;

pub use crate::rules::deployment::Decision;
use crate::rules::deployment::{self as rule};

/// The setting that names this deployment.
pub const SETTING: &str = "WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID";

/// The configured name, if any. Unset or blank is none.
///
/// # Errors
///
/// The value is not a name. The message names the setting and the rule, never the value.
pub fn configured() -> Result<Option<String>, String> {
    configured_from(crate::compat::env_var(SETTING))
}

fn configured_from(value: Option<String>) -> Result<Option<String>, String> {
    match value {
        None => Ok(None),
        Some(name) => rule::validate_name(&name)
            .map(|()| Some(name))
            .map_err(|rule| format!("{SETTING}: {rule}")),
    }
}

/// The name the database holds, if it holds one. A database that has not been migrated this far has no table, and so
/// no name.
///
/// # Errors
///
/// A database error.
pub async fn stored(pool: &PgPool) -> sqlx::Result<Option<String>> {
    let has_table: bool = sqlx::query_scalar(
        "SELECT to_regclass(quote_ident(current_schema()) || '.deployment') IS NOT NULL",
    )
    .fetch_one(pool)
    .await?;
    if !has_table {
        return Ok(None);
    }
    sqlx::query_scalar("SELECT name FROM deployment")
        .fetch_optional(pool)
        .await
}

/// Decide a start from the configured name and the stored one, before anything else touches the database.
///
/// # Errors
///
/// The start is refused, or the database could not be read. A refusal over two different names gives both, because a
/// name identifies a deployment, not a person; nothing here shows a connection string.
pub async fn check(
    pool: &PgPool,
    configured: Option<&str>,
    production: bool,
) -> Result<Decision, String> {
    let stored = stored(pool).await.map_err(|error| {
        format!("{SETTING}: the database could not be asked which deployment it serves: {error}")
    })?;
    let decision = rule::decide(configured, stored.as_deref(), production);
    match decision {
        Decision::Bind | Decision::Start => Ok(decision),
        Decision::Warn => {
            tracing::warn!(
                "{SETTING} is not set and this database is bound to no deployment: nothing stops this service starting \
                 against another deployment's database. Production refuses to start this way"
            );
            Ok(decision)
        }
        Decision::RefuseMismatch => Err(format!(
            "{SETTING}: this service is deployment `{}`, and this database is bound to deployment `{}`. It is another \
             deployment's database: nothing was migrated and the service does not start. If the deployment was renamed on \
             purpose, run the `deployment_rename` task",
            configured.unwrap_or("?"),
            stored.as_deref().unwrap_or("?"),
        )),
        Decision::RefuseUnnamedOverBound => Err(format!(
            "{SETTING} is not set, and this database is bound to deployment `{}`. A service with no name cannot show \
             that it is that deployment: nothing was migrated and the service does not start",
            stored.as_deref().unwrap_or("?"),
        )),
        Decision::RefuseUnnamedInProduction => Err(format!(
            "{SETTING} is not set. In production a deployment is named, so that its database can refuse another's \
             service: set it (for example `acme-example`). {}",
            rule::NAME_RULE
        )),
    }
}

/// The first start with a name: write it, and audit `deployment_bound`. If another instance of the same deployment
/// wrote it first, that is the same binding; if a different name got there first, this is refused.
///
/// # Errors
///
/// The database is bound to another name, has not been migrated, or failed.
pub async fn bind(pool: &PgPool, name: &str) -> Result<(), String> {
    rule::validate_name(name).map_err(|rule| format!("{SETTING}: {rule}"))?;
    let failed = |error: sqlx::Error| {
        format!(
            "{SETTING}: the database could not be bound to this deployment (has it been migrated?): {error}"
        )
    };
    let mut tx = pool.begin().await.map_err(failed)?;
    let written = sqlx::query("INSERT INTO deployment (name) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(name)
        .execute(&mut *tx)
        .await
        .map_err(failed)?
        .rows_affected();
    if written == 1 {
        crate::db::audit(
            &mut tx,
            "deployment",
            uuid::Uuid::new_v4(),
            "deployment_bound",
            None,
            Some(serde_json::json!({ "name": name })),
        )
        .await
        .map_err(failed)?;
        tx.commit().await.map_err(failed)?;
        tracing::info!(
            deployment = name,
            "this database is now bound to this deployment"
        );
        return Ok(());
    }
    tx.rollback().await.map_err(failed)?;
    match stored(pool).await.map_err(failed)? {
        Some(held) if held == name => Ok(()),
        held => Err(format!(
            "{SETTING}: this service is deployment `{name}`, and this database was bound to deployment `{}` first; the \
             service does not start",
            held.as_deref().unwrap_or("?")
        )),
    }
}

/// The deliberate change of a deployment's name: rewrite the row only if `from` is what it holds, and audit
/// `deployment_renamed` with both names.
///
/// # Errors
///
/// `from` is not the stored name, `to` is not a name, the database is bound to none, or it failed.
pub async fn rename(pool: &PgPool, from: &str, to: &str) -> Result<(), String> {
    let failed = |error: sqlx::Error| format!("the deployment could not be renamed: {error}");
    let mut tx = pool.begin().await.map_err(failed)?;
    let held: Option<String> = sqlx::query_scalar("SELECT name FROM deployment FOR UPDATE")
        .fetch_optional(&mut *tx)
        .await
        .map_err(failed)?;
    rule::check_rename(held.as_deref(), from, to)?;
    sqlx::query("UPDATE deployment SET name = $1, bound_at = now() WHERE name = $2")
        .bind(to)
        .bind(from)
        .execute(&mut *tx)
        .await
        .map_err(failed)?;
    crate::db::audit(
        &mut tx,
        "deployment",
        uuid::Uuid::new_v4(),
        "deployment_renamed",
        None,
        Some(serde_json::json!({ "from": from, "to": to })),
    )
    .await
    .map_err(failed)?;
    tx.commit().await.map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_is_a_name_or_the_start_is_refused_without_quoting_it() {
        assert_eq!(configured_from(None), Ok(None));
        assert_eq!(
            configured_from(Some("acme-example".to_string())),
            Ok(Some("acme-example".to_string()))
        );
        for bad in [
            "Acme",
            "acme example",
            "postgres://user:secret@host/db",
            "1st",
        ] {
            let refused = configured_from(Some(bad.to_string())).unwrap_err();
            assert!(
                refused.contains(SETTING) && !refused.contains(bad),
                "{refused}"
            );
        }
    }
}
