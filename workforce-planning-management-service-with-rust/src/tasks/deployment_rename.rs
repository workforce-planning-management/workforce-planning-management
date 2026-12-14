//! `cargo run -- task deployment_rename from:<old> to:<new>` — change the name of the deployment this database is bound to
//! (WPM-R277, WPM-T603).
//!
//! A deliberate act: the row is rewritten only if `from` is exactly the name it holds, and the change is audited as
//! `deployment_renamed`. It is the one command that does not check the configured name against the database first,
//! since it is run exactly when the two are about to differ. After it, set `WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID`
//! to the new name; a service still configured with the old one no longer starts. There is no task, and no route, that
//! clears the name.

use axa::prelude::*;
use axa::task::{TaskInfo, Vars};

/// The task's name, which the start-up check exempts.
pub const NAME: &str = "deployment_rename";

/// The rename task.
pub struct DeploymentRename;

#[async_trait]
impl Task for DeploymentRename {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: NAME.to_string(),
            detail: "Rename the deployment this database is bound to: from:<old> to:<new>; refuses unless from: is the stored name"
                .to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, vars: &Vars) -> Result<()> {
        let (Ok(from), Ok(to)) = (vars.cli_arg("from"), vars.cli_arg("to")) else {
            return Err(Error::string(
                "usage: task deployment_rename from:<old> to:<new>",
            ));
        };
        crate::deployment::rename(crate::db::pool(ctx), from, to)
            .await
            .map_err(|message| Error::string(&message))?;
        println!(
            "{}",
            serde_json::json!({ "renamed": true, "from": from, "to": to })
        );
        Ok(())
    }
}
