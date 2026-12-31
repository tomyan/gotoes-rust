//! Tests of the clock: the system clock, and the clock through a
//! reference and an `Arc`. Go: `timeprovider/provider_test.go`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use time::{OffsetDateTime, UtcOffset};

use gotoes::{Clock, SystemClock};
use gotoes_testkit::ManualClock;

/// How long the tests that sleep on the system clock wait at most before
/// they fail: far above the 20 ms they sleep, so that a loaded machine
/// does not fail them, and below the 10 s after which nextest kills a test.
const SLEEP_DEADLINE: Duration = Duration::from_secs(2);

// Go: TestRealProvider.
#[test]
fn given_the_system_clock_when_read_then_the_time_is_between_two_reads_of_the_system_time() {
    let before = OffsetDateTime::now_utc();
    let read = SystemClock.now();
    let after = OffsetDateTime::now_utc();

    assert!(
        before <= read && read <= after,
        "{before} <= {read} <= {after}"
    );
    assert_eq!(read.offset(), UtcOffset::UTC);
}

#[test]
fn given_the_system_clock_when_its_instant_is_read_then_it_is_between_two_reads_of_the_monotonic_time()
 {
    let before = Instant::now();
    let read = SystemClock.instant();
    let after = Instant::now();

    assert!(before <= read && read <= after);
}

// New (slice DO1, founder decision 95): no Go counterpart. On a native
// target the instant a clock returns is the standard library's own type,
// so code that names `std::time::Instant` is unchanged.
#[test]
fn given_a_native_target_when_a_clock_is_read_then_its_instant_is_the_standard_library_instant() {
    let before = std::time::Instant::now();
    let read: std::time::Instant = SystemClock.instant();

    assert!(before <= read);
    assert_eq!(
        std::any::TypeId::of::<gotoes::Instant>(),
        std::any::TypeId::of::<std::time::Instant>()
    );
}

#[tokio::test]
async fn given_the_system_clock_when_slept_then_the_sleep_ends_after_its_duration() {
    let asked = Duration::from_millis(20);
    let started = Instant::now();

    tokio::time::timeout(SLEEP_DEADLINE, SystemClock.sleep(asked))
        .await
        .expect("the sleep ended within its deadline");

    assert!(started.elapsed() >= asked);
}

#[tokio::test]
async fn given_the_system_clock_when_a_sleep_is_not_over_then_it_is_pending() {
    let sleep = SystemClock.sleep(Duration::from_mins(1));

    let ended = tokio::time::timeout(Duration::from_millis(20), sleep).await;

    assert!(ended.is_err(), "a sleep of 60 s ended within 20 ms");
}

#[test]
fn given_the_system_clock_then_it_is_the_default_and_equal_to_itself() {
    assert_eq!(<SystemClock as Default>::default(), SystemClock);
    assert_eq!(format!("{SystemClock:?}"), "SystemClock");
}

/// The two readings of a clock, through the trait.
fn readings<C: Clock>(clock: &C) -> (OffsetDateTime, Instant) {
    (clock.now(), clock.instant())
}

#[test]
fn given_a_clock_behind_a_reference_or_an_arc_when_read_then_each_reads_the_clock() {
    let clock = ManualClock::default();
    let shared = Arc::new(clock.clone());
    clock.advance(Duration::from_secs(90));

    let direct = readings(&clock);

    assert_eq!(readings(&&clock), direct);
    assert_eq!(readings(&shared), direct);
    assert_eq!(
        direct.0,
        ManualClock::default().now() + Duration::from_secs(90)
    );
}

#[test]
fn given_a_clock_behind_a_reference_or_an_arc_when_slept_then_the_clock_sleeps() {
    let clock = ManualClock::default();
    let shared: Arc<ManualClock> = Arc::new(clock.clone());

    drop(<&ManualClock as Clock>::sleep(
        &&clock,
        Duration::from_millis(3),
    ));
    drop(shared.sleep(Duration::from_millis(5)));

    assert_eq!(
        clock.requested_sleeps(),
        [Duration::from_millis(3), Duration::from_millis(5)]
    );
}

#[test]
fn given_a_clock_behind_an_arc_of_a_trait_object_when_read_then_it_reads_the_clock() {
    let clock = ManualClock::default();
    let shared: Arc<dyn Clock<Sleep = gotoes_testkit::ManualSleep>> = Arc::new(clock.clone());
    clock.advance(Duration::from_secs(1));

    assert_eq!(shared.now(), clock.now());
    assert_eq!(shared.instant(), clock.instant());
}
