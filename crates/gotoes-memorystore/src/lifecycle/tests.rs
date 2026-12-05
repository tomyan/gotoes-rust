//! Starting and closing the store, its erasure loop, and its health. Go:
//! `memorystore/erase_expired_sweep_test.go` and
//! `memorystore/health_test.go`, and the start's refusal outside a Tokio
//! runtime. The cases of Go's contract suites run from `tests/contracts.rs`,
//! through `gotoes-testkit`.

use std::task::Poll;
use std::time::Duration;

use gotoes::{
    Clock, ErasureConfig, EventParams, EventStore, HealthReporter, HealthState, Seq, Start,
};
use time::macros::datetime;

use super::{EXPIRED_ERASURE_INTERVAL, next_due};
use crate::fixture_tests::{Now, live_from, quote_received, ready, stored_ids};
use crate::{Error, MemoryStore, StartError};
use gotoes_testkit::ManualClock;

/// Go's `requireLiveRefused`: a live read's first two items are `refusal`.
fn assert_live_refused(store: &MemoryStore, start: &Start, refusal: &Error) {
    let mut stream = live_from(store, Vec::new(), start.clone());
    for read in 0..2 {
        match ready(&mut stream) {
            Poll::Ready(Some(Err(error))) => assert_eq!(&error, refusal, "{start:?}, read {read}"),
            other => panic!("{start:?}, read {read}: {other:?}"),
        }
    }
}

// Not in Go: start outside a Tokio runtime is refused and leaves the store unstarted.
#[test]
fn given_no_runtime_when_started_then_it_is_refused_and_the_store_is_not_started() {
    let store = MemoryStore::new();

    assert_eq!(store.start(), Err(StartError::NoRuntime));
    assert_eq!(
        StartError::NoRuntime.to_string(),
        "memorystore: start needs a Tokio runtime to run the erasure of expired events on"
    );
    assert_live_refused(&store, &Start::Beginning, &Error::StoreNotStarted);
}

// Not in Go: on a runtime without its timer, the system clock cannot wait, and start fails in the
// caller, not unseen in the erasure task, and leaves the store unstarted.
#[test]
fn given_a_runtime_without_its_timer_when_started_then_the_call_fails_and_the_store_is_not_started()
{
    let store = MemoryStore::new();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a runtime");
    let _entered = runtime.enter();

    let started = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| store.start()));

    assert!(started.is_err(), "start did not fail");
    assert_live_refused(&store, &Start::Beginning, &Error::StoreNotStarted);
}

/// Appends an event with the ID `id` that expires at `expires_at`. Go's
/// `appendExpiring`.
fn append_expiring<C: Clock + 'static>(
    store: &MemoryStore<C>,
    id: &str,
    expires_at: time::OffsetDateTime,
) -> Seq {
    store
        .add_event(
            EventParams::new("fact", id, quote_received("acme", id))
                .with_owner("o")
                .with_namespace("n")
                .with_id(id)
                .with_erasure(ErasureConfig::at(expires_at)),
        )
        .now()
        .expect("appended")
}

/// Lets the erasure loop's task run on the current-thread runtime.
async fn let_the_loop_run() {
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
}

// Go: TestErasureLoop_GivenAnEventExpiredPastTheMargin_WhenAMinutePassesAfterStart_ThenItIsRemoved,
// on a clock the test moves, where Go waits a real minute
#[tokio::test]
async fn given_an_event_expired_past_the_margin_when_a_minute_passes_after_start_then_it_is_removed()
 {
    let clock = ManualClock::default();
    let store = MemoryStore::with_clock(clock.clone());
    append_expiring(&store, "expired", clock.now() - Duration::from_mins(10));
    store.start().expect("started");
    let_the_loop_run().await;

    clock.advance(EXPIRED_ERASURE_INTERVAL.saturating_sub(Duration::from_nanos(1)));
    let_the_loop_run().await;
    assert_eq!(stored_ids(&store), ["expired"], "removed before a minute");

    clock.advance(Duration::from_nanos(1));
    let_the_loop_run().await;
    assert!(stored_ids(&store).is_empty(), "not removed at the minute");
    assert_eq!(clock.requested_sleeps()[0], EXPIRED_ERASURE_INTERVAL);
    store.close();
}

// Go: the loop runs every minute until Close (RunExpiredErasure)
#[tokio::test]
async fn given_a_started_store_when_minutes_pass_then_each_minute_removes_what_has_expired_by_then()
{
    let clock = ManualClock::default();
    let store = MemoryStore::with_clock(clock.clone());
    store.start().expect("started");
    append_expiring(&store, "second", clock.now() - Duration::from_mins(4));
    let_the_loop_run().await;

    clock.advance(EXPIRED_ERASURE_INTERVAL);
    let_the_loop_run().await;
    assert_eq!(
        stored_ids(&store),
        ["second"],
        "within the margin at the first run"
    );
    clock.advance(EXPIRED_ERASURE_INTERVAL);
    let_the_loop_run().await;

    assert!(stored_ids(&store).is_empty(), "the second run removes it");
    store.close();
}

// Go: TestErasureLoop_GivenAStoreClosedStraightAfterStart_WhenAMinutePasses_ThenNothingIsRemoved
#[tokio::test]
async fn given_a_store_closed_straight_after_start_when_a_minute_passes_then_nothing_is_removed() {
    let clock = ManualClock::default();
    let store = MemoryStore::with_clock(clock.clone());
    append_expiring(&store, "expired", clock.now() - Duration::from_mins(10));
    store.start().expect("started");
    let_the_loop_run().await;

    store.close();
    clock.advance(EXPIRED_ERASURE_INTERVAL * 2);
    let_the_loop_run().await;

    assert_eq!(stored_ids(&store), ["expired"]);
}

// Go's time.Ticker: a late run does not move the later ones, and after a run that lasts past
// whole intervals one run follows at once.
#[test]
fn given_each_lateness_then_the_next_run_is_due_as_go_s_ticker_would_tick() {
    let start = std::time::Instant::now();
    let minute = EXPIRED_ERASURE_INTERVAL;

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

// Go: TestHealth_ThenItIsOKWithNoReasonsBeforeStartWhileStartedAndAfterClose
#[tokio::test]
async fn given_a_store_before_start_while_started_and_after_close_then_its_health_is_ok_with_no_reasons()
 {
    let store = MemoryStore::new();
    let mut seen = vec![store.health()];
    store.start().expect("started");
    seen.push(store.health());
    store.close();
    seen.push(store.health());

    for health in seen {
        assert_eq!(health.state, HealthState::Ok);
        assert!(health.reasons.is_empty());
        assert_eq!(health.since, datetime!(0001-01-01 00:00 UTC));
    }
}

// Go's time.Ticker keeps its rate: a run that wakes late does not move the later ones. A wake
// 90 s after start, at the first run, is followed by a wait of 30 s, not a minute.
#[tokio::test]
async fn given_the_first_run_wakes_half_a_minute_late_then_the_next_wait_ends_at_the_second_minute()
{
    let clock = ManualClock::default();
    let store = MemoryStore::with_clock(clock.clone());
    store.start().expect("started");
    let_the_loop_run().await;

    clock.advance(EXPIRED_ERASURE_INTERVAL + EXPIRED_ERASURE_INTERVAL / 2);
    let_the_loop_run().await;

    assert_eq!(
        clock.requested_sleeps(),
        [EXPIRED_ERASURE_INTERVAL, EXPIRED_ERASURE_INTERVAL / 2]
    );
    store.close();
}

// Go: Close waits for a run in progress and none starts after it (memorystore/lifecycle.go,
// expiredErasure.stop): a run that woke as the store was closed finds it closed and removes
// nothing. The test closes the store as `close` does while the loop waits for the lifecycle lock.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_run_waking_as_the_store_is_closed_then_it_removes_nothing() {
    let clock = ManualClock::default();
    let store = MemoryStore::with_clock(clock.clone());
    append_expiring(&store, "expired", clock.now() - Duration::from_mins(10));
    store.start().expect("started");
    tokio::time::sleep(Duration::from_millis(20)).await;

    let erasure = {
        let mut lifecycle = store.shared().lifecycle();
        clock.advance(EXPIRED_ERASURE_INTERVAL);
        // Time for the woken loop to reach the lifecycle lock this test holds.
        std::thread::sleep(Duration::from_millis(50));
        lifecycle.phase = super::Phase::Closed;
        lifecycle.erasure.take().expect("the loop's task")
    };
    let ended = tokio::time::timeout(crate::fixture_tests::DEADLINE, erasure).await;

    assert!(ended.is_ok(), "the loop did not end");
    assert_eq!(stored_ids(&store), ["expired"]);
}

// Go's Start checks the state first (internal/store/lifecycle.go, Start): a second start, or a
// start after close, outside a runtime names the state, not the missing runtime
#[test]
fn given_a_started_and_then_a_closed_store_when_started_outside_a_runtime_then_the_state_is_named()
{
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("a runtime");
    let store = MemoryStore::new();
    runtime.block_on(async { store.start().expect("started") });

    assert_eq!(store.start(), Err(StartError::AlreadyStarted));
    store.close();
    assert_eq!(store.start(), Err(StartError::Closed));
}

// Go's ticker runs on the clock it is given: the loop schedules its runs by the store's clock. On
// a clock whose instant is ten minutes behind the system's, the wait after the first run is a
// minute, not the ten minutes the system's instant would give (the adversary of slice M2,
// next_due_system_instant)
#[tokio::test]
async fn given_a_clock_behind_the_system_s_when_the_first_run_ends_then_the_next_wait_is_a_minute()
{
    let clock = ManualClock::default().with_start_instant(
        std::time::Instant::now()
            .checked_sub(Duration::from_mins(10))
            .expect("an instant before the system's"),
    );
    let store = MemoryStore::with_clock(clock.clone());
    store.start().expect("started");
    let_the_loop_run().await;

    clock.advance(EXPIRED_ERASURE_INTERVAL);
    let_the_loop_run().await;

    assert_eq!(
        clock.requested_sleeps(),
        [EXPIRED_ERASURE_INTERVAL, EXPIRED_ERASURE_INTERVAL]
    );
    store.close();
}
