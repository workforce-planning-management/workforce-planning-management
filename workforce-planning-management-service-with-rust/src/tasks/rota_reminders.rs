//! `cargo run -- task rota_reminders [days_ahead:N] [as_of:YYYY-MM-DD]` — tell
//! each person whose on-call turn starts `days_ahead` days from `as_of`
//! (default 1 day from today) that it is about to.
//!
//! Run it daily. Idempotent: a person already reminded for that rota and
//! start date is left alone, so a re-run (or two overlapping schedules)
//! sends nothing twice. A turn only counts as starting when the person was
//! *not* already on call the day before, so someone carrying on is not
//! reminded again.

use axa::prelude::*;
use axa::task::{TaskInfo, Vars};
use jiff::civil::Date;

use crate::controllers::rotas::turns_starting_on;

/// The rota-reminder task.
pub struct RotaReminders;

#[async_trait]
impl Task for RotaReminders {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "rota_reminders".to_string(),
            detail: "Remind people whose on-call turn starts soon (optional days_ahead:N, \
                     as_of:YYYY-MM-DD; idempotent)"
                .to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, vars: &Vars) -> Result<()> {
        let as_of = match vars.cli_arg("as_of") {
            Ok(text) => text
                .parse::<Date>()
                .map_err(|e| Error::string(&format!("as_of must be YYYY-MM-DD: {e}")))?,
            Err(_) => crate::dates::today(),
        };
        let days_ahead = match vars.cli_arg("days_ahead") {
            Ok(text) => text
                .parse::<i64>()
                .ok()
                .filter(|n| (0..=14).contains(n))
                .ok_or_else(|| Error::string("days_ahead must be a number from 0 to 14"))?,
            Err(_) => 1,
        };
        let sent = send_reminders(ctx, window_end(as_of, days_ahead)?).await?;
        tracing::info!(%as_of, days_ahead, sent, "on-call reminders sent");
        Ok(())
    }
}

/// The day `days_ahead` days after `as_of`.
///
/// # Errors
///
/// When the day is outside the supported calendar.
fn window_end(as_of: Date, days_ahead: i64) -> Result<Date> {
    jiff::Span::new()
        .try_days(days_ahead)
        .and_then(|span| as_of.checked_add(span))
        .map_err(|e| Error::string(&format!("the reminder day leaves the calendar: {e}")))
}

/// Remind everyone whose on-call turn starts on `starts_on`; returns how many
/// were newly told (people already reminded for that rota and day are skipped).
///
/// # Errors
///
/// A database error.
pub async fn send_reminders(ctx: &AppContext, starts_on: Date) -> Result<usize> {
    let mut sent = 0;
    for (rota, worker) in turns_starting_on(ctx, starts_on).await? {
        // WPM-T851. Only the job that inserted this turn counts it.
        let inserted = sqlx::query!(
            "INSERT INTO notifications (pid, worker_pid, kind, body, data)
             VALUES ($1, $2, 'on_call_reminder', $3, $4)
             ON CONFLICT (worker_pid, (data->>'rota_pid'), (data->>'starts_on'))
             WHERE kind = 'on_call_reminder' AND NOT repeats_reminder DO NOTHING",
            uuid::Uuid::new_v4(),
            worker,
            format!("Your on-call turn for {} starts on {starts_on}.", rota.name),
            serde_json::json!({ "rota_pid": rota.pid, "starts_on": starts_on }),
        )
        .execute(crate::db::pool(ctx))
        .await?;
        if inserted.rows_affected() == 1 {
            crate::controllers::tally::bump(&mut sent);
        }
    }
    Ok(sent)
}

#[cfg(test)]
mod window_tests {
    use super::*;

    #[test]
    fn the_window_end_is_days_ahead_and_refuses_the_calendar_edge() {
        let day = crate::dates::ymd(2026, 3, 1).expect("date");
        assert_eq!(window_end(day, 2).ok(), crate::dates::ymd(2026, 3, 3));
        assert!(window_end(Date::MAX, 1).is_err());
        assert!(window_end(day, i64::MAX).is_err());
    }
}
