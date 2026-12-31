//! The Workers clock's rounding and steps, and what of it runs natively.
//! Not in Go, whose clock is the standard library's.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use gotoes::Clock;

use super::{WorkersClock, next_step, whole_millis};

#[test]
fn given_a_duration_then_it_is_rounded_up_to_a_whole_millisecond() {
    assert_eq!(whole_millis(Duration::ZERO), 0);
    assert_eq!(whole_millis(Duration::from_nanos(1)), 1);
    assert_eq!(whole_millis(Duration::from_millis(5)), 5);
    assert_eq!(whole_millis(Duration::from_micros(5_001)), 6);
    assert_eq!(whole_millis(Duration::from_mins(1)), 60_000);
    assert_eq!(whole_millis(Duration::MAX), u64::MAX);
}

#[test]
fn given_a_wait_longer_than_a_timeout_takes_then_it_is_waited_in_steps() {
    let longest = 2_147_483_647;

    assert_eq!(next_step(0), (0, 0));
    assert_eq!(next_step(1), (1, 0));
    assert_eq!(next_step(longest), (longest, 0));
    assert_eq!(next_step(longest + 1), (longest, 1));
    assert_eq!(next_step(u64::MAX), (longest, u64::MAX - longest));
}

#[test]
fn given_a_sleep_of_zero_then_it_is_ready_when_first_polled() {
    let sleep = pin!(WorkersClock.sleep(Duration::ZERO));
    let mut context = Context::from_waker(Waker::noop());

    assert_eq!(sleep.poll(&mut context), Poll::Ready(()));
}

#[test]
fn given_the_workers_clock_natively_then_its_times_are_read() {
    let clock = WorkersClock;
    let before = clock.instant();

    assert!(clock.now().year() >= 2026);
    assert!(clock.instant() >= before);
}

#[test]
fn given_a_sleep_not_yet_polled_then_it_shows_its_milliseconds_and_no_timer() {
    let sleep = WorkersClock.sleep(Duration::from_micros(4_500));

    assert_eq!(
        format!("{sleep:?}"),
        "WorkersSleep { remaining: 5, waiting: false }"
    );
}
