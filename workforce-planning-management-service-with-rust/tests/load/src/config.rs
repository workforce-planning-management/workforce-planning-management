//! Load test configuration, and the phases a configuration asks for.

use std::fmt;
use std::num::NonZeroUsize;
use std::time::Duration;

use crate::pacing::Rate;
use crate::scenarios::ScenarioType;

/// Configuration for a load test
#[derive(Debug, Clone)]
pub struct LoadTestConfig {
    /// Base URL of the WPM service (e.g., http://localhost:1241)
    pub base_url: String,

    /// Duration of the main phase
    pub duration: Duration,

    /// Target rate of request starts, shared by all workers
    pub rate: Rate,

    /// Number of concurrent workers: the most requests in flight at once
    pub num_workers: NonZeroUsize,

    /// Maximum requests per worker in each phase (None = no limit)
    pub max_requests_per_worker: Option<u64>,

    /// Warmup period before the main phase, at half the rate (zero = none)
    pub warmup: Duration,

    /// Linear increase from half to full rate before the main phase (zero = none)
    pub rampup: Duration,

    /// Rampdown period after the main phase, at half the rate (zero = none)
    pub rampdown: Duration,

    /// Test scenario to run
    pub scenario: ScenarioType,
}

impl LoadTestConfig {
    /// One main phase of the mixed scenario at a steady rate, with no warm-up and no limit on requests.
    pub fn steady(
        base_url: &str,
        duration: Duration,
        rate: Rate,
        num_workers: NonZeroUsize,
    ) -> Self {
        Self {
            base_url: base_url.to_string(),
            duration,
            rate,
            num_workers,
            max_requests_per_worker: None,
            warmup: Duration::ZERO,
            rampup: Duration::ZERO,
            rampdown: Duration::ZERO,
            scenario: ScenarioType::Mixed,
        }
    }
}

/// One phase of a test: a name, how long it lasts, and the rate it runs at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Phase {
    pub name: &'static str,
    pub duration: Duration,
    pub rate: Rate,
}

/// Why a configuration has no plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigError {
    /// Half the rate cannot be represented.
    HalfRateOutOfRange,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::HalfRateOutOfRange => write!(f, "half the requested rate is out of range"),
        }
    }
}

impl std::error::Error for ConfigError {}

/// The phases of a test, in order: warm-up and ramp-down at half the rate, ramp-up from half to full, main at the full rate. A
/// phase of zero length is left out, except the main phase, which is always present.
pub fn phase_plan(config: &LoadTestConfig) -> Result<Vec<Phase>, ConfigError> {
    let half = config
        .rate
        .halved()
        .ok_or(ConfigError::HalfRateOutOfRange)?;
    let mut plan = Vec::new();
    if !config.warmup.is_zero() {
        plan.push(Phase {
            name: "warmup",
            duration: config.warmup,
            rate: half,
        });
    }
    if !config.rampup.is_zero() {
        plan.push(Phase {
            name: "rampup",
            duration: config.rampup,
            rate: config.rate.ramping(config.rampup),
        });
    }
    plan.push(Phase {
        name: "main",
        duration: config.duration,
        rate: config.rate,
    });
    if !config.rampdown.is_zero() {
        plan.push(Phase {
            name: "rampdown",
            duration: config.rampdown,
            rate: half,
        });
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use super::*;

    fn config(rate: u32) -> LoadTestConfig {
        LoadTestConfig::steady(
            "http://localhost:1241",
            Duration::from_secs(60),
            Rate::per_second(NonZeroU32::new(rate).expect("a non-zero rate")),
            NonZeroUsize::new(4).expect("a non-zero worker count"),
        )
    }

    #[test]
    fn a_steady_test_is_one_main_phase() {
        let config = config(100);
        let plan = phase_plan(&config).expect("a plan");
        assert_eq!(
            plan,
            vec![Phase {
                name: "main",
                duration: Duration::from_secs(60),
                rate: config.rate
            }]
        );
    }

    #[test]
    fn warm_up_and_ramp_down_run_at_half_the_rate_even_at_one_per_second() {
        let mut config = config(1);
        config.warmup = Duration::from_secs(10);
        config.rampup = Duration::from_secs(20);
        config.rampdown = Duration::from_secs(10);
        let plan = phase_plan(&config).expect("a plan");
        let names: Vec<&str> = plan.iter().map(|phase| phase.name).collect();
        assert_eq!(names, ["warmup", "rampup", "main", "rampdown"]);
        let planned: Vec<Option<u64>> = plan
            .iter()
            .map(|phase| phase.rate.starts_within(phase.duration))
            .collect();
        // Half of one per second for ten seconds is five requests, not none.
        assert_eq!(planned, [Some(5), Some(15), Some(60), Some(5)]);
    }

    #[test]
    fn ramp_starts_at_half_rate_and_accelerates_to_the_target() {
        let mut input = config(16);
        input.rampup = Duration::from_secs(4);
        let plan = phase_plan(&input).unwrap();
        let ramp = plan[0].rate;
        // Start rates 8, 10, 12, 14, 16. Each second has its two endpoints' mean.
        for (second, count) in [(1, 9), (2, 20), (3, 33), (4, 48)] {
            let window = Duration::from_secs(second);
            assert_eq!(ramp.starts_within(window), Some(count));
            assert_eq!(ramp.start_offset(count), Some(window));
            assert!(ramp.start_offset(count.checked_sub(1).unwrap()).unwrap() < window);
        }
        assert_eq!(plan[1].rate.starts_within(input.rampup), Some(64));
    }
}
