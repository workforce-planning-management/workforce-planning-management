//! **Plain SQL** (WPM-D184): each query is written out with `sqlx::query!` and checked against the schema at build time, so a reviewer
//! reads exactly what runs.

use axa::AppContext;
use sqlx::PgPool;
use uuid::Uuid;

/// The connection pool: since axa 0.11, the context's own database handle (WPM-T482).
#[must_use]
pub const fn pool(ctx: &AppContext) -> &PgPool {
    &ctx.db
}

/// Whether `cause` is a unique constraint refusing a row.
#[must_use]
pub fn is_unique_violation(cause: &sqlx::Error) -> bool {
    cause
        .as_database_error()
        .is_some_and(sqlx::error::DatabaseError::is_unique_violation)
}

/// Record an audit entry: the audit write for a `sqlx` transaction. The database chains it.
///
/// # Errors
/// Propagates a database failure.
pub async fn audit(
    connection: &mut sqlx::PgConnection,
    entity: &str,
    entity_pid: Uuid,
    action: &str,
    actor: Option<&str>,
    snapshot: Option<serde_json::Value>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO audit_logs (entity, entity_pid, action, actor, snapshot) VALUES ($1, $2, $3, $4, $5)",
        entity,
        entity_pid,
        action,
        actor,
        snapshot,
    )
    .execute(&mut *connection)
    .await?;
    // A keyed request's claim is stamped in this same transaction, so a change that committed is never repeated (WPM-T668).
    crate::idempotency::mark_committed(connection).await?;
    Ok(())
}

/// Record one audit entry for each of `rows` (whose record, and its snapshot), in their order, all for the same action: one statement
/// for a read that names many, so the lock that chains the entries is held for one round trip and not one for each (WPM-T789).
///
/// # Errors
/// Propagates a database failure.
pub async fn audit_many(
    connection: &mut sqlx::PgConnection,
    entity: &str,
    action: &str,
    actor: Option<&str>,
    rows: &[(Uuid, Option<serde_json::Value>)],
) -> Result<(), sqlx::Error> {
    if rows.is_empty() {
        return Ok(());
    }
    let pids: Vec<Uuid> = rows.iter().map(|(pid, _)| *pid).collect();
    // No snapshot travels as JSON `null`, and is stored as none.
    let snapshots: Vec<serde_json::Value> = rows
        .iter()
        .map(|(_, snapshot)| snapshot.clone().unwrap_or(serde_json::Value::Null))
        .collect();
    sqlx::query!(
        "INSERT INTO audit_logs (entity, entity_pid, action, actor, snapshot)
         SELECT $1, r.pid, $2, $3, NULLIF(r.snapshot, 'null'::jsonb)
           FROM unnest($4::uuid[], $5::jsonb[]) WITH ORDINALITY AS r (pid, snapshot, n)
          ORDER BY r.n",
        entity,
        action,
        actor,
        &pids,
        &snapshots,
    )
    .execute(&mut *connection)
    .await?;
    crate::idempotency::mark_committed(connection).await?;
    Ok(())
}

/// Tell a worker something: the notification write for a `sqlx` transaction.
///
/// # Errors
/// Propagates a database failure.
pub async fn notify(
    connection: &mut sqlx::PgConnection,
    worker_pid: Uuid,
    kind: &str,
    body: &str,
    data: serde_json::Value,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO notifications (pid, worker_pid, kind, body, data) VALUES ($1, $2, $3, $4, $5)",
        Uuid::new_v4(),
        worker_pid,
        kind,
        body,
        data,
    )
    .execute(connection)
    .await?;
    Ok(())
}
