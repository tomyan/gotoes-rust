//! The lifecycle and its erasure loop, on a store the test makes: its
//! phases, its refusals, and when the loop runs. Go:
//! `internal/store/lifecycle.go` (`Lifecycle`) and `RunExpiredErasure`
//! (`internal/store/erase_expired.go`); the cases on a store are the
//! stores' own `lifecycle/tests.rs`, from
//! `memorystore/erase_expired_sweep_test.go`.

use std::convert::Infallible;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use gotoes::Clock;
use gotoes::expired_erasure::INTERVAL;
use gotoes_testkit::ManualClock;
use time::OffsetDateTime;

use super::{Phase, next_due};
use crate::{EraseExpired, Error, Lifecycle, StartError};

/// The deadline for a loop's task to end once it may: far more than a
/// task on an idle runtime takes, and short enough to fail the test fast.
const DEADLINE: Duration = Duration::from_secs(5);

/// A store the test makes: a clock it moves, a lifecycle it can reach
/// after the store is dropped, and the time of each run of the erasure.
struct Fake {
    clock: ManualClock,
    lifecycle: Arc<Mutex<Lifecycle>>,
    runs: Arc<Mutex<Vec<OffsetDateTime>>>,
    /// How long each run takes on the clock, first run first; a run past
    /// the list takes no time.
    lasting: Mutex<Vec<Duration>>,
}

impl Fake {
    fn new(clock: &ManualClock) -> Arc<Self> {
        Self::lasting(clock, Vec::new())
    }

    /// A store whose runs take `lasting` on the clock, first run first.
    fn lasting(clock: &ManualClock, mut lasting: Vec<Duration>) -> Arc<Self> {
        lasting.reverse();
        Arc::new(Self {
            clock: clock.clone(),
            lifecycle: Arc::default(),
            runs: Arc::default(),
            lasting: Mutex::new(lasting),
        })
    }

    fn runs(&self) -> Vec<OffsetDateTime> {
        self.runs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl EraseExpired for Fake {
    type Clock = ManualClock;

    fn clock(&self) -> &ManualClock {
        &self.clock
    }

    fn lifecycle(&self) -> MutexGuard<'_, Lifecycle> {
        self.lifecycle
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn erase_expired(&self, now: OffsetDateTime) {
        self.runs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(now);
        let lasting = self
            .lasting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop();
        if let Some(lasting) = lasting {
            self.clock.advance(lasting);
        }
    }
}

/// Starts `store`'s lifecycle.
fn start(store: &Arc<Fake>) -> Result<(), StartError> {
    store.lifecycle().start(store)
}

/// `lifecycle`'s answer to a live query.
fn live(lifecycle: &Lifecycle) -> Result<(), Error> {
    lifecycle.ensure_live::<Infallible>()
}

/// Lets the erasure loop's task run on the current-thread runtime.
async fn let_the_loop_run() {
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
}

// Go: TestLifecycle_GivenANewLifecycle_WhenAStreamIsTracked_ThenItIsRefusedAsNotStarted
// and TestLifecycle_GivenAClosedLifecycle_WhenAStreamIsTracked_ThenItIsRefusedAsClosedAndNotClosedByClose
// (internal/store/lifecycle_test.go): Lifecycle.LiveRefusal, before Start,
// while started and after Close. A refused stream is never registered
// (each store's `live` asks before it registers), so Go's check that Close
// does not close it has no Rust form.
#[tokio::test]
async fn given_each_phase_then_a_live_query_is_refused_unless_started() {
    let store = Fake::new(&ManualClock::default());
    assert_eq!(live(&store.lifecycle()), Err(Error::StoreNotStarted));

    start(&store).expect("started");
    assert_eq!(live(&store.lifecycle()), Ok(()));

    store.lifecycle().close();
    assert_eq!(live(&store.lifecycle()), Err(Error::StoreClosed));
}

// Not in Go: start outside a Tokio runtime is refused and leaves the
// lifecycle new, so that it can be started on a runtime.
#[test]
fn given_no_runtime_when_started_then_it_is_refused_and_the_lifecycle_is_new() {
    let store = Fake::new(&ManualClock::default());

    assert_eq!(start(&store), Err(StartError::NoRuntime));
    assert_eq!(store.lifecycle().phase, Phase::New);
    assert!(store.lifecycle().erasure.is_none());

    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a runtime");
    runtime.block_on(async { start(&store) }).expect("started");
    assert_eq!(store.lifecycle().phase, Phase::Started);
}

// Go: TestLifecycle_GivenAStartedLifecycle_WhenStartedAgain_ThenTheErrorNamesTheState
// (internal/store/lifecycle_test.go), without Startable, which only the
// PostgreSQL store calls. Go's Start checks the state first:
// a second start, or a start after close, outside a runtime names the
// state, not the missing runtime.
#[test]
fn given_a_started_and_then_a_closed_lifecycle_when_started_again_then_the_state_is_named() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a runtime");
    let store = Fake::new(&ManualClock::default());
    runtime.block_on(async { start(&store) }).expect("started");

    assert_eq!(start(&store), Err(StartError::AlreadyStarted));
    assert_eq!(store.lifecycle().phase, Phase::Started);
    store.lifecycle().close();
    assert_eq!(start(&store), Err(StartError::Closed));
    assert_eq!(store.lifecycle().phase, Phase::Closed);
}

// Go: Lifecycle.Close before Start closes all the same, and a second Close
// does nothing more.
#[test]
fn given_a_new_lifecycle_when_closed_twice_then_it_is_closed() {
    let mut lifecycle = Lifecycle::default();
    lifecycle.close();
    lifecycle.close();

    assert_eq!(lifecycle.phase, Phase::Closed);
    assert_eq!(format!("{lifecycle:?}"), "Lifecycle { phase: Closed, .. }");
    assert_eq!(
        format!("{:?}", Lifecycle::default()),
        "Lifecycle { phase: New, .. }"
    );
}

// Go: RunExpiredErasure waits a whole interval before its first run, then
// runs at each interval, at the store clock's time.
#[tokio::test]
async fn given_a_started_lifecycle_when_intervals_pass_then_the_store_is_erased_at_each() {
    let clock = ManualClock::default();
    let store = Fake::new(&clock);
    start(&store).expect("started");
    let_the_loop_run().await;

    clock.advance(INTERVAL.saturating_sub(Duration::from_secs(1)));
    let_the_loop_run().await;
    assert!(store.runs().is_empty());

    clock.advance(Duration::from_secs(1));
    let_the_loop_run().await;
    let first = clock.now();
    clock.advance(INTERVAL);
    let_the_loop_run().await;

    assert_eq!(store.runs(), [first, clock.now()]);
    assert_eq!(clock.requested_sleeps(), [INTERVAL, INTERVAL, INTERVAL]);
    store.lifecycle().close();
}

// Go's time.Ticker keeps its rate: a wake 90 s after start, at the first
// run, is followed by a wait of 30 s, not a minute.
#[tokio::test]
async fn given_the_first_run_wakes_half_an_interval_late_then_the_next_wait_ends_at_the_second() {
    let clock = ManualClock::default();
    let store = Fake::new(&clock);
    start(&store).expect("started");
    let_the_loop_run().await;

    clock.advance(INTERVAL + INTERVAL / 2);
    let_the_loop_run().await;

    assert_eq!(store.runs().len(), 1);
    assert_eq!(clock.requested_sleeps(), [INTERVAL, INTERVAL / 2]);
    store.lifecycle().close();
}

// Go's time.Ticker drops the ticks a slow receiver misses: after a run
// that lasts three and a half intervals, one run follows at once, and the
// wait after it ends at the next whole interval.
#[tokio::test]
async fn given_a_run_lasting_past_whole_intervals_then_one_run_follows_at_once() {
    let clock = ManualClock::default();
    let store = Fake::lasting(&clock, vec![INTERVAL * 3 + INTERVAL / 2]);
    start(&store).expect("started");
    let_the_loop_run().await;

    clock.advance(INTERVAL);
    let_the_loop_run().await;

    assert_eq!(store.runs().len(), 2);
    assert_eq!(
        clock.requested_sleeps(),
        [INTERVAL, Duration::ZERO, INTERVAL / 2]
    );
    store.lifecycle().close();
}

// Moved from the memory store's lifecycle tests (slice M2). Go's
// time.Ticker: a late run does not move the later ones, and after a run
// that lasts past whole intervals one run follows at once.
#[test]
fn given_each_lateness_then_the_next_run_is_due_as_go_s_ticker_would_tick() {
    let start = std::time::Instant::now();
    let minute = INTERVAL;

    assert_eq!(next_due(start, start), start + minute);
    assert_eq!(next_due(start, start + minute / 2), start + minute);
    assert_eq!(next_due(start, start + minute), start + minute);
    assert_eq!(
        next_due(start, start + minute * 3 + minute / 2),
        start + minute * 3
    );
    assert_eq!(
        next_due(start + minute * 3, start + minute * 3),
        start + minute * 4
    );
}

// Go: Close stops the loop: no run after it.
#[tokio::test]
async fn given_a_closed_lifecycle_when_an_interval_passes_then_the_store_is_not_erased() {
    let clock = ManualClock::default();
    let store = Fake::new(&clock);
    start(&store).expect("started");
    let_the_loop_run().await;
    store.lifecycle().close();

    clock.advance(INTERVAL);
    let_the_loop_run().await;

    assert!(store.runs().is_empty());
    assert!(store.lifecycle().erasure.is_none());
}

// Moved from the memory store's lifecycle tests (slice M2). Go: Close
// waits for a run in progress and none starts after it
// (memorystore/lifecycle.go, expiredErasure.stop): a run that woke as the
// store was closed finds it closed and runs nothing. The test closes the
// lifecycle as `close` does while the loop waits for the lock.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_run_waking_as_the_lifecycle_is_closed_then_it_runs_nothing() {
    let clock = ManualClock::default();
    let store = Fake::new(&clock);
    start(&store).expect("started");
    tokio::time::sleep(Duration::from_millis(20)).await;

    let erasure = {
        let mut lifecycle = store.lifecycle();
        clock.advance(INTERVAL);
        // Time for the woken loop to reach the lifecycle lock this test holds.
        std::thread::sleep(Duration::from_millis(50));
        lifecycle.phase = Phase::Closed;
        lifecycle.erasure.take().expect("the loop's task")
    };
    let ended = tokio::time::timeout(DEADLINE, erasure).await;

    assert!(ended.is_ok(), "the loop did not end");
    assert!(store.runs().is_empty());
}

// Go's RunExpiredErasure ends with its store: the loop holds the store
// weakly, and ends at its next wake once the store is dropped.
#[tokio::test]
async fn given_a_dropped_store_when_an_interval_passes_then_the_loop_ends() {
    let clock = ManualClock::default();
    let store = Fake::new(&clock);
    let lifecycle = Arc::clone(&store.lifecycle);
    start(&store).expect("started");
    let_the_loop_run().await;
    drop(store);

    clock.advance(INTERVAL);
    let erasure = lifecycle
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .erasure
        .take()
        .expect("the loop's task");
    let ended = tokio::time::timeout(DEADLINE, erasure).await;

    assert!(ended.is_ok(), "the loop did not end");
    assert_eq!(clock.requested_sleeps(), [INTERVAL]);
}

// Not in Go, whose stores all run the erasure loop.
#[test]
fn given_a_live_only_lifecycle_then_it_serves_live_queries_and_has_no_loop() {
    let mut lifecycle = Lifecycle::live_only();

    assert_eq!(lifecycle.ensure_live::<Infallible>(), Ok(()));
    assert_eq!(lifecycle.phase, Phase::Started);
    assert!(lifecycle.erasure.is_none());
    let fake = Fake::new(&ManualClock::default());
    assert_eq!(lifecycle.start(&fake), Err(StartError::AlreadyStarted));
    lifecycle.close();
    assert_eq!(
        lifecycle.ensure_live::<Infallible>(),
        Err(Error::StoreClosed)
    );
}
