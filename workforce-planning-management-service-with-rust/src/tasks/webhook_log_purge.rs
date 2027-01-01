//! `cargo run -- task webhook_log_purge` — delete webhook deliveries past their keep period (WPM-T788, WPM-D270).
//!
//! A delivery names the record it was about, so the log is not kept for ever: a delivered one for 30 calendar days, a given-up
//! one for 90, which leaves time to find out why and to replay it (WPM-T517). One still waiting to be sent is never deleted here.
//! Prints one JSON line: the rows deleted.

use axa::prelude::*;
use axa::task::{TaskInfo, Vars};
use jiff::{SignedDuration, Timestamp};

use crate::sql_time::SqlTimestamp;

/// How long a delivered delivery is kept: 30 calendar days.
const DELIVERED: SignedDuration = SignedDuration::from_hours(30 * 24);
/// How long a given-up delivery is kept: 90 calendar days.
const GIVEN_UP: SignedDuration = SignedDuration::from_hours(90 * 24);

/// Delete what is past its keep period at `now`, and say how many rows went.
///
/// # Errors
///
/// A database error, or a time outside the supported calendar.
pub async fn purge(ctx: &AppContext, now: Timestamp) -> Result<u64> {
    let before = |keep: SignedDuration| {
        now.checked_sub(keep)
            .map(SqlTimestamp)
            .map_err(|e| Error::string(&format!("the keep period leaves the calendar: {e}")))
    };
    let deleted = sqlx::query(
        "DELETE FROM webhook_deliveries
          WHERE (status = 'delivered' AND delivered_at < $1)
             OR (status IN ('given_up', 'rejected') AND updated_at < $2)",
    )
    .bind(before(DELIVERED)?)
    .bind(before(GIVEN_UP)?)
    .execute(crate::db::pool(ctx))
    .await?;
    Ok(deleted.rows_affected())
}

/// The webhook log purge task.
pub struct WebhookLogPurge;

#[async_trait]
impl Task for WebhookLogPurge {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "webhook_log_purge".to_string(),
            detail: "Delete webhook deliveries past their keep period; prints the count"
                .to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, _vars: &Vars) -> Result<()> {
        let deleted = purge(ctx, Timestamp::now()).await?;
        println!("{}", serde_json::json!({ "deleted": deleted }));
        Ok(())
    }
}
