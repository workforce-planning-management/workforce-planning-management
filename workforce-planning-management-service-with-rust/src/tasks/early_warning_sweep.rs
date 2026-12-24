//! `cargo run -- task early_warning_sweep [as_of:YYYY-MM-DD]` — look at every organization with a skill
//! pool, a recorded oversight position, a cutover or a warning still open, open a warning for each condition newly true, close those
//! that have stopped, and tell the HR administrators (WPM-R68). Run it daily: the date a condition is
//! first true is the date of the first sweep that saw it. Idempotent within a day. An organization whose
//! sweep fails does not stop the others: each is logged, and the task then fails (WPM-T821).

use jiff::civil::Date;
use std::collections::BTreeSet;

use axa::prelude::*;
use axa::task::{TaskInfo, Vars};

use crate::controllers::early_warning::sweep;

/// The sweep task.
pub struct EarlyWarningSweep;

#[async_trait]
impl Task for EarlyWarningSweep {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "early_warning_sweep".to_string(),
            detail: "Open and close early warnings for over-committed pools and measures in breach, and \
                     tell HR (optional as_of:YYYY-MM-DD; run daily)"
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
        let orgs: BTreeSet<String> = sqlx::query_scalar!(
            r#"SELECT organization_ref AS "organization_ref!" FROM skill_pools WHERE deleted_at IS NULL
               UNION SELECT organization_ref FROM oversight_positions
               UNION SELECT organization_ref FROM cutovers
               UNION SELECT organization_ref FROM early_warnings WHERE cleared_on IS NULL"#
        )
        .fetch_all(crate::db::pool(ctx))
        .await?
        .into_iter()
        .collect();
        let mut failed = Vec::new();
        for org in &orgs {
            match sweep(ctx, org, as_of).await {
                Ok(r) => {
                    tracing::info!(%org, %as_of, opened = r.opened, cleared = r.cleared, told = r.told, "early warning sweep");
                }
                Err(error) => {
                    tracing::error!(%org, %as_of, %error, "early warning sweep failed");
                    failed.push(org.as_str());
                }
            }
        }
        if failed.is_empty() {
            return Ok(());
        }
        Err(Error::string(&format!(
            "the early warning sweep failed for {} of {} organization(s): {}",
            failed.len(),
            orgs.len(),
            failed.join(", ")
        )))
    }
}
