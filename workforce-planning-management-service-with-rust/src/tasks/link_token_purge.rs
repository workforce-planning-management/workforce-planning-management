//! `cargo run -- task link_token_purge` — delete expired single-use link tokens (T32, WPM-T858).
//!
//! Link tokens are stored as SHA-256 hashes with an expiry timestamp (`link_tokens`). This task
//! removes rows past their expiry so expired hashes do not accumulate in backups. Prints one JSON
//! line with the count deleted, never any token or hash.

use axa::prelude::*;
use axa::task::{TaskInfo, Vars};
use jiff::Timestamp;

/// Delete expired link tokens as of `now` and return how many rows were removed.
///
/// # Errors
///
/// A database error.
pub async fn purge(ctx: &AppContext, now: Timestamp) -> Result<u64> {
    let mut conn = crate::db::pool(ctx).acquire().await?;
    crate::models::link_tokens::purge_expired(&mut conn, now).await
}

/// The link token purge task.
pub struct LinkTokenPurge;

#[async_trait]
impl Task for LinkTokenPurge {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "link_token_purge".to_string(),
            detail: "Delete expired single-use link tokens; prints the count".to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, _vars: &Vars) -> Result<()> {
        let deleted = purge(ctx, Timestamp::now()).await?;
        println!("{}", serde_json::json!({ "deleted": deleted }));
        Ok(())
    }
}
