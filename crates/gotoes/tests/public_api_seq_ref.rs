//! Uses the crate as an application does: only through its public items,
//! here the sequence reference markers. Every other test is inside the
//! crate and would still pass if an item here stopped being public.

use std::borrow::Cow;

use gotoes::{
    DrawMarkerError, MAX_SEQ_REF_MARKER, MIN_SEQ_REF_MARKER, RandomSourceError, Seq, SeqOutOfRange,
    SeqRefError, SeqRefMarker, SeqRefMarkers, find_seq_ref_markers, patch_seq_ref_markers,
    random_seq_ref_marker, seq_refs_as_written,
};

#[path = "support/assert_copied_default.rs"]
mod assert_copied_default;
#[path = "support/assert_copy_type.rs"]
mod assert_copy_type;
#[path = "support/assert_value_type.rs"]
mod assert_value_type;

use assert_copied_default::assert_copied_default;
use assert_copy_type::assert_copy_type;
use assert_value_type::assert_value_type;

/// The sequences `values`.
fn seqs(values: &[i64]) -> Result<Vec<Seq>, SeqOutOfRange> {
    values.iter().map(|&value| Seq::try_from(value)).collect()
}

#[test]
fn given_only_public_items_then_markers_are_handed_out_found_and_patched() {
    let floor: i64 = MIN_SEQ_REF_MARKER;
    let ceiling: i64 = MAX_SEQ_REF_MARKER;
    assert_eq!(
        (floor, ceiling),
        (1_000_000_000_000_000, 9_007_199_254_740_991)
    );
    let source: fn() -> Result<i64, DrawMarkerError> = random_seq_ref_marker;
    let mut markers = SeqRefMarkers::new(source);
    let first: i64 = markers.draw().expect("a marker is handed out");
    let second: i64 = markers.draw().expect("another is handed out");
    assert_ne!(first, second);
    assert!((floor..=ceiling).contains(&first) && (floor..=ceiling).contains(&second));

    let data = format!(r#"{{"quote":{{"batch_index":{first}}},"earlier":[{second}]}}"#);
    let references = [
        SeqRefMarker {
            marker: second,
            batch_index: 0,
            start: 0,
            end: 0,
        },
        SeqRefMarker {
            marker: first,
            batch_index: 1,
            ..SeqRefMarker::default()
        },
    ];
    let located: Vec<SeqRefMarker> =
        find_seq_ref_markers(data.as_bytes(), &references).expect("both are located");
    assert_eq!((located[1].start, located[1].end), (24, 40));
    assert_eq!((located[0].marker, located[0].batch_index), (second, 0));
    let patched: Cow<'_, [u8]> = patch_seq_ref_markers(
        data.as_bytes(),
        &located,
        &seqs(&[41, 42]).expect("sequences"),
    )
    .expect("both are patched");
    assert_eq!(&*patched, br#"{"quote":{"batch_index":42},"earlier":[41]}"#);
}

#[test]
fn given_only_public_items_then_markers_are_written_as_batch_positions() {
    let data = br#"{"quote":{"batch_index":1234567890123456},"earlier":[6543210987654321]}"#;
    let references = [
        SeqRefMarker {
            marker: 6_543_210_987_654_321,
            batch_index: 0,
            ..SeqRefMarker::default()
        },
        SeqRefMarker {
            marker: 1_234_567_890_123_456,
            batch_index: 1,
            ..SeqRefMarker::default()
        },
    ];
    let located = find_seq_ref_markers(data, &references).expect("both are located");
    let as_written: Cow<'_, [u8]> =
        seq_refs_as_written(data, &located, 2).expect("both are written");
    assert_eq!(
        &*as_written,
        br#"{"quote":{"batch_index":1},"earlier":[0]}"#
    );
    let refused: SeqRefError =
        seq_refs_as_written(data, &located, 1).expect_err("position 1 is not before 1");
    assert_eq!(
        refused,
        SeqRefError::NoSequence {
            batch_index: 1,
            assigned: 1
        }
    );
}

/// An application's own error, which a marker source can return.
#[derive(Debug, PartialEq)]
enum AppendError {
    NoEntropy,
    Marker(DrawMarkerError),
}

impl From<DrawMarkerError> for AppendError {
    fn from(error: DrawMarkerError) -> Self {
        Self::Marker(error)
    }
}

#[test]
fn given_a_source_with_the_applications_error_then_markers_are_handed_out_in_that_type() {
    let mut answers = vec![Err(AppendError::NoEntropy), Ok(12), Ok(MIN_SEQ_REF_MARKER)];
    let mut markers = SeqRefMarkers::new(move || answers.pop().unwrap_or(Ok(MAX_SEQ_REF_MARKER)));
    assert_eq!(markers.draw(), Ok(MIN_SEQ_REF_MARKER));
    assert_eq!(
        markers.draw(),
        Err(AppendError::Marker(DrawMarkerError::MarkerOutOfRange(12)))
    );
    assert_eq!(markers.draw(), Err(AppendError::NoEntropy));
    assert_eq!(markers.draw(), Ok(MAX_SEQ_REF_MARKER));
    assert_eq!(
        markers.draw(),
        Err(AppendError::Marker(DrawMarkerError::MarkerSourceRepeats))
    );
}

/// A refusal's name and fields as text. The parameter types hold the type
/// of every field: a field of another type does not compile here.
fn fields(name: &str, positions: &[&usize], markers: &[&i64]) -> String {
    format!("{name} {positions:?} {markers:?}")
}

/// The fields of a failure of a marker source, reached by naming every
/// variant.
fn draw_fields(error: &DrawMarkerError) -> String {
    match error {
        DrawMarkerError::RandomSource(cause) => {
            let cause: &RandomSourceError = cause;
            format!("random source {cause}")
        }
        DrawMarkerError::MarkerOutOfRange(marker) => fields("out of range", &[], &[marker]),
        DrawMarkerError::MarkerSourceRepeats => "repeats".to_owned(),
        _ => "a failure this test does not name".to_owned(),
    }
}

/// The fields of a refusal from a search, reached by naming every variant.
/// Empty for a refusal from a patch.
fn search_fields(error: &SeqRefError) -> String {
    match error {
        SeqRefError::MarkerMissing {
            batch_index,
            marker,
        } => fields("missing", &[batch_index], &[marker]),
        SeqRefError::MarkerRepeated {
            batch_index,
            marker,
            count,
        } => fields("repeated", &[batch_index, count], &[marker]),
        SeqRefError::MarkerInsideLongerToken {
            batch_index,
            marker,
        } => fields("longer token", &[batch_index], &[marker]),
        SeqRefError::NoSequence { .. }
        | SeqRefError::SpanOutsideData { .. }
        | SeqRefError::SpanHoldsOtherBytes { .. } => String::new(),
        _ => "a refusal this test does not name".to_owned(),
    }
}

/// The fields of a refusal from a patch, reached by naming every variant.
/// Empty for the others.
fn patch_fields(error: &SeqRefError) -> String {
    match error {
        SeqRefError::NoSequence {
            batch_index,
            assigned,
        } => fields("no sequence", &[batch_index, assigned], &[]),
        SeqRefError::SpanOutsideData {
            batch_index,
            start,
            end,
        } => fields("span", &[batch_index, start, end], &[]),
        SeqRefError::SpanHoldsOtherBytes {
            batch_index,
            found,
            start,
            end,
            marker,
        } => {
            let found: &Vec<u8> = found;
            fields("other bytes", &[batch_index, start, end], &[marker]) + &format!(" {found:?}")
        }
        SeqRefError::MarkerMissing { .. }
        | SeqRefError::MarkerRepeated { .. }
        | SeqRefError::MarkerInsideLongerToken { .. } => String::new(),
        _ => "a refusal this test does not name".to_owned(),
    }
}

/// Checks a refusal's fields and, as a standard error, its text.
fn assert_refusal(error: &SeqRefError, fields: &str, text: &str) {
    assert_eq!(search_fields(error) + &patch_fields(error), fields);
    let as_standard: &dyn std::error::Error = error;
    assert_eq!(as_standard.to_string(), text);
    assert!(as_standard.source().is_none());
}

fn reference_to_position_three(marker: i64, start: usize, end: usize) -> SeqRefMarker {
    SeqRefMarker {
        marker,
        batch_index: 3,
        start,
        end,
    }
}

/// Checks a draw failure's fields and, as a standard error, its text.
fn assert_draw_failure(error: &DrawMarkerError, fields: &str, text: &str) {
    assert_eq!(draw_fields(error), fields);
    let as_standard: &dyn std::error::Error = error;
    assert_eq!(as_standard.to_string(), text);
    assert!(as_standard.source().is_none());
}

#[test]
fn given_each_refusal_of_a_marker_source_then_it_is_a_standard_error_and_can_be_matched() {
    let out_of_range = SeqRefMarkers::new(|| Ok::<i64, DrawMarkerError>(5)).draw();
    assert_draw_failure(
        &out_of_range.expect_err("5 is out of range"),
        "out of range [] [5]",
        "sequence reference marker 5 is outside [1000000000000000, 9007199254740991]",
    );
    let mut stuck = SeqRefMarkers::new(|| Ok::<i64, DrawMarkerError>(MIN_SEQ_REF_MARKER));
    assert_eq!(stuck.draw(), Ok(MIN_SEQ_REF_MARKER));
    assert_draw_failure(
        &stuck.draw().expect_err("the source repeats"),
        "repeats",
        "the sequence reference marker source returned a marker already in use 8 times in a row",
    );
}

#[test]
fn given_each_refusal_of_a_search_then_it_is_a_standard_error_and_can_be_matched() {
    let find = |data: &str| {
        find_seq_ref_markers(data.as_bytes(), &[reference_to_position_three(77, 0, 0)])
    };
    assert_refusal(
        &find("[]").expect_err("missing"),
        "missing [3] [77]",
        "reference to batch position 3: its marker 77 is missing from the encoded data",
    );
    assert_refusal(
        &find("[77,77]").expect_err("repeated"),
        "repeated [3, 2] [77]",
        "reference to batch position 3: its marker 77 occurs 2 times in the encoded data",
    );
    assert_refusal(
        &find("[77.5]").expect_err("a longer token"),
        "longer token [3] [77]",
        "reference to batch position 3: its marker 77 occurs inside a longer token in the encoded data",
    );
}

#[test]
fn given_each_refusal_of_a_patch_then_it_is_a_standard_error_and_can_be_matched() {
    let patch = |start, end, values: &[i64]| {
        let marker = reference_to_position_three(77, start, end);
        patch_seq_ref_markers(b"[77,8]", &[marker], &seqs(values).expect("sequences"))
            .map(Cow::into_owned)
    };
    assert_refusal(
        &patch(1, 3, &[1, 2, 3]).expect_err("no fourth sequence"),
        "no sequence [3, 3] []",
        "reference to batch position 3: 3 sequences are assigned",
    );
    assert_refusal(
        &patch(5, 9, &[]).expect_err("the span is past the data"),
        "span [3, 5, 9] []",
        "reference to batch position 3: its marker's span 5:9 is not in the encoded data",
    );
    assert_refusal(
        &patch(4, 5, &[]).expect_err("the span holds 8"),
        "other bytes [3, 4, 5] [77] [56]",
        "reference to batch position 3: the encoded data holds \"8\" at 4:5, not its marker 77",
    );
}

/// Patches with markers and sequences that live only inside this function:
/// the result borrows from the data alone.
fn patched_with_local_markers(data: &[u8]) -> Result<Cow<'_, [u8]>, SeqRefError> {
    let located: Vec<SeqRefMarker> =
        find_seq_ref_markers(data, &[SeqRefMarker::default()]).unwrap_or_default();
    let seqs: Vec<Seq> = seqs(&[17]).unwrap_or_default();
    patch_seq_ref_markers(data, &located, &seqs)
}

#[test]
fn given_markers_and_sequences_that_do_not_outlive_the_call_then_the_patched_data_is_returned() {
    let patched = patched_with_local_markers(br#"{"earlier":0}"#).expect("it is patched");
    assert_eq!(&*patched, br#"{"earlier":17}"#);
    assert!(matches!(patched, Cow::Owned(_)));
    let no_markers = patched_with_local_markers(br#"{"earlier":null}"#).expect("no markers");
    assert_eq!(&*no_markers, br#"{"earlier":null}"#);
    assert!(matches!(no_markers, Cow::Borrowed(_)));
}

fn assert_shared_debug<T: std::fmt::Debug + Send + Sync>() {}

#[test]
fn given_each_sequence_reference_type_then_it_has_the_traits_an_application_relies_on() {
    assert_value_type::<SeqRefError>();
    assert_value_type::<SeqRefMarker>();
    assert_copied_default::<SeqRefMarker>();
    assert_shared_debug::<SeqRefMarkers<fn() -> Result<i64, DrawMarkerError>>>();
    assert_value_type::<DrawMarkerError>();
    assert_value_type::<RandomSourceError>();
    assert_copy_type::<RandomSourceError>();
}
