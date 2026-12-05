//! Tests of the cache and the cadence, with no database: Go's
//! `checkpoint_due_test.go`, and the cache's rules of
//! `persisted_watermark.go` with a load the test controls.

use std::sync::Mutex as StdMutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use gotoes::Seq;
use tokio::sync::oneshot;

use super::{
    CHECKPOINT_INTERVAL, CHECKPOINT_MAX_AGE, Cached, PersistedWatermark, WATERMARK_REFRESH,
};
use crate::fixture_tests::seq;

/// How long a test waits for something that should happen at once. The
/// cache takes microseconds; 2 s is far above that and below the 10 s
/// after which nextest kills a test.
const WAIT: Duration = Duration::from_secs(2);

/// A cache that last saw the persisted watermark rise, or first checked,
/// at `checked_at`. Go's tests set `store.persisted.checkedAt`.
fn checked_at(checked_at: Option<Instant>) -> PersistedWatermark {
    let watermark = PersistedWatermark::default();
    *watermark.state() = Cached {
        checked_at,
        ..Cached::default()
    };
    watermark
}

/// A clock the test moves: a start, and how far past it the time is.
struct TestClock {
    start: Instant,
    past: StdMutex<Duration>,
}

impl TestClock {
    fn new() -> Self {
        Self {
            start: Instant::now(),
            past: StdMutex::new(Duration::ZERO),
        }
    }

    fn now(&self) -> Instant {
        self.start + *self.past.lock().expect("the clock's lock")
    }

    fn advance(&self, by: Duration) {
        *self.past.lock().expect("the clock's lock") += by;
    }
}

/// A load that counts its calls and returns `value`.
fn counted(
    calls: &AtomicUsize,
    value: Option<Seq>,
) -> std::future::Ready<Result<Option<Seq>, String>> {
    calls.fetch_add(1, Ordering::SeqCst);
    std::future::ready(Ok(value))
}

// Go: TestCheckpointDue (checkpoint_due_test.go), its six cases, with the
// persisted watermark at 100.
#[test]
fn checkpoint_due() {
    let start = Instant::now();
    let at = |seconds: u64| start + Duration::from_secs(seconds);
    for (name, checked, proven, now, due) in CHECKPOINT_DUE_CASES {
        let watermark = checked_at(checked.map(at));

        let answer = watermark.checkpoint_due(seq(proven), Some(seq(100)), at(now));

        assert_eq!(answer, due, "{name}");
    }
}

/// Go's cases: the name, when the store last checked (seconds from the
/// start, or never), the proven watermark, the time of the check, and
/// whether a checkpoint is due over 100.
const CHECKPOINT_DUE_CASES: [(&str, Option<u64>, i64, u64, bool); 6] = [
    (
        "a checkpoint interval past, first check",
        None,
        1100,
        0,
        true,
    ),
    ("moved, first check", None, 102, 0, false),
    (
        "moved, under a minute since the last",
        Some(0),
        102,
        59,
        false,
    ),
    ("moved, a minute since the last", Some(0), 102, 60, true),
    (
        "moved by the checkpoint row alone, a minute since the last",
        Some(0),
        101,
        60,
        false,
    ),
    (
        "not moved, a minute since the last",
        Some(0),
        100,
        60,
        false,
    ),
];

// Go: TestCheckpointDue_GivenTheFirstCheck_ThenTheMinuteCountsFromIt.
#[test]
fn given_the_first_check_then_the_minute_counts_from_it() {
    let start = Instant::now();
    let watermark = PersistedWatermark::default();

    let first = watermark.checkpoint_due(seq(102), Some(seq(100)), start);
    let later = watermark.checkpoint_due(seq(102), Some(seq(100)), start + CHECKPOINT_MAX_AGE);

    assert!(!first);
    assert!(later);
}

// Go: TestCheckpointDue_GivenAnotherStoresCheckpointSeen_ThenTheMinuteCountsFromIt.
#[test]
fn given_another_stores_checkpoint_seen_then_the_minute_counts_from_it() {
    let start = Instant::now();
    let watermark = checked_at(Some(start));
    watermark.raise(Some(seq(100)), start);
    let rise = start + Duration::from_secs(50);
    watermark.raise(Some(seq(110)), rise);

    let at_starts_minute =
        watermark.checkpoint_due(seq(112), Some(seq(110)), start + CHECKPOINT_MAX_AGE);
    let at_rises_minute =
        watermark.checkpoint_due(seq(112), Some(seq(110)), rise + CHECKPOINT_MAX_AGE);

    assert!(!at_starts_minute);
    assert!(at_rises_minute);
}

// Go's constants and the reasons Go gives for them.
#[test]
fn the_cadence_is_gos() {
    assert_eq!(CHECKPOINT_INTERVAL, 1000);
    assert_eq!(CHECKPOINT_MAX_AGE, Duration::from_mins(1));
    assert_eq!(WATERMARK_REFRESH, Duration::from_secs(1));
}

// Go: checkpointDue's first rule, at its edge: exactly an interval past is
// due, one less is not, whether or not a check came before; with no
// persisted watermark the interval counts from 0.
#[test]
fn an_interval_past_is_due_and_one_less_is_not() {
    let start = Instant::now();
    for checked in [None, Some(start)] {
        let watermark = checked_at(checked);
        assert!(watermark.checkpoint_due(seq(1100), Some(seq(100)), start));
        assert!(!checked_at(checked).checkpoint_due(seq(1099), Some(seq(100)), start));
        assert!(checked_at(checked).checkpoint_due(seq(1000), None, start));
        assert!(!checked_at(checked).checkpoint_due(seq(999), None, start));
    }
}

// Go: checkpointDue with no persisted watermark: 2 is the first watermark
// due by time, as 102 is over 100.
#[test]
fn with_no_persisted_watermark_two_is_due_by_time_and_one_is_not() {
    let start = Instant::now();
    assert!(checked_at(Some(start)).checkpoint_due(seq(2), None, start + CHECKPOINT_MAX_AGE));
    assert!(!checked_at(Some(start)).checkpoint_due(seq(1), None, start + CHECKPOINT_MAX_AGE));
}

// Go's sums are int64 and wrap: a persisted watermark within an interval
// of the largest sequence makes every check due by the interval.
#[test]
fn near_the_largest_sequence_the_sums_wrap_as_gos_do() {
    let start = Instant::now();
    let current = Some(seq(i64::MAX - 10));
    assert!(checked_at(Some(start)).checkpoint_due(seq(5), current, start));
    assert!(checked_at(None).checkpoint_due(seq(i64::MAX), Some(seq(i64::MAX)), start));
}

// Go: raiseLocked raises only upwards, and a value that does not rise
// leaves the minute where it was.
#[test]
fn a_raise_only_moves_up_and_only_a_rise_restarts_the_minute() {
    let start = Instant::now();
    let watermark = checked_at(Some(start));
    watermark.raise(Some(seq(10)), start);
    let later = start + Duration::from_secs(30);

    watermark.raise(Some(seq(5)), later);
    watermark.raise(Some(seq(10)), later);
    watermark.raise(None, later);

    assert_eq!(watermark.cached(), Some(seq(10)));
    assert!(watermark.checkpoint_due(seq(12), Some(seq(10)), start + CHECKPOINT_MAX_AGE));
}

#[test]
fn a_new_cache_holds_no_watermark() {
    assert_eq!(PersistedWatermark::default().cached(), None);
}

// Go: persistedWatermarkValue uses the value it loaded for
// watermarkRefresh, then loads again.
#[tokio::test]
async fn a_loaded_value_is_used_for_a_second_and_then_loaded_again() {
    let (clock, calls) = (TestClock::new(), AtomicUsize::new(0));
    let watermark = PersistedWatermark::default();
    let now = || clock.now();

    let first = watermark
        .value(&now, || counted(&calls, Some(seq(7))))
        .await;
    clock.advance(Duration::from_millis(999));
    let within = watermark
        .value(&now, || counted(&calls, Some(seq(9))))
        .await;
    let calls_within = calls.load(Ordering::SeqCst);
    clock.advance(Duration::from_millis(1));
    let after = watermark
        .value(&now, || counted(&calls, Some(seq(9))))
        .await;

    assert_eq!(first, Ok(Some(seq(7))));
    assert_eq!(within, Ok(Some(seq(7))));
    assert_eq!(calls_within, 1);
    assert_eq!(after, Ok(Some(seq(9))));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(watermark.cached(), Some(seq(9)));
}

// Go: loadAndCache raises the value, so a load lower than a checkpoint the
// store recorded leaves the higher; and a load of none is none.
#[tokio::test]
async fn a_load_below_the_cached_value_returns_the_cached_value() {
    let (clock, calls) = (TestClock::new(), AtomicUsize::new(0));
    let watermark = PersistedWatermark::default();
    let now = || clock.now();

    let none = watermark.value(&now, || counted(&calls, None)).await;
    watermark.raise(Some(seq(20)), clock.now());
    clock.advance(WATERMARK_REFRESH);
    let lower = watermark
        .value(&now, || counted(&calls, Some(seq(5))))
        .await;

    assert_eq!(none, Ok(None));
    assert_eq!(lower, Ok(Some(seq(20))));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

// Go: a failed load is returned and not cached; the next call loads.
#[tokio::test]
async fn a_failed_load_is_returned_and_the_next_call_loads_again() {
    let (clock, calls) = (TestClock::new(), AtomicUsize::new(0));
    let watermark = PersistedWatermark::default();
    let now = || clock.now();

    let failed = watermark
        .value(&now, || async {
            Err::<Option<Seq>, _>("refused".to_owned())
        })
        .await;
    let next = watermark
        .value(&now, || counted(&calls, Some(seq(3))))
        .await;

    assert_eq!(failed, Err("refused".to_owned()));
    assert_eq!(next, Ok(Some(seq(3))));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

// Go: one caller loads and the others wait for its load, then use what it
// loaded.
#[tokio::test]
async fn a_caller_during_another_load_waits_for_it_and_does_not_load() {
    let (clock, calls) = (TestClock::new(), AtomicUsize::new(0));
    let watermark = PersistedWatermark::default();
    let now = || clock.now();
    let (release, released) = oneshot::channel::<()>();
    let first = watermark.value(&now, || async {
        released.await.expect("the test releases the load");
        counted(&calls, Some(seq(11))).await
    });
    let second = async {
        tokio::task::yield_now().await;
        let value = watermark
            .value(&now, || counted(&calls, Some(seq(99))))
            .await;
        (value, calls.load(Ordering::SeqCst))
    };
    let releasing = async {
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
        release.send(()).expect("the load waits");
    };

    let (first, (second, calls_seen), ()) =
        tokio::time::timeout(WAIT, async { tokio::join!(first, second, releasing) })
            .await
            .expect("the loads end");

    assert_eq!(first, Ok(Some(seq(11))));
    assert_eq!(second, Ok(Some(seq(11))));
    assert_eq!(calls_seen, 1, "the second caller used the first's load");
}

// Go: TestWatermark_GivenTheFirstLoadIsBlocked_WhenAnotherReaderStartsWithAShortDeadline_ThenItReturnsAtItsDeadline
// (watermark_robustness_test.go), on the cache: a caller waiting for a
// load that does not end returns at its own deadline.
#[tokio::test]
async fn a_caller_waiting_for_a_blocked_load_returns_at_its_own_deadline() {
    let clock = TestClock::new();
    let watermark = PersistedWatermark::default();
    let now = || clock.now();
    let blocked = watermark.value(&now, || {
        std::future::pending::<Result<Option<Seq>, String>>()
    });
    let short = Duration::from_millis(200);
    let second = async {
        tokio::task::yield_now().await;
        let started = Instant::now();
        let waited = tokio::time::timeout(
            short,
            watermark.value(&now, || {
                std::future::pending::<Result<Option<Seq>, String>>()
            }),
        )
        .await;
        (waited.is_err(), started.elapsed())
    };

    let outcome = tokio::time::timeout(WAIT, async {
        tokio::select! {
            _ = blocked => None,
            second = second => Some(second),
        }
    })
    .await
    .expect("the second caller returned within its deadline and the test's");

    let (timed_out, elapsed) = outcome.expect("the blocked load never ends");
    assert!(timed_out);
    assert!(elapsed < Duration::from_secs(1), "{elapsed:?}");
}

// A load whose future is dropped releases the cache: the next caller
// loads, as a Go waiter looks again when the loader's context ends.
#[tokio::test]
async fn a_dropped_load_lets_the_next_caller_load() {
    let (clock, calls) = (TestClock::new(), AtomicUsize::new(0));
    let watermark = PersistedWatermark::default();
    let now = || clock.now();

    let dropped = tokio::time::timeout(
        Duration::from_millis(10),
        watermark.value(&now, || {
            std::future::pending::<Result<Option<Seq>, String>>()
        }),
    )
    .await;
    let next = tokio::time::timeout(
        WAIT,
        watermark.value(&now, || counted(&calls, Some(seq(4)))),
    )
    .await
    .expect("the next caller is not held by the dropped load");

    assert!(dropped.is_err());
    assert_eq!(next, Ok(Some(seq(4))));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

// Go: checkpointDue returns at once when the proven watermark is an
// interval past, before it sets the time the minute counts from; so a
// check due by the interval does not start the minute.
#[test]
fn a_check_due_by_the_interval_does_not_start_the_minute() {
    let start = Instant::now();
    let watermark = PersistedWatermark::default();

    let by_interval = watermark.checkpoint_due(seq(1100), Some(seq(100)), start);
    let a_minute_later =
        watermark.checkpoint_due(seq(102), Some(seq(100)), start + CHECKPOINT_MAX_AGE);

    assert!(by_interval);
    assert!(!a_minute_later, "the later check is the first by time");
}

// Go: loadAndCache sets loadedAt after the load ends, so a slow load is
// not stale when it returns.
#[tokio::test]
async fn the_second_counts_from_the_end_of_the_load() {
    let (clock, calls) = (TestClock::new(), AtomicUsize::new(0));
    let watermark = PersistedWatermark::default();
    let now = || clock.now();

    let slow = watermark
        .value(&now, || {
            clock.advance(Duration::from_millis(800));
            counted(&calls, Some(seq(1)))
        })
        .await;
    clock.advance(Duration::from_millis(500));
    let later = watermark
        .value(&now, || counted(&calls, Some(seq(2))))
        .await;

    assert_eq!(slow, Ok(Some(seq(1))));
    assert_eq!(later, Ok(Some(seq(1))));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}
