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

/// The first day out of work: from the last day stated, else the one on the newest leaver record that was not cancelled, else today,
/// or the first day for somebody who never started.
///
/// # Errors
///
/// `422` when that last day is before the first day or still to come, or was not stated and time is recorded after it; a database
/// error.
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
    .fetch_optional(&mut *connection)
    .await?
    .map(SqlDate::get);
    let never_started = worker.status == "onboarding";
    let out_from =
        lifecycle::first_day_out(stated, record, worker.hired_on.get(), today, never_started)
            .map_err(|e| unprocessable(&e))?;
    if stated.is_none() && (record.is_some() || never_started) {
        let last_worked = sqlx::query_scalar!(
            r#"SELECT max(worked_on) AS "on: SqlDate" FROM time_entries WHERE worker_pid = $1 AND deleted_at IS NULL"#,
            worker.pid,
        )
        .fetch_one(connection)
        .await?
        .map(SqlDate::get);
        lifecycle::check_implied_last_day(out_from, last_worked).map_err(|e| unprocessable(&e))?;
    }
    Ok(out_from)
}

/// A notice taken back (WPM-R323): its leaver records are cancelled, open or completed, so that none of them dates a later ending.
///
/// # Errors
///
/// A database error.
pub(super) async fn cancel_withdrawn(
    connection: &mut sqlx::PgConnection,
    worker: Uuid,
    actor: Option<&str>,
) -> Result<()> {
    let cancelled = sqlx::query_scalar!(
        "UPDATE movements SET status = 'cancelled', updated_at = now()
          WHERE worker_pid = $1 AND kind = 'leaver' AND status <> 'cancelled'
          RETURNING pid",
        worker,
    )
    .fetch_all(&mut *connection)
    .await?;
    for movement in cancelled {
        db::audit(
            connection,
            "worker",
            worker,
            "leaver_cancelled",
            actor,
            Some(json!({ "movement_pid": movement, "reason": "notice_withdrawn" })),
        )
        .await?;
    }
    Ok(())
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
    // Every row lock is taken before the first audit entry: an entry takes the audit chain's lock, and a change to a post holds the
    // post's row while it writes its own, so the other order could deadlock.
    sqlx::query!(
        "SELECT id FROM positions WHERE holder_worker_pid = $1 ORDER BY id FOR UPDATE",
        worker,
    )
    .fetch_all(&mut **tx)
    .await?;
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
    for pid in &shifts {
        db::audit(tx, "shift_assignment", *pid, "deleted", actor, why()).await?;
    }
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
