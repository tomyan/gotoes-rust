//! `patch_seq_ref_markers`, ported from Go's
//! `internal/store/seq_ref_patch_test.go`.

use std::borrow::Cow;

use super::{SeqRefError, SeqRefMarker, find_seq_ref_markers, patch_seq_ref_markers};

const MARKER_A: i64 = 1_234_567_890_123_456;
const MARKER_B: i64 = 6_543_210_987_654_321;

/// A marker not yet located.
fn reference(marker: i64, batch_index: usize) -> SeqRefMarker {
    SeqRefMarker {
        marker,
        batch_index,
        ..SeqRefMarker::default()
    }
}

/// Go's `locate`.
fn locate(data: &[u8], markers: &[SeqRefMarker]) -> Vec<SeqRefMarker> {
    find_seq_ref_markers(data, markers).expect("the markers are located")
}

// Go: TestPatchSeqRefMarkers_GivenTwoMarkersInNestedData_WhenPatched_ThenEachHoldsItsPositionsSequenceAndNothingElseChanges
#[test]
fn given_two_markers_in_nested_data_when_patched_then_each_holds_its_positions_sequence_and_nothing_else_changes()
 {
    // The markers are given out of data order.
    let data = br#"{"inner":{"ref":{"batch_index":1234567890123456}}, "z":1, "refs":[{"batch_index":6543210987654321}]}"#;
    let markers = locate(data, &[reference(MARKER_B, 0), reference(MARKER_A, 2)]);

    let patched = patch_seq_ref_markers(data, &markers, &[10, 11, 12]).expect("it is patched");

    assert_eq!(
        String::from_utf8_lossy(&patched),
        r#"{"inner":{"ref":{"batch_index":12}}, "z":1, "refs":[{"batch_index":10}]}"#
    );
}

// Go: TestPatchSeqRefMarkers_GivenNoMarkers_WhenPatched_ThenTheDataIsReturnedUnchanged
#[test]
fn given_no_markers_when_patched_then_the_data_is_returned_unchanged() {
    let data = br#"{"inner":{},  "refs":[]}"#;

    let patched = patch_seq_ref_markers(data, &[], &[10]).expect("nothing is refused");

    assert_eq!(&*patched, data);
    // Go returns the slice it was given; here the data is borrowed, not copied.
    assert!(matches!(patched, Cow::Borrowed(_)));
}

#[test]
fn given_a_marker_when_patched_then_the_result_is_new_bytes() {
    let data = br#"{"batch_index":1234567890123456}"#;
    let markers = locate(data, &[reference(MARKER_A, 0)]);

    let patched = patch_seq_ref_markers(data, &markers, &[MARKER_A]).expect("it is patched");

    assert_eq!(&*patched, data, "the sequence equals the marker");
    assert!(matches!(patched, Cow::Owned(_)));
}

// Go: TestPatchSeqRefMarkers_GivenAMarkerNamingAPositionWithoutASequence_WhenPatched_ThenRefuses
#[test]
fn given_a_marker_naming_a_position_without_a_sequence_when_patched_then_refuses() {
    let data = br#"{"batch_index":1234567890123456}"#;
    let markers = locate(data, &[reference(MARKER_A, 1)]);

    let error = patch_seq_ref_markers(data, &markers, &[10]).expect_err("position 1 has none");

    assert_eq!(
        error,
        SeqRefError::NoSequence {
            batch_index: 1,
            assigned: 1
        }
    );
    assert_eq!(
        error.to_string(),
        "reference to batch position 1: 1 sequences are assigned"
    );
}

// Go: TestPatchSeqRefMarkers_GivenASpanNotHoldingTheMarker_WhenPatched_ThenRefuses
#[test]
fn given_a_span_not_holding_the_marker_when_patched_then_refuses() {
    // Located in other data.
    let markers = locate(
        br#"{"batch_index":1234567890123456}"#,
        &[reference(MARKER_A, 0)],
    );

    let error = patch_seq_ref_markers(br#"{"batch_index":6543210987654321}"#, &markers, &[10])
        .expect_err("the span holds another number");

    assert_eq!(
        error,
        SeqRefError::SpanHoldsOtherBytes {
            batch_index: 0,
            found: b"6543210987654321".to_vec(),
            start: 15,
            end: 31,
            marker: MARKER_A
        }
    );
    assert_eq!(
        error.to_string(),
        r#"reference to batch position 0: the encoded data holds "6543210987654321" at 15:31, not its marker 1234567890123456"#
    );
}

// Go: TestPatchSeqRefMarkers_GivenASpanPastTheData_WhenPatched_ThenRefuses
#[test]
fn given_a_span_past_the_data_when_patched_then_refuses() {
    let marker = SeqRefMarker {
        marker: MARKER_A,
        batch_index: 0,
        start: 1,
        end: 17,
    };

    let error = patch_seq_ref_markers(b"{}", &[marker], &[10]).expect_err("the span is past it");

    assert_eq!(
        error,
        SeqRefError::SpanOutsideData {
            batch_index: 0,
            start: 1,
            end: 17
        }
    );
    assert_eq!(
        error.to_string(),
        "reference to batch position 0: its marker's span 1:17 is not in the encoded data"
    );
}
