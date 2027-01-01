//! `cargo run -- task verify_audit_chain` — check the audit trail's hash chain (WPM-R115), and sign or check an anchor of it
//! (WPM-R271).
//!
//! Prints one JSON line: whether the chain holds, how many entries there are, the head hash and
//! the first entry that does not match. A chain proves entries were not changed or removed from
//! the middle, and only an outside record proves none were cut from the end. That record is an
//! **anchor**: the head, signed with a key the database does not hold.
//!
//! - `sign:true key_id:<name>` prints, after the report, an anchor of the head. Keep it somewhere the database cannot reach
//!   (an object store with object lock, a log service).
//! - `anchor:<file>` checks the chain against an anchor kept that way.
//!
//! The key is read from `key_file:<path>`, else from `WORKFORCE_PLANNING_MANAGEMENT_AUDIT_ANCHOR_KEY_FILE` (or
//! `…_AUDIT_ANCHOR_KEY`). The task exits with an error when the chain is broken or does not agree with the anchor, so a
//! schedule can alert on it.

use axa::prelude::*;
use axa::task::{TaskInfo, Vars};

use crate::controllers::audits::{current_head, verify_chain, verify_chain_against_anchor};
use crate::rules::audit_anchor::{AnchorVerdict, ChainAnchor, MIN_KEY_BYTES, sign_anchor};

/// The setting that holds the anchor key, or (with `_FILE`) names the file that does.
const KEY_SETTING: &str = "WORKFORCE_PLANNING_MANAGEMENT_AUDIT_ANCHOR_KEY";

/// The audit-chain verification task.
pub struct VerifyAuditChain;

/// The anchor key: the file named to the task, else the setting. Nothing of it is ever printed.
fn anchor_key(vars: &Vars) -> Result<Vec<u8>> {
    let key = match vars.cli_arg("key_file") {
        Ok(path) => Some(
            std::fs::read_to_string(path)
                .map_err(|e| Error::string(&format!("the anchor key file cannot be read: {e}")))?
                .trim_end_matches(['\r', '\n'])
                .to_string(),
        ),
        Err(_) => crate::compat::secret_var(KEY_SETTING).map_err(|e| Error::string(&e))?,
    };
    let key = key.ok_or_else(|| {
        Error::string(&format!(
            "no anchor key: give key_file:<path>, or set {KEY_SETTING}_FILE"
        ))
    })?;
    if key.len() < MIN_KEY_BYTES {
        return Err(Error::string(&format!(
            "the anchor key must be at least {MIN_KEY_BYTES} bytes"
        )));
    }
    Ok(key.into_bytes())
}

/// The head of the chain, signed.
///
/// # Errors
/// Propagates a database failure, and refuses an empty chain or a bad key name.
pub async fn signed_head(ctx: &AppContext, key_id: &str, key: &[u8]) -> Result<ChainAnchor> {
    let (chain_seq, entry_hash) = current_head(ctx)
        .await?
        .ok_or_else(|| Error::string("the audit chain is empty: there is no head to anchor"))?;
    sign_anchor(chain_seq, &entry_hash, jiff::Timestamp::now(), key_id, key)
        .map_err(|e| Error::string(&e))
}

fn print<T: serde::Serialize>(value: &T) -> Result<()> {
    println!(
        "{}",
        serde_json::to_string(value).map_err(|e| Error::string(&e.to_string()))?
    );
    Ok(())
}

fn broken(first_break: Option<i64>) -> Error {
    Error::string(&first_break.map_or_else(
        || "the audit chain is broken".to_string(),
        |seq| format!("the audit chain is broken at entry {seq}"),
    ))
}

async fn check_anchor(ctx: &AppContext, path: &str, key: &[u8]) -> Result<()> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| Error::string(&format!("the anchor cannot be read: {e}")))?;
    let anchor: ChainAnchor = serde_json::from_str(text.trim())
        .map_err(|e| Error::string(&format!("the anchor cannot be understood: {e}")))?;
    let report = verify_chain_against_anchor(ctx, &anchor, key).await?;
    print(&report)?;
    let disagreement = match report.anchor {
        AnchorVerdict::Consistent { .. } => None,
        AnchorVerdict::Truncated {
            anchor_seq,
            current_head_seq,
        } => Some(format!(
            "truncated: it was anchored at entry {anchor_seq} and now ends at {current_head_seq}"
        )),
        AnchorVerdict::Rewritten { anchor_seq, .. } => {
            Some(format!("rewritten at or before entry {anchor_seq}"))
        }
        AnchorVerdict::InvalidSignature => {
            Some("not checked: the anchor's signature does not match the key".to_string())
        }
    };
    match disagreement {
        Some(said) => Err(Error::string(&format!("the audit chain was {said}"))),
        None if report.chain.ok => Ok(()),
        None => Err(broken(report.chain.first_break)),
    }
}

#[async_trait]
impl Task for VerifyAuditChain {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "verify_audit_chain".to_string(),
            detail: "Check the audit trail's hash chain (anchor:<file> against a signed anchor; \
                     sign:true key_id:<name> to print one); fails when broken"
                .to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, vars: &Vars) -> Result<()> {
        if let Ok(path) = vars.cli_arg("anchor") {
            return check_anchor(ctx, path, &anchor_key(vars)?).await;
        }
        // Everything asked of the task is read before the chain is, so a missing key is said at once.
        let sign = match vars.cli_arg("sign") {
            Ok(value) if value == "true" => Some((
                vars.cli_arg("key_id")
                    .map_err(|_| Error::string("sign:true needs key_id:<name>"))?
                    .clone(),
                anchor_key(vars)?,
            )),
            Ok(_) => return Err(Error::string("sign takes only true")),
            Err(_) => None,
        };
        let report = verify_chain(ctx).await?;
        print(&report)?;
        if !report.ok {
            return Err(broken(report.first_break));
        }
        if let Some((key_id, key)) = sign {
            print(&signed_head(ctx, &key_id, &key).await?)?;
        }
        Ok(())
    }
}
