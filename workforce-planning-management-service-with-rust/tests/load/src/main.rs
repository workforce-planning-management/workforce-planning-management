//! Workforce Planning Management load tests with local workers and a disposable synthetic service.
//!
//! A rate is a rate of request starts shared by all workers (WPM-T708); a request succeeds only with a status its
//! scenario expects (WPM-T706); percentiles are nearest-rank over the recorded latencies (WPM-T707).
//!
//! Usage:
//!   cargo run --release -- --help
//!
#![deny(clippy::arithmetic_side_effects)]

use std::num::{NonZeroU32, NonZeroUsize};
use std::sync::Arc;
use std::time::Duration;

use clap::{Parser, Subcommand};
use reqwest::Client;
use tracing::{info, warn};

mod config;
mod metrics;
mod pacing;
mod runner;
mod scenarios;

use config::{LoadTestConfig, phase_plan};
use metrics::{LoadTestMetrics, LoadTestSummary, StressVerdict, render_summary, stress_verdict};
use pacing::Rate;
use runner::{http_job, run_plan};
use scenarios::ScenarioType;

type AnyError = Box<dyn std::error::Error>;

/// Workforce Planning Management Load Tester
#[derive(Parser, Debug)]
#[command(name = "wpm-load-tests")]
#[command(author = "WPM Team")]
#[command(version = "0.1.0")]
#[command(about = "WPM load tests with local workers. Use a disposable synthetic service seeded by scripts/load-test.sh with sign-in off. Mixed and write-heavy runs change records.", long_about = None)]
struct Args {
    /// Enable verbose logging
    #[arg(short, long)]
    verbose: bool,

    /// Print the summary as JSON on standard output, in place of the text summary (logs go to standard error)
    #[arg(short, long)]
    json: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Run a load test with specified parameters
    Run {
        /// Base URL of the WPM service (e.g., http://localhost:1241)
        #[arg(short, long, default_value = "http://localhost:1241")]
        base_url: String,

        /// Duration of the main phase in seconds
        #[arg(short, long, default_value = "60")]
        duration: u64,

        /// Request starts per second, shared by all workers (at least 1)
        #[arg(short, long, default_value = "100")]
        rate: NonZeroU32,

        /// Number of concurrent workers: the most requests in flight at once (at least 1)
        #[arg(short, long, default_value = "4")]
        workers: NonZeroUsize,

        /// Maximum number of requests per worker in each phase
        #[arg(short, long, default_value = "10000")]
        max_requests: u64,

        /// Scenario (mixed, read-heavy, write-heavy, api-heavy, stress, custom as an alias for mixed). Use auth-heavy only when sign-in is required. It expects 401
        #[arg(short, long, default_value = "mixed")]
        scenario: String,

        /// Warmup period in seconds, at half the rate
        #[arg(long, default_value = "10")]
        warmup: u64,

        /// Seconds to increase linearly from half to full rate before the main phase
        #[arg(long, default_value = "20")]
        rampup: u64,

        /// Ramp-down period in seconds, at half the rate
        #[arg(long, default_value = "10")]
        rampdown: u64,
    },

    /// Run the mixed scenario with several local workers (no remote coordination in this version)
    Distributed {
        /// Number of workers
        #[arg(short, long, default_value = "4")]
        workers: NonZeroUsize,

        /// Test duration in seconds
        #[arg(short, long, default_value = "300")]
        duration: u64,

        /// Request starts per second, shared by all workers
        #[arg(short, long, default_value = "500")]
        rate: NonZeroU32,

        /// Base URL of the WPM service
        #[arg(short, long, default_value = "http://localhost:1241")]
        base_url: String,
    },

    /// Run endurance test (long-running, steady load)
    Endurance {
        /// Base URL of the WPM service
        #[arg(short, long, default_value = "http://localhost:1241")]
        base_url: String,

        /// Duration in seconds (default: 8 hours = 28800s)
        #[arg(short, long, default_value = "28800")]
        duration: u64,

        /// Steady request rate per second
        #[arg(short, long, default_value = "50")]
        rate: NonZeroU32,

        /// Number of workers
        #[arg(short, long, default_value = "2")]
        workers: NonZeroUsize,
    },

    /// Increase the mixed load in steps. Warn and continue when more than 10% of completed requests fail
    Stress {
        /// Base URL of the WPM service
        #[arg(short, long, default_value = "http://localhost:1241")]
        base_url: String,

        /// Starting rate per second
        #[arg(short, long, default_value = "100")]
        start_rate: NonZeroU32,

        /// Maximum rate per second to attempt
        #[arg(short, long, default_value = "5000")]
        max_rate: NonZeroU32,

        /// Rate increment per step
        #[arg(short, long, default_value = "100")]
        increment: NonZeroU32,

        /// Duration at each rate in seconds
        #[arg(short = 'd', long, default_value = "60")]
        step_duration: u64,

        /// Number of workers
        #[arg(short, long, default_value = "4")]
        workers: NonZeroUsize,
    },

    /// Run spike test (sudden load spikes)
    Spike {
        /// Base URL of the WPM service
        #[arg(long, default_value = "http://localhost:1241")]
        base_url: String,

        /// Base rate per second
        #[arg(short, long, default_value = "100")]
        base_rate: NonZeroU32,

        /// Spike rate per second
        #[arg(short, long, default_value = "2000")]
        spike_rate: NonZeroU32,

        /// Spike duration in seconds
        #[arg(short = 'd', long, default_value = "30")]
        spike_duration: u64,

        /// Recovery period in seconds
        #[arg(short, long, default_value = "60")]
        recovery: u64,

        /// Number of spikes to test
        #[arg(short = 'k', long, default_value = "5")]
        spikes: u32,

        /// Number of workers
        #[arg(short, long, default_value = "4")]
        workers: NonZeroUsize,
    },

    /// Run soak test (sustained load over extended period)
    Soak {
        /// Base URL of the WPM service
        #[arg(short, long, default_value = "http://localhost:1241")]
        base_url: String,

        /// Duration in seconds (default: 24 hours = 86400s)
        #[arg(short, long, default_value = "86400")]
        duration: u64,

        /// Steady request rate per second
        #[arg(short, long, default_value = "100")]
        rate: NonZeroU32,

        /// Number of workers
        #[arg(short, long, default_value = "4")]
        workers: NonZeroUsize,
    },
}

#[tokio::main]
async fn main() -> Result<(), AnyError> {
    let args = Args::parse();

    // Logs go to standard error, so that standard output holds only the summary.
    let level = if args.verbose {
        tracing::Level::DEBUG
    } else {
        tracing::Level::INFO
    };
    tracing_subscriber::fmt()
        .with_max_level(level)
        .with_writer(std::io::stderr)
        .init();

    info!("WPM Load Test v0.1.0");
    info!("Starting load test with command: {:?}", args.command);
    let json = args.json;

    match args.command {
        Commands::Run {
            base_url,
            duration,
            rate,
            workers,
            max_requests,
            scenario,
            warmup,
            rampup,
            rampdown,
        } => {
            // An unknown scenario name is an error, not a reason to run a different scenario.
            let scenario: ScenarioType = scenario.parse()?;
            let config = LoadTestConfig {
                base_url,
                duration: Duration::from_secs(duration),
                rate: Rate::per_second(rate),
                num_workers: workers,
                max_requests_per_worker: Some(max_requests),
                warmup: Duration::from_secs(warmup),
                rampup: Duration::from_secs(rampup),
                rampdown: Duration::from_secs(rampdown),
                scenario,
            };
            run_load_test(&config, json).await?;
        }
        Commands::Distributed {
            workers,
            duration,
            rate,
            base_url,
        } => {
            info!("Distributed test: local workers only");
            run_steady(&base_url, duration, rate, workers, json).await?;
        }
        Commands::Endurance {
            base_url,
            duration,
            rate,
            workers,
        } => {
            info!("Endurance test");
            run_steady(&base_url, duration, rate, workers, json).await?;
        }
        Commands::Stress {
            base_url,
            start_rate,
            max_rate,
            increment,
            step_duration,
            workers,
        } => {
            let steps = StressSteps {
                start_rate,
                max_rate,
                increment,
            };
            run_stress_test(&base_url, steps, step_duration, workers, json).await?;
        }
        Commands::Spike {
            base_url,
            base_rate,
            spike_rate,
            spike_duration,
            recovery,
            spikes,
            workers,
        } => {
            let spike = Spike {
                base_rate,
                spike_rate,
                spike_duration_secs: spike_duration,
                recovery_secs: recovery,
                count: spikes,
            };
            run_spike_test(&base_url, spike, workers, json).await?;
        }
        Commands::Soak {
            base_url,
            duration,
            rate,
            workers,
        } => {
            info!("Soak test");
            run_steady(&base_url, duration, rate, workers, json).await?;
        }
    }

    info!("Load test run ended; read the summary for failures");
    Ok(())
}

/// Run every phase of a configuration, print the summary, and return it.
async fn run_load_test(
    config: &LoadTestConfig,
    json_output: bool,
) -> Result<LoadTestSummary, AnyError> {
    let plan = phase_plan(config)?;
    let metrics = Arc::new(LoadTestMetrics::new());
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(30))
        .build()?;
    let scenario = Arc::new(
        scenarios::Scenario::prepare(config.scenario.clone(), &client, &config.base_url).await?,
    );

    info!(
        "Main phase: target {}, workers {}, duration {}s",
        config.rate,
        config.num_workers,
        config.duration.as_secs()
    );
    info!("Scenario: {}", config.scenario);

    run_plan(
        &plan,
        config.num_workers,
        config.max_requests_per_worker,
        &metrics,
        |phase| {
            http_job(
                client.clone(),
                &config.base_url,
                Arc::clone(&scenario),
                Arc::clone(&metrics),
                phase,
            )
        },
    )
    .await?;

    let summary = metrics.summary()?;
    if json_output {
        println!("{}", serde_json::to_string(&summary)?);
    } else {
        println!("{}", render_summary(&summary));
    }
    Ok(summary)
}

/// One main phase of the mixed scenario at a steady rate.
async fn run_steady(
    base_url: &str,
    duration_secs: u64,
    rate: NonZeroU32,
    workers: NonZeroUsize,
    json_output: bool,
) -> Result<LoadTestSummary, AnyError> {
    let config = LoadTestConfig::steady(
        base_url,
        Duration::from_secs(duration_secs),
        Rate::per_second(rate),
        workers,
    );
    run_load_test(&config, json_output).await
}

/// The rates of a stress test.
#[derive(Debug, Clone, Copy)]
struct StressSteps {
    start_rate: NonZeroU32,
    max_rate: NonZeroU32,
    increment: NonZeroU32,
}

/// The rates a stress test steps through: from the start, by the increment, up to and including the maximum. The
/// sequence ends before a rate that would not fit, and is empty when the start is above the maximum.
fn stress_rates(steps: StressSteps) -> impl Iterator<Item = NonZeroU32> {
    std::iter::successors(Some(steps.start_rate), move |rate| {
        rate.checked_add(steps.increment.get())
    })
    .take_while(move |rate| *rate <= steps.max_rate)
}

async fn run_stress_test(
    base_url: &str,
    steps: StressSteps,
    step_duration_secs: u64,
    workers: NonZeroUsize,
    json_output: bool,
) -> Result<(), AnyError> {
    info!(
        "Stress test: Start {} RPS, Max {} RPS, Increment {} RPS, Step {}s",
        steps.start_rate, steps.max_rate, steps.increment, step_duration_secs
    );

    let mut last_tested = None;
    for (step, rate) in stress_rates(steps).enumerate() {
        info!("Step {}: Testing at {} RPS", step, rate);

        // The verdict is read from this step's own summary (WPM-T706): the figures the step recorded.
        let summary = run_steady(base_url, step_duration_secs, rate, workers, json_output).await?;
        match stress_verdict(summary.total_requests, summary.total_errors) {
            StressVerdict::HighErrorRate { error_percent } => warn!(
                "High error rate ({:.2}%) at {} RPS - system under stress",
                error_percent, rate
            ),
            StressVerdict::WithinThreshold { error_percent } => {
                info!("Error rate {:.2}% at {} RPS", error_percent, rate)
            }
            StressVerdict::NoRequests => warn!(
                "No request completed at {} RPS ({} unfinished) - no error rate for this step",
                rate, summary.total_unfinished
            ),
        }
        last_tested = Some(rate);
    }

    match last_tested {
        Some(rate) => info!("Stress test completed. Maximum tested RPS: {}", rate),
        None => warn!("Stress test ran no step: the starting rate is above the maximum rate"),
    }
    Ok(())
}

/// The shape of a spike test.
#[derive(Debug, Clone, Copy)]
struct Spike {
    base_rate: NonZeroU32,
    spike_rate: NonZeroU32,
    spike_duration_secs: u64,
    recovery_secs: u64,
    count: u32,
}

/// Seconds at the base rate before each spike.
const SPIKE_BASE_SECS: u64 = 10;

async fn run_spike_test(
    base_url: &str,
    spike: Spike,
    workers: NonZeroUsize,
    json_output: bool,
) -> Result<(), AnyError> {
    info!(
        "Spike test: Base {} RPS, Spike {} RPS, Duration {}s, Recovery {}s, Spikes {}",
        spike.base_rate,
        spike.spike_rate,
        spike.spike_duration_secs,
        spike.recovery_secs,
        spike.count
    );

    for number in (1..=spike.count).take_while(|number| *number <= spike.count) {
        info!("Spike {}: Base load", number);
        run_steady(
            base_url,
            SPIKE_BASE_SECS,
            spike.base_rate,
            workers,
            json_output,
        )
        .await?;

        info!("Spike {}: Spiking to {} RPS", number, spike.spike_rate);
        run_steady(
            base_url,
            spike.spike_duration_secs,
            spike.spike_rate,
            workers,
            json_output,
        )
        .await?;

        info!("Spike {}: Recovery period", number);
        run_steady(
            base_url,
            spike.recovery_secs,
            spike.base_rate,
            workers,
            json_output,
        )
        .await?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;

    fn rate(value: u32) -> NonZeroU32 {
        NonZeroU32::new(value).expect("a non-zero rate")
    }

    #[test]
    fn the_command_line_is_well_formed() {
        Args::command().debug_assert();
    }

    #[test]
    fn a_zero_rate_or_no_workers_is_refused() {
        assert!(Args::try_parse_from(["wpm-load-tests", "run", "-r", "0"]).is_err());
        assert!(Args::try_parse_from(["wpm-load-tests", "run", "-w", "0"]).is_err());
        assert!(Args::try_parse_from(["wpm-load-tests", "stress", "-i", "0"]).is_err());
        assert!(Args::try_parse_from(["wpm-load-tests", "run", "-r", "1", "-w", "1"]).is_ok());
    }

    #[test]
    fn the_documented_invocations_parse() {
        for line in [
            "run -d 60 -r 100",
            "run -s read-heavy",
            "distributed -w 4 -d 300 -r 500",
            "endurance -d 28800 -r 50",
            "stress -s 100 -m 5000 -i 100",
            "spike -b 100 -s 2000 -k 5",
            "soak -d 86400 -r 100",
            "--json run -d 60 -r 100 -w 4",
            "--verbose run",
        ] {
            let words = std::iter::once("wpm-load-tests").chain(line.split(' '));
            assert!(Args::try_parse_from(words).is_ok(), "{line}");
        }
    }

    #[test]
    fn stress_rates_step_to_the_maximum_and_stop() {
        let rates = |start, max, increment| -> Vec<u32> {
            stress_rates(StressSteps {
                start_rate: rate(start),
                max_rate: rate(max),
                increment: rate(increment),
            })
            .map(NonZeroU32::get)
            .collect()
        };
        assert_eq!(rates(100, 500, 100), [100, 200, 300, 400, 500]);
        assert_eq!(rates(100, 450, 100), [100, 200, 300, 400]);
        assert_eq!(rates(1, 1, 1), [1]);
        assert_eq!(rates(600, 500, 100), Vec::<u32>::new());
        // The last step does not wrap past the largest rate.
        assert_eq!(rates(u32::MAX - 1, u32::MAX, 2), [u32::MAX - 1]);
    }

    #[test]
    fn help_describes_local_workers_the_seed_and_the_ramp() {
        let mut cli = Args::command();
        let help = cli.render_long_help().to_string();
        assert!(help.contains("local workers"), "{help}");
        assert!(help.contains("synthetic"), "{help}");
        let run = cli
            .find_subcommand_mut("run")
            .unwrap()
            .render_long_help()
            .to_string();
        assert!(run.contains("half to full"), "{run}");
        assert!(run.contains("expects 401"), "{run}");
        let stress = cli
            .find_subcommand_mut("stress")
            .unwrap()
            .render_long_help()
            .to_string();
        assert!(stress.contains("Warn and continue"), "{stress}");
        assert!(Args::try_parse_from(["wpm-load-tests", "--prometheus", "addr", "run"]).is_err());
        assert!(Args::try_parse_from(["wpm-load-tests", "soak", "--check-memory"]).is_err());
    }
}
