//! Load test metrics: what is recorded for each request, and the figures worked out from it.
//!
//! A request succeeds only when its status is one its scenario expects (WPM-T706). Percentiles are read from the
//! recorded latencies by the nearest-rank method, and a figure with nothing behind it is absent rather than zero
//! (WPM-T707).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;

use crate::pacing::{PhaseRun, duration_from_nanos};
use crate::scenarios::Outcome;

/// Why a figure could not be recorded or worked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricsError {
    /// A count or a sum does not fit its type.
    Overflow,
    /// A thread panicked while it held the metrics.
    Poisoned,
}

impl fmt::Display for MetricsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MetricsError::Overflow => write!(f, "a metrics count or sum is out of range"),
            MetricsError::Poisoned => write!(f, "the metrics were left unusable by a panic"),
        }
    }
}

impl std::error::Error for MetricsError {}

/// The value at percent in samples sorted from lowest to highest, by the nearest-rank method: the sample at
/// position ceil(percent / 100 * n), counting from one. It is always one of the samples, so it lies between the
/// minimum and the maximum. None when there are no samples or percent is not from 1 to 100.
pub fn nearest_rank(sorted: &[Duration], percent: u32) -> Option<Duration> {
    if percent == 0 || percent > 100 {
        return None;
    }
    let count = u128::try_from(sorted.len()).ok()?;
    let rank = u128::from(percent)
        .checked_mul(count)?
        .checked_add(99)?
        .checked_div(100)?;
    let index = usize::try_from(rank.checked_sub(1)?).ok()?;
    sorted.get(index).copied()
}

/// Latency figures of a set of samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LatencyFigures {
    pub min: Duration,
    pub mean: Duration,
    pub p50: Duration,
    pub p95: Duration,
    pub p99: Duration,
    pub max: Duration,
}

/// The figures of samples, in any order. Ok(None) when there are none: no figure is made up.
pub fn latency_figures(samples: &[Duration]) -> Result<Option<LatencyFigures>, MetricsError> {
    let mut sorted = samples.to_vec();
    sorted.sort();
    let (Some(min), Some(max)) = (sorted.first().copied(), sorted.last().copied()) else {
        return Ok(None);
    };
    let total = sorted
        .iter()
        .try_fold(0u128, |sum, sample| sum.checked_add(sample.as_nanos()))
        .ok_or(MetricsError::Overflow)?;
    let count = u128::try_from(sorted.len()).map_err(|_| MetricsError::Overflow)?;
    let mean = total
        .checked_div(count)
        .and_then(duration_from_nanos)
        .ok_or(MetricsError::Overflow)?;
    let at = |percent| nearest_rank(&sorted, percent).ok_or(MetricsError::Overflow);
    Ok(Some(LatencyFigures {
        min,
        mean,
        p50: at(50)?,
        p95: at(95)?,
        p99: at(99)?,
        max,
    }))
}

/// part as a percentage of total. None when total is zero: there is no rate of nothing.
pub fn percentage(part: u64, total: u64) -> Option<f64> {
    if total == 0 {
        return None;
    }
    // Reported figure: the conversion to floating point may round counts above 2^53.
    Some(part as f64 * 100.0 / total as f64)
}

/// Above one failed request in this many, a stress step is reported as failing: more than 10%.
const HIGH_ERROR_ONE_IN: u64 = 10;

/// What a stress step's counts say.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StressVerdict {
    /// No request completed, so there is no error rate to judge.
    NoRequests,
    /// At most 10% of the requests failed.
    WithinThreshold { error_percent: f64 },
    /// More than 10% of the requests failed.
    HighErrorRate { error_percent: f64 },
}

/// Judge a stress step from its completed requests and how many of them failed.
pub fn stress_verdict(total_requests: u64, total_errors: u64) -> StressVerdict {
    let Some(error_percent) = percentage(total_errors, total_requests) else {
        return StressVerdict::NoRequests;
    };
    // errors > requests / 10, rounded down, is the same as errors * 10 > requests, and cannot overflow.
    let high = total_requests
        .checked_div(HIGH_ERROR_ONE_IN)
        .is_some_and(|limit| total_errors > limit);
    if high {
        StressVerdict::HighErrorRate { error_percent }
    } else {
        StressVerdict::WithinThreshold { error_percent }
    }
}

fn count_up(counter: &mut u64) -> Result<(), MetricsError> {
    *counter = counter.checked_add(1).ok_or(MetricsError::Overflow)?;
    Ok(())
}

fn sum(figures: impl Iterator<Item = u64>) -> Result<u64, MetricsError> {
    let mut total = 0u64;
    for figure in figures {
        total = total.checked_add(figure).ok_or(MetricsError::Overflow)?;
    }
    Ok(total)
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

/// Counts for one endpoint in one phase.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct EndpointSummary {
    pub count: u64,
    pub success: u64,
    pub errors: u64,
}

/// What was recorded in one phase.
#[derive(Debug, Default)]
struct PhaseMetrics {
    success: u64,
    unexpected_status: u64,
    no_response: u64,
    status_codes: BTreeMap<u16, u64>,
    endpoints: BTreeMap<String, EndpointSummary>,
    /// One sample for each completed request: 16 bytes each, kept until the summary.
    latencies: Vec<Duration>,
    planned_starts: Option<u64>,
    run: Option<PhaseRun>,
}

#[derive(Debug, Default)]
struct Recorded {
    order: Vec<String>,
    phases: BTreeMap<String, PhaseMetrics>,
    total_duration: Option<Duration>,
}

impl Recorded {
    fn phase(&mut self, name: &str) -> &mut PhaseMetrics {
        if !self.phases.contains_key(name) {
            self.order.push(name.to_string());
        }
        self.phases.entry(name.to_string()).or_default()
    }
}

/// Metrics collected during a load test
#[derive(Debug, Default)]
pub struct LoadTestMetrics {
    recorded: Mutex<Recorded>,
}

impl LoadTestMetrics {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a completed request: one that got a response, or failed without one.
    pub fn record_request(
        &self,
        phase: &str,
        endpoint: &str,
        outcome: Outcome,
        latency: Duration,
    ) -> Result<(), MetricsError> {
        let mut recorded = self.recorded.lock().map_err(|_| MetricsError::Poisoned)?;
        let phase = recorded.phase(phase);
        let success = matches!(outcome, Outcome::Expected(_));
        match outcome {
            Outcome::Expected(_) => count_up(&mut phase.success)?,
            Outcome::Unexpected(_) => count_up(&mut phase.unexpected_status)?,
            Outcome::NoResponse => count_up(&mut phase.no_response)?,
        }
        // A request with no response has no status: it is not filed under a made-up code.
        if let Outcome::Expected(status) | Outcome::Unexpected(status) = outcome {
            count_up(phase.status_codes.entry(status).or_insert(0))?;
        }
        let per_endpoint = phase.endpoints.entry(endpoint.to_string()).or_default();
        count_up(&mut per_endpoint.count)?;
        if success {
            count_up(&mut per_endpoint.success)?;
        } else {
            count_up(&mut per_endpoint.errors)?;
        }
        phase.latencies.push(latency);
        Ok(())
    }

    /// Record how a phase ran: the starts its rate asked for, and what the runner did.
    pub fn record_phase_run(
        &self,
        phase: &str,
        planned_starts: Option<u64>,
        run: PhaseRun,
    ) -> Result<(), MetricsError> {
        let mut recorded = self.recorded.lock().map_err(|_| MetricsError::Poisoned)?;
        let phase = recorded.phase(phase);
        phase.planned_starts = planned_starts;
        phase.run = Some(run);
        Ok(())
    }

    /// Record how long the whole test took.
    pub fn set_total_duration(&self, duration: Duration) -> Result<(), MetricsError> {
        let mut recorded = self.recorded.lock().map_err(|_| MetricsError::Poisoned)?;
        recorded.total_duration = Some(duration);
        Ok(())
    }

    /// Get a summary of all metrics
    pub fn summary(&self) -> Result<LoadTestSummary, MetricsError> {
        let recorded = self.recorded.lock().map_err(|_| MetricsError::Poisoned)?;
        let mut phases = BTreeMap::new();
        for (name, phase) in &recorded.phases {
            phases.insert(name.clone(), summarize_phase(phase)?);
        }
        let total_requests = sum(phases.values().map(|phase| phase.total_requests))?;
        let total_success = sum(phases.values().map(|phase| phase.success_count))?;
        let total_errors = sum(phases.values().map(|phase| phase.error_count))?;
        let total_unfinished = sum(phases.values().filter_map(|phase| phase.unfinished_count))?;
        Ok(LoadTestSummary {
            total_duration_secs: recorded
                .total_duration
                .map(|duration| duration.as_secs_f64()),
            total_requests,
            total_success,
            total_errors,
            total_unfinished,
            success_rate: percentage(total_success, total_requests),
            phase_order: recorded.order.clone(),
            phases,
        })
    }
}

fn summarize_phase(phase: &PhaseMetrics) -> Result<PhaseSummary, MetricsError> {
    let error_count = phase
        .unexpected_status
        .checked_add(phase.no_response)
        .ok_or(MetricsError::Overflow)?;
    let total_requests = phase
        .success
        .checked_add(error_count)
        .ok_or(MetricsError::Overflow)?;
    let latency = latency_figures(&phase.latencies)?;
    let duration_secs = phase.run.map(|run| run.elapsed.as_secs_f64());
    let achieved_rps = phase.run.and_then(|run| {
        let secs = run.elapsed.as_secs_f64();
        // Reported figure; a phase of no length has no rate.
        (secs > 0.0).then_some(run.started as f64 / secs)
    });
    Ok(PhaseSummary {
        total_requests,
        success_count: phase.success,
        error_count,
        unexpected_status_count: phase.unexpected_status,
        no_response_count: phase.no_response,
        unfinished_count: phase.run.map(|run| run.unfinished),
        success_rate: percentage(phase.success, total_requests),
        planned_starts: phase.planned_starts,
        started: phase.run.map(|run| run.started),
        duration_secs,
        achieved_rps,
        min_latency_ms: latency.map(|figures| millis(figures.min)),
        max_latency_ms: latency.map(|figures| millis(figures.max)),
        avg_latency_ms: latency.map(|figures| millis(figures.mean)),
        p50_latency_ms: latency.map(|figures| millis(figures.p50)),
        p95_latency_ms: latency.map(|figures| millis(figures.p95)),
        p99_latency_ms: latency.map(|figures| millis(figures.p99)),
        status_codes: phase.status_codes.clone(),
        endpoints: phase.endpoints.clone(),
    })
}

/// Summary structure for JSON output. A figure that was not measured is null, never zero.
#[derive(Debug, Clone, Serialize)]
pub struct LoadTestSummary {
    /// Wall time of the whole test; null when it was not timed.
    pub total_duration_secs: Option<f64>,
    /// Completed requests: those with a response, and those that failed without one.
    pub total_requests: u64,
    /// Requests whose status was one the scenario expects.
    pub total_success: u64,
    /// Requests with any other status, or with no response.
    pub total_errors: u64,
    /// Requests dropped at a phase deadline; they are in no other count.
    pub total_unfinished: u64,
    /// Null when no request completed.
    pub success_rate: Option<f64>,
    /// The phases in the order they ran.
    pub phase_order: Vec<String>,
    pub phases: BTreeMap<String, PhaseSummary>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PhaseSummary {
    pub total_requests: u64,
    pub success_count: u64,
    pub error_count: u64,
    pub unexpected_status_count: u64,
    pub no_response_count: u64,
    pub unfinished_count: Option<u64>,
    pub success_rate: Option<f64>,
    /// The request starts the rate asked for over the phase.
    pub planned_starts: Option<u64>,
    /// The request starts made.
    pub started: Option<u64>,
    pub duration_secs: Option<f64>,
    /// started / duration_secs.
    pub achieved_rps: Option<f64>,
    pub min_latency_ms: Option<f64>,
    pub max_latency_ms: Option<f64>,
    pub avg_latency_ms: Option<f64>,
    /// Nearest-rank percentiles of every completed request, failed ones included.
    pub p50_latency_ms: Option<f64>,
    pub p95_latency_ms: Option<f64>,
    pub p99_latency_ms: Option<f64>,
    pub status_codes: BTreeMap<u16, u64>,
    pub endpoints: BTreeMap<String, EndpointSummary>,
}

const NOT_MEASURED: &str = "not measured";

fn shown(figure: Option<f64>, unit: &str) -> String {
    match figure {
        Some(value) => format!("{value:.2}{unit}"),
        None => NOT_MEASURED.to_string(),
    }
}

fn shown_count(figure: Option<u64>) -> String {
    match figure {
        Some(value) => value.to_string(),
        None => NOT_MEASURED.to_string(),
    }
}

/// A human-readable summary
pub fn render_summary(summary: &LoadTestSummary) -> String {
    let rule = "=".repeat(80);
    let thin_rule = "-".repeat(80);
    let mut lines = vec![
        String::new(),
        rule.clone(),
        "LOAD TEST SUMMARY".to_string(),
        rule.clone(),
        String::new(),
        format!(
            "Total Duration: {}",
            shown(summary.total_duration_secs, "s")
        ),
        format!("Total Requests: {}", summary.total_requests),
        format!("Total Success: {}", summary.total_success),
        format!("Total Errors: {}", summary.total_errors),
        format!("Total Unfinished: {}", summary.total_unfinished),
        format!("Success Rate: {}", shown(summary.success_rate, "%")),
        String::new(),
        thin_rule.clone(),
        "PHASE METRICS".to_string(),
        thin_rule,
    ];
    for name in &summary.phase_order {
        let Some(phase) = summary.phases.get(name) else {
            continue;
        };
        lines.push(String::new());
        lines.push(format!("Phase: {name}"));
        lines.push(format!("  Duration: {}", shown(phase.duration_secs, "s")));
        lines.push(format!(
            "  Starts: {} of {} planned ({} requests per second achieved)",
            shown_count(phase.started),
            shown_count(phase.planned_starts),
            shown(phase.achieved_rps, "")
        ));
        lines.push(format!("  Requests: {}", phase.total_requests));
        lines.push(format!(
            "  Success: {} ({})",
            phase.success_count,
            shown(phase.success_rate, "%")
        ));
        lines.push(format!(
            "  Errors: {} ({} unexpected status, {} no response)",
            phase.error_count, phase.unexpected_status_count, phase.no_response_count
        ));
        lines.push(format!(
            "  Unfinished at the deadline: {}",
            shown_count(phase.unfinished_count)
        ));
        lines.push(format!(
            "  Avg Latency: {}",
            shown(phase.avg_latency_ms, "ms")
        ));
        lines.push(format!(
            "  Min Latency: {}",
            shown(phase.min_latency_ms, "ms")
        ));
        lines.push(format!(
            "  P50 Latency: {}",
            shown(phase.p50_latency_ms, "ms")
        ));
        lines.push(format!(
            "  P95 Latency: {}",
            shown(phase.p95_latency_ms, "ms")
        ));
        lines.push(format!(
            "  P99 Latency: {}",
            shown(phase.p99_latency_ms, "ms")
        ));
        lines.push(format!(
            "  Max Latency: {}",
            shown(phase.max_latency_ms, "ms")
        ));
        if !phase.status_codes.is_empty() {
            lines.push("  Status Codes:".to_string());
            for (code, count) in &phase.status_codes {
                lines.push(format!("    {code}: {count}"));
            }
        }
        let failing: Vec<_> = phase
            .endpoints
            .iter()
            .filter(|(_, endpoint)| endpoint.errors > 0)
            .collect();
        if !failing.is_empty() {
            lines.push("  Endpoints with errors:".to_string());
            for (endpoint, counts) in failing {
                lines.push(format!(
                    "    {endpoint}: {} of {}",
                    counts.errors, counts.count
                ));
            }
        }
    }
    lines.push(String::new());
    lines.push(rule);
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenarios::{Expected, classify};

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    fn ordered(figures: &LatencyFigures) -> bool {
        figures.min <= figures.p50
            && figures.p50 <= figures.p95
            && figures.p95 <= figures.p99
            && figures.p99 <= figures.max
    }

    #[test]
    fn nearest_rank_reads_the_sample_at_the_rank() {
        let sorted: Vec<Duration> = (1..=100).map(ms).collect();
        assert_eq!(nearest_rank(&sorted, 50), Some(ms(50)));
        assert_eq!(nearest_rank(&sorted, 95), Some(ms(95)));
        assert_eq!(nearest_rank(&sorted, 99), Some(ms(99)));
        assert_eq!(nearest_rank(&sorted, 100), Some(ms(100)));
        assert_eq!(nearest_rank(&sorted, 1), Some(ms(1)));
        // Five samples: ranks ceil(2.5) = 3, ceil(4.75) = 5, ceil(4.95) = 5.
        let five = [ms(10), ms(20), ms(30), ms(40), ms(50)];
        assert_eq!(nearest_rank(&five, 50), Some(ms(30)));
        assert_eq!(nearest_rank(&five, 95), Some(ms(50)));
        assert_eq!(nearest_rank(&five, 99), Some(ms(50)));
        assert_eq!(nearest_rank(&[ms(7)], 50), Some(ms(7)));
    }

    #[test]
    fn nearest_rank_has_no_answer_without_samples_or_outside_one_to_a_hundred() {
        assert_eq!(nearest_rank(&[], 50), None);
        assert_eq!(nearest_rank(&[ms(1)], 0), None);
        assert_eq!(nearest_rank(&[ms(1)], 101), None);
    }

    #[test]
    fn identical_samples_give_one_value_for_every_figure() {
        let samples = vec![ms(20); 1_000];
        let figures = latency_figures(&samples)
            .expect("figures")
            .expect("samples");
        assert!(ordered(&figures));
        // The old code reported p95 as 19 ms and p99 as 19.8 ms here: below the fastest request.
        assert_eq!(
            figures,
            LatencyFigures {
                min: ms(20),
                mean: ms(20),
                p50: ms(20),
                p95: ms(20),
                p99: ms(20),
                max: ms(20)
            }
        );
    }

    #[test]
    fn a_slow_tail_shows_in_the_high_percentiles_not_in_the_median() {
        // 90 requests at 10 ms and 10 at 2 s, recorded out of order.
        let mut samples = vec![ms(2_000); 10];
        samples.extend(vec![ms(10); 90]);
        let figures = latency_figures(&samples)
            .expect("figures")
            .expect("samples");
        assert!(ordered(&figures));
        assert_eq!(figures.min, ms(10));
        assert_eq!(figures.p50, ms(10));
        assert_eq!(figures.p95, ms(2_000));
        assert_eq!(figures.p99, ms(2_000));
        assert_eq!(figures.max, ms(2_000));
        // (90 * 10 + 10 * 2000) / 100
        assert_eq!(figures.mean, ms(209));

        // One slow request in a hundred is past p99's rank (99) and shows only in the maximum.
        let mut one_slow = vec![ms(10); 99];
        one_slow.push(ms(5_000));
        let figures = latency_figures(&one_slow)
            .expect("figures")
            .expect("samples");
        assert!(ordered(&figures));
        assert_eq!(figures.p99, ms(10));
        assert_eq!(figures.max, ms(5_000));
    }

    #[test]
    fn no_samples_give_no_figures() {
        assert_eq!(latency_figures(&[]), Ok(None));
    }

    #[test]
    fn a_percentage_of_nothing_is_absent() {
        assert_eq!(percentage(0, 0), None);
        assert_eq!(percentage(1, 4), Some(25.0));
        assert_eq!(percentage(0, 4), Some(0.0));
    }

    #[test]
    fn the_stress_warning_starts_above_ten_percent() {
        assert_eq!(stress_verdict(0, 0), StressVerdict::NoRequests);
        assert_eq!(
            stress_verdict(10, 0),
            StressVerdict::WithinThreshold { error_percent: 0.0 }
        );
        assert_eq!(
            stress_verdict(10, 1),
            StressVerdict::WithinThreshold {
                error_percent: 10.0
            }
        );
        assert_eq!(
            stress_verdict(1_000, 100),
            StressVerdict::WithinThreshold {
                error_percent: 10.0
            }
        );
        assert_eq!(
            stress_verdict(1_000, 101),
            StressVerdict::HighErrorRate {
                error_percent: 10.1
            }
        );
        assert_eq!(
            stress_verdict(10, 4),
            StressVerdict::HighErrorRate {
                error_percent: 40.0
            }
        );
        assert_eq!(
            stress_verdict(9, 1),
            StressVerdict::HighErrorRate {
                error_percent: 100.0 / 9.0
            }
        );
        assert!(matches!(
            stress_verdict(u64::MAX, u64::MAX),
            StressVerdict::HighErrorRate { .. }
        ));
    }

    /// A known mix: 6 x 200, 2 x 500, 1 x 404 and 1 with no response for requests that expect success, and for
    /// requests that expect a 401, 3 x 401 and 1 x 200.
    fn known_mix() -> LoadTestMetrics {
        let metrics = LoadTestMetrics::new();
        let record = |endpoint: &str, expected: Expected, status: Option<u16>, latency: u64| {
            metrics
                .record_request("main", endpoint, classify(expected, status), ms(latency))
                .expect("recorded");
        };
        for _ in 0..6 {
            record("api/workers", Expected::Success, Some(200), 10);
        }
        record("api/workers", Expected::Success, Some(500), 40);
        record("api/shifts", Expected::Success, Some(500), 40);
        record("api/shifts", Expected::Success, Some(404), 5);
        record("api/shifts", Expected::Success, None, 30_000);
        for _ in 0..3 {
            record("api/auth/self", Expected::Exactly(401), Some(401), 3);
        }
        record("api/auth/self", Expected::Exactly(401), Some(200), 3);
        metrics
    }

    #[test]
    fn a_known_mix_gives_the_right_counts_and_the_stress_warning() {
        let metrics = known_mix();
        let summary = metrics.summary().expect("a summary");
        assert_eq!(summary.total_requests, 14);
        assert_eq!(summary.total_success, 9);
        assert_eq!(summary.total_errors, 5);
        assert_eq!(summary.total_unfinished, 0);
        assert_eq!(summary.success_rate, percentage(9, 14));
        assert_eq!(summary.phase_order, ["main"]);

        let main = &summary.phases["main"];
        assert_eq!(main.total_requests, 14);
        assert_eq!(main.success_count, 9);
        assert_eq!(main.error_count, 5);
        assert_eq!(main.unexpected_status_count, 4);
        assert_eq!(main.no_response_count, 1);
        // The request with no response is under no status code.
        let codes: Vec<(u16, u64)> = main
            .status_codes
            .iter()
            .map(|(code, count)| (*code, *count))
            .collect();
        assert_eq!(codes, [(200, 7), (401, 3), (404, 1), (500, 2)]);
        assert_eq!(
            main.endpoints["api/workers"],
            EndpointSummary {
                count: 7,
                success: 6,
                errors: 1
            }
        );
        assert_eq!(
            main.endpoints["api/shifts"],
            EndpointSummary {
                count: 3,
                success: 0,
                errors: 3
            }
        );
        assert_eq!(
            main.endpoints["api/auth/self"],
            EndpointSummary {
                count: 4,
                success: 3,
                errors: 1
            }
        );

        // 5 of 14 failed: over 10%, so a stress step with these counts warns.
        match stress_verdict(summary.total_requests, summary.total_errors) {
            StressVerdict::HighErrorRate { error_percent } => {
                assert!(
                    (error_percent - 500.0 / 14.0).abs() < 1e-9,
                    "{error_percent}"
                );
            }
            other => panic!("expected the warning, got {other:?}"),
        }

        let text = render_summary(&summary);
        assert!(text.contains("Total Errors: 5"), "{text}");
        assert!(
            text.contains("Errors: 5 (4 unexpected status, 1 no response)"),
            "{text}"
        );
        assert!(text.contains("api/shifts: 3 of 3"), "{text}");
    }

    #[test]
    fn a_mix_with_no_failures_does_not_warn() {
        let metrics = LoadTestMetrics::new();
        for _ in 0..20 {
            metrics
                .record_request(
                    "main",
                    "api/workers",
                    classify(Expected::Success, Some(200)),
                    ms(10),
                )
                .expect("recorded");
        }
        let summary = metrics.summary().expect("a summary");
        assert_eq!(
            stress_verdict(summary.total_requests, summary.total_errors),
            StressVerdict::WithinThreshold { error_percent: 0.0 }
        );
    }

    #[test]
    fn the_summary_percentiles_are_ordered_and_come_from_the_samples() {
        let summary = known_mix().summary().expect("a summary");
        let main = &summary.phases["main"];
        let figures = [
            main.min_latency_ms,
            main.p50_latency_ms,
            main.p95_latency_ms,
            main.p99_latency_ms,
            main.max_latency_ms,
        ];
        let figures: Vec<f64> = figures
            .into_iter()
            .map(|figure| figure.expect("a figure"))
            .collect();
        assert!(
            figures.windows(2).all(|pair| pair[0] <= pair[1]),
            "{figures:?}"
        );
        // Sorted: 3 3 3 3 5 10 10 10 10 10 10 40 40 30000; the ranks are 7, 14 and 14.
        assert_eq!(figures, [3.0, 10.0, 30_000.0, 30_000.0, 30_000.0]);
    }

    #[test]
    fn what_was_not_measured_is_absent_not_zero() {
        let empty = LoadTestMetrics::new().summary().expect("a summary");
        assert_eq!(empty.total_duration_secs, None);
        assert_eq!(empty.success_rate, None);
        assert!(render_summary(&empty).contains("Total Duration: not measured"));

        let metrics = LoadTestMetrics::new();
        metrics
            .record_phase_run(
                "main",
                Some(5),
                PhaseRun {
                    started: 2,
                    unfinished: 2,
                    elapsed: Duration::from_secs(5),
                },
            )
            .expect("recorded");
        metrics
            .set_total_duration(Duration::from_secs(5))
            .expect("recorded");
        let summary = metrics.summary().expect("a summary");
        assert_eq!(summary.total_duration_secs, Some(5.0));
        assert_eq!(summary.total_requests, 0);
        assert_eq!(summary.total_unfinished, 2);
        let main = &summary.phases["main"];
        assert_eq!(main.p50_latency_ms, None);
        assert_eq!(main.success_rate, None);
        assert_eq!(main.achieved_rps, Some(0.4));
        let json = serde_json::to_value(&summary).expect("JSON");
        assert!(json["phases"]["main"]["p95_latency_ms"].is_null(), "{json}");
        assert!(json["success_rate"].is_null(), "{json}");
        let text = render_summary(&summary);
        assert!(text.contains("P95 Latency: not measured"), "{text}");
        assert!(text.contains("Starts: 2 of 5 planned"), "{text}");
    }

    #[test]
    fn phases_are_reported_in_the_order_they_ran() {
        let metrics = LoadTestMetrics::new();
        for phase in ["warmup", "rampup", "main", "rampdown"] {
            metrics
                .record_request(
                    phase,
                    "_ping",
                    classify(Expected::Success, Some(200)),
                    ms(1),
                )
                .expect("recorded");
        }
        let summary = metrics.summary().expect("a summary");
        assert_eq!(
            summary.phase_order,
            ["warmup", "rampup", "main", "rampdown"]
        );
    }
}
