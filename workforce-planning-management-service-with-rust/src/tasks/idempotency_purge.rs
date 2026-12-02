//! `cargo run -- task idempotency_purge` — delete idempotency replay copies past their keep period (WPM-T669, WPM-R132).
//!
//! The copies hold responses that can carry personal data, so they must not outlive the retention schedule's one
//! calendar day just because nobody is calling. Prints one JSON line: rows deleted, rows left, and the cleanup lag
//! (seconds the oldest expired row waited past its deadline before this run). It names no caller, key or response.

use axa::prelude::*;
use axa::task::{TaskInfo, Vars};

/// The idempotency purge task.
pub struct IdempotencyPurge;

#[async_trait]
impl Task for IdempotencyPurge {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "idempotency_purge".to_string(),
            detail: "Delete idempotency replay copies past their keep period; prints counts and the cleanup lag"
                .to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, _vars: &Vars) -> Result<()> {
        let lag = crate::idempotency::cleanup_lag_seconds(ctx).await?;
        let deleted = crate::idempotency::purge(ctx).await?;
        let remaining = crate::idempotency::held_count(ctx).await?;
        println!(
            "{}",
            serde_json::json!({ "deleted": deleted, "remaining": remaining, "lag_seconds": lag })
        );
        Ok(())
    }
}
