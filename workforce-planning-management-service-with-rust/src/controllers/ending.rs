//! What ending somebody's employment settles, in the transaction that ends it (WPM-R323): the shifts they were to work after their last
//! day, the benefit enrolments still open, and the posts they hold. Each change is audited on the record it changes.

use axa::prelude::*;
use jiff::civil::Date;
use serde_json::json;
use uuid::Uuid;

use super::{positions, unprocessable};
use crate::db;
use crate::models::_entities::workers;
use crate::rules::lifecycle;
use crate::sql_time::{SqlDate, SqlTimestamp};

/// How many records were settled, for the audit entry of the ending itself.
#[derive(Debug, serde::Serialize)]
pub(super) struct Settled {
    shifts_cancelled: usize,
    enrollments_ended: usize,
    positions_released: usize,
}

/// The first day out of work: from the last day stated, else the one on the newest leaver record that was not cancelled, else today.
///
/// # Errors
///
/// `422` when that last day is before the first day or still to come; a database error.
pub(super) async fn first_day_out(
    connection: &mut sqlx::PgConnection,
    worker: &workers::Model,
    stated: Option<Date>,
    today: Date,
) -> Result<Date> {
    let record = sqlx::query_scalar!(
        r#"SELECT effective_on AS "on: SqlDate" FROM movements
            WHERE worker_pid = $1 AND kind = 'leaver' AND status <> 'cancelled'
            ORDER BY id DESC LIMIT 1"#,
        worker.pid,
    )
    .fetch_optional(connection)
    .await?
    .map(SqlDate::get);
    lifecycle::first_day_out(stated, record, worker.hired_on.get(), today)
        .map_err(|e| unprocessable(&e))
}

/// Settle what the worker still has open, from the first day they are out of work.
///
/// # Errors
///
/// A database error.
pub(super) async fn settle(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    worker: Uuid,
    out_from: Date,
    actor: Option<&str>,
) -> Result<Settled> {
    let why = || Some(json!({ "reason": "employment_ended" }));
    // A shift that starts on the last day is still theirs, whenever it ends.
    let shifts = sqlx::query_scalar!(
        "UPDATE shift_assignments a SET deleted_at = now()
           FROM shifts s
          WHERE s.pid = a.shift_pid AND a.worker_pid = $1 AND a.deleted_at IS NULL AND s.starts_at >= $2
      RETURNING a.pid",
        worker,
        SqlTimestamp(crate::dates::start_of_day(out_from)),
    )
    .fetch_all(&mut **tx)
    .await?;
    for pid in &shifts {
        db::audit(tx, "shift_assignment", *pid, "deleted", actor, why()).await?;
    }
    // An enrolment ends on the last day; one that had not begun by then is removed, since it never will.
    let enrollments = sqlx::query!(
        r#"UPDATE benefit_enrollments
              SET ends_on = CASE WHEN starts_on >= $2 THEN ends_on ELSE $2::date - 1 END,
                  deleted_at = CASE WHEN starts_on >= $2 THEN now() END
            WHERE worker_pid = $1 AND deleted_at IS NULL AND (ends_on IS NULL OR ends_on >= $2)
        RETURNING pid, (deleted_at IS NOT NULL) AS "removed!""#,
        worker,
        SqlDate(out_from),
    )
    .fetch_all(&mut **tx)
    .await?;
    for row in &enrollments {
        if row.removed {
            db::audit(tx, "benefit_enrollment", row.pid, "deleted", actor, why()).await?;
        } else {
            db::audit(tx, "benefit_enrollment", row.pid, "ended", actor, why()).await?;
        }
    }
    let posts = positions::release_all_held_by(
        tx,
        worker,
        positions::Release::EmploymentEnded(out_from),
        actor,
    )
    .await?;
    Ok(Settled {
        shifts_cancelled: shifts.len(),
        enrollments_ended: enrollments.len(),
        positions_released: posts,
    })
}

/// Refuse to open something for a worker who has left: a shift, an enrolment or a post, up to `until` (with none, it has no end). Holds the
/// worker's row, so that it cannot be opened beside an ending that has already looked for it.
///
/// # Errors
///
/// `422` when the worker is out of work by `until`; a database error.
pub(super) async fn ensure_not_left(
    connection: &mut sqlx::PgConnection,
    worker: Uuid,
    until: Option<Date>,
) -> Result<()> {
    let row = sqlx::query!(
        "SELECT status, terminated_on FROM workers WHERE pid = $1 AND deleted_at IS NULL FOR SHARE",
        worker,
    )
    .fetch_optional(connection)
    .await?
    .ok_or(Error::NotFound)?;
    let out_from = row.terminated_on.map(SqlDate::get);
    let within = until.is_some_and(|day| out_from.is_some_and(|out| day < out));
    if lifecycle::is_ended(&row.status) && !within {
        return Err(unprocessable("the worker's employment has ended"));
    }
    Ok(())
}
