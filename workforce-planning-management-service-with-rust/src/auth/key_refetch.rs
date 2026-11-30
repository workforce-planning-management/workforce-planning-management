//! The bounded, shared key refetch (WPM-R300, WPM-D239).
//!
//! A token that names a `kid` the verifier does not hold may be a provider's key rollover or an attacker's guess. This gate
//! lets such a token cause **one fetch per cooldown, shared by every caller waiting**, and never more. It is pure of the
//! clock (the caller passes `now`) and of the network (the caller passes the fetch), so a test drives it with a fake of each.
//!
//! The provider fetch runs in a detached task (`tokio::spawn`) so that if the first caller disconnects or times out mid-fetch,
//! the shared fetch still finishes and updates the keys for every waiting caller instead of aborting and burning the cooldown.
//!
//! A refused refetch and a failed one look the same to the caller: it verifies again against the keys it holds, and a
//! failed fetch left those keys as they were, so the token is refused (fail closed).

use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::watch;

/// Starting values (WPM-D239): WPM's own, to be set from what a real provider's rollover looks like (WPM-T674).
pub const DEFAULT_COOLDOWN_SECS: u64 = 60;
/// The longest a refetch may take before it is given up.
pub const FETCH_TIMEOUT: Duration = Duration::from_secs(5);

struct GateState {
    /// The `now` of the last attempt, successful or not.
    last_attempt_ms: Option<u64>,
    /// While a detached fetch is running, callers wait on this receiver (never missing completion).
    in_flight: Option<watch::Receiver<bool>>,
}

/// Clears `in_flight` and wakes waiters when the detached fetch ends, even on panic.
struct ClearOnDrop {
    state: Arc<Mutex<GateState>>,
    done: watch::Sender<bool>,
}

impl Drop for ClearOnDrop {
    fn drop(&mut self) {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .in_flight = None;
        let _ = self.done.send(true);
    }
}

/// One gate per key source. Cheap to hold in a `static`.
pub struct RefetchGate {
    cooldown_ms: u64,
    state: Arc<Mutex<GateState>>,
}

impl RefetchGate {
    /// A gate that allows one fetch per `cooldown`.
    #[must_use]
    pub fn new(cooldown: Duration) -> Self {
        Self {
            cooldown_ms: u64::try_from(cooldown.as_millis()).unwrap_or(u64::MAX),
            state: Arc::new(Mutex::new(GateState {
                last_attempt_ms: None,
                in_flight: None,
            })),
        }
    }

    /// Run `fetch` unless one is already in flight (in which case wait for it) or one started less than one cooldown ago.
    /// Returns `true` when this call started the fetch.
    ///
    /// The attempt is counted when it starts, so a failing or slow provider is asked once per cooldown, not once per token.
    /// The fetch runs in a detached task so cancelling one caller never aborts the shared fetch.
    pub async fn run<N, F, Fut>(&self, now: N, fetch: F) -> bool
    where
        N: Fn() -> u64,
        F: FnOnce() -> Fut,
        Fut: Future<Output = ()> + Send + 'static,
    {
        let (started, mut rx) = {
            let mut guard = self
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(existing) = guard.in_flight.clone() {
                (false, Some(existing))
            } else {
                let at = now();
                let cooling_down = guard.last_attempt_ms.is_some_and(|previous| {
                    at.checked_sub(previous)
                        .is_none_or(|elapsed| elapsed < self.cooldown_ms)
                });
                if cooling_down {
                    (false, None)
                } else {
                    guard.last_attempt_ms = Some(at);
                    let (tx, rx) = watch::channel(false);
                    guard.in_flight = Some(rx.clone());
                    let state = Arc::clone(&self.state);
                    let fut = fetch();
                    tokio::spawn(async move {
                        let _clear = ClearOnDrop { state, done: tx };
                        fut.await;
                    });
                    (true, Some(rx))
                }
            }
        };
        if let Some(ref mut rx) = rx {
            let _ = rx.wait_for(|done| *done).await;
        }
        started
    }
}

/// Verify, and if the refusal says the key is not held, fetch (through `gate`) and verify once more. Nothing else is retried,
/// and the second answer is final: a token the fetch did not make verifiable is refused.
pub async fn verify_after_refetch<T, E, N, V, U, F, Fut>(
    gate: Option<&RefetchGate>,
    now: N,
    verify: V,
    is_unknown_key: U,
    fetch: F,
) -> Result<T, E>
where
    N: Fn() -> u64,
    V: Fn() -> Result<T, E>,
    U: Fn(&E) -> bool,
    F: FnOnce() -> Fut,
    Fut: Future<Output = ()> + Send + 'static,
{
    match verify() {
        Err(refusal) if is_unknown_key(&refusal) => {
            let Some(gate) = gate else {
                return Err(refusal);
            };
            gate.run(now, fetch).await;
            verify()
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn gate() -> RefetchGate {
        RefetchGate::new(Duration::from_secs(60))
    }

    async fn counted(gate: &RefetchGate, clock: &AtomicU64, fetches: &Arc<AtomicU64>) -> bool {
        let fetches = Arc::clone(fetches);
        gate.run(
            || clock.load(Ordering::SeqCst),
            move || async move {
                fetches.fetch_add(1, Ordering::SeqCst);
            },
        )
        .await
    }

    #[tokio::test]
    async fn the_first_unknown_kid_fetches() {
        let (clock, fetches) = (AtomicU64::new(0), Arc::new(AtomicU64::new(0)));
        assert!(counted(&gate(), &clock, &fetches).await);
        assert_eq!(fetches.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_second_inside_the_cooldown_does_not_fetch() {
        let (clock, fetches, gate) = (AtomicU64::new(1_000), Arc::new(AtomicU64::new(0)), gate());
        assert!(counted(&gate, &clock, &fetches).await);
        clock.store(60_999, Ordering::SeqCst); // one millisecond short
        assert!(!counted(&gate, &clock, &fetches).await);
        assert_eq!(fetches.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn one_cooldown_later_it_fetches_again() {
        let (clock, fetches, gate) = (AtomicU64::new(1_000), Arc::new(AtomicU64::new(0)), gate());
        assert!(counted(&gate, &clock, &fetches).await);
        clock.store(61_000, Ordering::SeqCst); // exactly one cooldown
        assert!(counted(&gate, &clock, &fetches).await);
        assert_eq!(fetches.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_thousand_random_kids_cause_one_fetch_per_cooldown() {
        let (clock, fetches, gate) = (AtomicU64::new(0), Arc::new(AtomicU64::new(0)), gate());
        for i in 0..1_000u64 {
            clock.store(i * 10, Ordering::SeqCst); // 10 s of traffic, in 10 ms steps
            counted(&gate, &clock, &fetches).await;
        }
        assert_eq!(fetches.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_failed_fetch_still_counts_against_the_cooldown() {
        // A provider that is down is asked once per cooldown, not once per token.
        let (clock, gate) = (AtomicU64::new(0), gate());
        let attempts = Arc::new(AtomicU64::new(0));
        for _ in 0..5 {
            let attempts = Arc::clone(&attempts);
            gate.run(
                || clock.load(Ordering::SeqCst),
                move || async move {
                    attempts.fetch_add(1, Ordering::SeqCst); // the fetch "failed": it changes nothing
                },
            )
            .await;
        }
        assert_eq!(attempts.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn fifty_concurrent_callers_share_one_fetch() {
        let gate = Arc::new(gate());
        let fetches = Arc::new(AtomicU64::new(0));
        let fetch_open = Arc::new(tokio::sync::Notify::new());
        let mut handles = Vec::new();
        for _ in 0..50 {
            let (gate, fetches, fetch_open) = (gate.clone(), fetches.clone(), fetch_open.clone());
            handles.push(tokio::spawn(async move {
                gate.run(
                    || 0, // the clock does not move: every caller is inside the cooldown of the first
                    move || async move {
                        fetches.fetch_add(1, Ordering::SeqCst);
                        // Hold the fetch open until the test says so, so the other callers really are waiting on it. (WPM-D240: a state, not a pause.)
                        fetch_open.notified().await;
                    },
                )
                .await
            }));
        }
        // Wait on a state: the one fetch has started.
        while fetches.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
        fetch_open.notify_one();
        let mut ran = 0;
        for handle in handles {
            if handle.await.expect("task") {
                ran += 1;
            }
        }
        assert_eq!(ran, 1);
        assert_eq!(fetches.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn cancelling_the_first_caller_does_not_abort_the_shared_fetch() {
        let fake = Fake::new(&["old"], &["old", "new"], true);
        let gate = Arc::new(gate());
        let started = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());

        let leader = {
            let (fake, gate, started, release) = (
                Arc::clone(&fake),
                Arc::clone(&gate),
                Arc::clone(&started),
                Arc::clone(&release),
            );
            tokio::spawn(async move {
                gate.run(
                    || 0,
                    move || async move {
                        started.notify_one();
                        release.notified().await;
                        fake.apply_fetch();
                    },
                )
                .await
            })
        };
        // Wait until the detached fetch is definitely running, then drop the leader request.
        started.notified().await;
        leader.abort();
        let _ = leader.await;

        // A second caller joins while the fetch is still open, then the provider answers.
        let waiter = {
            let (fake, gate) = (Arc::clone(&fake), Arc::clone(&gate));
            tokio::spawn(async move { fake.token(&gate, 0, "new").await })
        };
        release.notify_one();
        assert!(
            waiter.await.expect("waiter").is_ok(),
            "the detached fetch finished and updated the keys despite the leader disconnecting"
        );
        assert_eq!(fake.fetches.load(Ordering::SeqCst), 1);
    }

    /// A fake key source: the `kid`s the verifier holds, and a provider whose fetch adds the ones it has published.
    struct Fake {
        held: std::sync::Mutex<std::collections::HashSet<String>>,
        published: std::sync::Mutex<Vec<String>>,
        fetch_works: bool,
        fetches: AtomicU64,
    }

    impl Fake {
        fn new(held: &[&str], published: &[&str], fetch_works: bool) -> Arc<Self> {
            Arc::new(Self {
                held: std::sync::Mutex::new(held.iter().map(|k| (*k).to_string()).collect()),
                published: std::sync::Mutex::new(
                    published.iter().map(|k| (*k).to_string()).collect(),
                ),
                fetch_works,
                fetches: AtomicU64::new(0),
            })
        }

        fn verify(&self, kid: &str) -> Result<(), String> {
            if self.held.lock().expect("lock").contains(kid) {
                Ok(())
            } else {
                Err("unknown signing key".to_string())
            }
        }

        fn apply_fetch(&self) {
            self.fetches.fetch_add(1, Ordering::SeqCst);
            if self.fetch_works {
                // A good fetch replaces the set; a failed one (below) leaves it.
                *self.held.lock().expect("lock") = self
                    .published
                    .lock()
                    .expect("lock")
                    .iter()
                    .cloned()
                    .collect();
            }
        }

        async fn token(
            self: &Arc<Self>,
            gate: &RefetchGate,
            now: u64,
            kid: &str,
        ) -> Result<(), String> {
            let this = Arc::clone(self);
            verify_after_refetch(
                Some(gate),
                || now,
                || self.verify(kid),
                |refusal: &String| refusal == "unknown signing key",
                move || async move {
                    this.apply_fetch();
                },
            )
            .await
        }
    }

    #[tokio::test]
    async fn a_rollover_verifies_after_one_fetch() {
        let fake = Fake::new(&["old"], &["old", "new"], true);
        let gate = gate();
        assert!(fake.token(&gate, 0, "old").await.is_ok());
        assert_eq!(
            fake.fetches.load(Ordering::SeqCst),
            0,
            "a held key costs no fetch"
        );
        assert!(fake.token(&gate, 1, "new").await.is_ok());
        assert_eq!(fake.fetches.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_kid_the_provider_does_not_publish_is_refused_after_one_fetch() {
        let fake = Fake::new(&["old"], &["old", "new"], true);
        assert!(fake.token(&gate(), 0, "guess").await.is_err());
        assert_eq!(fake.fetches.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_failed_fetch_keeps_the_old_keys_and_refuses_the_token() {
        let fake = Fake::new(&["old"], &["old", "new"], false);
        let gate = gate();
        assert!(fake.token(&gate, 0, "new").await.is_err());
        assert_eq!(fake.fetches.load(Ordering::SeqCst), 1);
        assert!(
            fake.token(&gate, 1, "old").await.is_ok(),
            "the held key still verifies"
        );
    }

    #[tokio::test]
    async fn inside_the_cooldown_a_new_kid_is_refused_without_a_fetch() {
        let fake = Fake::new(&["old"], &["old"], true);
        let gate = gate();
        assert!(fake.token(&gate, 0, "guess").await.is_err()); // uses the one fetch
        // The provider now rolls its key.
        fake.published.lock().expect("lock").push("new".to_string());
        assert!(
            fake.token(&gate, 30_000, "new").await.is_err(),
            "the cooldown has not ended"
        );
        assert_eq!(fake.fetches.load(Ordering::SeqCst), 1);
        assert!(
            fake.token(&gate, 60_000, "new").await.is_ok(),
            "once it has, the rollover is found"
        );
        assert_eq!(fake.fetches.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_thousand_random_kids_cause_one_fetch() {
        let fake = Fake::new(&["old"], &["old"], true);
        let gate = gate();
        for i in 0..1_000u64 {
            assert!(fake.token(&gate, i, &format!("random-{i}")).await.is_err());
        }
        assert_eq!(fake.fetches.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn with_the_refetch_off_an_unknown_kid_is_just_refused() {
        let fake = Fake::new(&["old"], &["old", "new"], true);
        let this = Arc::clone(&fake);
        let refused = verify_after_refetch(
            None,
            || 0,
            || fake.verify("new"),
            |_: &String| true,
            move || async move {
                this.apply_fetch();
            },
        )
        .await;
        assert!(refused.is_err());
        assert_eq!(fake.fetches.load(Ordering::SeqCst), 0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn fifty_concurrent_tokens_with_one_unknown_kid_cause_one_fetch() {
        let fake = Fake::new(&["old"], &["old", "new"], true);
        let gate = Arc::new(gate());
        let handles: Vec<_> = (0..50)
            .map(|_| {
                let (fake, gate) = (fake.clone(), gate.clone());
                tokio::spawn(async move { fake.token(&gate, 0, "new").await })
            })
            .collect();
        for handle in handles {
            assert!(
                handle.await.expect("task").is_ok(),
                "every waiter verifies against the one fetch"
            );
        }
        assert_eq!(fake.fetches.load(Ordering::SeqCst), 1);
    }
}
