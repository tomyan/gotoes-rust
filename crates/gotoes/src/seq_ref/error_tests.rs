//! The text of each refusal is Go's, word for word. The texts with Go's
//! own tests are also checked where those tests are ported, and against
//! `golden/seq_ref.json`.

use std::error::Error;

use super::SeqRefError;

/// Checks each refusal's text.
fn assert_texts(cases: &[(SeqRefError, &str)]) {
    for (error, text) in cases {
        assert_eq!(&error.to_string(), text, "{error:?}");
    }
}

#[test]
fn given_each_refusal_of_a_marker_source_then_its_text_is_gos() {
    assert_texts(&[
        (
            SeqRefError::Draw("no random source".to_owned()),
            "draw a sequence reference marker: no random source",
        ),
        (
            SeqRefError::MarkerOutOfRange(-3),
            "sequence reference marker -3 is outside [1000000000000000, 9007199254740991]",
        ),
        (
            SeqRefError::MarkerSourceRepeats,
            "the sequence reference marker source returned a marker already in use 8 times in a row",
        ),
    ]);
}

#[test]
fn given_each_refusal_of_a_search_then_its_text_is_gos() {
    assert_texts(&[
        (
            SeqRefError::MarkerMissing {
                batch_index: 3,
                marker: 42,
            },
            "reference to batch position 3: its marker 42 is missing from the encoded data",
        ),
        (
            SeqRefError::MarkerRepeated {
                batch_index: 3,
                marker: 42,
                count: 5,
            },
            "reference to batch position 3: its marker 42 occurs 5 times in the encoded data",
        ),
        (
            SeqRefError::MarkerInsideLongerToken {
                batch_index: 3,
                marker: 42,
            },
            "reference to batch position 3: its marker 42 occurs inside a longer token in the encoded data",
        ),
    ]);
}

#[test]
fn given_each_refusal_of_a_patch_then_its_text_is_gos() {
    assert_texts(&[
        (
            SeqRefError::NoSequence {
                batch_index: 3,
                assigned: 2,
            },
            "reference to batch position 3: 2 sequences are assigned",
        ),
        (
            SeqRefError::SpanOutsideData {
                batch_index: 3,
                start: 6,
                end: 9,
            },
            "reference to batch position 3: its marker's span 6:9 is not in the encoded data",
        ),
        (
            SeqRefError::SpanHoldsOtherBytes {
                batch_index: 3,
                found: b"a\"b\\\n\xff".to_vec(),
                start: 6,
                end: 12,
                marker: 42,
            },
            r#"reference to batch position 3: the encoded data holds "a\"b\\\n\xff" at 6:12, not its marker 42"#,
        ),
    ]);
}

#[test]
fn given_a_refusal_then_it_is_a_standard_error_with_no_source() {
    let error = SeqRefError::MarkerSourceRepeats;
    let standard: &dyn Error = &error;
    assert!(standard.source().is_none());
}

#[test]
fn given_bytes_in_a_span_that_are_valid_text_past_ascii_then_they_are_written_as_they_are() {
    let error = SeqRefError::SpanHoldsOtherBytes {
        batch_index: 0,
        found: "caf\u{e9} \u{20ac} \u{1f600} \u{fffd}".as_bytes().to_vec(),
        start: 1,
        end: 19,
        marker: 42,
    };
    assert_eq!(
        error.to_string(),
        "reference to batch position 0: the encoded data holds \"caf\u{e9} \u{20ac} \u{1f600} \u{fffd}\" at 1:19, not its marker 42"
    );
}
