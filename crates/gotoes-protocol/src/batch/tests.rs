//! Tests for the batch request and response (`PROTOCOL.md` sections 2 and
//! 5). The reference is the specification.

use gotoes::Seq;

use super::{BatchRequest, BatchResponse, SeqRef};
use crate::support_tests::{refusal, with};

const FIRST: &str = r#"{"aggregate_type":"quote","aggregate_id":"quote-1","schema_type":"quote_received_v1","data":{"price":12.5}}"#;
const SECOND: &str = r#"{"aggregate_type":"quote","aggregate_id":"quote-1","schema_type":"quote_accepted_v1","data":{"received":{"batch_index":4821093372651044}},"seq_refs":[{"marker":4821093372651044,"batch_index":0}]}"#;

fn batch(events: &[&str]) -> String {
    format!(r#"{{"events":[{}]}}"#, events.join(","))
}

fn decode(json: &str) -> BatchRequest {
    serde_json::from_str(json).unwrap_or_else(|error| panic!("{json} does not decode: {error}"))
}

/// A batch whose second event is `SECOND` with `name` set to `value`.
fn second_with(name: &str, value: Option<&str>) -> String {
    batch(&[FIRST, &with(SECOND, name, value)])
}

/// A batch whose second event's one sequence reference is `seq_ref`.
fn with_seq_ref(seq_ref: &str) -> String {
    second_with("seq_refs", Some(&format!("[{seq_ref}]")))
}

#[test]
fn given_a_batch_when_decoded_then_each_event_and_reference_has_its_value() {
    let request = decode(&batch(&[FIRST, SECOND]));
    assert_eq!(request.events.len(), 2);
    assert_eq!(request.events[0].event.schema_type, "quote_received_v1");
    assert_eq!(request.events[0].event.data.get(), r#"{"price":12.5}"#);
    assert_eq!(request.events[0].seq_refs, []);
    assert_eq!(request.events[1].event.schema_type, "quote_accepted_v1");
    assert_eq!(
        request.events[1].event.data.get(),
        r#"{"received":{"batch_index":4821093372651044}}"#
    );
    let seq_ref = SeqRef {
        marker: 4_821_093_372_651_044,
        batch_index: 0,
    };
    assert_eq!(request.events[1].seq_refs, [seq_ref]);
}

#[test]
fn given_a_batch_when_encoded_then_the_json_is_the_one_decoded() {
    let json = batch(&[FIRST, SECOND]);
    let encoded = serde_json::to_string(&decode(&json)).expect("a batch encodes");
    assert_eq!(encoded, json);
}

#[test]
fn given_data_with_white_space_in_a_batch_then_it_is_kept_as_the_bytes_sent() {
    let spaced = with_data(" { \"price\" : 12.50 } ");
    let request = decode(&spaced);
    assert_eq!(request.events[0].event.data.get(), "{ \"price\" : 12.50 }");
    let encoded = serde_json::to_string(&request).expect("a batch encodes");
    assert!(
        encoded.contains(r#""data":{ "price" : 12.50 }"#),
        "{encoded}"
    );
}

fn with_data(data: &str) -> String {
    format!(
        r#"{{"events":[{{"aggregate_type":"quote","aggregate_id":"quote-1","schema_type":"s","data":{data}}}]}}"#
    )
}

#[test]
fn given_no_events_or_several_references_then_the_batch_decodes() {
    assert_eq!(decode(r#"{"events":[]}"#).events.len(), 0);
    let two = second_with(
        "seq_refs",
        Some(r#"[{"marker":1,"batch_index":7},{"batch_index":0,"marker":-5}]"#),
    );
    let wanted = [
        SeqRef {
            marker: 1,
            batch_index: 7,
        },
        SeqRef {
            marker: -5,
            batch_index: 0,
        },
    ];
    assert_eq!(decode(&two).events[1].seq_refs, wanted);
}

#[test]
fn given_seq_refs_absent_null_or_empty_then_there_are_none_and_none_are_encoded() {
    for value in [None, Some("null"), Some("[]")] {
        let request = decode(&second_with("seq_refs", value));
        assert_eq!(request.events[1].seq_refs, []);
        let encoded = serde_json::to_string(&request).expect("a batch encodes");
        assert!(!encoded.contains("seq_refs"), "{encoded}");
    }
}

const EVENTS_REFUSALS: &[(&str, &str)] = &[
    ("{}", "field `events` is required"),
    (r#"{"events":null}"#, "field `events` is required"),
    (r#"{"Events":[]}"#, "field `events` is required"),
    (r#"{"events":{}}"#, "field `events` must be an array"),
    (r#"{"events":"a"}"#, "field `events` must be an array"),
    (r#"{"events":5}"#, "field `events` must be an array"),
    (r#"{"events":true}"#, "field `events` must be an array"),
    (
        r#"{"events":[],"events":[]}"#,
        "field `events` is written twice",
    ),
    (r#"{"events":[],"event":{}}"#, "unknown field `event`"),
    (r#"{"events":[],"Events":[]}"#, "unknown field `Events`"),
    (r#"{"events":[],"seq_refs":[]}"#, "unknown field `seq_refs`"),
    (r#"{"events":[],"atomic":null}"#, "unknown field `atomic`"),
    ("[]", "invalid type: sequence, expected a JSON object"),
    ("null", "invalid type: null, expected a JSON object"),
];

#[test]
fn given_events_of_another_shape_then_the_batch_is_refused_by_name() {
    for &(body, wanted) in EVENTS_REFUSALS {
        assert_eq!(refusal::<BatchRequest>(body), wanted, "{body}");
    }
    let bare_list = format!("[{FIRST}]");
    assert_eq!(
        refusal::<BatchRequest>(&bare_list),
        "invalid type: sequence, expected a JSON object"
    );
}

#[test]
fn given_an_element_that_is_not_an_object_then_it_is_refused_by_position() {
    for wrong in ["null", "5", "\"a\"", "true", "[]"] {
        let body = batch(&[FIRST, wrong]);
        let wanted = "field `events[1]` must be an object";
        assert_eq!(refusal::<BatchRequest>(&body), wanted, "{body}");
    }
    let nested = format!("[{FIRST}]");
    let body = batch(&[&nested, FIRST]);
    assert_eq!(
        refusal::<BatchRequest>(&body),
        "field `events[0]` must be an object"
    );
}

const ELEMENT_REFUSALS: &[(&str, Option<&str>, &str)] = &[
    (
        "aggregate_type",
        None,
        "field `events[1].aggregate_type` is required",
    ),
    (
        "aggregate_id",
        Some("null"),
        "field `events[1].aggregate_id` is required",
    ),
    (
        "schema_type",
        Some("\"\""),
        "field `events[1].schema_type` must not be an empty string",
    ),
    (
        "schema_type",
        Some("5"),
        "field `events[1].schema_type` must be a string",
    ),
    (
        "schema_type",
        Some(r#""quote\naccepted""#),
        "field `events[1].schema_type` must not hold a carriage return or a line feed",
    ),
    (
        "schema_type",
        Some(r#""quote_accepted_v1\r""#),
        "field `events[1].schema_type` must not hold a carriage return or a line feed",
    ),
    ("id", Some("5"), "field `events[1].id` must be a string"),
    (
        "owner",
        Some("[]"),
        "field `events[1].owner` must be a string",
    ),
    (
        "namespace",
        Some("{}"),
        "field `events[1].namespace` must be a string",
    ),
    ("data", None, "field `events[1].data` is required"),
    (
        "data",
        Some("null"),
        "field `events[1].data` must not be null",
    ),
    (
        "erasure",
        Some("5"),
        "field `events[1].erasure` must be an object",
    ),
    (
        "erasure",
        Some(r#"{"expires_at":5}"#),
        "field `events[1].erasure.expires_at` must be an RFC 3339 time",
    ),
    (
        "erasure",
        Some(r#"{"until":5}"#),
        "unknown field `events[1].erasure.until`",
    ),
    ("origin", Some("{}"), "unknown field `events[1].origin`"),
    ("seqRefs", Some("[]"), "unknown field `events[1].seqRefs`"),
    ("SeqRefs", Some("[]"), "unknown field `events[1].SeqRefs`"),
    (
        "schemaType",
        Some("\"s\""),
        "unknown field `events[1].schemaType`",
    ),
    ("events", Some("[]"), "unknown field `events[1].events`"),
];

#[test]
fn given_a_wrong_field_in_an_element_then_it_is_refused_with_its_position() {
    for &(name, value, wanted) in ELEMENT_REFUSALS {
        let body = second_with(name, value);
        assert_eq!(refusal::<BatchRequest>(&body), wanted, "{body}");
    }
    let third = batch(&[FIRST, FIRST, &with(FIRST, "aggregate_id", None)]);
    assert_eq!(
        refusal::<BatchRequest>(&third),
        "field `events[2].aggregate_id` is required"
    );
    let reference_twice = batch(&[
        FIRST,
        r#"{"aggregate_type":"quote","aggregate_id":"quote-1","schema_type":"s","data":1,"seq_refs":[{"marker":1,"marker":1,"batch_index":0}]}"#,
    ]);
    assert_eq!(
        refusal::<BatchRequest>(&reference_twice),
        "field `events[1].seq_refs[0].marker` is written twice"
    );
    let twice = batch(&[r#"{"id":"a","id":"a"}"#]);
    assert_eq!(
        refusal::<BatchRequest>(&twice),
        "field `events[0].id` is written twice"
    );
}

#[test]
fn given_seq_refs_of_another_shape_then_the_batch_is_refused_by_name() {
    for wrong in [
        "{}",
        "5",
        "\"a\"",
        "true",
        r#"{"marker":1,"batch_index":0}"#,
    ] {
        let body = second_with("seq_refs", Some(wrong));
        let wanted = "field `events[1].seq_refs` must be an array";
        assert_eq!(refusal::<BatchRequest>(&body), wanted, "{body}");
    }
    for wrong in ["null", "5", "\"a\"", "[1,0]", "true"] {
        let body = with_seq_ref(wrong);
        let wanted = "field `events[1].seq_refs[0]` must be an object";
        assert_eq!(refusal::<BatchRequest>(&body), wanted, "{body}");
    }
    let second_reference = second_with("seq_refs", Some(r#"[{"marker":1,"batch_index":0},7]"#));
    assert_eq!(
        refusal::<BatchRequest>(&second_reference),
        "field `events[1].seq_refs[1]` must be an object"
    );
}

/// The refusal of a `marker` or `batch_index` that is not a JSON integer
/// fitting 64 signed bits (section 5, decisions W6 and W17).
const INTEGER: &str = "must be an integer from -9223372036854775808 to 9223372036854775807";

/// A reference, the field of it that is refused, and why.
const REFERENCE_REFUSALS: &[(&str, &str, &str)] = &[
    (r#"{"batch_index":0}"#, "marker", "is required"),
    (
        r#"{"marker":null,"batch_index":0}"#,
        "marker",
        "is required",
    ),
    (r#"{"Marker":1,"batch_index":0}"#, "marker", "is required"),
    (r#"{"marker":"1","batch_index":0}"#, "marker", INTEGER),
    (r#"{"marker":1.5,"batch_index":0}"#, "marker", INTEGER),
    (r#"{"marker":1e15,"batch_index":0}"#, "marker", INTEGER),
    (
        r#"{"marker":1000000000000000.0,"batch_index":0}"#,
        "marker",
        INTEGER,
    ),
    (
        r#"{"marker":9223372036854775808,"batch_index":0}"#,
        "marker",
        INTEGER,
    ),
    (
        r#"{"marker":-9223372036854775809,"batch_index":0}"#,
        "marker",
        INTEGER,
    ),
    (
        r#"{"marker":99999999999999999999,"batch_index":0}"#,
        "marker",
        INTEGER,
    ),
    (r#"{"marker":[1],"batch_index":0}"#, "marker", INTEGER),
    (r#"{"marker":true,"batch_index":0}"#, "marker", INTEGER),
    (r#"{"marker":1}"#, "batch_index", "is required"),
    (
        r#"{"marker":1,"batch_index":null}"#,
        "batch_index",
        "is required",
    ),
    (
        r#"{"marker":1,"batchIndex":0}"#,
        "batch_index",
        "is required",
    ),
    (
        r#"{"marker":1,"batch_index":9223372036854775808}"#,
        "batch_index",
        INTEGER,
    ),
    (
        r#"{"marker":1,"batch_index":-9223372036854775809}"#,
        "batch_index",
        INTEGER,
    ),
    (
        r#"{"marker":1,"batch_index":18446744073709551616}"#,
        "batch_index",
        INTEGER,
    ),
    (r#"{"marker":1,"batch_index":0.0}"#, "batch_index", INTEGER),
    (r#"{"marker":1,"batch_index":"0"}"#, "batch_index", INTEGER),
    (r#"{"marker":1,"batch_index":[0]}"#, "batch_index", INTEGER),
    (
        r#"{"marker":1,"batch_index":false}"#,
        "batch_index",
        INTEGER,
    ),
];

#[test]
fn given_a_wrong_field_in_a_reference_then_it_is_refused_with_its_path() {
    for &(seq_ref, field, problem) in REFERENCE_REFUSALS {
        let body = with_seq_ref(seq_ref);
        let wanted = format!("field `events[1].seq_refs[0].{field}` {problem}");
        assert_eq!(refusal::<BatchRequest>(&body), wanted, "{body}");
    }
}

// Founder decision 33: `7.0`, `1e0` and `-0` are refused wherever the
// protocol carries an integer. A Go server decoding into `int64` reads
// `-0` as 0; that is a recorded difference from Go.
#[test]
fn given_a_marker_or_batch_index_written_7_0_1e0_or_minus_0_then_it_is_refused() {
    for written in ["7.0", "1e0", "-0"] {
        for (seq_ref, field) in [
            (
                format!(r#"{{"marker":{written},"batch_index":0}}"#),
                "marker",
            ),
            (
                format!(r#"{{"marker":1,"batch_index":{written}}}"#),
                "batch_index",
            ),
        ] {
            let body = with_seq_ref(&seq_ref);
            let wanted = format!("field `events[1].seq_refs[0].{field}` {INTEGER}");
            assert_eq!(refusal::<BatchRequest>(&body), wanted, "{body}");
        }
    }
}

#[test]
fn given_an_undefined_field_in_a_reference_then_it_is_refused_with_its_path() {
    for name in ["batchIndex", "Marker", "BatchIndex", "path", "seq"] {
        let body = with_seq_ref(&format!(r#"{{"marker":1,"batch_index":0,"{name}":0}}"#));
        let wanted = format!("unknown field `events[1].seq_refs[0].{name}`");
        assert_eq!(refusal::<BatchRequest>(&body), wanted, "{body}");
    }
}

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
