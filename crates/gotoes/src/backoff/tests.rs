//! Tests of the error back-off's options and their arithmetic, which reach
//! private items. Go's channel of
//! `StreamToChannelWithOptions` (`internal/stream/channel.go`), whose Go
//! tests are `internal/stream/channel_test.go`. The tests of the stream
//! adapter itself are in `tests/backoff.rs`, on `gotoes-testkit`'s clock.

use std::num::NonZeroU32;
use std::time::Duration;

use super::{BackoffOptions, ZeroBackoff};
use crate::{StoreError, StoreErrorKind};

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn retries(limit: u32) -> NonZeroU32 {
    NonZeroU32::new(limit).unwrap()
}

fn options(initial: u64, max: u64) -> BackoffOptions {
    BackoffOptions::default()
        .with_initial_backoff(ms(initial))
        .unwrap()
        .with_max_backoff(ms(max))
        .unwrap()
}

#[test]
fn given_the_default_options_then_they_are_gos_default_channel_options() {
    let options = BackoffOptions::default();

    assert!(!options.close_on_error());
    assert_eq!(options.max_error_retries(), None);
    assert_eq!(options.initial_backoff(), ms(10));
    assert_eq!(options.max_backoff(), Duration::from_secs(5));
    assert_eq!(BackoffOptions::DEFAULT_INITIAL_BACKOFF, ms(10));
    assert_eq!(BackoffOptions::DEFAULT_MAX_BACKOFF, Duration::from_secs(5));
}

#[test]
fn given_each_setter_then_it_sets_its_option_and_keeps_the_others() {
    let options = BackoffOptions::default()
        .with_close_on_error(true)
        .with_max_error_retries(retries(3))
        .with_initial_backoff(ms(7))
        .unwrap()
        .with_max_backoff(ms(70))
        .unwrap();

    assert!(options.close_on_error());
    assert_eq!(options.max_error_retries(), Some(retries(3)));
    assert_eq!(options.initial_backoff(), ms(7));
    assert_eq!(options.max_backoff(), ms(70));
    assert!(!options.with_close_on_error(false).close_on_error());
}

#[test]
fn given_a_zero_back_off_then_each_setter_refuses_it() {
    let options = BackoffOptions::default();

    assert_eq!(
        options.with_initial_backoff(Duration::ZERO),
        Err(ZeroBackoff)
    );
    assert_eq!(options.with_max_backoff(Duration::ZERO), Err(ZeroBackoff));
    assert_eq!(
        options
            .with_initial_backoff(Duration::from_nanos(1))
            .map(|set| set.initial_backoff()),
        Ok(Duration::from_nanos(1))
    );
    assert_eq!(
        options
            .with_max_backoff(Duration::from_nanos(1))
            .map(|set| set.max_backoff()),
        Ok(Duration::from_nanos(1))
    );
    assert_eq!(
        ZeroBackoff.to_string(),
        "a back-off must be longer than zero"
    );
    assert_eq!(ZeroBackoff.kind(), StoreErrorKind::Other);
}

#[test]
fn given_a_first_wait_above_the_longest_then_every_wait_is_the_longest() {
    let options = options(80, 30);

    assert_eq!(
        [1, 2, 3].map(|count| options.backoff(count)),
        [ms(30), ms(30), ms(30)]
    );
}

#[test]
fn given_a_long_run_of_errors_then_the_doubling_saturates_at_the_longest() {
    let defaults = BackoffOptions::default();
    let huge = BackoffOptions::default()
        .with_initial_backoff(Duration::MAX)
        .unwrap()
        .with_max_backoff(Duration::MAX)
        .unwrap();

    assert_eq!(defaults.backoff(9), Duration::from_millis(2560));
    assert_eq!(defaults.backoff(10), Duration::from_secs(5));
    assert_eq!(defaults.backoff(33), Duration::from_secs(5));
    assert_eq!(defaults.backoff(u32::MAX), Duration::from_secs(5));
    assert_eq!(huge.backoff(2), Duration::MAX);
}

// The adversary's capped survivor d5 of slice A8 (reviews/A8/adversary.md):
// a doubling that overflows, and so panics, in place of saturating.
#[test]
fn given_a_first_wait_above_half_the_longest_possible_then_the_next_wait_is_the_longest_possible() {
    let options = BackoffOptions::default()
        .with_initial_backoff(Duration::MAX / 2 + Duration::from_nanos(1))
        .unwrap()
        .with_max_backoff(Duration::MAX)
        .unwrap();

    assert_eq!(options.backoff(2), Duration::MAX);
}

#[test]
fn given_a_longest_wait_far_above_the_first_then_the_wait_doubles_past_32_doublings_as_gos_does() {
    assert_eq!(options(1, u64::MAX).backoff(32), ms(1 << 31));
    assert_eq!(options(1, u64::MAX).backoff(33), ms(1 << 32));
    assert_eq!(options(1, u64::MAX).backoff(41), ms(1 << 40));
    assert_eq!(options(1, 1 << 40).backoff(u32::MAX), ms(1 << 40));
}
