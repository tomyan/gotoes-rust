//! Tests of the manual clock. Go: `timeprovider/provider_test.go`,
//! `mock_pending_timers_test.go` and `mock_concurrency_test.go`.

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

use gotoes::Clock;
use time::macros::datetime;

use super::ManualClock;

/// A waker that counts how often it was woken.
#[derive(Default)]
struct Counted(std::sync::atomic::AtomicUsize);

impl Wake for Counted {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

impl Counted {
    fn count(&self) -> usize {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// `future` polled once with `waker`.
fn poll_with<F: Future>(future: std::pin::Pin<&mut F>, waker: &Waker) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(waker))
}

// Go: TestVirtualProvider.
#[test]
fn given_a_clock_at_a_start_when_advanced_and_set_then_it_reads_each_time() {
    let start = datetime!(2024-01-01 12:00 UTC);
    let clock = ManualClock::new(start);
    assert_eq!(clock.now(), start);

    clock.advance(Duration::from_mins(30));
    assert_eq!(clock.now(), datetime!(2024-01-01 12:30 UTC));

    clock.advance_to(datetime!(2024-02-01 12:00 UTC));
    assert_eq!(clock.now(), datetime!(2024-02-01 12:00 UTC));
}

#[test]
fn given_a_clock_when_set_to_an_earlier_or_the_same_time_then_it_stays_where_it_is() {
    let clock = ManualClock::new(datetime!(2024-01-01 12:00 UTC));
    let instant = clock.instant();

    clock.advance_to(datetime!(2024-01-01 11:00 UTC));
    clock.advance_to(datetime!(2024-01-01 12:00 UTC));

    assert_eq!(clock.now(), datetime!(2024-01-01 12:00 UTC));
    assert_eq!(clock.instant(), instant);
}

#[test]
fn given_a_clock_when_set_ahead_then_its_instant_moves_by_the_same_time() {
    let clock = ManualClock::new(datetime!(2024-01-01 12:00 UTC));
    let instant = clock.instant();

    clock.advance_to(datetime!(2024-01-01 12:00:07 UTC));

    assert_eq!(clock.instant(), instant + Duration::from_secs(7));
}

#[test]
fn given_the_default_clock_then_it_starts_at_the_default_start_and_its_instant_is_now() {
    let before = Instant::now();
    let clock = ManualClock::default();
    let after = Instant::now();

    assert_eq!(clock.now(), datetime!(2026-12-03 09:30 UTC));
    assert_eq!(ManualClock::DEFAULT_START, datetime!(2026-12-03 09:30 UTC));
    assert!(before <= clock.instant() && clock.instant() <= after);
}

#[test]
fn given_a_clock_and_its_clone_when_one_is_advanced_then_both_read_the_same_time() {
    let clock = ManualClock::default();
    let clone = clock.clone();

    clone.advance(Duration::from_secs(90));

    assert_eq!(
        clock.now(),
        ManualClock::DEFAULT_START + Duration::from_secs(90)
    );
    assert_eq!(clock.instant(), clone.instant());
}

#[test]
fn given_a_sleep_when_the_clock_reaches_its_end_then_it_is_woken_once_and_ready() {
    let clock = ManualClock::default();
    let counted = Arc::new(Counted::default());
    let waker = Waker::from(Arc::clone(&counted));
    let mut sleep = pin!(clock.sleep(Duration::from_secs(10)));
    assert_eq!(poll_with(sleep.as_mut(), &waker), Poll::Pending);

    clock.advance(Duration::from_secs(9));
    assert_eq!(counted.count(), 0);
    assert_eq!(poll_with(sleep.as_mut(), &waker), Poll::Pending);
    clock.advance(Duration::from_secs(1));

    assert_eq!(counted.count(), 1);
    assert_eq!(poll_with(sleep.as_mut(), &waker), Poll::Ready(()));
    clock.advance(Duration::from_secs(1));
    assert_eq!(counted.count(), 1);
}

#[test]
fn given_two_sleeps_when_the_clock_reaches_the_first_then_only_the_first_is_woken() {
    let clock = ManualClock::default();
    let first = Arc::new(Counted::default());
    let second = Arc::new(Counted::default());
    let mut short = pin!(clock.sleep(Duration::from_secs(1)));
    let mut long = pin!(clock.sleep(Duration::from_secs(2)));
    let _ = poll_with(short.as_mut(), &Waker::from(Arc::clone(&first)));
    let _ = poll_with(long.as_mut(), &Waker::from(Arc::clone(&second)));

    clock.advance(Duration::from_secs(1));

    assert_eq!((first.count(), second.count()), (1, 0));
    assert_eq!(clock.pending_sleeps(), 1);
    assert_eq!(poll_with(long.as_mut(), Waker::noop()), Poll::Pending);
}

#[test]
fn given_a_sleep_of_zero_then_it_is_ready_at_once() {
    let clock = ManualClock::default();
    let mut sleep = pin!(clock.sleep(Duration::ZERO));

    assert_eq!(poll_with(sleep.as_mut(), Waker::noop()), Poll::Ready(()));
}

#[test]
fn given_sleeps_asked_for_then_each_duration_is_recorded_in_order() {
    let clock = ManualClock::default();

    drop(clock.sleep(Duration::from_millis(3)));
    drop(clock.clone().sleep(Duration::ZERO));
    drop(clock.sleep(Duration::from_millis(5)));

    assert_eq!(
        clock.requested_sleeps(),
        [
            Duration::from_millis(3),
            Duration::ZERO,
            Duration::from_millis(5)
        ]
    );
}

#[test]
fn given_a_clock_and_a_sleep_then_their_debug_forms_say_where_they_are() {
    let clock = ManualClock::default();
    let sleep = clock.sleep(Duration::from_secs(2));

    assert_eq!(
        format!("{clock:?}"),
        "ManualClock { now: 2026-12-03 9:30:00.0 +00:00:00, pending_sleeps: 1 }"
    );
    assert_eq!(
        format!("{sleep:?}"),
        "ManualSleep { end: 2s, ended: false, .. }"
    );
}

type Act = fn(&ManualClock) -> Vec<super::ManualSleep>;

/// Go's cases: a name, what is done to a new clock (the sleeps it returns
/// are kept until the count is read), and the count wanted.
fn pending_cases() -> Vec<(&'static str, Act, usize)> {
    let mut cases = made_cases();
    cases.extend(moved_cases());
    cases
}

/// Go's cases that make sleeps and drop them.
fn made_cases() -> Vec<(&'static str, Act, usize)> {
    vec![
        ("no timers", |_| Vec::new(), 0),
        (
            "one pending timer",
            |clock| vec![clock.sleep(Duration::from_secs(1))],
            1,
        ),
        (
            "timer due at once never pends",
            |clock| vec![clock.sleep(Duration::ZERO)],
            0,
        ),
        (
            "stopped timer",
            |clock| {
                drop(clock.sleep(Duration::from_secs(1)));
                Vec::new()
            },
            0,
        ),
    ]
}

/// Go's cases that move the clock past a sleep or make one again.
fn moved_cases() -> Vec<(&'static str, Act, usize)> {
    vec![
        (
            "fired timer",
            |clock| {
                let sleep = clock.sleep(Duration::from_secs(1));
                clock.advance(Duration::from_secs(1));
                vec![sleep]
            },
            0,
        ),
        (
            "fired then reset timer",
            |clock| {
                let fired = clock.sleep(Duration::from_secs(1));
                clock.advance(Duration::from_secs(1));
                vec![fired, clock.sleep(Duration::from_secs(1))]
            },
            1,
        ),
        (
            "reset while pending counts once",
            |clock| {
                drop(clock.sleep(Duration::from_secs(1)));
                vec![clock.sleep(Duration::from_secs(2))]
            },
            1,
        ),
    ]
}

// Go: TestMockPendingTimersCountsTimersThatHaveNotFiredOrStopped.
#[test]
fn given_sleeps_made_ended_dropped_and_made_again_then_only_those_pending_are_counted() {
    let cases = pending_cases();
    for (name, act, want) in cases {
        let clock = ManualClock::default();

        let _kept = act(&clock);

        assert_eq!(clock.pending_sleeps(), want, "{name}");
    }
}

/// Go's `concurrencyRounds` and `operationsPerSide`.
const ROUNDS: usize = 50;
const OPERATIONS_PER_SIDE: usize = 200;

/// Go's `roundDeadline`: one round finishes in well under a millisecond on
/// an idle machine; 5 s is headroom for a loaded one, not a measured need.
const ROUND_DEADLINE: Duration = Duration::from_secs(5);

// Go: TestMockAdvanceConcurrentWithTimerStopAndResetDoesNotDeadlock.
#[test]
fn given_the_clock_advanced_on_one_thread_while_another_makes_polls_and_drops_sleeps_then_both_finish()
 {
    let clock = ManualClock::default();
    for round in 1..=ROUNDS {
        let (done, finished) = std::sync::mpsc::channel();
        let advancing = clock.clone();
        let advancer = std::thread::spawn(move || {
            for _ in 0..OPERATIONS_PER_SIDE {
                advancing.advance(Duration::from_millis(1));
            }
        });
        let sleeping = clock.clone();
        let sleeper = std::thread::spawn(move || {
            for _ in 0..OPERATIONS_PER_SIDE {
                let mut sleep = pin!(sleeping.sleep(Duration::from_millis(1)));
                let _ = poll_with(sleep.as_mut(), Waker::noop());
            }
        });
        std::thread::spawn(move || {
            let joined = advancer.join().is_ok() && sleeper.join().is_ok();
            let _ = done.send(joined);
        });

        let joined = finished.recv_timeout(ROUND_DEADLINE);

        assert_eq!(
            joined,
            Ok(true),
            "round {round} of {ROUNDS} did not finish within {ROUND_DEADLINE:?}"
        );
    }
    assert_eq!(clock.pending_sleeps(), 0);
}

#[test]
fn given_a_start_instant_then_the_clock_and_its_later_clones_count_from_it_and_move_with_it() {
    let earlier = Instant::now()
        .checked_sub(Duration::from_mins(10))
        .expect("an instant ten minutes ago");
    let before = ManualClock::default();

    let clock = before.clone().with_start_instant(earlier);
    clock.advance(Duration::from_secs(3));

    assert_eq!(clock.instant(), earlier + Duration::from_secs(3));
    assert_eq!(clock.clone().instant(), clock.instant());
    assert_eq!(before.now(), clock.now());
    assert_ne!(before.instant(), clock.instant());
}

#[test]
fn given_the_longest_sleep_then_it_is_pending_and_the_clock_can_still_be_moved() {
    let clock = ManualClock::default();
    clock.advance(Duration::from_secs(1));
    let mut sleep = pin!(clock.sleep(Duration::MAX));

    clock.advance(Duration::from_hours(1));

    assert_eq!(poll_with(sleep.as_mut(), Waker::noop()), Poll::Pending);
    assert_eq!(clock.pending_sleeps(), 1);
    assert_eq!(
        clock.now(),
        ManualClock::DEFAULT_START + Duration::from_secs(3601)
    );
}

#[test]
fn given_a_sleep_polled_by_two_tasks_when_it_ends_then_the_last_task_is_woken() {
    let clock = ManualClock::default();
    let first = Arc::new(Counted::default());
    let second = Arc::new(Counted::default());
    let mut sleep = pin!(clock.sleep(Duration::from_secs(1)));
    let _ = poll_with(sleep.as_mut(), &Waker::from(Arc::clone(&first)));
    let _ = poll_with(sleep.as_mut(), &Waker::from(Arc::clone(&second)));

    clock.advance(Duration::from_secs(1));

    assert_eq!((first.count(), second.count()), (0, 1));
}

#[test]
fn given_an_ended_sleep_then_its_debug_form_says_it_ended() {
    let clock = ManualClock::default();
    let mut sleep = pin!(clock.sleep(Duration::from_secs(2)));
    clock.advance(Duration::from_secs(2));

    assert_eq!(poll_with(sleep.as_mut(), Waker::noop()), Poll::Ready(()));

    assert_eq!(
        format!("{sleep:?}"),
        "ManualSleep { end: 2s, ended: true, .. }"
    );
}

#[test]
fn given_two_sleeps_ending_together_and_a_shorter_one_when_the_clock_passes_them_then_each_is_woken_and_ready()
 {
    let clock = ManualClock::default();
    let counted: Vec<Arc<Counted>> = (0..3).map(|_| Arc::new(Counted::default())).collect();
    let mut first = pin!(clock.sleep(Duration::from_secs(2)));
    let mut second = pin!(clock.sleep(Duration::from_secs(2)));
    let mut shorter = pin!(clock.sleep(Duration::from_secs(1)));
    let _ = poll_with(first.as_mut(), &Waker::from(Arc::clone(&counted[0])));
    let _ = poll_with(second.as_mut(), &Waker::from(Arc::clone(&counted[1])));
    let _ = poll_with(shorter.as_mut(), &Waker::from(Arc::clone(&counted[2])));

    clock.advance(Duration::from_secs(2));

    let woken: Vec<usize> = counted.iter().map(|counted| counted.count()).collect();
    assert_eq!(woken, [1, 1, 1]);
    assert_eq!(clock.pending_sleeps(), 0);
    assert_eq!(poll_with(first.as_mut(), Waker::noop()), Poll::Ready(()));
    assert_eq!(poll_with(second.as_mut(), Waker::noop()), Poll::Ready(()));
    assert_eq!(poll_with(shorter.as_mut(), Waker::noop()), Poll::Ready(()));
}

#[test]
fn given_a_time_part_of_a_second_ahead_when_advanced_to_then_both_readings_move_by_it() {
    let clock = ManualClock::new(datetime!(2024-01-01 12:00 UTC));
    let instant = clock.instant();

    clock.advance_to(datetime!(2024-01-01 12:00:01.5 UTC));
    clock.advance_to(datetime!(2024-01-01 12:00:01.75 UTC));

    assert_eq!(clock.now(), datetime!(2024-01-01 12:00:01.75 UTC));
    assert_eq!(clock.instant(), instant + Duration::from_millis(1750));
}

#[test]
fn given_a_move_past_the_longest_duration_then_the_clock_stays_at_its_latest_time_and_wakes_its_sleeps()
 {
    let clock = ManualClock::default();
    let counted = Arc::new(Counted::default());
    let mut sleep = pin!(clock.sleep(Duration::from_secs(5)));
    let _ = poll_with(sleep.as_mut(), &Waker::from(Arc::clone(&counted)));
    clock.advance(Duration::from_secs(1));

    clock.advance(Duration::MAX);

    assert_eq!(counted.count(), 1);
    assert_eq!(
        clock.now(),
        ManualClock::DEFAULT_START.saturating_add(time::Duration::MAX)
    );
}

#[test]
fn given_a_moved_clock_with_a_dropped_sleep_then_its_debug_form_shows_its_time_and_what_is_pending()
{
    let clock = ManualClock::default();
    drop(clock.sleep(Duration::from_secs(1)));
    let _kept = clock.sleep(Duration::from_secs(9));

    clock.advance(Duration::from_secs(90));

    assert_eq!(
        format!("{clock:?}"),
        "ManualClock { now: 2026-12-03 9:31:30.0 +00:00:00, pending_sleeps: 0 }"
    );
}
