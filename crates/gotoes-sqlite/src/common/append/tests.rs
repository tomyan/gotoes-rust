//! The refusal of a batch past the store's last sequence: `i64::MAX` for
//! the `SQLite` store, which no sequence passes, and 2^53 - 1 for the
//! Durable Object store. Go's memory store has no last sequence below
//! `int64`'s; the refusal is `SequencesExhausted` either way.

use super::within;
use crate::Error;
use crate::common::fixture_tests::quote;

#[test]
fn given_a_batch_up_to_the_last_sequence_then_it_is_within() {
    assert_eq!(within(&[], 5), Ok(()));
    assert_eq!(within(&[quote(4), quote(5)], 5), Ok(()));
    assert_eq!(within(&[quote(i64::MAX)], i64::MAX), Ok(()));
}

#[test]
fn given_a_batch_whose_last_event_is_past_the_last_sequence_then_it_is_refused() {
    assert_eq!(within(&[quote(6)], 5), Err(Error::SequencesExhausted));
    assert_eq!(
        within(&[quote(5), quote(6)], 5),
        Err(Error::SequencesExhausted)
    );
}
