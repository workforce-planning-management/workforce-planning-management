//! Load test scenarios
//!
//! Different scenarios simulate different usage patterns of the WPM service.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

use jiff::civil::{Date, date};
use reqwest::{Client, Method};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Type of load test scenario
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ScenarioType {
    /// Four reads before each write
    Mixed,
    /// Small reads
    ReadHeavy,
    /// Cycle through the five writes
    WriteHeavy,
    /// Anonymous worker read on a service that requires sign-in
    AuthHeavy,
    /// Workforce intelligence and working time
    ApiHeavy,
    /// Larger reads
    Stress,
    /// Legacy alias for mixed
    Custom,
}

impl fmt::Display for ScenarioType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScenarioType::Mixed => write!(f, "mixed"),
            ScenarioType::ReadHeavy => write!(f, "read-heavy"),
            ScenarioType::WriteHeavy => write!(f, "write-heavy"),
            ScenarioType::AuthHeavy => write!(f, "auth-heavy"),
            ScenarioType::ApiHeavy => write!(f, "api-heavy"),
            ScenarioType::Stress => write!(f, "stress"),
            ScenarioType::Custom => write!(f, "custom"),
        }
    }
}

impl std::str::FromStr for ScenarioType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "mixed" => Ok(ScenarioType::Mixed),
            "read-heavy" | "read_heavy" | "read" => Ok(ScenarioType::ReadHeavy),
            "write-heavy" | "write_heavy" | "write" => Ok(ScenarioType::WriteHeavy),
            "auth-heavy" | "auth_heavy" | "auth" => Ok(ScenarioType::AuthHeavy),
            "api-heavy" | "api_heavy" | "api" => Ok(ScenarioType::ApiHeavy),
            "stress" => Ok(ScenarioType::Stress),
            "custom" => Ok(ScenarioType::Custom),
            _ => Err(format!("Unknown scenario type: {}", s)),
        }
    }
}

/// The statuses a request counts as a success (WPM-T706). Any other status is a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expected {
    /// Any status from 200 to 299.
    Success,
    /// This status and no other, for example an unauthenticated read on a sign-in-required service.
    Exactly(u16),
}

impl Expected {
    /// Whether `status` is one this expectation accepts.
    pub fn accepts(self, status: u16) -> bool {
        match self {
            Expected::Success => (200..=299).contains(&status),
            Expected::Exactly(expected) => status == expected,
        }
    }
}

/// How a request ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// A response with a status the scenario expects: a success.
    Expected(u16),
    /// A response with any other status: a failure.
    Unexpected(u16),
    /// No response (refused, reset, timed out): a failure with no status.
    NoResponse,
}

/// Classify a request from what it expects and the status it got, if it got a response at all.
pub fn classify(expected: Expected, status: Option<u16>) -> Outcome {
    match status {
        Some(status) if expected.accepts(status) => Outcome::Expected(status),
        Some(status) => Outcome::Unexpected(status),
        None => Outcome::NoResponse,
    }
}

/// Routes have stable metric labels, even when a request uses a worker's actual pid.
#[derive(Debug)]
pub struct Request {
    pub expected: Expected,
    pub method: Method,
    pub path: String,
    pub body: Option<Value>,
    pub endpoint: &'static str,
}

impl Request {
    fn read(path: &'static str) -> Self {
        Self {
            expected: Expected::Success,
            method: Method::GET,
            path: path.into(),
            body: None,
            endpoint: path,
        }
    }

    fn write(method: Method, label: &'static str, path: String, body: Value) -> Self {
        Self {
            expected: Expected::Success,
            method,
            path,
            body: Some(body),
            endpoint: label,
        }
    }
}

const ORG: &str = "organization:00000000-0000-4000-8000-0000000000aa";
const READS: [&str; 5] = [
    "api/workers?limit=10",
    "api/skills",
    "api/shifts",
    "api/leave-requests",
    "_health/live",
];
const API: [&str; 4] = [
    "api/workforce-intelligence/metrics",
    "api/workforce-intelligence/overview",
    "api/workforce-intelligence/insights",
    "api/workforce/working-time",
];
const LARGE: [&str; 2] = [
    "api/workers?limit=100",
    "api/org-chart?organization=organization:00000000-0000-4000-8000-0000000000aa",
];

#[derive(Deserialize)]
struct Worker {
    pid: String,
    worker_number: String,
    display_name: String,
    organization_ref: String,
    status: String,
}

impl Worker {
    fn seed_pid(self) -> Result<String, &'static str> {
        if self.worker_number == "W1"
            && self.display_name == "Synthetic Worker 1"
            && self.organization_ref == ORG
            && self.status == "active"
            && self.pid.len() == 36
            && self.pid.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-')
        {
            Ok(self.pid)
        } else {
            Err("writes require the active synthetic W1 fixture from scripts/load-test.sh")
        }
    }
}

#[derive(Deserialize)]
struct Leave {
    end_on: Date,
}

/// WPM-T749. Setup is outside the timed window. Only the shell drill's synthetic
/// record can be changed. Resume beyond any days used by an earlier step.
struct Fixture {
    pid: String,
    first_day: Date,
}

impl Fixture {
    async fn read(client: &Client, base: &str) -> Result<Self, crate::AnyError> {
        let rows: Vec<Worker> = client.get(format!("{base}/api/workers?limit=1&fields=pid,worker_number,display_name,organization_ref,status"))
            .send().await?.error_for_status()?.json().await?;
        let pid = rows
            .into_iter()
            .next()
            .ok_or("no synthetic workers seeded")?
            .seed_pid()?;
        let leave: Vec<Leave> = client
            .get(format!("{base}/api/workers/{pid}/leave-requests"))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let first_day = Self::next_day(&leave)?;
        Ok(Self { pid, first_day })
    }

    fn next_day(leave: &[Leave]) -> Result<Date, jiff::Error> {
        leave
            .iter()
            .map(|row| row.end_on)
            .fold(date(2029, 12, 31), Date::max)
            .tomorrow()
    }

    fn write(&self, index: u64) -> Result<Request, &'static str> {
        let round = i64::try_from(index / 5).map_err(|_| "too many writes")?;
        let day = self
            .first_day
            .checked_add(
                jiff::Span::new()
                    .try_days(round)
                    .map_err(|_| "too many days")?,
            )
            .map_err(|_| "synthetic leave dates exhausted")?;
        let pid = &self.pid;
        Ok(match index % 5 {
            0 => Request::write(
                Method::POST,
                "POST time-entries",
                format!("api/workers/{pid}/time-entries"),
                json!({"worked_on": worked_on(day)?, "minutes": 1, "kind":"regular", "notes":"load fixture"}),
            ),
            1 => Request::write(
                Method::POST,
                "POST leave-requests",
                format!("api/workers/{pid}/leave-requests"),
                json!({"kind":"unpaid", "start_on":day, "end_on":day}),
            ),
            2 => Request::write(
                Method::PUT,
                "PUT worker",
                format!("api/workers/{pid}"),
                json!({"location":format!("Load {day}")}),
            ),
            3 => Request::write(
                Method::POST,
                "POST shifts",
                "api/shifts".into(),
                json!({"department":"load-fixture","starts_at":format!("{day}T08:00:00Z"),"ends_at":format!("{day}T16:00:00Z")}),
            ),
            _ => Request::write(
                Method::POST,
                "POST announcements",
                "api/announcements".into(),
                json!({"organization_ref":ORG, "title":"Load fixture", "body":format!("Synthetic update {day}")}),
            ),
        })
    }
}

// A round writes one minute. Move to another past date every 1,000 rounds,
// below the 1,440-minute daily cap, including across successive plans.
fn worked_on(day: Date) -> Result<Date, &'static str> {
    let offset = day.duration_since(date(2030, 1, 1)).as_secs() / 86_400_000;
    date(2023, 1, 1)
        .checked_sub(
            jiff::Span::new()
                .try_days(offset)
                .map_err(|_| "too many days")?,
        )
        .map_err(|_| "synthetic time dates exhausted")
}

pub struct Scenario {
    kind: ScenarioType,
    fixture: Option<Fixture>,
    next: AtomicU64,
}

impl Scenario {
    pub async fn prepare(
        kind: ScenarioType,
        client: &Client,
        base_url: &str,
    ) -> Result<Self, crate::AnyError> {
        let fixture = match kind {
            ScenarioType::Mixed | ScenarioType::Custom | ScenarioType::WriteHeavy => {
                Some(Fixture::read(client, base_url.trim_end_matches('/')).await?)
            }
            _ => None,
        };
        Ok(Self {
            kind,
            fixture,
            next: AtomicU64::new(0),
        })
    }

    /// One sequence shared across workers and phases. Every 25 mixed requests
    /// contain 20 reads and exactly one of each write.
    pub fn next_request(&self) -> Result<Request, &'static str> {
        let index = self.next.fetch_add(1, Ordering::Relaxed);
        let read = |routes: &[&'static str], n: u64| {
            let slot = n
                .checked_rem(routes.len() as u64)
                .ok_or("empty read list")?;
            Ok(Request::read(routes[slot as usize]))
        };
        let write = |n| self.fixture.as_ref().ok_or("no write fixture")?.write(n);
        match self.kind {
            ScenarioType::Mixed | ScenarioType::Custom if index % 5 == 4 => write(index / 5),
            ScenarioType::Mixed | ScenarioType::Custom => read(
                &READS,
                (index / 5)
                    .checked_add(index % 5)
                    .ok_or("read index overflow")?,
            ),
            ScenarioType::ReadHeavy => read(&READS, index),
            ScenarioType::WriteHeavy => write(index),
            ScenarioType::ApiHeavy => read(&API, index),
            ScenarioType::Stress => read(&LARGE, index),
            ScenarioType::AuthHeavy => Ok(Request {
                expected: Expected::Exactly(401),
                ..Request::read(READS[0])
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_expected_status_is_a_success() {
        assert_eq!(
            classify(Expected::Success, Some(200)),
            Outcome::Expected(200)
        );
        assert_eq!(
            classify(Expected::Success, Some(204)),
            Outcome::Expected(204)
        );
        assert_eq!(
            classify(Expected::Success, Some(299)),
            Outcome::Expected(299)
        );
        for status in [100, 199, 300, 304, 400, 401, 404, 429, 500, 503] {
            assert_eq!(
                classify(Expected::Success, Some(status)),
                Outcome::Unexpected(status)
            );
        }
        assert_eq!(classify(Expected::Success, None), Outcome::NoResponse);
    }

    #[test]
    fn a_request_made_to_be_refused_fails_when_it_is_accepted() {
        assert_eq!(
            classify(Expected::Exactly(401), Some(401)),
            Outcome::Expected(401)
        );
        assert_eq!(
            classify(Expected::Exactly(401), Some(200)),
            Outcome::Unexpected(200)
        );
        assert_eq!(
            classify(Expected::Exactly(401), Some(403)),
            Outcome::Unexpected(403)
        );
        assert_eq!(
            classify(Expected::Exactly(401), Some(500)),
            Outcome::Unexpected(500)
        );
        assert_eq!(classify(Expected::Exactly(401), None), Outcome::NoResponse);
    }

    #[test]
    fn an_unknown_scenario_name_is_an_error() {
        assert_eq!("read-heavy".parse(), Ok(ScenarioType::ReadHeavy));
        assert!("reed-heavy".parse::<ScenarioType>().is_err());
    }

    #[tokio::test]
    async fn unsigned_read_needs_no_fixture_and_expects_only_401() {
        let plan = Scenario::prepare(ScenarioType::AuthHeavy, &Client::new(), "unused")
            .await
            .unwrap();
        let request = plan.next_request().unwrap();
        assert_eq!(request.method, Method::GET);
        assert_eq!(request.path, "api/workers?limit=10");
        assert!(request.body.is_none());
        assert_eq!(request.expected, Expected::Exactly(401));
    }

    fn mixed() -> Scenario {
        Scenario {
            kind: ScenarioType::Mixed,
            next: AtomicU64::new(0),
            fixture: Some(Fixture {
                pid: "seed".into(),
                first_day: date(2032, 2, 28),
            }),
        }
    }

    #[test]
    fn mixed_repeats_all_five_writes_and_advances_leave_across_a_leap_day() {
        let plan = mixed();
        for expected in ["2032-02-28", "2032-02-29", "2032-03-01"] {
            let mut writes = Vec::new();
            for _ in 0..25 {
                let request = plan.next_request().unwrap();
                assert_eq!(request.expected, Expected::Success);
                if request.method != Method::GET {
                    writes.push(request);
                }
            }
            assert_eq!(writes.len(), 5);
            assert_eq!(writes[0].path, "api/workers/seed/time-entries");
            assert_eq!(writes[1].path, "api/workers/seed/leave-requests");
            assert_eq!(writes[1].body.as_ref().unwrap()["start_on"], expected);
            assert_eq!(writes[2].method, Method::PUT);
            assert_eq!(writes[2].path, "api/workers/seed");
            assert_eq!(writes[3].path, "api/shifts");
            assert_eq!(writes[4].path, "api/announcements");
        }
    }

    #[test]
    fn setup_requires_the_named_synthetic_record_and_skips_all_existing_leave() {
        let seed = || Worker {
            pid: "00000000-0000-4000-8000-000000000001".into(),
            worker_number: "W1".into(),
            display_name: "Synthetic Worker 1".into(),
            organization_ref: ORG.into(),
            status: "active".into(),
        };
        assert!(seed().seed_pid().is_ok());
        assert!(
            Worker {
                organization_ref: "other".into(),
                ..seed()
            }
            .seed_pid()
            .is_err()
        );
        assert!(
            Worker {
                display_name: "different".into(),
                ..seed()
            }
            .seed_pid()
            .is_err()
        );
        assert!(
            Worker {
                pid: "{pid}".into(),
                ..seed()
            }
            .seed_pid()
            .is_err()
        );
        let leave = [
            Leave {
                end_on: date(2031, 12, 31),
            },
            Leave {
                end_on: date(2030, 1, 1),
            },
        ];
        assert_eq!(Fixture::next_day(&leave).unwrap(), date(2032, 1, 1));
        assert_eq!(Fixture::next_day(&[]).unwrap(), date(2030, 1, 1));
        assert_eq!(worked_on(date(2032, 9, 26)).unwrap(), date(2023, 1, 1));
        assert_eq!(worked_on(date(2032, 9, 27)).unwrap(), date(2022, 12, 31));
    }
}
