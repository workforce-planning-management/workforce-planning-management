//! Chaos testing (WPM-R137, WPM-D88): what the service does when its database misbehaves.
//!
//! A small TCP proxy sits between the app and PostgreSQL and, on command, resets connections,
//! swallows them, or slows them. The test then asks the questions that matter in an outage:
//!
//! * does every request **finish, and soon** (no hang, no panic);
//! * is the failure a plain `5xx` that **leaks nothing** (no connection string, driver or SQL text);
//! * is a write **all or nothing** (every worker has its audit row; none half-written);
//! * does the service **heal** by itself once the database is back.
//!
//! Then a seeded "monkey" flips the proxy's mode at random while writes are in flight. The seed is
//! printed (and `WORKFORCE_PLANNING_MANAGEMENT_CHAOS_SEED` replays it), so a failure can be reproduced.
//!
//! Its own test binary: it points `DATABASE_URL` at the proxy for the whole process.
//! `#[ignore]`d: needs PostgreSQL. Run with `cargo test --test chaos -- --ignored`.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

use axa_test::prelude::*;
use serde_json::{Value, json};
use serial_test::serial;
use tokio::io::copy_bidirectional;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast;
use workforce_planning_management::app::App;

const PASS: u8 = 0;
const RESET: u8 = 1;
const BLACKHOLE: u8 = 2;
const SLOW: u8 = 3;

/// A proxy to PostgreSQL whose behaviour changes on command.
struct Chaos {
    mode: AtomicU8,
    sever: broadcast::Sender<()>,
}

impl Chaos {
    /// Set the mode and cut every connection already open, as a real network does when it
    /// partitions or heals (a healed partition resets the half-open flows left behind).
    fn set(&self, mode: u8) {
        self.mode.store(mode, Ordering::SeqCst);
        let _ = self.sever.send(());
    }
}

async fn start_proxy(upstream: String) -> (Arc<Chaos>, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let (sever, _) = broadcast::channel(16);
    let chaos = Arc::new(Chaos {
        mode: AtomicU8::new(PASS),
        sever,
    });
    let state = Arc::clone(&chaos);
    tokio::spawn(async move {
        loop {
            let Ok((mut client, _)) = listener.accept().await else {
                break;
            };
            let state = Arc::clone(&state);
            let upstream = upstream.clone();
            tokio::spawn(async move {
                let mut cut = state.sever.subscribe();
                match state.mode.load(Ordering::SeqCst) {
                    RESET => {} // dropped on return: the client sees the connection die
                    BLACKHOLE => {
                        // accepted and never answered, until the next change of mode
                        let _ = cut.recv().await;
                    }
                    mode => {
                        if mode == SLOW {
                            #[allow(
                                clippy::disallowed_methods,
                                reason = "WPM-D240: the injected fault is latency"
                            )]
                            let nap = tokio::time::sleep(Duration::from_millis(300));
                            nap.await;
                        }
                        if let Ok(mut server) = TcpStream::connect(&upstream).await {
                            tokio::select! {
                                _ = copy_bidirectional(&mut client, &mut server) => {}
                                _ = cut.recv() => {}
                            }
                        }
                    }
                }
            });
        }
    });
    (chaos, port)
}

/// `host:port` of the real database, from `DATABASE_URL` or the test default.
fn upstream_address() -> String {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres:postgres@localhost:5432/x".to_string());
    let after_at = url.rsplit('@').next().unwrap_or("localhost:5432/x");
    after_at
        .split('/')
        .next()
        .unwrap_or("localhost:5432")
        .to_string()
}

/// The database URL with its host and port replaced by the proxy's.
fn through_proxy(port: u16) -> String {
    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| {
        "postgres://postgres:postgres@localhost:5432/workforce_planning_management_test".to_string()
    });
    let (credentials, rest) = url.rsplit_once('@').expect("a URL with credentials");
    let database = rest.split_once('/').map_or("", |(_, d)| d);
    format!("{credentials}@127.0.0.1:{port}/{database}")
}

/// A tiny seeded generator, so a run can be replayed.
struct Seeded(u64);
impl Seeded {
    fn next(&mut self) -> u64 {
        // xorshift64: shifts and xor only, so nothing wraps. The seed must not be zero.
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 >> 33
    }
}

/// No connection detail, driver name or SQL in what a caller is shown.
fn assert_no_leak(body: &str) {
    let lower = body.to_lowercase();
    for word in [
        "postgres",
        "sqlx",
        "postgres:postgres",
        "password",
        "127.0.0.1",
        "select ",
        "insert ",
        "panicked",
    ] {
        assert!(!lower.contains(word), "the response leaks `{word}`: {body}");
    }
}

fn worker_body(org: &str, number: &str) -> Value {
    json!({
        "person_ref": format!("person:{}", uuid::Uuid::new_v4()),
        "organization_ref": org, "worker_number": number,
        "display_name": format!("Chaos Worker {number}"), "employment_type": "permanent",
        "department": "engineering", "job_title": "Engineer", "hired_on": "2026-01-05",
    })
}

#[tokio::test(flavor = "multi_thread")]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test chaos -- --ignored`"]
#[allow(clippy::too_many_lines)] // one story: baseline, three faults, recovery, then the monkey
async fn the_service_fails_cleanly_and_heals() {
    let (chaos, port) = start_proxy(upstream_address()).await;
    // `set_var` is `unsafe` in edition 2024; set before the app boots and reads it.
    unsafe {
        // Both names: the service reads `DB_URL` first, so setting only `DATABASE_URL` would go round the proxy (WPM-T482).
        std::env::set_var("DATABASE_URL", through_proxy(port));
        std::env::set_var("DB_URL", through_proxy(port));
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH", "0");
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_RATE_LIMIT_PER_MINUTE", "0");
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_RATE_LIMIT_SENSITIVE_PER_MINUTE",
            "0",
        );
    }
    let seed = std::env::var("WORKFORCE_PLANNING_MANAGEMENT_CHAOS_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(1, |d| d.as_secs())
        });
    println!("chaos seed: {seed} (replay with WORKFORCE_PLANNING_MANAGEMENT_CHAOS_SEED={seed})");

    request::<App, _, _>(|request, ctx| async move {
        let org = format!("organization:{}", uuid::Uuid::new_v4());

        // Baseline: healthy through the proxy.
        let made = request
            .post("/api/workers")
            .json(&worker_body(&org, "base-1"))
            .await;
        assert_eq!(made.status_code(), 200, "baseline write");
        assert_eq!(request.get("/api/workers").await.status_code(), 200);

        // Three faults: each request ends soon, as a plain 5xx, leaking nothing, writing nothing.
        for (name, mode) in [("reset", RESET), ("blackhole", BLACKHOLE)] {
            chaos.set(mode);
            let number = format!("fault-{name}");
            for attempt in 0..3 {
                let started = Instant::now();
                let write = if attempt == 0 {
                    request
                        .post("/api/workers")
                        .json(&worker_body(&org, &number))
                        .await
                } else if attempt == 1 {
                    request.get("/api/workers").await
                } else {
                    request.get("/api/directory").await
                };
                let took = started.elapsed();
                assert!(took < Duration::from_secs(8), "{name}: took {took:?}");
                let status = write.status_code().as_u16();
                assert!((500..600).contains(&status), "{name}: status {status}");
                assert_no_leak(&write.text());
            }
            chaos.set(PASS);
            heal(&request, workforce_planning_management::db::pool(&ctx)).await;
            let leftover: i64 = sqlx::query_scalar("SELECT count(*) FROM workers WHERE worker_number = $1")
                .bind(number.as_str())
                .fetch_one(workforce_planning_management::db::pool(&ctx))
                .await
                .expect("count");
            assert_eq!(leftover, 0, "{name}: a refused write left a worker behind");
        }

        // Slow: requests still end, either way, and nothing leaks.
        chaos.set(SLOW);
        let started = Instant::now();
        let slow = request.get("/api/workers").await;
        assert!(started.elapsed() < Duration::from_secs(8), "slow database");
        if slow.status_code().as_u16() >= 500 {
            assert_no_leak(&slow.text());
        }
        chaos.set(PASS);
        heal(&request, workforce_planning_management::db::pool(&ctx)).await;

        // The monkey: random faults between and during writes (one after another: the test server is not shared across tasks).
        // xorshift is stuck at zero, so a zero seed is replaced by one.
        let mut rng = Seeded(seed.max(1));
        let mut created = 0usize;
        let mut attempted = 0usize;
        for round in 0..30 {
            let mode = match rng.next() % 4 {
                0 => PASS,
                1 => RESET,
                2 => BLACKHOLE,
                _ => SLOW,
            };
            chaos.set(mode);
            for i in 0..3 {
                let number = format!("monkey-{round}-{i}");
                attempted += 1;
                let response = request
                    .post("/api/workers")
                    .json(&worker_body(&org, &number))
                    .await;
                let status = response.status_code().as_u16();
                assert!(
                    status == 200 || (500..600).contains(&status),
                    "round {round}, mode {mode}: unexpected {status} (seed {seed})"
                );
                if status == 200 {
                    created += 1;
                } else {
                    assert_no_leak(&response.text());
                }
            }
        }
        chaos.set(PASS);
        heal(&request, workforce_planning_management::db::pool(&ctx)).await;

        // All or nothing: a cut can lose the reply to a write that committed, so there may be more
        // workers than `201`s, never fewer, never more than were tried, and none without its audit row.
        let monkeys: Vec<(uuid::Uuid, String)> = sqlx::query_as(
            "SELECT pid, worker_number FROM workers WHERE organization_ref = $1 AND worker_number LIKE 'monkey-%'",
        )
        .bind(org.as_str())
        .fetch_all(workforce_planning_management::db::pool(&ctx))
        .await
        .expect("workers");
        assert!(monkeys.len() >= created, "a 200 was lost (seed {seed})");
        assert!(
            monkeys.len() <= attempted,
            "a write happened twice (seed {seed})"
        );
        for (pid, worker_number) in &monkeys {
            let audits: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM audit_logs WHERE entity_pid = $1 AND action = 'created'",
            )
            .bind(pid)
            .fetch_one(workforce_planning_management::db::pool(&ctx))
            .await
            .expect("audits");
            assert_eq!(
                audits, 1,
                "worker {worker_number} has {audits} audit rows: half-written (seed {seed})"
            );
        }
        println!(
            "monkey: {created} created, {} present, {attempted} tried",
            monkeys.len()
        );
    })
    .await;
}

/// The service must answer `200` again within a few seconds of the database returning.
async fn heal(request: &axa_test::TestServer, db: &sqlx::PgPool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let response = request.get("/api/workers").await;
        if response.status_code() == 200 {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "the service did not recover: {} {} (ping: {:?})",
            response.status_code(),
            response.text(),
            sqlx::query("SELECT 1").execute(db).await.map(|_| ())
        );
        #[allow(
            clippy::disallowed_methods,
            reason = "WPM-D240: the pause between polls of a state, under a 15 s deadline"
        )]
        let nap = tokio::time::sleep(Duration::from_millis(250));
        nap.await;
    }
}
