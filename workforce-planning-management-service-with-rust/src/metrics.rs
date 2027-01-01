//! Prometheus metrics for the WPM service.
//!
//! A process-wide [`Registry`](prometheus::Registry) with lifecycle
//! counters plus live workforce **gauges** (headcount, open
//! requisitions, pending leave), rendered at `GET /metrics.prom`
//! (`metrics_path: /metrics.prom`).

use std::sync::OnceLock;

use std::collections::BTreeMap;

use jiff::Timestamp;
use prometheus::{Counter, Encoder, IntGauge, IntGaugeVec, Opts, Registry, TextEncoder};

/// Content type for the Prometheus text-exposition format.
pub const CONTENT_TYPE: &str = "text/plain; version=0.0.4";

/// Process-wide registry and the WPM metric handles.
pub struct Metrics {
    /// The underlying registry.
    pub registry: Registry,
    /// Workers hired, from an application or created directly.
    pub worker_hired_total: Counter,
    /// Workers activated (`onboarding → active`).
    pub worker_activated_total: Counter,
    /// Workers terminated.
    pub worker_terminated_total: Counter,
    /// Leave requests decided (approved + rejected).
    pub leave_decided_total: Counter,
    /// Payroll runs calculated.
    pub payroll_calculated_total: Counter,
    /// Live gauge: active workers.
    pub workers_active: IntGauge,
    /// Live gauge: open requisitions.
    pub requisitions_open: IntGauge,
    /// Live gauge: leave requests awaiting decision.
    pub leave_pending: IntGauge,
    /// Live gauge: seconds the oldest expired idempotency replay row has waited past its keep period (WPM-T669, WPM-R132).
    pub idempotency_cleanup_lag_seconds: IntGauge,
}

/// The names of the gauges counted when they are read.
const GAUGES: [&str; 4] = [
    "workers_active",
    "requisitions_open",
    "leave_pending",
    "idempotency_cleanup_lag_seconds",
];

/// The workforce as the database counts it at one moment, for the gauges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Live {
    /// Workers whose status is `active`.
    pub workers_active: i64,
    /// Requisitions that are hiring (`open`, `interviewing`, `evaluating`, `offer`, or `accepted`).
    pub requisitions_open: i64,
    /// Leave requests awaiting a decision.
    pub leave_pending: i64,
    /// Seconds the oldest expired idempotency replay row has waited past its keep period (0 when none is expired).
    pub idempotency_cleanup_lag_seconds: i64,
}

/// One series for each scheduled job that has ever succeeded: when it last did. Built for each scrape, so a job no longer recorded
/// has no series. Nothing when there is none to show.
fn job_families(jobs: &BTreeMap<String, Timestamp>) -> Vec<prometheus::proto::MetricFamily> {
    let options = Opts::new(
        "scheduled_job_last_success_timestamp_seconds",
        "When each scheduled job last succeeded, in Unix seconds.",
    );
    let registry = Registry::new();
    let Ok(gauge) = IntGaugeVec::new(options, &["job"]) else {
        return Vec::new();
    };
    if jobs.is_empty() || registry.register(boxed(gauge.clone())).is_err() {
        return Vec::new();
    }
    for (job, at) in jobs {
        gauge.with_label_values(&[job]).set(at.as_second());
    }
    registry.gather()
}

/// A collector as the registry takes it.
fn boxed(
    collector: impl prometheus::core::Collector + 'static,
) -> Box<dyn prometheus::core::Collector> {
    Box::new(collector)
}

impl Metrics {
    /// Construct the metric set into a fresh registry. The `.expect`s
    /// are infallible: static opts, empty registry.
    #[expect(
        clippy::expect_used,
        reason = "static names and options on an empty registry; built once at start-up, before any request, and a unit test builds it"
    )]
    fn new() -> Self {
        let registry = Registry::new();
        let counter = |name: &str, help: &str| {
            Counter::with_opts(Opts::new(name, help)).expect("static counter opts are always valid")
        };
        let gauge = |name: &str, help: &str| {
            IntGauge::with_opts(Opts::new(name, help)).expect("static gauge opts are always valid")
        };
        let worker_hired_total = counter("worker_hired_total", "Total workers hired.");
        let worker_activated_total = counter("worker_activated_total", "Total workers activated.");
        let worker_terminated_total =
            counter("worker_terminated_total", "Total workers terminated.");
        let leave_decided_total = counter("leave_decided_total", "Total leave requests decided.");
        let payroll_calculated_total =
            counter("payroll_calculated_total", "Total payroll runs calculated.");
        let workers_active = gauge("workers_active", "Workers currently active.");
        let requisitions_open = gauge(
            "requisitions_open",
            "Requisitions open, interviewing or at offer.",
        );
        let leave_pending = gauge("leave_pending", "Leave requests awaiting decision.");
        let idempotency_cleanup_lag_seconds = gauge(
            "idempotency_cleanup_lag_seconds",
            "Seconds the oldest expired idempotency replay copy has waited past its keep period (0 when none is expired).",
        );
        for collector in [
            boxed(worker_hired_total.clone()),
            boxed(worker_activated_total.clone()),
            boxed(worker_terminated_total.clone()),
            boxed(leave_decided_total.clone()),
            boxed(payroll_calculated_total.clone()),
            boxed(workers_active.clone()),
            boxed(requisitions_open.clone()),
            boxed(leave_pending.clone()),
            boxed(idempotency_cleanup_lag_seconds.clone()),
        ] {
            registry
                .register(collector)
                .expect("registering a freshly-constructed collector cannot fail");
        }
        Self {
            registry,
            worker_hired_total,
            worker_activated_total,
            worker_terminated_total,
            leave_decided_total,
            payroll_calculated_total,
            workers_active,
            requisitions_open,
            leave_pending,
            idempotency_cleanup_lag_seconds,
        }
    }

    /// The process-wide metrics, initialised on first access.
    #[must_use]
    pub fn global() -> &'static Self {
        static METRICS: OnceLock<Metrics> = OnceLock::new();
        METRICS.get_or_init(Self::new)
    }

    /// Render the registry in Prometheus text-exposition format, with the workforce gauges as `live` counts them. With no count (the
    /// database did not answer) the gauges are left out: a figure that could not be read is absent, never 0 or the last one.
    ///
    /// The text encoder writes into a `Vec` and produces UTF-8, so neither fallback is taken in practice; a failure
    /// gives an empty or lossy page rather than a panic.
    #[must_use]
    pub fn render(&self, live: Option<Live>, jobs: &BTreeMap<String, Timestamp>) -> String {
        if let Some(live) = live {
            self.workers_active.set(live.workers_active);
            self.requisitions_open.set(live.requisitions_open);
            self.leave_pending.set(live.leave_pending);
            self.idempotency_cleanup_lag_seconds
                .set(live.idempotency_cleanup_lag_seconds);
        }
        let mut families = self.registry.gather();
        if live.is_none() {
            families.retain(|family| !GAUGES.contains(&family.name()));
        }
        families.extend(job_families(jobs));
        let encoder = TextEncoder::new();
        let mut buf = Vec::new();
        if encoder.encode(&families, &mut buf).is_err() {
            buf.clear();
        }
        String::from_utf8_lossy(&buf).into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Counters and gauges register and render in valid exposition
    /// format.
    #[test]
    fn render_yields_valid_prometheus_text() {
        let m = Metrics::global();
        m.worker_hired_total.inc();
        let jobs = BTreeMap::from([(
            "webhook_deliver".to_string(),
            Timestamp::from_second(1_800_000_000).unwrap(),
        )]);
        let live = Live {
            workers_active: 42,
            requisitions_open: 7,
            leave_pending: 0,
            idempotency_cleanup_lag_seconds: 120,
        };
        let body = m.render(Some(live), &jobs);
        assert!(body.contains(
            "scheduled_job_last_success_timestamp_seconds{job=\"webhook_deliver\"} 1800000000"
        ));
        assert!(body.contains("# TYPE worker_hired_total counter"));
        assert!(body.contains("# TYPE workers_active gauge"));
        assert!(body.contains("workers_active 42"));
        assert!(body.contains("requisitions_open 7"));
        assert!(body.contains("leave_pending 0"));
        assert!(body.contains("idempotency_cleanup_lag_seconds 120"));
        // Not counted: absent, neither 0 nor the last figure. The counters stay.
        let body = m.render(None, &BTreeMap::new());
        assert!(!body.contains("scheduled_job"));
        for gauge in GAUGES {
            assert!(!body.contains(gauge), "{gauge}");
        }
        assert!(body.contains("worker_hired_total"));
    }
}
