//! Tests for the append response (`PROTOCOL.md` sections 2 and 4, and the
//! decisions S4, S5, W4 and W14 of section 12). There is no Go
//! implementation of the protocol: the reference is the specification.

use gotoes::Seq;

use super::AppendResponse;
use crate::support_tests::refusal;

/// The sequence `value`. Panics when it is below 1.
fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("the test's sequence is 1 or above")
}

fn response(json: &str) -> AppendResponse {
    serde_json::from_str(json).unwrap_or_else(|error| panic!("{json} does not decode: {error}"))
}

/// A response body and the `seq` it decodes to. Section 2: a sequence in a
/// success response is an integer from 1 to 2^53 - 1.
const RESPONSES: &[(&str, i64)] = &[
    (r#"{"seq":12345}"#, 12345),
    (r#"{"seq":1}"#, 1),
    (r#"{"seq":2}"#, 2),
    (r#"{"seq":9007199254740990}"#, 9_007_199_254_740_990),
    (r#"{"seq":9007199254740991}"#, crate::MAX_SEQUENCE),
];

#[test]
fn given_a_response_then_seq_decodes() {
    for &(json, seq) in RESPONSES {
        assert_eq!(
            response(json),
            AppendResponse {
                seq: self::seq(seq)
            },
            "{json}"
        );
        assert_eq!(
            response(json),
            AppendResponse::from(self::seq(seq)),
            "{json}"
        );
    }
}

#[test]
fn given_a_response_then_it_encodes_as_seq_alone() {
    let encoded = serde_json::to_string(&AppendResponse::from(seq(12345))).expect("it encodes");
    assert_eq!(encoded, r#"{"seq":12345}"#);
}

/// The refusal of a `seq` that is not a sequence a server may issue.
const SEQ_RANGE: &str = "field `seq` must be an integer from 1 to 9007199254740991";

const RESPONSE_REFUSALS: &[(&str, &str)] = &[
    ("{}", "field `seq` is required"),
    (r#"{"seq":null}"#, "field `seq` is required"),
    (r#"{"Seq":7}"#, "field `seq` is required"),
    (r#"{"sequence":7}"#, "field `seq` is required"),
    (r#"{"existing":true}"#, "field `seq` is required"),
    (r#"{"seq":"7"}"#, SEQ_RANGE),
    (r#"{"seq":7.5}"#, SEQ_RANGE),
    (r#"{"seq":7.0}"#, SEQ_RANGE),
    (r#"{"seq":1e0}"#, SEQ_RANGE),
    (r#"{"seq":7E0}"#, SEQ_RANGE),
    (r#"{"seq":[7]}"#, SEQ_RANGE),
    (r#"{"seq":true}"#, SEQ_RANGE),
    (r#"{"seq":0}"#, SEQ_RANGE),
    (r#"{"seq":-0}"#, SEQ_RANGE),
    (r#"{"seq":-1}"#, SEQ_RANGE),
    (r#"{"seq":-9007199254740991}"#, SEQ_RANGE),
    (r#"{"seq":-9223372036854775808}"#, SEQ_RANGE),
    (r#"{"seq":9007199254740992}"#, SEQ_RANGE),
    (r#"{"seq":9007199254740993}"#, SEQ_RANGE),
    (r#"{"seq":18014398509481983}"#, SEQ_RANGE),
    (r#"{"seq":9223372036854775807}"#, SEQ_RANGE),
    (r#"{"seq":9223372036854775808}"#, SEQ_RANGE),
    (r#"{"seq":18446744073709551616}"#, SEQ_RANGE),
    (r#"{"seq":7,"seq":0}"#, SEQ_RANGE),
    ("[12345]", "invalid type: sequence, expected a JSON object"),
    (
        "12345",
        "invalid type: integer `12345`, expected a JSON object",
    ),
];

#[test]
fn given_a_response_of_another_shape_or_out_of_range_then_it_is_refused_by_field() {
    for &(body, wanted) in RESPONSE_REFUSALS {
        assert_eq!(refusal::<AppendResponse>(body), wanted, "{body}");
    }
}

// Section 2 and decision W4: a client ignores a response field the
// document does not define. Decision S4 removed `existing`, so it is now
// such a field, whatever its value.
#[test]
fn given_a_response_with_a_field_the_protocol_does_not_define_then_it_is_ignored() {
    for json in [
        r#"{"seq":7,"served_by":"replica-1"}"#,
        r#"{"seq":7,"existing":true}"#,
        r#"{"existing":true,"seq":7}"#,
        r#"{"seq":7,"existing":"yes"}"#,
        r#"{"seq":7,"existing":null}"#,
    ] {
        assert_eq!(response(json), AppendResponse::from(seq(7)), "{json}");
    }
}

// Section 2: a client ignores a response field the protocol does not
// define, also when it is written twice, and reads a defined field written
// twice as its last value.
#[test]
fn given_a_response_with_a_field_written_twice_then_the_last_value_counts() {
    for (json, seq) in [
        (r#"{"seq":7,"seq":8}"#, 8),
        (r#"{"seq":0,"seq":8}"#, 8),
        (r#"{"seq":7,"x":1,"x":2}"#, 7),
        (r#"{"x":{"y":1,"y":2},"seq":7}"#, 7),
        (r#"{"seq":null,"seq":7}"#, 7),
    ] {
        let response: AppendResponse = serde_json::from_str(json).expect("it decodes");
        assert_eq!(response.seq.get(), seq, "{json}");
    }
}

// Decision W18 reads a field written twice as its last value, and section 2
// reads `null` as absent, so a last `null` leaves the field absent.
#[test]
fn given_a_field_whose_last_value_is_null_then_it_is_absent() {
    assert_eq!(
        refusal::<AppendResponse>(r#"{"seq":7,"seq":null}"#),
        "field `seq` is required"
    );
}
