//! `cargo run -- task policy_reminders [days_ahead:N] [as_of:YYYY-MM-DD]`
//! — tell each worker who has not acknowledged the newest version in force of a policy aimed at them, once the day due is within
//! `days_ahead` calendar days of `as_of` (default 3) or has passed.
//!
//! Run it daily. Idempotent: someone already told for a version is not told again, so a re-run sends nothing twice. Only workers
//! employed on `as_of` and not erased are told. The message names the policy and the day due; it holds no policy text and tells
//! no one else. A reminder never forces anything: an overdue acknowledgement is flagged, not required (WPM-D105).

use crate::sql_time::SqlDate;
use axa::prelude::*;
use axa::task::{TaskInfo, Vars};
use jiff::civil::Date;
use std::collections::BTreeSet;
use uuid::Uuid;

use crate::rules::metrics as metric_rules;
use crate::rules::policy as rules;

/// The policy reminder task.
pub struct PolicyReminders;

#[async_trait]
impl Task for PolicyReminders {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "policy_reminders".to_string(),
            detail: "Remind workers who have not acknowledged a policy aimed at them and whose day due is near or past \
                     (optional days_ahead:N calendar days 0-30, as_of:YYYY-MM-DD; idempotent per version)"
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
                .filter(|n| (0..=30).contains(n))
                .ok_or_else(|| {
                    Error::string("days_ahead must be a number of calendar days from 0 to 30")
                })?,
            Err(_) => rules::REMIND_DAYS,
        };
        let sent = send_reminders(ctx, as_of, days_ahead).await?;
        tracing::info!(%as_of, days_ahead, sent, "policy reminders sent");
        Ok(())
    }
}

/// Tell every worker who is due a reminder on `as_of`; returns how many were newly told.
///
/// # Errors
///
/// A database error.
pub async fn send_reminders(ctx: &AppContext, as_of: Date, days_ahead: i64) -> Result<usize> {
    let mut sent = 0;
    for policy in sqlx::query!("SELECT pid, organization_ref, name FROM policies ORDER BY id")
        .fetch_all(crate::db::pool(ctx))
        .await?
    {
        let versions = sqlx::query!(
            "SELECT pid, version, effective_on, audience_kind, audience_value, acknowledge_within_days
               FROM policy_versions WHERE policy_pid = $1 ORDER BY version",
            policy.pid,
        )
        .fetch_all(crate::db::pool(ctx))
        .await?;
        let facts: Vec<rules::Fact> = versions
            .iter()
            .map(|v| rules::Fact {
                version: v.version,
                effective_on: v.effective_on.get(),
            })
            .collect();
        let Some(version) = rules::current(&facts, as_of).and_then(|i| versions.get(i)) else {
            continue;
        };
        let acknowledged: BTreeSet<Uuid> = sqlx::query_scalar!(
            "SELECT worker_pid FROM policy_acknowledgements WHERE version_pid = $1",
            version.pid,
        )
        .fetch_all(crate::db::pool(ctx))
        .await?
        .into_iter()
        .collect();
        // Skip earlier reminders in the staff query. Only the insert can settle a race (WPM-T851).
        let staff = sqlx::query!(
            "SELECT pid, department, job_title, hired_on, terminated_on
               FROM workers w WHERE organization_ref = $1 AND deleted_at IS NULL
                AND NOT EXISTS (
                    SELECT 1 FROM notifications n
                     WHERE n.worker_pid = w.pid AND n.kind = 'policy_due' AND NOT n.repeats_reminder
                       AND n.data->>'version_pid' = $2
                )",
            policy.organization_ref,
            version.pid.to_string(),
        )
        .fetch_all(crate::db::pool(ctx))
        .await?;
        for worker in staff {
            if !metric_rules::is_employed_on(
                as_of,
                worker.hired_on.get(),
                worker.terminated_on.map(SqlDate::get),
            ) || !rules::in_audience(
                &version.audience_kind,
                version.audience_value.as_deref(),
                &worker.department,
                &worker.job_title,
            ) {
                continue;
            }
            // Days that are out of range leave the day due unknown: no reminder is invented (RCA-IN-6).
            let Some(standing) = rules::standing(
                version.effective_on.get(),
                worker.hired_on.get(),
                version.acknowledge_within_days,
                acknowledged.contains(&worker.pid).then_some(as_of),
                as_of,
            ) else {
                continue;
            };
            if !rules::remind_now(standing, days_ahead, as_of) {
                continue;
            }
            let due = match standing {
                rules::Standing::Waiting { due_on } | rules::Standing::Overdue { due_on, .. } => {
                    due_on
                }
                rules::Standing::Done { .. } => continue,
            };
            let inserted = sqlx::query!(
                "INSERT INTO notifications (pid, worker_pid, kind, body, data)
                 VALUES ($1, $2, 'policy_due', $3, $4)
                 ON CONFLICT (worker_pid, (data->>'version_pid'))
                 WHERE kind = 'policy_due' AND NOT repeats_reminder DO NOTHING",
                Uuid::new_v4(),
                worker.pid,
                format!(
                    "Please acknowledge the policy \"{}\" by {due}.",
                    policy.name
                ),
                serde_json::json!({ "version_pid": version.pid, "due_on": due }),
            )
            .execute(crate::db::pool(ctx))
            .await?;
            if inserted.rows_affected() == 1 {
                crate::controllers::tally::bump(&mut sent);
            }
        }
    }
    Ok(sent)
}
