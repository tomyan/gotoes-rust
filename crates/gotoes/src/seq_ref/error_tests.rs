//! The text of each refusal is Go's, word for word, with one exception:
//! `SpanHoldsOtherBytes` quotes the bytes in the span, and a UTF-8 character
//! past ASCII that Go's `unicode.IsPrint` calls unprintable is written here
//! as it is, where Go writes `\u` and four digits or `\U` and eight. The
//! last test of this file holds the form written here. The texts with Go's
//! own tests are also checked where those tests are ported, and against
//! `golden/seq_ref.json`.

use std::error::Error;

use super::draw_error::RandomSourceError;
use super::{DrawMarkerError, SeqRefError};

/// Checks each refusal's text.
fn assert_texts(cases: &[(SeqRefError, &str)]) {
    for (error, text) in cases {
        assert_eq!(&error.to_string(), text, "{error:?}");
    }
}

#[test]
fn given_each_failure_of_a_marker_source_then_its_text_is_gos() {
    let unsupported = getrandom::Error::UNSUPPORTED;
    let cases = [
        (
            DrawMarkerError::RandomSource(RandomSourceError::new(unsupported)),
            format!("draw a sequence reference marker: {unsupported}"),
        ),
        (
            DrawMarkerError::MarkerOutOfRange(-3),
            "sequence reference marker -3 is outside [1000000000000000, 9007199254740991]"
                .to_owned(),
        ),
        (
            DrawMarkerError::MarkerSourceRepeats,
            "the sequence reference marker source returned a marker already in use 8 times in a row"
                .to_owned(),
        ),
    ];
    for (error, text) in cases {
        assert_eq!(error.to_string(), text, "{error:?}");
    }
    let random = RandomSourceError::new(unsupported);
    assert_eq!(random.to_string(), unsupported.to_string());
    assert!(Error::source(&random).is_none());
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
    let error = SeqRefError::MarkerMissing {
        batch_index: 0,
        marker: 42,
    };
    let standard: &dyn Error = &error;
    assert!(standard.source().is_none());
    let repeats = DrawMarkerError::MarkerSourceRepeats;
    let standard: &dyn Error = &repeats;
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

/// The text of the refusal for a span holding `found`.
fn held_text(found: &str) -> String {
    let error = SeqRefError::SpanHoldsOtherBytes {
        batch_index: 0,
        found: found.as_bytes().to_vec(),
        start: 0,
        end: found.len(),
        marker: 42,
    };
    error.to_string()
}

// This is the one text that is not Go's. Go's `%q` writes each of these
// characters, which its `unicode.IsPrint` calls unprintable, as `\u0085`,
// `\u00a0`, `\u00ad`, `\u2028`, `\u200b`, `\ufeff`, `\u0378`,
// `\ue000` and `\U000e0001`. U+0378 is not assigned and U+E000 is for
// private use.
#[test]
fn given_a_character_past_ascii_that_go_calls_unprintable_then_it_is_written_as_it_is() {
    let cases = [
        ("\u{85}", 2),
        ("\u{a0}", 2),
        ("\u{ad}", 2),
        ("\u{2028}", 3),
        ("\u{200b}", 3),
        ("\u{feff}", 3),
        ("\u{378}", 2),
        ("\u{e000}", 3),
        ("\u{e0001}", 4),
    ];
    for (found, length) in cases {
        assert_eq!(
            held_text(found),
            format!(
                "reference to batch position 0: the encoded data holds \"{found}\" at 0:{length}, not its marker 42"
            ),
            "{}",
            found.escape_unicode()
        );
    }
}
