//! `NonZeroDuration`, which Go does not have: Go's limits are
//! `time.Duration`, where zero means the default (`sse/config.go`).

use std::collections::HashSet;
use std::error::Error;
use std::time::Duration;

use super::{NonZeroDuration, ZeroDurationError};

/// Lengths from the shortest to the longest a `Duration` holds.
const LENGTHS: [Duration; 9] = [
    Duration::from_nanos(1),
    Duration::from_nanos(999),
    Duration::from_millis(1),
    Duration::from_secs(1),
    Duration::from_secs(15),
    Duration::from_mins(5),
    Duration::from_hours(49),
    Duration::new(u64::MAX, 0),
    Duration::MAX,
];

// Go: TestNewHandler_GivenIncompleteConfig_WhenConstructed_ThenReturnsValidationError,
// case "non-positive heartbeat". A heartbeat is a `NonZeroDuration`, so
// the zero heartbeat Go refuses is refused here, where one is made; a
// negative one cannot be held by a `Duration`. The cases for a missing
// store, resolver or marshaller come with the handler.
#[test]
fn given_zero_then_it_is_refused() {
    assert_eq!(NonZeroDuration::new(Duration::ZERO), None);
    assert_eq!(
        NonZeroDuration::try_from(Duration::ZERO),
        Err(ZeroDurationError)
    );
    assert_eq!(
        NonZeroDuration::try_from(Duration::from_nanos(0)),
        Err(ZeroDurationError)
    );
}

#[test]
fn given_any_length_above_zero_then_it_is_held_unchanged() {
    for length in LENGTHS {
        let held = NonZeroDuration::new(length).expect("a length above zero");
        assert_eq!(held.get(), length);
        assert_eq!(NonZeroDuration::try_from(length), Ok(held));
        assert_eq!(Duration::from(held), length);
    }
}

#[test]
fn given_two_lengths_then_they_compare_and_hash_as_the_durations_do() {
    let held: Vec<NonZeroDuration> = LENGTHS
        .iter()
        .map(|length| NonZeroDuration::new(*length).expect("a length above zero"))
        .collect();
    for (left, left_length) in held.iter().zip(LENGTHS) {
        for (right, right_length) in held.iter().zip(LENGTHS) {
            assert_eq!(left.cmp(right), left_length.cmp(&right_length));
            assert_eq!(left == right, left_length == right_length);
        }
    }
    let distinct: HashSet<NonZeroDuration> = held.iter().copied().collect();
    assert_eq!(distinct.len(), LENGTHS.len());
}

#[test]
fn given_the_refusal_then_its_text_says_why_and_it_has_no_source() {
    let refusal = ZeroDurationError;
    assert_eq!(refusal.to_string(), "duration must be greater than zero");
    assert!(refusal.source().is_none());
}

#[test]
fn given_seconds_then_the_crate_s_constructor_holds_that_many() {
    assert_eq!(
        NonZeroDuration::from_secs(15).get(),
        Duration::from_secs(15)
    );
    assert_eq!(NonZeroDuration::from_secs(1).get(), Duration::from_secs(1));
}
