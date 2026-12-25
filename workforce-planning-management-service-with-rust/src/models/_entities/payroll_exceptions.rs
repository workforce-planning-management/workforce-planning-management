//! Payroll omissions awaiting review (WPM-T830).
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[expect(missing_docs, reason = "a row type mirroring payroll_exceptions")]
pub struct Model {
    pub id: i64,
    pub run_pid: Uuid,
    pub worker_pid: Uuid,
    pub reason: Option<String>,
    pub plan: Option<String>,
    pub currency: Option<String>,
}
