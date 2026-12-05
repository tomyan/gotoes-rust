//! `find_seq_ref_markers`, ported from Go's
//! `internal/store/seq_ref_find_test.go`.

use super::{SeqRefError, SeqRefMarker, find_seq_ref_markers};

pub(super) const MARKER_A: i64 = 1_234_567_890_123_456;
pub(super) const MARKER_B: i64 = 6_543_210_987_654_321;

/// A marker not yet located.
pub(super) fn reference(marker: i64, batch_index: usize) -> SeqRefMarker {
    SeqRefMarker {
        marker,
        batch_index,
        ..SeqRefMarker::default()
    }
}

/// The text of the refusal for one reference with marker A to position 0.
fn refusal(data: &str) -> String {
    find_seq_ref_markers(data.as_bytes(), &[reference(MARKER_A, 0)])
        .expect_err("the marker is refused")
        .to_string()
}

// Go: TestFindSeqRefMarkers_GivenTwoMarkersInNestedData_WhenFound_ThenEachIsLocatedAtItsDigits
#[test]
fn given_two_markers_in_nested_data_when_found_then_each_is_located_at_its_digits() {
    let data = br#"{"inner":{"ref":{"batch_index":1234567890123456}},"refs":[{"batch_index":6543210987654321}]}"#;

    let located = find_seq_ref_markers(data, &[reference(MARKER_A, 2), reference(MARKER_B, 0)]);

    let expected = vec![
        SeqRefMarker {
            marker: MARKER_A,
            batch_index: 2,
            start: 31,
            end: 47,
        },
        SeqRefMarker {
            marker: MARKER_B,
            batch_index: 0,
            start: 73,
            end: 89,
        },
    ];
    assert_eq!(located, Ok(expected));
    assert_eq!(&data[31..47], b"1234567890123456");
    assert_eq!(&data[73..89], b"6543210987654321");
}

// Go: TestFindSeqRefMarkers_GivenAMarkerEncodedBesideOtherKeys_WhenFound_ThenItIsLocated
#[test]
fn given_a_marker_encoded_beside_other_keys_when_found_then_it_is_located() {
    let data = br#"{"batch_index":1234567890123456,"note":"second"}"#;

    let located = find_seq_ref_markers(data, &[reference(MARKER_A, 0)]);

    let expected = SeqRefMarker {
        marker: MARKER_A,
        batch_index: 0,
        start: 15,
        end: 31,
    };
    assert_eq!(located, Ok(vec![expected]));
}

// Go: TestFindSeqRefMarkers_GivenAMarkerMissingFromTheData_WhenFound_ThenRefusesNamingTheReference
#[test]
fn given_a_marker_missing_from_the_data_when_found_then_refuses_naming_the_reference() {
    let data = br#"{"note":"second"}"#;

    let error = find_seq_ref_markers(data, &[reference(MARKER_A, 0)]).expect_err("it is missing");

    assert_eq!(
        error,
        SeqRefError::MarkerMissing {
            batch_index: 0,
            marker: MARKER_A
        }
    );
    assert_eq!(
        error.to_string(),
        "reference to batch position 0: its marker 1234567890123456 is missing from the encoded data"
    );
}

// Go: TestFindSeqRefMarkers_GivenTheMarkerDigitsElsewhereInTheData_WhenFound_ThenRefusesAsRepeated
#[test]
fn given_the_marker_digits_elsewhere_in_the_data_when_found_then_refuses_as_repeated() {
    let cases = [
        (
            "as another number",
            r#"{"ref":{"batch_index":1234567890123456},"amount":1234567890123456}"#,
        ),
        (
            "inside a string",
            r#"{"ref":{"batch_index":1234567890123456},"note":"id 1234567890123456"}"#,
        ),
        (
            "inside a longer number",
            r#"{"ref":{"batch_index":1234567890123456},"amount":91234567890123456}"#,
        ),
    ];
    for (name, data) in cases {
        assert_eq!(
            refusal(data),
            "reference to batch position 0: its marker 1234567890123456 occurs 2 times in the encoded data",
            "{name}"
        );
        assert_eq!(
            find_seq_ref_markers(data.as_bytes(), &[reference(MARKER_A, 0)]),
            Err(SeqRefError::MarkerRepeated {
                batch_index: 0,
                marker: MARKER_A,
                count: 2
            }),
            "{name}"
        );
    }
}

// Go: TestFindSeqRefMarkers_GivenTheOnlyOccurrenceInsideALongerToken_WhenFound_ThenRefuses
#[test]
fn given_the_only_occurrence_inside_a_longer_token_when_found_then_refuses() {
    let cases = [
        ("a digit before", r#"{"batch_index":91234567890123456}"#),
        ("a digit after", r#"{"batch_index":12345678901234567}"#),
        ("a fraction after", r#"{"batch_index":1234567890123456.5}"#),
        ("an exponent", r#"{"batch_index":1234567890123456e3}"#),
        (
            "an upper-case exponent before",
            r#"{"batch_index":1E1234567890123456}"#,
        ),
        (
            "an exponent sign before",
            r#"{"batch_index":1e+1234567890123456}"#,
        ),
        ("a sign before", r#"{"batch_index":-1234567890123456}"#),
    ];
    for (name, data) in cases {
        assert_eq!(
            refusal(data),
            "reference to batch position 0: its marker 1234567890123456 occurs inside a longer token in the encoded data",
            "{name}"
        );
        assert_eq!(
            find_seq_ref_markers(data.as_bytes(), &[reference(MARKER_A, 0)]),
            Err(SeqRefError::MarkerInsideLongerToken {
                batch_index: 0,
                marker: MARKER_A
            }),
            "{name}"
        );
    }
}

// Go: TestFindSeqRefMarkers_GivenNoMarkers_WhenFound_ThenReturnsNone
#[test]
fn given_no_markers_when_found_then_returns_none() {
    let located = find_seq_ref_markers(br#"{"amount":1234567890123456}"#, &[]);

    assert_eq!(located, Ok(Vec::new()));
}

#[test]
fn given_markers_already_located_elsewhere_when_found_then_the_bounds_are_set_afresh() {
    let stale = SeqRefMarker {
        marker: MARKER_A,
        batch_index: 4,
        start: 90,
        end: 91,
    };

    let located = find_seq_ref_markers(b"[1234567890123456]", &[stale]);

    let expected = SeqRefMarker {
        marker: MARKER_A,
        batch_index: 4,
        start: 1,
        end: 17,
    };
    assert_eq!(located, Ok(vec![expected]));
}
