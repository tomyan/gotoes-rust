//! The start a `Last-Event-ID` names, from Go's `sse/query_options.go`
//! (`streamOptions` reads the header) and `sse/handler_resume_test.go`.
//! The stream route's tests (`routes/stream/request_tests.rs`) check
//! that the route resumes from it; these check the reading itself.

use gotoes::{ParseSeqError, Seq, Start};
use gotoes_testkit::seq;
use http::HeaderValue;

use super::resume_start;
use crate::request_error::StreamRequestError;

/// `resume_start` with the header value `text`, which the test knows
/// `HeaderValue` can hold.
fn resume(text: Option<&str>) -> Result<Option<Start>, StreamRequestError> {
    let value = text.map(|text| HeaderValue::from_str(text).expect("a header value"));
    resume_start(value.as_ref())
}

// Go: TestHandler_GivenInvalidLastEventID_WhenSubscriberConnects_ThenRejectsBeforeQuery
// (the refusal and its text; the route's tests hold the 400 and that no
// query is made).
#[test]
fn given_an_invalid_last_event_id_then_it_is_refused_with_go_s_text() {
    for last_event_id in ["not-a-sequence", "-1"] {
        let refusal = resume(Some(last_event_id)).expect_err("an invalid Last-Event-ID is refused");
        assert!(
            matches!(refusal, StreamRequestError::InvalidLastEventId(_)),
            "{last_event_id}"
        );
        assert_eq!(
            refusal.to_string(),
            "invalid Last-Event-ID",
            "{last_event_id}"
        );
    }
}

// Go's `Header.Get` gives "" for a header that is not there, and
// `streamOptions` keeps the configured start for "".
#[test]
fn given_no_header_or_an_empty_one_then_there_is_no_resume() {
    assert_eq!(resume(None), Ok(None));
    assert_eq!(resume(Some("")), Ok(None));
}

#[test]
fn given_a_sequence_then_the_resume_is_after_it_and_zero_is_the_beginning() {
    for (header, start) in [
        ("12", Start::AfterSeq(seq(12))),
        ("1", Start::AfterSeq(seq(1))),
        ("9223372036854775807", Start::AfterSeq(seq(i64::MAX))),
        ("0", Start::Beginning),
    ] {
        assert_eq!(resume(Some(header)), Ok(Some(start)), "{header}");
    }
}

/// The sequence `resume_start` resumes after for a header value: 0 for a
/// resume from the beginning, which is Go's `SinceSequence: 0`.
fn since(text: &str) -> Result<Option<i64>, StreamRequestError> {
    resume(Some(text)).map(|start| match start {
        Some(Start::AfterSeq(after)) => Some(after.get()),
        Some(Start::Beginning) => Some(0),
        _ => None,
    })
}

#[test]
fn given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted() {
    let accepted = [
        ("0", 0),
        ("-0", 0),
        ("+0", 0),
        ("000", 0),
        ("1", 1),
        ("+1", 1),
        ("+7", 7),
        ("07", 7),
        ("9223372036854775807", i64::MAX),
        ("0000000000000000000000000000000000000007", 7),
    ];
    for (text, sequence) in accepted {
        assert_eq!(since(text), Ok(Some(sequence)), "{text:?}");
    }
}

#[test]
fn given_text_that_is_not_a_sequence_then_it_is_refused() {
    let refused = [
        "9223372036854775808",
        "-9223372036854775808",
        " 7",
        "7 ",
        "7.0",
        "1e3",
        "0x7",
        " ",
        "\t",
        "\t7",
        "  ",
    ];
    for text in refused {
        assert!(since(text).is_err(), "{text:?} must be refused");
    }
}

// Go's ParseInt refuses each byte that is not an ASCII digit or sign,
// with the same 400; a value `to_str` refuses is not text.
#[test]
fn given_a_value_that_is_not_visible_ascii_then_it_is_refused_as_not_text() {
    let values: [&[u8]; 5] = [
        b"\xff",
        b"7\x80",
        "\u{667}".as_bytes(),
        "\u{ff17}".as_bytes(),
        b"\x7f7",
    ];
    for bytes in values.into_iter().take(4) {
        let value = HeaderValue::from_bytes(bytes).expect("a header value");
        let refusal = resume_start(Some(&value)).expect_err("a value that is not text is refused");
        assert_eq!(refusal, StreamRequestError::LastEventIdNotText, "{bytes:?}");
        assert_eq!(refusal.to_string(), "invalid Last-Event-ID");
    }
    assert!(
        HeaderValue::from_bytes(values[4]).is_err(),
        "DEL cannot be sent"
    );
}

/// The decimal digits of 2^power + 7, built by doubling a decimal string, so
/// that no integer type limits the size.
fn power_of_two_plus_seven(power: u32) -> String {
    // Least significant digit first.
    let mut digits = vec![1_u8];
    for _ in 0..power {
        let mut carry = 0;
        for digit in &mut digits {
            let doubled = *digit * 2 + carry;
            *digit = doubled % 10;
            carry = doubled / 10;
        }
        if carry > 0 {
            digits.push(carry);
        }
    }
    let mut carry = 7;
    for digit in &mut digits {
        let sum = *digit + carry;
        *digit = sum % 10;
        carry = sum / 10;
    }
    if carry > 0 {
        digits.push(carry);
    }
    digits
        .iter()
        .rev()
        .map(|digit| char::from(b'0' + digit))
        .collect()
}

#[test]
fn given_the_decimal_doubling_then_it_writes_powers_of_two_plus_seven() {
    assert_eq!(power_of_two_plus_seven(0), "8");
    assert_eq!(power_of_two_plus_seven(10), "1031");
    assert_eq!(power_of_two_plus_seven(63), "9223372036854775815");
    assert_eq!(
        power_of_two_plus_seven(128),
        "340282366920938463463374607431768211463"
    );
}

#[test]
fn given_a_number_past_the_largest_sequence_at_any_size_then_it_is_refused() {
    // Go's strconv.ParseInt refuses every value outside int64 with a range
    // error. A parser that wraps would read 2^64 + 7, or 2^128 + 7 with a
    // wider accumulator, as 7. Each power of two from 2^63 to 2^300 is
    // tried, plus 7, in each written form: wider than any integer type.
    for power in 63..=300 {
        let past = power_of_two_plus_seven(power);
        for text in [
            past.clone(),
            format!("-{past}"),
            format!("+{past}"),
            format!("000{past}"),
        ] {
            assert!(since(&text).is_err(), "{text:?} must be refused");
        }
    }
    for digits in [41, 60, 100] {
        let text = format!("1{}", "0".repeat(digits - 1));
        assert!(since(&text).is_err(), "{digits} digits must be refused");
    }
}

#[test]
fn given_an_invalid_last_event_id_then_the_reason_is_seq_s_and_is_the_source() {
    for (text, below_one) in [("-1", true), ("-9223372036854775808", true), ("abc", false)] {
        let Err(refusal) = resume(Some(text)) else {
            panic!("{text:?} must be refused");
        };
        let reason = text.parse::<Seq>().expect_err("not a sequence");
        assert_eq!(
            refusal,
            StreamRequestError::InvalidLastEventId(reason.clone())
        );
        assert_eq!(
            matches!(reason, ParseSeqError::OutOfRange(_)),
            below_one,
            "{text}"
        );
        let as_standard: &dyn std::error::Error = &refusal;
        let source = as_standard.source().map(ToString::to_string);
        assert_eq!(source, Some(reason.to_string()), "{text}");
    }
}

// TIDY "2026-12-05, slice I3" item 6 (the adversary's survivor m22): a tab
// is text to `HeaderValue::to_str`, so a value holding one is refused by
// the sequence's parser, as `InvalidLastEventId`, with the parser's reason
// as its source, and not as `LastEventIdNotText`.
#[test]
fn given_a_last_event_id_holding_a_tab_then_it_is_refused_as_not_a_sequence_with_a_source() {
    for text in ["\t", "\t7", "7\t8", "7\t"] {
        let refusal = resume(Some(text)).expect_err("a tab is refused");
        let reason = text.parse::<Seq>().expect_err("not a sequence");
        assert_eq!(
            refusal,
            StreamRequestError::InvalidLastEventId(reason.clone()),
            "{text:?}"
        );
        let as_standard: &dyn std::error::Error = &refusal;
        let source = as_standard.source().map(ToString::to_string);
        assert_eq!(source, Some(reason.to_string()), "{text:?}");
    }
}
