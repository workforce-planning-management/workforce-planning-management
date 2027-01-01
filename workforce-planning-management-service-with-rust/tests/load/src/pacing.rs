//! Pacing: a request rate as a schedule of start times, and the runner that keeps to it (WPM-T708).
//!
//! A rate is a count of request starts in a span of whole seconds. Request number k (from zero) of a steady phase is due
//! at k * span / count after the phase starts, whatever the number of workers. The workers share one counter, so the
//! rate is a property of the phase, not of each worker. A phase ends at its deadline: a worker waiting for its next
//! start never waits past it, and a request still in flight at the deadline is dropped and counted as unfinished.

use std::fmt;
use std::future::Future;
use std::num::{NonZeroU32, NonZeroUsize};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::task::JoinSet;
use tokio::time::{Instant, sleep_until, timeout_at};

const NANOS_PER_SEC: u128 = 1_000_000_000;

/// A duration from a count of nanoseconds; None when it does not fit a Duration.
pub fn duration_from_nanos(nanos: u128) -> Option<Duration> {
    let secs = u64::try_from(nanos.checked_div(NANOS_PER_SEC)?).ok()?;
    let subsec = u32::try_from(nanos.checked_rem(NANOS_PER_SEC)?).ok()?;
    Some(Duration::new(secs, subsec))
}

/// A request rate: requests request starts every per_secs seconds. Neither part can be zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rate {
    requests: NonZeroU32,
    per_secs: NonZeroU32,
    ramp: Option<Duration>,
}

impl Rate {
    /// requests starts in each second.
    pub fn per_second(requests: NonZeroU32) -> Self {
        Self {
            requests,
            per_secs: NonZeroU32::MIN,
            ramp: None,
        }
    }

    /// Half this rate, exactly: the same count over twice the span, so one per second becomes one per two seconds
    /// and never zero. None when the span no longer fits.
    pub fn halved(self) -> Option<Self> {
        let per_secs = self.per_secs.checked_mul(NonZeroU32::new(2)?)?;
        Some(Self { per_secs, ..self })
    }

    /// Increase from half to full rate over this phase (WPM-T749).
    pub fn ramping(self, duration: Duration) -> Self {
        Self {
            ramp: Some(duration),
            ..self
        }
    }

    /// When request number index (from zero) is due, measured from the start of the phase, rounded down to a
    /// nanosecond. None when the figure does not fit.
    pub fn start_offset(self, index: u64) -> Option<Duration> {
        if let Some(end) = self.ramp {
            // Find the last nanosecond with at most index starts strictly before it.
            // Returning the deadline for an out-of-window index stops the worker.
            let (mut low, mut high) = (0u128, end.as_nanos());
            while low < high {
                let middle = low.midpoint(high).max(low.checked_add(1)?);
                if self.starts_within(duration_from_nanos(middle)?)? <= index {
                    low = middle;
                } else {
                    high = middle.checked_sub(1)?;
                }
            }
            return duration_from_nanos(low);
        }
        let nanos = u128::from(index)
            .checked_mul(u128::from(self.per_secs.get()))?
            .checked_mul(NANOS_PER_SEC)?
            .checked_div(u128::from(self.requests.get()))?;
        duration_from_nanos(nanos)
    }

    /// How many requests are due strictly before window has passed: the smallest count that is at least
    /// window * requests / per_secs. None when the figure does not fit.
    pub fn starts_within(self, window: Duration) -> Option<u64> {
        let mut numerator = window
            .as_nanos()
            .checked_mul(u128::from(self.requests.get()))?;
        let mut denominator = u128::from(self.per_secs.get()).checked_mul(NANOS_PER_SEC)?;
        if let Some(end) = self.ramp {
            // Integrate rate * (1/2 + t/(2D)) from zero to t. Round only once,
            // so even a ramp at one request per second has a shared schedule.
            let duration = end.as_nanos();
            numerator =
                numerator.checked_mul(duration.checked_mul(2)?.checked_add(window.as_nanos())?)?;
            denominator = denominator.checked_mul(duration.checked_mul(4)?)?;
        }
        let rounded_up = numerator
            .checked_div(denominator)?
            .checked_add(u128::from(numerator.checked_rem(denominator)? != 0))?;
        u64::try_from(rounded_up).ok()
    }
}

impl fmt::Display for Rate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.ramp.is_some() {
            write!(f, "half to full rate of ")?;
        }
        if self.per_secs == NonZeroU32::MIN {
            write!(f, "{} per second", self.requests)
        } else {
            write!(f, "{} per {} seconds", self.requests, self.per_secs)
        }
    }
}

/// Why a job stopped the phase (for example, a result that could not be recorded).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobError(pub String);

/// What one job returns. A failed HTTP request is not a job error: it is recorded as a failed request.
pub type JobResult = Result<(), JobError>;

/// Why a phase could not be run to its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaceError {
    /// A start time or the deadline does not fit the clock.
    TimeOutOfRange,
    /// A count of requests does not fit its type.
    CountOverflow,
    /// A job reported an error.
    Job(String),
    /// A worker task panicked or was cancelled.
    WorkerFailed(String),
}

impl fmt::Display for PaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PaceError::TimeOutOfRange => {
                write!(f, "a start time or the phase deadline is out of range")
            }
            PaceError::CountOverflow => write!(f, "a request count is out of range"),
            PaceError::Job(message) => write!(f, "a request could not be recorded: {message}"),
            PaceError::WorkerFailed(message) => write!(f, "a worker task failed: {message}"),
        }
    }
}

impl std::error::Error for PaceError {}

/// What a phase did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PhaseRun {
    /// Requests started.
    pub started: u64,
    /// Requests started and still in flight at the deadline; they were dropped, so nothing is known of their result.
    pub unfinished: u64,
    /// Time the phase took: its whole window, or less when every worker stopped at its cap on requests.
    pub elapsed: Duration,
}

#[derive(Debug, Default, Clone, Copy)]
struct Tally {
    started: u64,
    unfinished: u64,
    /// The worker stopped at its cap on requests, with the schedule not yet at its end.
    capped: bool,
}

struct Schedule {
    rate: Rate,
    window: Duration,
    start: Instant,
    end: Instant,
    max_per_worker: Option<u64>,
    next: AtomicU64,
}

/// Run job at rate for window, on workers tasks. The job is given the request's number in the phase.
///
/// The rate is a ceiling on starts: when every worker is busy the schedule falls behind, and the next free worker
/// starts at once until it has caught up. PhaseRun says how many requests started, so the achieved rate is known.
pub async fn run_paced<F, Fut>(
    rate: Rate,
    window: Duration,
    workers: NonZeroUsize,
    max_per_worker: Option<u64>,
    job: F,
) -> Result<PhaseRun, PaceError>
where
    F: Fn(u64) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = JobResult> + Send + 'static,
{
    let start = Instant::now();
    let end = start.checked_add(window).ok_or(PaceError::TimeOutOfRange)?;
    let schedule = Arc::new(Schedule {
        rate,
        window,
        start,
        end,
        max_per_worker,
        next: AtomicU64::new(0),
    });
    let job = Arc::new(job);

    let mut set = JoinSet::new();
    for _ in 0..workers.get() {
        set.spawn(worker(Arc::clone(&schedule), Arc::clone(&job)));
    }

    let mut total = Tally::default();
    let mut capped_workers = 0usize;
    while let Some(joined) = set.join_next().await {
        let tally = match joined {
            Ok(Ok(tally)) => tally,
            Ok(Err(error)) => return Err(error),
            Err(error) => return Err(PaceError::WorkerFailed(error.to_string())),
        };
        if tally.capped {
            capped_workers = capped_workers
                .checked_add(1)
                .ok_or(PaceError::CountOverflow)?;
        }
        total.started = total
            .started
            .checked_add(tally.started)
            .ok_or(PaceError::CountOverflow)?;
        total.unfinished = total
            .unfinished
            .checked_add(tally.unfinished)
            .ok_or(PaceError::CountOverflow)?;
    }

    // A phase lasts its whole window, so that the starts made are over a known time: the last start is due before
    // the deadline, and the workers end when it has answered. When every worker stopped at its cap there is nothing
    // left to wait for, and the phase ends early; elapsed says so.
    if capped_workers < workers.get() {
        sleep_until(end).await;
    }

    Ok(PhaseRun {
        started: total.started,
        unfinished: total.unfinished,
        elapsed: start.elapsed(),
    })
}

async fn worker<F, Fut>(schedule: Arc<Schedule>, job: Arc<F>) -> Result<Tally, PaceError>
where
    F: Fn(u64) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = JobResult> + Send + 'static,
{
    let mut tally = Tally::default();
    loop {
        if schedule
            .max_per_worker
            .is_some_and(|max| tally.started >= max)
        {
            tally.capped = true;
            break;
        }
        // The counter is shared, so each start time is taken by one worker. It cannot wrap in practice: at a
        // million starts a second it would take more than 500,000 years.
        let index = schedule.next.fetch_add(1, Ordering::Relaxed);
        let offset = schedule
            .rate
            .start_offset(index)
            .ok_or(PaceError::TimeOutOfRange)?;
        if offset >= schedule.window {
            break;
        }
        let due = schedule
            .start
            .checked_add(offset)
            .ok_or(PaceError::TimeOutOfRange)?;
        // due is before the deadline, so this wait cannot outlast the phase.
        sleep_until(due).await;
        if Instant::now() >= schedule.end {
            break;
        }
        tally.started = tally
            .started
            .checked_add(1)
            .ok_or(PaceError::CountOverflow)?;
        match timeout_at(schedule.end, job(index)).await {
            Ok(Ok(())) => {}
            Ok(Err(JobError(message))) => return Err(PaceError::Job(message)),
            Err(_deadline) => {
                tally.unfinished = tally
                    .unfinished
                    .checked_add(1)
                    .ok_or(PaceError::CountOverflow)?;
                break;
            }
        }
    }
    Ok(tally)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    fn per_second(requests: u32) -> Rate {
        Rate::per_second(NonZeroU32::new(requests).expect("a non-zero rate"))
    }

    fn workers(count: usize) -> NonZeroUsize {
        NonZeroUsize::new(count).expect("a non-zero worker count")
    }

    #[test]
    fn start_offsets_follow_the_rate() {
        let rate = per_second(4);
        assert_eq!(rate.start_offset(0), Some(Duration::ZERO));
        assert_eq!(rate.start_offset(1), Some(Duration::from_millis(250)));
        assert_eq!(rate.start_offset(4), Some(Duration::from_secs(1)));
        assert_eq!(rate.start_offset(10), Some(Duration::from_millis(2_500)));
        // A rate that does not divide a second: rounded down to a nanosecond, never accumulating the error.
        let thirds = per_second(3);
        assert_eq!(
            thirds.start_offset(1),
            Some(Duration::from_nanos(333_333_333))
        );
        assert_eq!(thirds.start_offset(3), Some(Duration::from_secs(1)));
        assert_eq!(thirds.start_offset(300), Some(Duration::from_secs(100)));
    }

    #[test]
    fn half_of_one_per_second_is_one_per_two_seconds_not_zero() {
        let half = per_second(1).halved().expect("half of one per second");
        assert_eq!(half.start_offset(0), Some(Duration::ZERO));
        assert_eq!(half.start_offset(1), Some(Duration::from_secs(2)));
        assert_eq!(half.start_offset(2), Some(Duration::from_secs(4)));
        assert_eq!(half.starts_within(Duration::from_secs(10)), Some(5));
        assert_eq!(half.to_string(), "1 per 2 seconds");
        assert_eq!(per_second(1).to_string(), "1 per second");
        // An odd rate halves exactly too: 5 per second becomes 5 per 2 seconds, so 25 in 10 seconds.
        let odd = per_second(5).halved().expect("half of five per second");
        assert_eq!(odd.starts_within(Duration::from_secs(10)), Some(25));
    }

    #[test]
    fn halving_reports_a_span_that_no_longer_fits() {
        let mut rate = per_second(1);
        for _ in 0..31 {
            rate = rate.halved().expect("the span still fits");
        }
        assert_eq!(rate.halved(), None);
    }

    #[test]
    fn starts_within_counts_the_offsets_before_the_window_ends() {
        let cases = [
            (per_second(1), Duration::from_secs(10), 10),
            (per_second(100), Duration::from_secs(60), 6_000),
            (per_second(3), Duration::from_secs(1), 3),
            (per_second(3), Duration::from_millis(1_001), 4),
            (per_second(7), Duration::ZERO, 0),
            (per_second(1), Duration::from_nanos(1), 1),
        ];
        for (rate, window, expected) in cases {
            assert_eq!(
                rate.starts_within(window),
                Some(expected),
                "{rate} over {window:?}"
            );
            // The count agrees with the offsets: the last counted start is inside the window, the next is not.
            if expected > 0 {
                assert!(rate.start_offset(expected - 1).expect("an offset") < window);
            }
            assert!(rate.start_offset(expected).expect("an offset") >= window);
        }
    }

    #[test]
    fn out_of_range_figures_are_none() {
        assert_eq!(duration_from_nanos(u128::MAX), None);
        assert_eq!(per_second(u32::MAX).starts_within(Duration::MAX), None);
        assert_eq!(
            duration_from_nanos(1_500_000_000),
            Some(Duration::from_millis(1_500))
        );
    }

    /// Run a phase whose job takes latency and return the phase result with each start time, sorted.
    #[expect(
        clippy::disallowed_methods,
        reason = "WPM-D240: the clock is paused (start_paused), so this sleep advances virtual time to stand for a request's latency; nothing waits on a real clock"
    )]
    async fn observed(
        rate: Rate,
        window: Duration,
        worker_count: usize,
        max_per_worker: Option<u64>,
        latency: Duration,
    ) -> (PhaseRun, Vec<Duration>) {
        let starts = Arc::new(Mutex::new(Vec::new()));
        let begun = Instant::now();
        let recorder = Arc::clone(&starts);
        let run = run_paced(
            rate,
            window,
            workers(worker_count),
            max_per_worker,
            move |_index| {
                let recorder = Arc::clone(&recorder);
                async move {
                    recorder
                        .lock()
                        .expect("the start list")
                        .push(begun.elapsed());
                    tokio::time::sleep(latency).await;
                    Ok(())
                }
            },
        )
        .await
        .expect("the phase runs");
        let mut starts = starts.lock().expect("the start list").clone();
        starts.sort();
        (run, starts)
    }

    #[tokio::test(start_paused = true)]
    async fn four_workers_share_one_accelerating_schedule() {
        let window = Duration::from_secs(4);
        let (run, starts) = observed(
            per_second(16).ramping(window),
            window,
            4,
            None,
            Duration::from_millis(5),
        )
        .await;
        assert_eq!((run.started, run.unfinished), (48, 0));
        for (second, expected) in [9, 11, 13, 15].into_iter().enumerate() {
            assert_eq!(
                starts
                    .iter()
                    .filter(|t| t.as_secs() == second as u64)
                    .count(),
                expected
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn one_per_second_halved_for_warm_up_finishes_on_schedule() {
        let rate = per_second(1).halved().expect("half of one per second");
        let (run, starts) = observed(
            rate,
            Duration::from_secs(10),
            4,
            None,
            Duration::from_millis(20),
        )
        .await;
        let expected: Vec<Duration> = [0, 2, 4, 6, 8]
            .into_iter()
            .map(Duration::from_secs)
            .collect();
        assert_eq!(starts, expected);
        assert_eq!(run.started, 5);
        assert_eq!(run.unfinished, 0);
        assert_eq!(run.elapsed, Duration::from_secs(10));
    }

    #[tokio::test(start_paused = true)]
    async fn starts_over_a_known_interval_match_the_rate_whatever_the_worker_count() {
        for worker_count in [1, 4, 16] {
            let (run, starts) = observed(
                per_second(10),
                Duration::from_secs(3),
                worker_count,
                None,
                Duration::from_millis(5),
            )
            .await;
            let expected: Vec<Duration> = (0..30).map(|k| Duration::from_millis(k * 100)).collect();
            assert_eq!(starts, expected, "{worker_count} workers");
            assert_eq!(run.started, 30);
            assert_eq!(run.unfinished, 0);
            assert_eq!(run.elapsed, Duration::from_secs(3));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_job_that_never_answers_is_cut_off_at_the_deadline() {
        let run = run_paced(
            per_second(1),
            Duration::from_secs(5),
            workers(2),
            None,
            |_index| std::future::pending::<JobResult>(),
        )
        .await
        .expect("the phase ends");
        assert_eq!(run.started, 2);
        assert_eq!(run.unfinished, 2);
        assert_eq!(run.elapsed, Duration::from_secs(5));
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_service_lowers_the_achieved_rate_and_does_not_start_at_the_deadline() {
        // One worker, each request takes 4 s, 1 per second asked for 10 s: starts at 0, 4 and 8 s; the third is
        // still in flight at 10 s.
        let (run, starts) = observed(
            per_second(1),
            Duration::from_secs(10),
            1,
            None,
            Duration::from_secs(4),
        )
        .await;
        let expected: Vec<Duration> = [0, 4, 8].into_iter().map(Duration::from_secs).collect();
        assert_eq!(starts, expected);
        assert_eq!(run.started, 3);
        assert_eq!(run.unfinished, 1);
        assert_eq!(run.elapsed, Duration::from_secs(10));
    }

    #[tokio::test(start_paused = true)]
    async fn the_cap_on_requests_per_worker_holds() {
        let (run, starts) = observed(
            per_second(10),
            Duration::from_secs(10),
            2,
            Some(3),
            Duration::from_millis(1),
        )
        .await;
        assert_eq!(run.started, 6);
        assert_eq!(starts.len(), 6);
        // Both workers stopped at their cap, so the phase does not sit out the rest of its window.
        assert!(run.elapsed < Duration::from_secs(1), "{:?}", run.elapsed);
    }

    #[tokio::test(start_paused = true)]
    async fn a_job_error_stops_the_phase() {
        let result = run_paced(
            per_second(10),
            Duration::from_secs(10),
            workers(2),
            None,
            |index| async move {
                if index == 3 {
                    Err(JobError("no room".to_string()))
                } else {
                    Ok(())
                }
            },
        )
        .await;
        assert_eq!(result, Err(PaceError::Job("no room".to_string())));
    }
}
