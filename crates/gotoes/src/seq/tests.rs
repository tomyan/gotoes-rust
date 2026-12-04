//! Tests for sequences. Go has no sequence type: its sequences are `int64`
//! and its stores assign them from 1. The text form is what Go's
//! `strconv.ParseInt(text, 10, 64)` reads, which `gotoes-server` checks
//! against Go case by case for the `Last-Event-ID` header.

use std::collections::{BTreeSet, HashSet};
use std::error::Error as _;

use super::{ParseSeqError, Seq, SeqOutOfRange};
use crate::{StoreError, StoreErrorKind};

fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a test's sequence is 1 or more")
}

#[test]
fn given_an_integer_from_one_to_the_largest_then_it_is_a_sequence_holding_it() {
    for value in [1, 2, 7, 1 << 53, i64::MAX - 1, i64::MAX] {
        let sequence = Seq::try_from(value).expect("1 or more is a sequence");
        assert_eq!(sequence.get(), value);
        assert_eq!(i64::from(sequence), value);
    }
}

#[test]
fn given_an_integer_below_one_then_it_is_refused_carrying_it() {
    for value in [0, -1, -2, i64::MIN + 1, i64::MIN] {
        let refused = Seq::try_from(value).expect_err("below 1 is refused");
        assert_eq!(refused.value(), value);
        assert_eq!(refused.to_string(), format!("sequence {value} is below 1"));
        assert!(refused.source().is_none());
        assert_eq!(refused.kind(), StoreErrorKind::Other);
    }
}

#[test]
fn given_text_go_reads_as_a_positive_integer_then_it_is_a_sequence() {
    let accepted = [
        ("1", 1),
        ("7", 7),
        ("+7", 7),
        ("07", 7),
        ("0000000000000000000000000000000000000007", 7),
        ("9223372036854775807", i64::MAX),
        ("+9223372036854775807", i64::MAX),
    ];
    for (text, value) in accepted {
        assert_eq!(text.parse::<Seq>(), Ok(seq(value)), "{text:?}");
    }
}

#[test]
fn given_text_of_an_integer_below_one_then_it_is_refused_as_out_of_range() {
    for (text, value) in [
        ("0", 0),
        ("-0", 0),
        ("+0", 0),
        ("-1", -1),
        ("-9223372036854775808", i64::MIN),
    ] {
        let refused = text.parse::<Seq>().expect_err("below 1 is refused");
        let ParseSeqError::OutOfRange(out_of_range) = &refused else {
            panic!("{text:?} is an integer: {refused:?}");
        };
        assert_eq!(out_of_range.value(), value, "{text:?}");
        assert_eq!(refused.to_string(), format!("sequence {value} is below 1"));
        assert!(refused.source().is_none(), "{text:?}");
        assert_eq!(refused.kind(), StoreErrorKind::Other);
    }
}

#[test]
fn given_text_that_is_not_a_decimal_integer_of_64_bits_then_it_is_refused_as_such() {
    let refused = [
        "",
        " ",
        "+",
        "-",
        "++7",
        "--7",
        " 7",
        "7 ",
        "\t7",
        "7\n",
        "7.0",
        "1e3",
        "1_000",
        "0x7",
        "0b1",
        "0o7",
        "abc",
        "٣",
        "9223372036854775808",
        "-9223372036854775809",
        "100000000000000000000000000000000000000000",
    ];
    for text in refused {
        let error = text.parse::<Seq>().expect_err("not a sequence");
        let ParseSeqError::NotAnInteger(cause) = &error else {
            panic!("{text:?} is not an integer: {error:?}");
        };
        assert_eq!(
            error.to_string(),
            "not a decimal integer that fits 64 signed bits",
            "{text:?}"
        );
        let source = error.source().expect("the parser's error is the source");
        assert_eq!(source.to_string(), cause.to_string(), "{text:?}");
        assert_eq!(error.kind(), StoreErrorKind::Other);
    }
}

#[test]
fn given_a_sequence_when_displayed_then_it_is_written_as_its_integer_is() {
    for value in [1, 42, i64::MAX] {
        assert_eq!(seq(value).to_string(), value.to_string());
    }
    assert_eq!(format!("{:>6}", seq(42)), "    42");
    assert_eq!(format!("{:<6}|", seq(42)), "42    |");
    assert_eq!(format!("{:06}", seq(42)), "000042");
    assert_eq!(format!("{:+}", seq(42)), "+42");
}

#[test]
fn given_sequences_then_they_are_ordered_and_hashed_as_their_integers() {
    let values = [9, 1, i64::MAX, 3, 3];
    let ordered: BTreeSet<Seq> = values.into_iter().map(seq).collect();
    let integers: Vec<i64> = ordered.into_iter().map(Seq::get).collect();
    assert_eq!(integers, [1, 3, 9, i64::MAX]);
    let hashed: HashSet<Seq> = values.into_iter().map(seq).collect();
    assert_eq!(hashed.len(), 4);
    assert!(hashed.contains(&seq(i64::MAX)));
    assert!(seq(1) < seq(2));
    assert_eq!(seq(5).max(seq(4)), seq(5));
}

#[test]
fn given_a_sequence_when_encoded_then_it_is_a_json_integer() {
    for value in [1, 7, i64::MAX] {
        let encoded = serde_json::to_string(&seq(value)).expect("a sequence encodes");
        assert_eq!(encoded, value.to_string());
        let decoded: Seq = serde_json::from_str(&encoded).expect("it decodes");
        assert_eq!(decoded, seq(value));
    }
}

#[test]
fn given_json_that_is_not_an_integer_from_one_when_decoded_then_it_is_refused() {
    for below_one in ["0", "-1", "-9223372036854775808"] {
        let error = serde_json::from_str::<Seq>(below_one).expect_err("below 1 is refused");
        assert!(
            error.to_string().contains("is below 1"),
            "{below_one}: {error}"
        );
    }
    let not_integers = [
        "9223372036854775808",
        "18446744073709551616",
        "-0",
        "7.0",
        "1e0",
        "7.5",
        r#""7""#,
        "null",
        "true",
        "[7]",
        "{}",
    ];
    for text in not_integers {
        assert!(
            serde_json::from_str::<Seq>(text).is_err(),
            "{text} must be refused"
        );
    }
}

#[test]
fn given_the_two_refusals_then_each_is_a_value_that_can_be_compared_and_copied() {
    let out_of_range: SeqOutOfRange = Seq::try_from(-4).expect_err("below 1");
    let copy = out_of_range;
    assert_eq!(copy, out_of_range);
    assert_ne!(Seq::try_from(-5).expect_err("below 1"), out_of_range);
    let parsed = "-4".parse::<Seq>().expect_err("below 1");
    assert_eq!(parsed, ParseSeqError::OutOfRange(out_of_range));
    assert_ne!("x".parse::<Seq>().expect_err("not an integer"), parsed);
}
