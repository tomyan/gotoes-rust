//! Tests of the ULID steps, given their random bytes. They do not touch
//! the process-wide last ULID, which another test in the same process may
//! change.

use ulid::Ulid;

use super::{MAX_RANDOM, next_ulid};
use crate::PrepareCause;

const MILLIS: u64 = 1_796_377_800_123;

/// A source handing out `chunks` in order, one per fill.
fn bytes(chunks: &[&[u8]]) -> impl FnMut(&mut [u8]) -> Result<(), PrepareCause> {
    let mut chunks: Vec<Vec<u8>> = chunks.iter().map(|chunk| chunk.to_vec()).collect();
    chunks.reverse();
    move |into: &mut [u8]| {
        let chunk = chunks.pop().expect("a chunk for each fill");
        into.copy_from_slice(&chunk);
        Ok(())
    }
}

// Go: MonotonicEntropy.MonotonicRead reads a new random part for a new
// millisecond.
#[test]
fn given_no_last_or_another_millisecond_then_the_random_part_is_the_bytes_drawn() {
    let random = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
    let expected = Ulid::from_parts(
        MILLIS,
        u128::from_be_bytes([0, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]),
    );
    assert_eq!(
        next_ulid(None, MILLIS, &mut bytes(&[&random])).expect("a ULID"),
        expected
    );
    let earlier = Ulid::from_parts(MILLIS - 1, 77);
    assert_eq!(
        next_ulid(Some(earlier), MILLIS, &mut bytes(&[&random])).expect("a ULID"),
        expected
    );
}

// Go: MonotonicEntropy.increment and random: the step is 1 plus a value
// below math.MaxUint32.
#[test]
fn given_the_same_millisecond_then_the_last_random_part_is_stepped_by_one_to_two_to_the_thirty_two_less_one()
 {
    let last = Ulid::from_parts(MILLIS, 1000);
    for (drawn, step) in [
        ([0, 0, 0, 0, 0, 0, 0, 0], 1),
        ([0, 0, 0, 0, 0, 0, 0, 1], 2),
        ([0, 0, 0, 0, 0xff, 0xff, 0xff, 0xfe], 0xffff_ffff),
        ([0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff], 1),
        ([0, 0, 0, 1, 0, 0, 0, 1], 3),
        ([0xff; 8], 1),
    ] {
        let next = next_ulid(Some(last), MILLIS, &mut bytes(&[&drawn])).expect("a ULID");
        assert_eq!(next, Ulid::from_parts(MILLIS, 1000 + step), "{drawn:?}");
    }
}

// No Go test: Go's Make panics on ErrMonotonicOverflow.
#[test]
fn given_a_step_past_eighty_bits_then_a_new_random_part_is_drawn() {
    let last = Ulid::from_parts(MILLIS, MAX_RANDOM - 1);
    let at_the_top = next_ulid(Some(last), MILLIS, &mut bytes(&[&[0; 8]])).expect("a ULID");
    assert_eq!(at_the_top.random(), MAX_RANDOM);
    let past = next_ulid(
        Some(last),
        MILLIS,
        &mut bytes(&[&[0, 0, 0, 0, 0, 0, 0, 1], &[0, 0, 0, 0, 0, 0, 0, 0, 0, 9]]),
    )
    .expect("a ULID");
    assert_eq!(past, Ulid::from_parts(MILLIS, 9));
}

#[test]
fn given_a_random_source_that_fails_then_its_error_is_returned() {
    let mut failing = |_: &mut [u8]| Err(PrepareCause::AggregateIdRequired);
    assert_eq!(
        next_ulid(None, MILLIS, &mut failing),
        Err(PrepareCause::AggregateIdRequired)
    );
    assert_eq!(
        next_ulid(Some(Ulid::from_parts(MILLIS, 1)), MILLIS, &mut failing),
        Err(PrepareCause::AggregateIdRequired)
    );
}

// Go: MonotonicRead continues the last id only in its own millisecond; a
// clock that goes back gives a new random part at its own time.
#[test]
fn given_a_last_id_of_a_later_millisecond_then_the_id_has_the_time_given_and_new_random_bits() {
    let later = Ulid::from_parts(MILLIS + 1, 1000);
    let next = next_ulid(
        Some(later),
        MILLIS,
        &mut bytes(&[&[0, 0, 0, 0, 0, 0, 0, 0, 0, 3]]),
    )
    .expect("a ULID");
    assert_eq!(next, Ulid::from_parts(MILLIS, 3));
}

// No Go test: the random part is 80 bits drawn whole.
#[test]
fn given_random_bytes_with_every_bit_set_then_the_random_part_is_eighty_bits() {
    let next = next_ulid(None, MILLIS, &mut bytes(&[&[0xff; 10]])).expect("a ULID");
    assert_eq!(next.random(), MAX_RANDOM);
    assert_eq!(next.timestamp_ms(), MILLIS);
}

// No Go test: the random parts come from the operating system, so ids of
// different milliseconds do not share them, and some use the top bits.
#[test]
fn given_ids_of_many_milliseconds_when_made_then_their_random_parts_are_drawn() {
    let start = time::macros::datetime!(2030-01-01 00:00:00 UTC);
    let randoms: Vec<u128> = (0..32)
        .map(|offset| {
            let id = super::new_ulid(start + time::Duration::milliseconds(offset)).expect("a ULID");
            Ulid::from_string(&id).expect("a ULID").random()
        })
        .collect();
    assert!(
        randoms.iter().any(|random| random >> 64 != 0),
        "{randoms:?}"
    );
    assert!(
        randoms.windows(2).all(|pair| pair[0] != pair[1]),
        "{randoms:?}"
    );
}
