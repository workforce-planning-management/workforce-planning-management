//! Running a plan of phases, and the job that makes one HTTP request.

use std::future::Future;
use std::num::NonZeroUsize;
use std::pin::Pin;
use std::sync::Arc;

use reqwest::Client;
use tracing::{info, warn};

use crate::config::Phase;
use crate::metrics::LoadTestMetrics;
use crate::pacing::{JobError, JobResult, run_paced};
use crate::scenarios::{Scenario, classify};

/// A job future: one request, made and recorded.
pub type JobFuture = Pin<Box<dyn Future<Output = JobResult> + Send>>;

/// Run each phase of plan in turn at its rate, record how each ran, and record the time the whole plan took.
/// make_job gives the job for a phase; the job records its own requests.
pub async fn run_plan<M, J, Fut>(
    plan: &[Phase],
    workers: NonZeroUsize,
    max_requests_per_worker: Option<u64>,
    metrics: &LoadTestMetrics,
    make_job: M,
) -> Result<(), Box<dyn std::error::Error>>
where
    M: Fn(&Phase) -> J,
    J: Fn(u64) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = JobResult> + Send + 'static,
{
    let begun = tokio::time::Instant::now();
    for phase in plan {
        let planned = phase.rate.starts_within(phase.duration);
        info!(
            "Phase '{}' runs for {} seconds at {}",
            phase.name,
            phase.duration.as_secs_f64(),
            phase.rate
        );
        let run = run_paced(
            phase.rate,
            phase.duration,
            workers,
            max_requests_per_worker,
            make_job(phase),
        )
        .await?;
        info!(
            "Phase '{}' completed: {} requests started, {} unfinished at the deadline, in {:.2}s",
            phase.name,
            run.started,
            run.unfinished,
            run.elapsed.as_secs_f64()
        );
        metrics.record_phase_run(phase.name, planned, run)?;
    }
    metrics.set_total_duration(begun.elapsed())?;
    Ok(())
}

/// The job for one phase of an HTTP load test: make the scenario's next request, and record it as a success only
/// when its status is one the request expects (WPM-T706).
pub fn http_job(
    client: Client,
    base: &str,
    scenario: Arc<Scenario>,
    metrics: Arc<LoadTestMetrics>,
    phase: &Phase,
) -> impl Fn(u64) -> JobFuture + Send + Sync + 'static + use<> {
    let base_url = base.trim_end_matches('/').to_owned();
    let phase_name = phase.name;
    move |_index| {
        let client = client.clone();
        let metrics = Arc::clone(&metrics);
        let request = scenario.next_request();
        let base = base_url.clone();
        Box::pin(async move {
            let request = request.map_err(|error| JobError(error.to_owned()))?;
            let begun = std::time::Instant::now();
            let mut outgoing = client.request(request.method, format!("{base}/{}", request.path));
            if let Some(body) = request.body {
                outgoing = outgoing.json(&body);
            }
            let response = outgoing.send().await;
            // Time to the response's status and headers; the body is not read.
            let latency = begun.elapsed();
            let status = match response {
                Ok(response) => Some(response.status().as_u16()),
                Err(error) => {
                    warn!("Request failed: {}: {}", request.endpoint, error);
                    None
                }
            };
            metrics
                .record_request(
                    phase_name,
                    request.endpoint,
                    classify(request.expected, status),
                    latency,
                )
                .map_err(|error| JobError(error.to_string()))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;
    use std::time::Duration;

    use super::*;
    use crate::config::{LoadTestConfig, phase_plan};
    use crate::pacing::Rate;
    use crate::scenarios::Expected;

    /// A job that answers after 50 ms: a 500 for every fourth request of the phase, a 200 for the others.
    #[expect(
        clippy::disallowed_methods,
        reason = "WPM-D240: the clock is paused (start_paused), so this sleep advances virtual time to stand for a request's latency; nothing waits on a real clock"
    )]
    fn fake_job(
        metrics: Arc<LoadTestMetrics>,
        phase: &Phase,
    ) -> impl Fn(u64) -> JobFuture + Send + Sync + 'static + use<> {
        let phase_name = phase.name;
        move |index| {
            let metrics = Arc::clone(&metrics);
            Box::pin(async move {
                let latency = Duration::from_millis(50);
                tokio::time::sleep(latency).await;
                let status = if index % 4 == 3 { 500 } else { 200 };
                metrics
                    .record_request(
                        phase_name,
                        "api/workers",
                        classify(Expected::Success, Some(status)),
                        latency,
                    )
                    .map_err(|error| JobError(error.to_string()))
            })
        }
    }

    #[tokio::test(start_paused = true)]
    async fn one_per_second_with_warm_up_finishes_with_a_duration_and_true_counts() {
        let mut config = LoadTestConfig::steady(
            "http://localhost:1241",
            Duration::from_secs(8),
            Rate::per_second(NonZeroU32::new(1).expect("a non-zero rate")),
            NonZeroUsize::new(4).expect("a non-zero worker count"),
        );
        config.warmup = Duration::from_secs(10);
        config.rampdown = Duration::from_secs(4);
        let plan = phase_plan(&config).expect("a plan");
        let metrics = Arc::new(LoadTestMetrics::new());

        run_plan(&plan, config.num_workers, None, &metrics, |phase| {
            fake_job(Arc::clone(&metrics), phase)
        })
        .await
        .expect("the plan runs to its end");

        let summary = metrics.summary().expect("a summary");
        // Each phase lasts its window: 10 + 8 + 4 seconds. The old code never left the warm-up.
        let total = summary.total_duration_secs.expect("a duration");
        assert!(total > 0.0, "{total}");
        assert_eq!(total, 22.0);
        assert_eq!(summary.phases["warmup"].achieved_rps, Some(0.5));
        assert_eq!(summary.phases["main"].achieved_rps, Some(1.0));
        assert_eq!(summary.phase_order, ["warmup", "main", "rampdown"]);

        let warmup = &summary.phases["warmup"];
        assert_eq!((warmup.planned_starts, warmup.started), (Some(5), Some(5)));
        assert_eq!((warmup.success_count, warmup.error_count), (4, 1));
        let main = &summary.phases["main"];
        assert_eq!((main.planned_starts, main.started), (Some(8), Some(8)));
        assert_eq!((main.success_count, main.error_count), (6, 2));
        let rampdown = &summary.phases["rampdown"];
        assert_eq!(
            (rampdown.planned_starts, rampdown.started),
            (Some(2), Some(2))
        );
        assert_eq!((rampdown.success_count, rampdown.error_count), (2, 0));

        assert_eq!(summary.total_requests, 15);
        assert_eq!(summary.total_success, 12);
        assert_eq!(summary.total_errors, 3);
        assert_eq!(summary.total_unfinished, 0);
        assert_eq!(main.p50_latency_ms, Some(50.0));
        assert_eq!(main.p99_latency_ms, Some(50.0));
    }
}
