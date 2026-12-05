//! Handing out distinct markers, and the marker range. The tests named
//! after a Go test are ported from `internal/store/seq_ref_markers_test.go`.
//! The tests of drawing one marker from random bits are in `draw_tests.rs`.

use std::cell::Cell;
use std::collections::HashSet;
use std::error::Error;

use super::draw_error::RandomSourceError;
use super::{
    DrawMarkerError, MAX_SEQ_REF_MARKER, MIN_SEQ_REF_MARKER, SeqRefMarkers, random_seq_ref_marker,
};

mod draw_tests;

/// How many values the marker range holds: 2^53 - 10^15.
const SPAN: u64 = 8_007_199_254_740_992;

/// A marker source that returns the given values in order, then the last
/// one for ever, and counts its calls. Go's `fixedMarkers`.
fn repeating_markers<'a>(
    values: &'a [i64],
    calls: &'a Cell<usize>,
) -> impl FnMut() -> Result<i64, DrawMarkerError> + 'a {
    move || {
        let value = values[calls.get().min(values.len() - 1)];
        calls.set(calls.get() + 1);
        Ok(value)
    }
}

/// The refusal of a random source that failed with `getrandom`'s
/// `UNSUPPORTED`.
fn unsupported() -> DrawMarkerError {
    DrawMarkerError::RandomSource(RandomSourceError::new(getrandom::Error::UNSUPPORTED))
}

#[test]
fn given_the_range_then_it_is_ten_to_the_fifteenth_up_to_the_largest_safe_integer() {
    assert_eq!(MIN_SEQ_REF_MARKER, 1_000_000_000_000_000);
    assert_eq!(MAX_SEQ_REF_MARKER, 9_007_199_254_740_991);
    assert_eq!(MAX_SEQ_REF_MARKER, 2_i64.pow(53) - 1);
    assert_eq!(
        u64::try_from(MAX_SEQ_REF_MARKER - MIN_SEQ_REF_MARKER + 1),
        Ok(SPAN)
    );
}

#[test]
fn given_the_real_source_when_many_are_taken_then_each_is_in_range_and_none_repeats() {
    let mut markers = SeqRefMarkers::new(random_seq_ref_marker);
    let mut seen = HashSet::new();
    for _ in 0..2_000 {
        let marker = markers.draw().expect("a marker is handed out");
        assert!((MIN_SEQ_REF_MARKER..=MAX_SEQ_REF_MARKER).contains(&marker));
        assert!(seen.insert(marker), "{marker} was handed out twice");
    }
}

// Go: TestSeqRefMarkers_GivenASourceThatRepeatsOnce_WhenTwoAreTaken_ThenTheRepeatIsSkipped
#[test]
fn given_a_source_that_repeats_once_when_two_are_taken_then_the_repeat_is_skipped() {
    let calls = Cell::new(0);
    let values = [
        MIN_SEQ_REF_MARKER,
        MIN_SEQ_REF_MARKER,
        MIN_SEQ_REF_MARKER + 1,
    ];
    let mut markers = SeqRefMarkers::new(repeating_markers(&values, &calls));

    let first = markers.draw();
    let second = markers.draw();

    assert_eq!(first, Ok(MIN_SEQ_REF_MARKER));
    assert_eq!(second, Ok(MIN_SEQ_REF_MARKER + 1));
    assert_eq!(calls.get(), 3);
}

// Go: TestSeqRefMarkers_GivenASourceStuckOnOneValue_WhenASecondIsTaken_ThenRefusesAfterTheBoundedDraws
#[test]
fn given_a_source_stuck_on_one_value_when_a_second_is_taken_then_refuses_after_the_bounded_draws() {
    let calls = Cell::new(0);
    let values = [MIN_SEQ_REF_MARKER];
    let mut markers = SeqRefMarkers::new(repeating_markers(&values, &calls));
    assert_eq!(markers.draw(), Ok(MIN_SEQ_REF_MARKER));
    assert_eq!(calls.get(), 1);

    let error = markers.draw().expect_err("the source repeats");

    assert_eq!(error, DrawMarkerError::MarkerSourceRepeats);
    assert_eq!(
        error.to_string(),
        "the sequence reference marker source returned a marker already in use 8 times in a row"
    );
    assert_eq!(calls.get(), 9, "one draw for the first marker, then eight");
}

#[test]
fn given_a_source_that_repeats_seven_times_when_a_second_is_taken_then_the_eighth_draw_is_used() {
    let calls = Cell::new(0);
    let mut values = [MIN_SEQ_REF_MARKER; 9];
    values[8] = MAX_SEQ_REF_MARKER;
    let mut markers = SeqRefMarkers::new(repeating_markers(&values, &calls));
    assert_eq!(markers.draw(), Ok(MIN_SEQ_REF_MARKER));

    assert_eq!(markers.draw(), Ok(MAX_SEQ_REF_MARKER));
    assert_eq!(calls.get(), 9);
}

#[test]
fn given_a_refusal_for_repeats_when_the_source_then_gives_a_new_value_then_it_is_handed_out() {
    let calls = Cell::new(0);
    let mut values = [MIN_SEQ_REF_MARKER; 10];
    values[9] = MIN_SEQ_REF_MARKER + 2;
    let mut markers = SeqRefMarkers::new(repeating_markers(&values, &calls));
    assert_eq!(markers.draw(), Ok(MIN_SEQ_REF_MARKER));
    assert_eq!(markers.draw(), Err(DrawMarkerError::MarkerSourceRepeats));

    assert_eq!(markers.draw(), Ok(MIN_SEQ_REF_MARKER + 2));
}

// Go: TestSeqRefMarkers_GivenASourceOutsideTheRange_WhenTaken_ThenRefuses
#[test]
fn given_a_source_outside_the_range_when_taken_then_refuses() {
    let cases = [
        ("below the floor", MIN_SEQ_REF_MARKER - 1),
        ("above the ceiling", MAX_SEQ_REF_MARKER + 1),
        ("zero", 0),
        ("negative", -MIN_SEQ_REF_MARKER),
        ("the largest 64-bit value", i64::MAX),
    ];
    for (name, value) in cases {
        let calls = Cell::new(0);
        let values = [value];
        let mut markers = SeqRefMarkers::new(repeating_markers(&values, &calls));

        let error = markers.draw().expect_err(name);

        assert_eq!(error, DrawMarkerError::MarkerOutOfRange(value), "{name}");
        assert_eq!(
            error.to_string(),
            format!(
                "sequence reference marker {value} is outside [1000000000000000, 9007199254740991]"
            ),
            "{name}"
        );
        assert_eq!(
            calls.get(),
            1,
            "{name}: a value out of range is not drawn again"
        );
    }
}

#[test]
fn given_a_source_at_each_end_of_the_range_when_taken_then_both_are_handed_out() {
    let calls = Cell::new(0);
    let values = [MIN_SEQ_REF_MARKER, MAX_SEQ_REF_MARKER];
    let mut markers = SeqRefMarkers::new(repeating_markers(&values, &calls));

    assert_eq!(markers.draw(), Ok(MIN_SEQ_REF_MARKER));
    assert_eq!(markers.draw(), Ok(MAX_SEQ_REF_MARKER));
}

// Go: TestSeqRefMarkers_GivenASourceThatFails_WhenTaken_ThenReturnsItsError
#[test]
fn given_a_source_that_fails_when_taken_then_returns_its_error() {
    let source = || Err::<i64, Box<dyn Error + Send + Sync>>("entropy unavailable".into());
    let mut markers = SeqRefMarkers::new(source);

    let error = markers.draw().expect_err("the source fails");

    assert_eq!(error.to_string(), "entropy unavailable");
}

#[test]
fn given_a_source_with_its_own_error_type_when_it_repeats_then_the_refusal_is_in_that_type() {
    let source = || Ok::<i64, Box<dyn Error + Send + Sync>>(MIN_SEQ_REF_MARKER);
    let mut markers = SeqRefMarkers::new(source);
    assert_eq!(markers.draw().ok(), Some(MIN_SEQ_REF_MARKER));

    let error = markers.draw().expect_err("the source repeats");

    assert_eq!(
        error.downcast_ref::<DrawMarkerError>(),
        Some(&DrawMarkerError::MarkerSourceRepeats)
    );
}

#[test]
fn given_a_source_that_fails_after_a_repeat_when_taken_then_returns_its_error() {
    let calls = Cell::new(0);
    let source = || {
        calls.set(calls.get() + 1);
        if calls.get() <= 2 {
            Ok(MIN_SEQ_REF_MARKER)
        } else {
            Err(unsupported())
        }
    };
    let mut markers = SeqRefMarkers::new(source);
    assert_eq!(markers.draw(), Ok(MIN_SEQ_REF_MARKER));

    assert_eq!(markers.draw(), Err(unsupported()));
    assert_eq!(calls.get(), 3);
}

/// A marker source that gives the listed answers in order, then
/// `MAX_SEQ_REF_MARKER` for ever, and counts its calls.
fn scripted<'a>(
    answers: &'a [Result<i64, DrawMarkerError>],
    calls: &'a Cell<usize>,
) -> impl FnMut() -> Result<i64, DrawMarkerError> + 'a {
    move || {
        let answer = answers.get(calls.get()).cloned();
        calls.set(calls.get() + 1);
        answer.unwrap_or(Ok(MAX_SEQ_REF_MARKER))
    }
}

const A: i64 = MIN_SEQ_REF_MARKER + 10;
const B: i64 = MIN_SEQ_REF_MARKER + 20;
const C: i64 = MIN_SEQ_REF_MARKER + 30;

#[test]
fn given_a_source_that_returns_the_marker_before_the_last_when_taken_then_it_is_drawn_again() {
    let calls = Cell::new(0);
    let values = [A, B, A, C];
    let mut markers = SeqRefMarkers::new(repeating_markers(&values, &calls));

    assert_eq!(markers.draw(), Ok(A));
    assert_eq!(markers.draw(), Ok(B));
    assert_eq!(markers.draw(), Ok(C));
    assert_eq!(calls.get(), 4);
}

#[test]
fn given_a_source_stuck_on_the_marker_before_the_last_when_taken_then_refuses_after_eight_draws() {
    let calls = Cell::new(0);
    let values = [A, B, A];
    let mut markers = SeqRefMarkers::new(repeating_markers(&values, &calls));
    assert_eq!(markers.draw(), Ok(A));
    assert_eq!(markers.draw(), Ok(B));

    assert_eq!(markers.draw(), Err(DrawMarkerError::MarkerSourceRepeats));
    assert_eq!(calls.get(), 10, "two draws for two markers, then eight");
}

#[test]
fn given_a_source_stuck_outside_the_range_when_taken_twice_then_each_refuses_after_one_draw() {
    let calls = Cell::new(0);
    let values = [MAX_SEQ_REF_MARKER + 1];
    let mut markers = SeqRefMarkers::new(repeating_markers(&values, &calls));

    let refusal = Err(DrawMarkerError::MarkerOutOfRange(MAX_SEQ_REF_MARKER + 1));
    assert_eq!(markers.draw(), refusal);
    assert_eq!(calls.get(), 1);
    assert_eq!(markers.draw(), refusal);
    assert_eq!(calls.get(), 2);
}

#[test]
fn given_a_refusal_when_the_source_then_returns_an_earlier_marker_then_it_is_drawn_again() {
    let entropy = unsupported();
    let refusals = [
        (vec![Ok(A); 8], DrawMarkerError::MarkerSourceRepeats),
        (vec![Err(entropy.clone())], entropy),
        (vec![Ok(5)], DrawMarkerError::MarkerOutOfRange(5)),
    ];
    for (refused_draws, refusal) in refusals {
        let calls = Cell::new(0);
        let mut answers = vec![Ok(A)];
        answers.extend(refused_draws);
        let before = answers.len();
        answers.extend([Ok(A), Ok(C)]);
        let mut markers = SeqRefMarkers::new(scripted(&answers, &calls));
        assert_eq!(markers.draw(), Ok(A));
        assert_eq!(markers.draw(), Err(refusal.clone()), "{refusal:?}");
        assert_eq!(calls.get(), before, "{refusal:?}");

        assert_eq!(markers.draw(), Ok(C), "after {refusal:?}");
        assert_eq!(calls.get(), before + 2, "after {refusal:?}");
    }
}

#[test]
fn given_the_first_marker_again_after_three_hundred_others_when_taken_then_it_is_drawn_again() {
    let calls = Cell::new(0);
    let mut values: Vec<i64> = (0..=300).map(|step| MIN_SEQ_REF_MARKER + step).collect();
    values.extend([
        MIN_SEQ_REF_MARKER,
        MIN_SEQ_REF_MARKER + 150,
        MAX_SEQ_REF_MARKER,
    ]);
    let mut markers = SeqRefMarkers::new(repeating_markers(&values, &calls));
    for step in 0..=300 {
        assert_eq!(markers.draw(), Ok(MIN_SEQ_REF_MARKER + step));
    }

    assert_eq!(markers.draw(), Ok(MAX_SEQ_REF_MARKER));
    assert_eq!(
        calls.get(),
        304,
        "the first and the 151st marker are passed over"
    );
}
