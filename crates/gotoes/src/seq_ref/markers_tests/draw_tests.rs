//! Drawing one marker: `random_seq_ref_marker`, `draw_marker` and the
//! arithmetic of `marker_from_random_bits`, which Go leaves to
//! `crypto/rand`, with the random bits given by the test. The test named
//! after a Go test is ported from `internal/store/seq_ref_markers_test.go`.

use std::collections::HashSet;
use std::error::Error;

use super::super::draw_error::RandomSourceError;
use super::super::markers::{draw_marker, marker_from_random_bits};
use super::super::{MAX_SEQ_REF_MARKER, MIN_SEQ_REF_MARKER, random_seq_ref_marker};
use super::{SPAN, unsupported};

/// A source of random bits that returns the given values in order and then
/// fails, so that a draw that takes too many ends.
fn fixed_bits(values: &[u64]) -> impl FnMut() -> Result<u64, getrandom::Error> + '_ {
    let mut values = values.iter();
    move || values.next().copied().ok_or(getrandom::Error::UNSUPPORTED)
}

// Go: TestRandomSeqRefMarker_GivenManyDraws_WhenDrawn_ThenEachIsSixteenDigitsInsideTheRange
#[test]
fn given_many_draws_when_drawn_then_each_is_sixteen_digits_inside_the_range() {
    for _ in 0..10_000 {
        let marker = random_seq_ref_marker().expect("the random source answers");
        assert!(marker >= MIN_SEQ_REF_MARKER, "{marker}");
        assert!(marker <= MAX_SEQ_REF_MARKER, "{marker}");
        assert_eq!(marker.to_string().len(), 16, "{marker}");
    }
}

#[test]
fn given_zero_bits_when_a_marker_is_made_then_it_is_the_lowest() {
    assert_eq!(
        marker_from_random_bits(fixed_bits(&[0])),
        Ok(MIN_SEQ_REF_MARKER)
    );
    assert_eq!(
        marker_from_random_bits(fixed_bits(&[1])),
        Ok(MIN_SEQ_REF_MARKER + 1)
    );
}

#[test]
fn given_the_last_offset_of_the_range_when_a_marker_is_made_then_it_is_the_highest() {
    assert_eq!(
        marker_from_random_bits(fixed_bits(&[SPAN - 1])),
        Ok(MAX_SEQ_REF_MARKER)
    );
}

#[test]
fn given_an_offset_in_the_range_when_a_marker_is_made_then_it_is_the_floor_plus_the_offset() {
    let offset = 4_321_098_765_432_109;
    assert_eq!(
        marker_from_random_bits(fixed_bits(&[offset])),
        Ok(5_321_098_765_432_109)
    );
}

#[test]
fn given_an_offset_past_the_range_when_a_marker_is_made_then_it_is_drawn_again() {
    // Mapping a refused offset back into the range would make some markers
    // likelier than others; each of these is thrown away instead.
    let all_fifty_three_bits = (1 << 53) - 1;
    let bits = [SPAN, SPAN + 1, all_fifty_three_bits, 7];
    let mut draws = 0;
    let mut source = fixed_bits(&bits);
    let marker = marker_from_random_bits(|| {
        draws += 1;
        source()
    });
    assert_eq!(marker, Ok(MIN_SEQ_REF_MARKER + 7));
    assert_eq!(draws, 4);
}

#[test]
fn given_an_offset_in_the_range_when_a_marker_is_made_then_one_draw_is_taken() {
    let mut draws = 0;
    let mut source = fixed_bits(&[SPAN - 1, 3]);
    let marker = marker_from_random_bits(|| {
        draws += 1;
        source()
    });
    assert_eq!(marker, Ok(MAX_SEQ_REF_MARKER));
    assert_eq!(draws, 1);
}

#[test]
fn given_bits_above_the_fifty_third_when_a_marker_is_made_then_they_are_not_used() {
    let high_bits = 0xffe0_0000_0000_0000_u64;
    assert_eq!(
        marker_from_random_bits(fixed_bits(&[high_bits])),
        Ok(MIN_SEQ_REF_MARKER)
    );
    assert_eq!(
        marker_from_random_bits(fixed_bits(&[high_bits | 5])),
        Ok(MIN_SEQ_REF_MARKER + 5)
    );
    assert_eq!(
        marker_from_random_bits(fixed_bits(&[high_bits | (SPAN - 1)])),
        Ok(MAX_SEQ_REF_MARKER)
    );
    assert_eq!(
        marker_from_random_bits(fixed_bits(&[high_bits | SPAN, (1 << 53) | 9])),
        Ok(MIN_SEQ_REF_MARKER + 9)
    );
}

#[test]
fn given_a_source_of_bits_that_fails_when_a_marker_is_made_then_its_error_is_returned() {
    assert_eq!(
        marker_from_random_bits(fixed_bits(&[])),
        Err(getrandom::Error::UNSUPPORTED)
    );
    assert_eq!(
        marker_from_random_bits(fixed_bits(&[SPAN])),
        Err(getrandom::Error::UNSUPPORTED)
    );
}

#[test]
fn given_a_source_of_bits_that_fails_when_a_marker_is_drawn_then_the_refusal_holds_its_error() {
    assert_eq!(draw_marker(fixed_bits(&[])), Err(unsupported()));
    let refusal = draw_marker(fixed_bits(&[SPAN])).expect_err("the second draw fails");
    assert_eq!(
        refusal.to_string(),
        format!(
            "draw a sequence reference marker: {}",
            getrandom::Error::UNSUPPORTED
        )
    );
    let source = refusal.source().expect("the random source's error is kept");
    assert_eq!(
        source.downcast_ref::<RandomSourceError>(),
        Some(&RandomSourceError::new(getrandom::Error::UNSUPPORTED))
    );
    assert_eq!(
        source.to_string(),
        getrandom::Error::UNSUPPORTED.to_string()
    );
}

#[test]
fn given_a_source_of_bits_that_answers_when_a_marker_is_drawn_then_it_is_made_from_the_bits() {
    assert_eq!(draw_marker(fixed_bits(&[0])), Ok(MIN_SEQ_REF_MARKER));
    assert_eq!(
        draw_marker(fixed_bits(&[SPAN, SPAN - 1])),
        Ok(MAX_SEQ_REF_MARKER)
    );
}

// Each check can fail by chance for a correct implementation; none will in
// practice. With 10,000 draws from the 8.0e15 values of the range:
// - two repeats: the expected number of equal pairs is 10,000^2 / 2 / 8.0e15,
//   about 6.2e-9, so two or more occur with probability about 2e-17 (one
//   repeat, at 6.2e-9, is let through for that reason);
// - a bit of the offset never set, or never clear: the top bit is set in
//   0.44 of the range and every other bit in about half, so one of the 106
//   cases happens with probability below 106 x 0.57^10,000, under 1e-2400;
// - no draw in the lowest hundredth of the range, or none in the highest:
//   2 x 0.99^10,000, about 4e-44.
#[test]
fn given_many_draws_when_drawn_then_they_are_spread_over_the_whole_range() {
    let draws: Vec<i64> = (0..10_000)
        .map(|_| random_seq_ref_marker().expect("the random source answers"))
        .collect();

    let distinct: HashSet<i64> = draws.iter().copied().collect();
    assert!(distinct.len() >= 9_999, "{} distinct draws", distinct.len());
    let offsets = draws.iter().map(|marker| marker - MIN_SEQ_REF_MARKER);
    let seen_set = offsets.clone().fold(0, |seen, offset| seen | offset);
    let seen_clear = offsets.fold(0, |seen, offset| seen | !offset);
    let all_fifty_three_bits = (1_i64 << 53) - 1;
    assert_eq!(seen_set, all_fifty_three_bits, "bits seen set");
    assert_eq!(
        seen_clear & all_fifty_three_bits,
        all_fifty_three_bits,
        "bits seen clear"
    );
    let hundredth = (MAX_SEQ_REF_MARKER - MIN_SEQ_REF_MARKER) / 100;
    let (lowest, highest) = (draws.iter().min(), draws.iter().max());
    assert!(
        lowest < Some(&(MIN_SEQ_REF_MARKER + hundredth)),
        "{lowest:?}"
    );
    assert!(
        highest > Some(&(MAX_SEQ_REF_MARKER - hundredth)),
        "{highest:?}"
    );
}

#[test]
fn given_fifty_offsets_past_the_range_in_a_row_when_a_marker_is_drawn_then_each_is_thrown_away() {
    let mut bits = [SPAN + 12_345; 51];
    bits[50] = 6;
    let mut draws = 0;
    let mut source = fixed_bits(&bits);
    let marker = draw_marker(|| {
        draws += 1;
        source()
    });
    assert_eq!(marker, Ok(MIN_SEQ_REF_MARKER + 6));
    assert_eq!(draws, 51);
}
