//! **The recurring tasks** (WPM-T300): the schedule, and the small loop that keeps it, run as
//!
//! ```text
//! workforce-planning-management scheduler --tag wpm    # the tasks that need nothing configured
//! workforce-planning-management scheduler --tag scim   # only where WORKFORCE_PLANNING_MANAGEMENT_SCIM_BASE_URL and WORKFORCE_PLANNING_MANAGEMENT_SCIM_TOKEN are set
//! workforce-planning-management scheduler --list       # what is scheduled
//! ```
//!
//! Run ONE scheduler per deployment: two would run every task twice. Every task here is idempotent (a second run in the same window
//! sends and records nothing new), so a double run is untidy, not harmful. A job runs as a child process of the scheduler, so it needs
//! the same environment as the server (`DATABASE_URL`, `WORKFORCE_PLANNING_MANAGEMENT_*`), and a job already running is not started again. Times are UTC. Cron
//! fields: second minute hour day-of-month month day-of-week. A job's output goes to the scheduler's own output, so a failure is
//! visible.
//!
//! **A missed run is made up, and a stop is clean** (WPM-T790). The time each job last succeeded is kept in `scheduled_jobs`. At start,
//! a job that should have run since then runs at once; one with no recorded success waits for its turn, since nothing says it was
//! missed. On SIGTERM or SIGINT no new job starts and the running ones are left to finish; a second signal ends the wait. Without
//! the table or the database the schedule is still kept, and the reason is logged. The age of each last success is at
//! `/metrics.prom`.
//!
//! Not here, because they are not tasks: `POST /api/retention/sweep` (an admin action), `scripts/backup.sh` and
//! `scripts/export-erasure-ledger.sh`. `replay_erasures` is run by hand after a restore, never on a schedule.

use std::collections::{BTreeMap, HashMap};

use crate::app::App;
use axa::Environment;
use clap::Parser;
use croner::{
    Cron,
    parser::{CronParser, Seconds, Year},
};
use jiff::{Timestamp, tz::TimeZone};

/// One recurring task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Job {
    /// The job's name.
    pub name: &'static str,
    /// The task it runs, as `task <name>` would.
    pub task: &'static str,
    /// When: second minute hour day-of-month month day-of-week.
    pub cron: &'static str,
    /// The tags that start it.
    pub tags: &'static [&'static str],
}

/// Every recurring task.
pub const JOBS: &[Job] = &[
    // Webhooks: send what is queued. The delivery endpoint is rate-limited, so a minute is the finest sensible interval.
    Job {
        name: "webhook_deliver",
        task: "webhook_deliver",
        cron: "0 * * * * *",
        tags: &["wpm"],
    },
    // Headcount history cannot be backfilled: a day missed is a day with no figure. Early in the morning, before the reminders.
    Job {
        name: "snapshot_headcount",
        task: "snapshot_headcount",
        cron: "0 30 1 * * *",
        tags: &["wpm"],
    },
    // Open and close warnings; the date a condition is first true is the date of the first sweep that saw it.
    Job {
        name: "early_warning_sweep",
        task: "early_warning_sweep",
        cron: "0 0 2 * * *",
        tags: &["wpm"],
    },
    // Freeze last month's oversight pack. Idempotent: an organization that already has a pack for the month is skipped, so the
    // first days of the month are all tried and only the first one writes.
    Job {
        name: "oversight_pack_freeze",
        task: "oversight_pack_freeze",
        cron: "0 0 3 1-3 * *",
        tags: &["wpm"],
    },
    // Reminders, once a day, in the morning. Each is idempotent per person and date or version.
    Job {
        name: "engagement_end_reminders",
        task: "engagement_end_reminders",
        cron: "0 0 7 * * *",
        tags: &["wpm"],
    },
    Job {
        name: "rota_reminders",
        task: "rota_reminders",
        cron: "0 5 7 * * *",
        tags: &["wpm"],
    },
    Job {
        name: "pay_progression_reminders",
        task: "pay_progression_reminders",
        cron: "0 10 7 * * *",
        tags: &["wpm"],
    },
    Job {
        name: "qualification_expiry_reminders",
        task: "qualification_expiry_reminders",
        cron: "0 20 7 * * *",
        tags: &["wpm"],
    },
    Job {
        name: "coverage_expiry_reminders",
        task: "coverage_expiry_reminders",
        cron: "0 25 7 * * *",
        tags: &["wpm"],
    },
    Job {
        name: "policy_reminders",
        task: "policy_reminders",
        cron: "0 15 7 * * *",
        tags: &["wpm"],
    },
    // The audit chain: prints whether it holds and its head hash, and exits with an error when it is broken. Keep the output
    // somewhere the database cannot reach (see backup-and-restore.md); this job only runs the check, it cannot keep that record.
    Job {
        name: "verify_audit_chain",
        task: "verify_audit_chain",
        cron: "0 0 4 * * *",
        tags: &["wpm"],
    },
    // Idempotency replay copies expire after one calendar day; delete them even when no keyed request arrives (WPM-T669).
    Job {
        name: "idempotency_purge",
        task: "idempotency_purge",
        cron: "0 15 * * * *",
        tags: &["wpm"],
    },
    // The webhook log names records, so it is kept for a time and no longer (WPM-D270).
    Job {
        name: "webhook_log_purge",
        task: "webhook_log_purge",
        cron: "0 30 4 * * *",
        tags: &["wpm"],
    },
    // Expired single-use link tokens are deleted daily so hashes do not accumulate in backups (T32, WPM-T858).
    Job {
        name: "link_token_purge",
        task: "link_token_purge",
        cron: "0 45 4 * * *",
        tags: &["wpm"],
    },
    // SCIM provisioning: needs WORKFORCE_PLANNING_MANAGEMENT_SCIM_BASE_URL and WORKFORCE_PLANNING_MANAGEMENT_SCIM_TOKEN, and fails every run without them, so it is not tagged `wpm`.
    Job {
        name: "scim_push",
        task: "scim_push",
        cron: "0 */15 * * * *",
        tags: &["scim"],
    },
];

/// The scheduler's command line.
#[derive(Debug, Parser)]
#[command(name = "scheduler", about = "Run the recurring tasks")]
struct Args {
    /// Run the jobs with this tag.
    #[arg(long)]
    tag: Option<String>,
    /// List what is scheduled, and stop.
    #[arg(long)]
    list: bool,
}

/// The jobs with `tag`.
#[must_use]
pub fn tagged(tag: &str) -> Vec<Job> {
    JOBS.iter()
        .filter(|job| job.tags.contains(&tag))
        .copied()
        .collect()
}

/// The next time `job` runs after `now`, or `None` when it never does.
///
/// # Errors
/// A sentence saying the expression is not valid.
pub fn next_after(job: &Job, now: Timestamp) -> Result<Option<Timestamp>, String> {
    let schedule = parse(job)?;
    // Times are UTC; a search that finds no later time (a year that has passed) is `None`, as before.
    Ok(schedule
        .find_next_occurrence(&now.to_zoned_datetime(TimeZone::UTC), false)
        .ok()
        .map(|at| at.timestamp()))
}

/// A job's expression, as the schedule has always written them: seconds first and required, an optional year after the
/// day of the week (six or seven fields).
fn parse(job: &Job) -> Result<Cron, String> {
    CronParser::builder()
        .seconds(Seconds::Required)
        .year(Year::Optional)
        .build()
        .parse(job.cron)
        .map_err(|cause| format!("{}: {cause}", job.name))
}

fn start(job: &Job, exe: &std::path::Path) -> Option<tokio::process::Child> {
    match tokio::process::Command::new(exe)
        .args(["task", job.task])
        .kill_on_drop(false)
        .spawn()
    {
        Ok(child) => Some(child),
        Err(cause) => {
            tracing::error!(job = job.name, %cause, "the job did not start");
            None
        }
    }
}

/// Split the jobs due on this turn into starts and overlaps. Keeping this decision separate from
/// process creation makes the scheduler's no-overlap promise directly testable.
fn due_jobs(
    upcoming: &[(Timestamp, Job)],
    through: Timestamp,
    is_running: impl Fn(&str) -> bool,
) -> (Vec<Job>, Vec<Job>) {
    upcoming
        .iter()
        .filter(|(at, _)| *at <= through)
        .map(|(_, job)| *job)
        .partition(|job| !is_running(job.name))
}

/// `scheduler ...`: list the schedule, or keep it until the process is stopped.
///
/// # Errors
/// The arguments or task settings are invalid, a cron expression is invalid or this program's own path cannot be read.
pub async fn run(arguments: &[String]) -> axa::Result<()> {
    let args = Args::try_parse_from(
        std::iter::once("scheduler").chain(arguments.iter().map(String::as_str)),
    )
    .map_err(|cause| axa::Error::string(&cause.to_string()))?;
    if args.list {
        for job in JOBS {
            println!("{}\t{}\t{}", job.name, job.cron, job.tags.join(","));
        }
        return Ok(());
    }
    let Some(tag) = args.tag else {
        return Err(axa::Error::string(
            "say which jobs to run: --tag wpm, --tag scim, or --list",
        ));
    };
    let jobs = tagged(&tag);
    if jobs.is_empty() {
        return Err(axa::Error::string(&format!("no job has the tag {tag}")));
    }
    // Listing jobs needs no settings. A running scheduler uses the same settings as its children.
    let config = App::task_config(&Environment::from_env())?;
    axa::logger::init(env!("CARGO_CRATE_NAME"), &config.logger);
    let exe = std::env::current_exe()?;
    let mut stop = Stop::new()?;
    let mut running: HashMap<&'static str, tokio::task::JoinHandle<()>> = HashMap::new();
    // Catch up through startup, then search from the same instant. Even a job without
    // history keeps its first turn if the database read crosses it.
    let mut boundary = Timestamp::now();
    let last = last_known(&config.database.uri).await;
    for job in missed(&jobs, &last, boundary).map_err(|cause| axa::Error::string(&cause))? {
        tracing::info!(job = job.name, "a run was missed, so it runs now");
        launch(&job, &exe, &mut running);
    }
    loop {
        let mut upcoming = Vec::with_capacity(jobs.len());
        for job in &jobs {
            if let Some(at) =
                next_after(job, boundary).map_err(|cause| axa::Error::string(&cause))?
            {
                upcoming.push((at, *job));
            }
        }
        let Some(soonest) = upcoming.iter().map(|(at, _)| *at).min() else {
            return Ok(());
        };
        boundary = loop {
            let current = Timestamp::now();
            if current >= soonest {
                break current;
            }
            let wait =
                std::time::Duration::try_from(soonest.duration_since(current)).unwrap_or_default();
            #[expect(
                clippy::disallowed_methods,
                reason = "WPM-D240: the schedule's own wait until the next run, not a test wait"
            )]
            let nap = tokio::time::sleep(wait);
            tokio::select! {
                () = nap => {}
                () = stop.asked() => {
                    finish(running, &mut stop).await;
                    return Ok(());
                }
            }
        };
        running.retain(|_, watch| !watch.is_finished());
        let (starts, overlaps) = due_jobs(&upcoming, boundary, |name| running.contains_key(name));
        for job in overlaps {
            tracing::warn!(job = job.name, "still running, so this turn is skipped");
        }
        for job in starts {
            launch(&job, &exe, &mut running);
        }
    }
}

/// The signals that ask the scheduler to stop: SIGINT, and SIGTERM, which is what a container platform sends.
struct Stop {
    #[cfg(unix)]
    terminate: tokio::signal::unix::Signal,
}

impl Stop {
    fn new() -> std::io::Result<Self> {
        Ok(Self {
            #[cfg(unix)]
            terminate: tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?,
        })
    }

    /// Wait for the next request to stop.
    async fn asked(&mut self) {
        #[cfg(unix)]
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = self.terminate.recv() => {}
        }
        #[cfg(not(unix))]
        let _ = tokio::signal::ctrl_c().await;
    }
}

/// Leave the running jobs to finish, until they have or a second request to stop comes.
async fn finish(running: HashMap<&'static str, tokio::task::JoinHandle<()>>, stop: &mut Stop) {
    for (job, watch) in running {
        if !watch.is_finished() {
            tracing::info!(job, "stopping: waiting for this job to finish");
        }
        tokio::select! {
            _ = watch => {}
            () = stop.asked() => {
                tracing::warn!(job, "stopped again: not waiting for this job");
                return;
            }
        }
    }
}

/// Start a job, and watch it: a success is recorded and a failure is logged when it ends, not at the job's next turn.
fn launch(
    job: &Job,
    exe: &std::path::Path,
    running: &mut HashMap<&'static str, tokio::task::JoinHandle<()>>,
) {
    let Some(mut child) = start(job, exe) else {
        return;
    };
    let name = job.name;
    running.insert(
        name,
        tokio::spawn(async move {
            match child.wait().await {
                Ok(status) if status.success() => {
                    if let Err(cause) = succeeded(name).await {
                        tracing::warn!(job = name, %cause, "the job's success could not be recorded");
                    }
                }
                Ok(status) => {
                    tracing::error!(job = name, %status, "scheduled job exited with failure");
                }
                Err(cause) => {
                    tracing::error!(job = name, %cause, "could not check scheduled job status");
                }
            }
        }),
    );
}

/// The jobs that should have run between their last success and `now`. A job with no recorded success is not one of them.
fn missed(
    jobs: &[Job],
    last: &BTreeMap<String, Timestamp>,
    now: Timestamp,
) -> Result<Vec<Job>, String> {
    let mut out = Vec::new();
    for job in jobs {
        let Some(at) = last.get(job.name) else {
            continue;
        };
        if next_after(job, *at)?.is_some_and(|due| due <= now) {
            out.push(*job);
        }
    }
    Ok(out)
}

/// A connection for one short read or write: the scheduler is idle nearly all the time and holds none open.
async fn connect(url: &str) -> Result<sqlx::PgConnection, String> {
    <sqlx::PgConnection as sqlx::Connection>::connect(url)
        .await
        .map_err(|cause| cause.to_string())
}

/// Record that a job has just succeeded.
async fn succeeded(job: &str) -> Result<(), String> {
    // Re-read a mounted credential on each new connection, as a fresh task does.
    let config = App::task_config(&Environment::from_env()).map_err(|cause| cause.to_string())?;
    let mut on = connect(&config.database.uri).await?;
    record_success(&mut on, job, Timestamp::now())
        .await
        .map_err(|cause| cause.to_string())
}

/// When each job last succeeded; empty when that cannot be read, which is logged.
async fn last_known(url: &str) -> BTreeMap<String, Timestamp> {
    let read = async {
        let mut on = connect(url).await?;
        last_successes(&mut on)
            .await
            .map_err(|cause| cause.to_string())
    };
    read.await.unwrap_or_else(|cause: String| {
        tracing::warn!(%cause, "the last runs could not be read, so no missed run is made up");
        BTreeMap::new()
    })
}

/// When each job last succeeded.
///
/// # Errors
/// The database cannot be read.
pub async fn last_successes(
    on: impl sqlx::PgExecutor<'_>,
) -> sqlx::Result<BTreeMap<String, Timestamp>> {
    let rows: Vec<(String, crate::sql_time::SqlTimestamp)> =
        sqlx::query_as("SELECT job, succeeded_at FROM scheduled_jobs")
            .fetch_all(on)
            .await?;
    Ok(rows.into_iter().map(|(job, at)| (job, at.get())).collect())
}

/// Record that `job` succeeded at `at`; an earlier time never replaces a later one.
///
/// # Errors
/// The database refuses the write.
pub async fn record_success(
    on: impl sqlx::PgExecutor<'_>,
    job: &str,
    at: Timestamp,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO scheduled_jobs (job, succeeded_at) VALUES ($1, $2)
         ON CONFLICT (job) DO UPDATE SET succeeded_at = GREATEST(scheduled_jobs.succeeded_at, EXCLUDED.succeeded_at)",
    )
    .bind(job)
    .bind(crate::sql_time::SqlTimestamp(at))
    .execute(on)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: Job = Job {
        name: "first",
        task: "first_task",
        cron: "0 * * * * *",
        tags: &["test"],
    };
    const SECOND: Job = Job {
        name: "second",
        task: "second_task",
        cron: "0 * * * * *",
        tags: &["test"],
    };

    #[test]
    fn due_jobs_start_once_and_skip_an_overlap() {
        let due: Timestamp = "2026-11-19T12:00:00Z".parse().unwrap();
        let later: Timestamp = "2026-11-19T12:01:00Z".parse().unwrap();
        let delayed = [(due, FIRST), (later, SECOND)];
        assert_eq!(due_jobs(&delayed, later, |_| false).0, [FIRST, SECOND]);
        let upcoming = [(due, FIRST), (due, SECOND), (later, FIRST)];
        let (starts, overlaps) = due_jobs(&upcoming, due, |name| name == "second");
        assert_eq!(starts, [FIRST]);
        assert_eq!(overlaps, [SECOND]);
    }

    /// WPM-T726: the operator's guide names every scheduled task, so a task added here is not one nobody runs. Three
    /// were missing when this test was written. Skipped where the guide is not beside the crate (a packaged copy).
    #[test]
    fn the_deployment_guide_names_every_scheduled_task() {
        let guide = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../spec/operations/deployment.md"
        );
        let Ok(guide) = std::fs::read_to_string(guide) else {
            return;
        };
        let missing: Vec<&str> = JOBS
            .iter()
            .map(|job| job.task)
            .filter(|task| !guide.contains(&format!("`task {task}`")))
            .collect();
        assert!(
            missing.is_empty(),
            "not in spec/operations/deployment.md: {missing:?}"
        );
    }

    #[test]
    fn an_invalid_expression_names_its_job() {
        let invalid = Job {
            cron: "not cron",
            ..FIRST
        };
        assert!(
            next_after(&invalid, Timestamp::now())
                .unwrap_err()
                .starts_with("first:")
        );
        let at: Timestamp = "2026-11-19T12:00:00Z".parse().unwrap();
        let next = next_after(&FIRST, at).unwrap().expect("next minute");
        assert_eq!(next, "2026-11-19T12:01:00Z".parse::<Timestamp>().unwrap());
        assert!(tagged("wpm").len() >= 10);
        assert_eq!(tagged("scim").len(), 1);
    }

    /// WPM-T790: a run that fell due since the last success was missed; one never recorded, or not yet due, was not.
    #[test]
    fn a_run_due_since_the_last_success_was_missed() {
        let daily = Job {
            name: "daily",
            cron: "0 30 1 * * *",
            ..FIRST
        };
        let at = |text: &str| text.parse::<Timestamp>().unwrap();
        let now = at("2026-12-24T09:00:00Z");
        let names = |last: &str| -> Vec<&str> {
            let last = BTreeMap::from([("daily".to_string(), at(last))]);
            missed(&[daily, SECOND], &last, now)
                .unwrap()
                .iter()
                .map(|job| job.name)
                .collect()
        };
        assert_eq!(names("2026-12-23T01:30:04Z"), ["daily"]);
        assert_eq!(
            names("2026-12-20T01:30:04Z"),
            ["daily"],
            "once, however many were missed"
        );
        assert!(names("2026-12-24T01:30:04Z").is_empty(), "done today");
        assert!(
            missed(&[daily], &BTreeMap::new(), now).unwrap().is_empty(),
            "nothing recorded"
        );
    }

    #[test]
    fn a_due_time_crossed_during_startup_is_covered_once() {
        let daily = Job {
            name: "daily",
            cron: "0 30 1 * * *",
            ..FIRST
        };
        let at = |s: &str| s.parse::<Timestamp>().unwrap();
        let last = BTreeMap::from([("daily".to_string(), at("2026-12-23T01:30:01Z"))]);
        let before = at("2026-12-24T01:29:59Z");
        assert_eq!(missed(&[daily], &last, before).unwrap(), [] as [Job; 0]);
        let due = next_after(&daily, before).unwrap().unwrap();
        for end in ["2026-12-24T01:30:00Z", "2026-12-24T01:30:01Z"] {
            let boundary = at(end);
            assert_eq!(due_jobs(&[(due, daily)], boundary, |_| false).0, [daily]);
            assert_eq!(
                next_after(&daily, boundary).unwrap(),
                Some(at("2026-12-25T01:30:00Z"))
            );
        }
    }

    /// WPM-T790: on a stop, the running jobs are waited for.
    #[tokio::test]
    async fn a_stop_waits_for_what_is_running() {
        let (send, wait) = tokio::sync::oneshot::channel::<()>();
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let seen = done.clone();
        let job = tokio::spawn(async move {
            wait.await.unwrap();
            seen.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        let mut stop = Stop::new().unwrap();
        let ending =
            tokio::spawn(async move { finish(HashMap::from([("first", job)]), &mut stop).await });
        tokio::task::yield_now().await;
        assert!(!ending.is_finished());
        send.send(()).unwrap();
        ending.await.unwrap();
        assert!(done.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[tokio::test]
    async fn a_child_starts_and_a_missing_executable_is_reported() {
        let mut child = start(&FIRST, std::path::Path::new("/usr/bin/true")).expect("starts");
        assert!(child.wait().await.expect("wait").success());
        assert!(start(&FIRST, std::path::Path::new("/definitely/not/wpm")).is_none());
    }

    #[tokio::test]
    async fn finite_command_lines_list_or_explain_the_error() {
        run(&["--list".to_string()]).await.unwrap();
        assert!(
            run(&[])
                .await
                .unwrap_err()
                .to_string()
                .contains("say which jobs")
        );
        assert!(
            run(&["--tag".to_string(), "missing".to_string()])
                .await
                .unwrap_err()
                .to_string()
                .contains("no job has the tag missing")
        );
        assert!(run(&["--unknown".to_string()]).await.is_err());
    }
}
