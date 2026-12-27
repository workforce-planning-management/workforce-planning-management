//! The program itself, run as an operator runs it (WPM-T802): `check`, `db`, `task`, `start` and `scheduler`. The other suites build
//! the router inside the test, so nothing else runs the order of a start (name check, migration, bind, listen) or a clean stop.
//!
//! All but `check` and the scheduler configuration check are `#[ignore]`d: they need PostgreSQL (`DATABASE_URL`, a role that may create a database), and each makes and
//! drops its own. They wait on what the program logs, never on a clock (WPM-D240).

use std::process::Stdio;

use jiff::Timestamp;
use sqlx::{Connection, PgConnection};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader, Lines};
use tokio::process::{Child, ChildStdout, Command};
use workforce_planning_management::deployment::SETTING;
use workforce_planning_management::migrations::MIGRATOR;

fn admin_url() -> String {
    std::env::var("DATABASE_URL").expect("DATABASE_URL")
}

/// A database of the test's own.
struct Database {
    name: String,
    url: String,
}

impl Database {
    async fn new() -> Self {
        let name = format!(
            "wpm_program_{}",
            &uuid::Uuid::new_v4().simple().to_string()[..12]
        );
        let admin = admin_url();
        let (base, _) = admin
            .rsplit_once('/')
            .expect("a database name in DATABASE_URL");
        let url = format!("{base}/{name}");
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&mut PgConnection::connect(&admin).await.expect("connect"))
            .await
            .expect("create");
        Self { name, url }
    }

    async fn connect(&self) -> PgConnection {
        PgConnection::connect(&self.url).await.expect("connect")
    }

    async fn drop(self) {
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "DROP DATABASE {} WITH (FORCE)",
            self.name
        )))
        .execute(&mut PgConnection::connect(&admin_url()).await.expect("connect"))
        .await
        .expect("drop");
    }

    /// The program, set up to use this database, as the deployment `drill-one`.
    fn program(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_workforce-planning-management"));
        command
            .args(args)
            .env("APP_ENV", "development")
            .env("DB_URL", &self.url)
            .env_remove("DB_URL_FILE")
            .env(SETTING, "drill-one")
            .env("LOG_FORMAT", "json")
            .env_remove("DATABASE_URL")
            .env_remove("AXA_DESTROY_DATA")
            .env_remove("RUST_LOG")
            .env_remove("LOG_LEVEL")
            .env_remove("INTERNAL_PORT")
            .stdin(Stdio::null())
            .kill_on_drop(true);
        command
    }

    /// Run a command to its end: whether it succeeded, and all it printed.
    async fn run(&self, args: &[&str]) -> (bool, String) {
        finished(self.program(args)).await
    }

    /// The same, with the leave to destroy data that `db down`, `db reset` and `db truncate` ask for.
    async fn destroy(&self, args: &[&str]) -> (bool, String) {
        let mut command = self.program(args);
        command.env("AXA_DESTROY_DATA", "true");
        finished(command).await
    }
}

/// The deployment names the database holds. Not prepared, since `db reset` replaces the table under this connection.
async fn names(on: &mut PgConnection) -> Vec<String> {
    sqlx::query_scalar("SELECT name FROM deployment")
        .persistent(false)
        .fetch_all(on)
        .await
        .expect("names")
}

async fn finished(mut command: Command) -> (bool, String) {
    let out = command.output().await.expect("run the program");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

/// A program that keeps running, and the lines it logs.
struct Running {
    child: Child,
    lines: Lines<BufReader<ChildStdout>>,
}

impl Running {
    fn new(mut command: Command) -> Self {
        let mut child = command.stdout(Stdio::piped()).spawn().expect("start");
        let lines = BufReader::new(child.stdout.take().expect("stdout")).lines();
        Self { child, lines }
    }

    /// Read on until a line holds `text`, and give that line.
    async fn until(&mut self, text: &str) -> String {
        let mut seen = String::new();
        while let Some(line) = self.lines.next_line().await.expect("read") {
            if line.contains(text) {
                return line;
            }
            seen.push_str(&line);
            seen.push('\n');
        }
        panic!("the program ended without logging {text:?}:\n{seen}");
    }

    /// Ask it to stop, as a container platform does, and give whether it ended well and what it logged after that.
    async fn stop(mut self) -> (bool, String) {
        let id = self.child.id().expect("still running").to_string();
        let sent = Command::new("kill")
            .args(["-TERM", &id])
            .status()
            .await
            .expect("kill");
        assert!(sent.success());
        let mut rest = String::new();
        self.lines
            .into_inner()
            .read_to_string(&mut rest)
            .await
            .expect("read");
        (self.child.wait().await.expect("wait").success(), rest)
    }
}

#[tokio::test]
async fn check_prints_the_settings_and_not_the_database_password() {
    let nowhere = Database {
        name: String::new(),
        url: "postgres://someone:hunter2@127.0.0.1:1/nowhere".to_string(),
    };
    // Nothing listens there, so this also shows that `check` does not connect.
    let (ok, text) = nowhere.run(&["check"]).await;
    assert!(ok, "{text}");
    assert!(text.contains("PORT="), "{text}");
    assert!(text.contains("DB_URL="), "{text}");
    assert!(!text.contains("hunter2"), "{text}");
}

#[tokio::test]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test main -- --ignored`"]
async fn the_database_commands_do_what_they_say() {
    let database = Database::new().await;
    let all = MIGRATOR.iter().count();
    let states = |text: &str, state: &str| {
        text.lines()
            .filter(|line| line.split('\t').nth(1) == Some(state))
            .count()
    };

    let (ok, text) = database.run(&["db", "status"]).await;
    assert!(ok, "{text}");
    assert_eq!(states(&text, "pending"), all, "{text}");
    let (ok, text) = database.run(&["db", "migrate"]).await;
    assert!(ok, "{text}");
    let (ok, text) = database.run(&["db", "status"]).await;
    assert!(ok, "{text}");
    assert_eq!(states(&text, "applied"), all, "{text}");

    // The migrations are forward only (WPM-D193), and the refusal says what to do instead.
    let (ok, text) = database.destroy(&["db", "down", "1"]).await;
    assert!(!ok, "{text}");
    assert!(text.contains("restore a backup"), "{text}");
    let (_, text) = database.run(&["db", "status"]).await;
    assert_eq!(states(&text, "applied"), all, "{text}");

    let (ok, text) = database.run(&["task"]).await;
    assert!(ok, "{text}");
    assert!(
        text.lines().any(|line| line.starts_with("seed\t")),
        "{text}"
    );

    let mut on = database.connect().await;
    for command in ["truncate", "reset"] {
        sqlx::query("INSERT INTO deployment (name) VALUES ('drill-one')")
            .execute(&mut on)
            .await
            .expect("a row to lose");
        // Without leave to destroy data, nothing is lost.
        let (ok, text) = database.run(&["db", command]).await;
        assert!(!ok, "{command}: {text}");
        assert_eq!(names(&mut on).await, ["drill-one"], "{command}");
        let (ok, text) = database.destroy(&["db", command]).await;
        assert!(ok, "{command}: {text}");
        assert!(names(&mut on).await.is_empty(), "{command}");
    }
    let (_, text) = database.run(&["db", "status"]).await;
    assert_eq!(states(&text, "applied"), all, "{text}");

    on.close().await.expect("close");
    database.drop().await;
}

#[tokio::test]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test main -- --ignored`"]
async fn a_start_migrates_binds_serves_and_stops_when_asked() {
    let database = Database::new().await;
    let mut service =
        Running::new(database.program(&["start", "--binding", "127.0.0.1", "--port", "0"]));
    let line = service.until("\"listening\"").await;
    let port: String = line
        .split_once("127.0.0.1:")
        .expect("the address it listens on")
        .1
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let (ok, text) = database.run(&["health", "--ready", "--port", &port]).await;
    assert!(ok, "{text}");
    let (ok, text) = service.stop().await;
    assert!(ok, "a stop that was asked for is not a failure: {text}");

    let mut on = database.connect().await;
    assert_eq!(names(&mut on).await, ["drill-one"]);

    // Another deployment's service neither serves from this database nor renames it (WPM-R277).
    let mut other = database.program(&["start", "--binding", "127.0.0.1", "--port", "0"]);
    other.env(SETTING, "drill-two");
    let (ok, text) = finished(other).await;
    assert!(!ok, "{text}");
    assert!(text.contains(SETTING), "{text}");
    assert!(!text.contains("\"listening\""), "{text}");
    assert_eq!(names(&mut on).await, ["drill-one"]);

    on.close().await.expect("close");
    database.drop().await;
}

#[tokio::test]
async fn scheduler_listing_needs_no_settings_but_a_run_refuses_an_unreadable_address() {
    let missing = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let command = |args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_workforce-planning-management"));
        command
            .args(args)
            .env_remove("DB_URL")
            .env_remove("DATABASE_URL")
            .env("APP_ENV", "development")
            .env("DB_URL_FILE", &missing)
            .kill_on_drop(true);
        command
    };
    let (ok, list) = finished(command(&["scheduler", "--list"])).await;
    assert!(ok && list.contains("webhook_deliver"), "{list}");
    let (ok, error) = tokio::time::timeout(
        std::time::Duration::from_secs(10),
        finished(command(&["scheduler", "--tag", "wpm"])),
    )
    .await
    .expect("configuration error before the first turn");
    assert!(
        !ok && error.contains("DB_URL_FILE") && !error.contains("panicked"),
        "{error}"
    );
}

/// Remove the address even if an assertion fails or the scheduler times out.
struct MountedAddress(std::path::PathBuf);

impl MountedAddress {
    fn new(database: &Database) -> Self {
        let path = std::env::temp_dir().join(&database.name);
        let mut options = std::fs::OpenOptions::new();
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options
            .create_new(true)
            .write(true)
            .open(&path)
            .expect("create mount");
        let mount = Self(path);
        std::io::Write::write_all(&mut file, database.url.as_bytes()).expect("write mount");
        mount
    }
}

impl Drop for MountedAddress {
    fn drop(&mut self) {
        std::fs::remove_file(&self.0).expect("remove mount");
    }
}

/// The scheduler starts with `job` last run long ago, is asked to stop as soon as it has started the missed run, and ends. Gives
/// whether the run was recorded as a success, and the log.
async fn a_missed_run_of(job: &str, tag: &str, mounted: bool) -> (bool, String) {
    let database = Database::new().await;
    let (ok, text) = database.run(&["db", "migrate"]).await;
    assert!(ok, "{text}");
    let mut on = database.connect().await;
    let long_ago: Timestamp = "2026-01-01T00:00:00Z".parse().expect("time");
    workforce_planning_management::scheduler::record_success(&mut on, job, long_ago)
        .await
        .expect("record");

    let mut command = database.program(&["scheduler", "--tag", tag]);
    command
        .env_remove("WORKFORCE_PLANNING_MANAGEMENT_SCIM_BASE_URL")
        .env_remove("WORKFORCE_PLANNING_MANAGEMENT_SCIM_TOKEN");
    let _mount = mounted.then(|| {
        let mount = MountedAddress::new(&database);
        command.env_remove("DB_URL").env("DB_URL_FILE", &mount.0);
        mount
    });
    let mut scheduler = Running::new(command);
    let line = tokio::time::timeout(
        std::time::Duration::from_secs(20),
        scheduler.until("a run was missed"),
    )
    .await
    .expect("missed job should start immediately");
    assert!(line.contains(job), "{line}");
    let (ok, text) = scheduler.stop().await;
    assert!(ok, "a stop that was asked for is not a failure: {text}");

    let last = workforce_planning_management::scheduler::last_successes(&mut on)
        .await
        .expect("read");
    let recorded = last.get(job).is_some_and(|at| *at > long_ago);
    on.close().await.expect("close");
    database.drop().await;
    (recorded, text)
}

#[tokio::test]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test main -- --ignored`"]
async fn the_scheduler_makes_up_a_missed_run_and_lets_it_finish_before_it_stops() {
    for mounted in [false, true] {
        let (recorded, text) = a_missed_run_of("idempotency_purge", "wpm", mounted).await;
        assert!(recorded, "{text}");
    }
}

#[tokio::test]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test main -- --ignored`"]
async fn a_job_that_fails_is_logged_and_not_recorded_as_a_success() {
    // With no SCIM server set, every run of this job fails.
    let (recorded, text) = a_missed_run_of("scim_push", "scim", false).await;
    assert!(!recorded, "{text}");
    assert!(text.contains("scheduled job exited with failure"), "{text}");
}
