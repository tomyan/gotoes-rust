//! Tests for the batch response (`PROTOCOL.md` section 2). The reference
//! is the specification.

use gotoes::Seq;

use crate::BatchResponse;
use crate::support_tests::refusal;

// Section 2 and decision W14: each sequence of a success response is an
// integer from 1 to 2^53 - 1. Decision W8: an empty batch is answered
// with `{"seqs": []}`.
#[test]
fn given_a_response_then_seqs_decode_and_encode_in_order() {
    let json = r#"{"seqs":[12346,12347,3,1,9007199254740991]}"#;
    let response: BatchResponse = serde_json::from_str(json).expect("it decodes");
    let seqs: Vec<i64> = response.seqs.iter().map(|seq| seq.get()).collect();
    assert_eq!(seqs, [12346, 12347, 3, 1, crate::MAX_SEQUENCE]);
    assert_eq!(BatchResponse::from(response.seqs.clone()), response);
    assert_eq!(serde_json::to_string(&response).expect("it encodes"), json);
    let empty: BatchResponse = serde_json::from_str(r#"{"seqs":[]}"#).expect("it decodes");
    assert_eq!(empty.seqs, Vec::<Seq>::new());
    let extra: BatchResponse =
        serde_json::from_str(r#"{"seqs":[1],"served_by":"a"}"#).expect("it decodes");
    assert_eq!(extra.seqs, [Seq::try_from(1).expect("a sequence")]);
}

/// The refusal of a `seqs` that is not an array of integers.
const NOT_INTEGERS: &str = "field `seqs` must be an array of integers";

const RESPONSE_REFUSALS: &[(&str, &str)] = &[
    ("{}", "field `seqs` is required"),
    (r#"{"seqs":null}"#, "field `seqs` is required"),
    (r#"{"seq":[1]}"#, "field `seqs` is required"),
    (r#"{"Seqs":[1]}"#, "field `seqs` is required"),
    (r#"{"seqs":1}"#, NOT_INTEGERS),
    (r#"{"seqs":"1"}"#, NOT_INTEGERS),
    (r#"{"seqs":{}}"#, NOT_INTEGERS),
    (r#"{"seqs":[1,"2"]}"#, NOT_INTEGERS),
    (r#"{"seqs":[1.5]}"#, NOT_INTEGERS),
    (r#"{"seqs":[null]}"#, NOT_INTEGERS),
    (r#"{"seqs":[18446744073709551616]}"#, NOT_INTEGERS),
    (r#"{"seqs":[-0]}"#, NOT_INTEGERS),
    (r#"{"seqs":[7.0]}"#, NOT_INTEGERS),
    (r#"{"seqs":[1,1e0]}"#, NOT_INTEGERS),
    ("[1]", "invalid type: sequence, expected a JSON object"),
];

#[test]
fn given_a_response_of_another_shape_then_it_is_refused_by_field() {
    for &(body, wanted) in RESPONSE_REFUSALS {
        assert_eq!(refusal::<BatchResponse>(body), wanted, "{body}");
    }
}

/// Sequences no server may issue: below 1 or above 2^53 - 1.
const OUT_OF_RANGE: [&str; 7] = [
    "0",
    "-1",
    "-9223372036854775808",
    "9007199254740992",
    "9007199254740993",
    "18014398509481983",
    "9223372036854775807",
];

#[test]
fn given_a_sequence_out_of_range_at_any_position_then_the_response_is_refused_naming_it() {
    for value in OUT_OF_RANGE {
        for (seqs, position) in [
            (format!("[{value}]"), 0),
            (format!("[{value},5]"), 0),
            (format!("[5,{value}]"), 1),
            (format!("[1,2,{value},4]"), 2),
            (format!("[1,9007199254740991,3,{value}]"), 3),
        ] {
            let body = format!(r#"{{"seqs":{seqs}}}"#);
            let wanted =
                format!("field `seqs[{position}]` must be an integer from 1 to 9007199254740991");
            assert_eq!(refusal::<BatchResponse>(&body), wanted, "{body}");
        }
    }
}

#[test]
fn given_two_sequences_out_of_range_then_the_first_is_named() {
    let body = r#"{"seqs":[4,0,-1]}"#;
    assert_eq!(
        refusal::<BatchResponse>(body),
        "field `seqs[1]` must be an integer from 1 to 9007199254740991"
    );
}

// Section 2: a client ignores a response field the protocol does not
// define, also when it is written twice, and reads a defined field written
// twice as its last value.
#[test]
fn given_a_response_with_a_field_written_twice_then_the_last_value_counts() {
    let response: BatchResponse =
        serde_json::from_str(r#"{"seqs":[1],"x":1,"x":2,"seqs":[4,5]}"#).expect("it decodes");
    let seqs: Vec<i64> = response.seqs.into_iter().map(i64::from).collect();
    assert_eq!(seqs, [4, 5]);
    assert_eq!(
        refusal::<BatchResponse>(r#"{"seqs":[4],"seqs":null}"#),
        "field `seqs` is required"
    );
    assert_eq!(
        refusal::<BatchResponse>(r#"{"seqs":[4],"seqs":[0]}"#),
        "field `seqs[0]` must be an integer from 1 to 9007199254740991"
    );
}
