//! Tests for the bodies `ErrorBody::decode` refuses (`PROTOCOL.md`
//! section 10). The reference is the specification.

use gotoes::IdempotencyConflictReason;

use super::{ErrorBody, ErrorKind};
use crate::support_tests::code;
use crate::wire_name::WireName;

fn body(name: &str, extra: &str) -> String {
    format!(r#"{{"error":{{"kind":"{name}","message":"a sentence for people"{extra}}}}}"#)
}

fn refusal(status: u16, json: &str) -> String {
    ErrorBody::decode(code(status), json.as_bytes())
        .expect_err(json)
        .to_string()
}

const EXTRA_FIELD_REFUSALS: &[(&str, &str, &str)] = &[
    ("invalid_seq_ref", "", "field `error.position` is required"),
    (
        "invalid_seq_ref",
        r#","position":null"#,
        "field `error.position` is required",
    ),
    (
        "invalid_seq_ref",
        r#","Position":1"#,
        "field `error.position` is required",
    ),
    (
        "invalid_seq_ref",
        r#","position":"1""#,
        "field `error.position` must be a non-negative integer",
    ),
    (
        "invalid_seq_ref",
        r#","position":-1"#,
        "field `error.position` must be a non-negative integer",
    ),
    (
        "invalid_seq_ref",
        r#","position":1.5"#,
        "field `error.position` must be a non-negative integer",
    ),
    ("event_not_found", "", "field `error.sequence` is required"),
    (
        "event_not_found",
        r#","seq":41"#,
        "field `error.sequence` is required",
    ),
    (
        "event_not_found",
        r#","sequence":"41""#,
        "field `error.sequence` must be an integer",
    ),
    (
        "event_not_found",
        r#","sequence":41.5"#,
        "field `error.sequence` must be an integer",
    ),
    (
        "idempotency_conflict",
        r#","reason":"payload differs""#,
        "field `error.sequence` is required",
    ),
    (
        "idempotency_conflict",
        r#","sequence":true,"reason":"payload differs""#,
        "field `error.sequence` must be an integer",
    ),
    (
        "idempotency_conflict",
        r#","sequence":12"#,
        "field `error.reason` is required",
    ),
    (
        "idempotency_conflict",
        r#","sequence":12,"reason":null"#,
        "field `error.reason` is required",
    ),
    (
        "idempotency_conflict",
        r#","sequence":12,"reason":7"#,
        "field `error.reason` must be a string",
    ),
    (
        "idempotency_conflict",
        r#","sequence":12,"reason":"a","position":"0""#,
        "field `error.position` must be a non-negative integer",
    ),
    (
        "idempotency_conflict",
        r#","sequence":12,"reason":"a","position":-2"#,
        "field `error.position` must be a non-negative integer",
    ),
    (
        "event_already_exists",
        r#","position":4"#,
        "field `error.sequence` is required",
    ),
    (
        "event_already_exists",
        r#","sequence":[9],"position":4"#,
        "field `error.sequence` must be an integer",
    ),
    (
        "event_already_exists",
        r#","sequence":9,"position":-1"#,
        "field `error.position` must be a non-negative integer",
    ),
    (
        "event_already_exists",
        r#","sequence":9,"position":"4""#,
        "field `error.position` must be a non-negative integer",
    ),
    (
        "event_already_exists",
        r#","sequence":9,"position":{}"#,
        "field `error.position` must be a non-negative integer",
    ),
    (
        "sequence_not_committed",
        r#","highest":44"#,
        "field `error.wanted` is required",
    ),
    (
        "sequence_not_committed",
        r#","wanted":"50","highest":44"#,
        "field `error.wanted` must be an integer",
    ),
    (
        "sequence_not_committed",
        r#","wanted":50"#,
        "field `error.highest` is required",
    ),
    (
        "sequence_not_committed",
        r#","wanted":50,"highest":4.4"#,
        "field `error.highest` must be an integer",
    ),
    ("not_supported", "", "field `error.operation` is required"),
    (
        "not_supported",
        r#","operation":5"#,
        "field `error.operation` must be a string",
    ),
    (
        "replica_behind",
        r#","wanted":70,"reached":66"#,
        "field `error.endpoint` is required",
    ),
    (
        "replica_behind",
        r#","endpoint":1,"wanted":70,"reached":66"#,
        "field `error.endpoint` must be a string",
    ),
    (
        "replica_behind",
        r#","endpoint":"r","reached":66"#,
        "field `error.wanted` is required",
    ),
    (
        "replica_behind",
        r#","endpoint":"r","wanted":"70","reached":66"#,
        "field `error.wanted` must be an integer",
    ),
    (
        "replica_behind",
        r#","endpoint":"r","wanted":70"#,
        "field `error.reached` is required",
    ),
    (
        "replica_behind",
        r#","endpoint":"r","wanted":70,"reached":null"#,
        "field `error.reached` is required",
    ),
    (
        "replica_behind",
        r#","endpoint":"r","wanted":70,"reached":"66""#,
        "field `error.reached` must be an integer",
    ),
];

#[test]
fn given_a_known_kind_without_its_extra_field_then_the_body_is_refused_by_name() {
    for &(name, extra, wanted) in EXTRA_FIELD_REFUSALS {
        let json = body(name, extra);
        assert_eq!(
            refusal(409, &json),
            format!("not an error body: {wanted}"),
            "{json}"
        );
    }
}

const SHAPE_REFUSALS: &[(&str, &str)] = &[
    ("{}", "field `error` is required"),
    (r#"{"error":null}"#, "field `error` is required"),
    (
        r#"{"Error":{"kind":"internal","message":"m"}}"#,
        "field `error` is required",
    ),
    (
        r#"{"kind":"internal","message":"m"}"#,
        "field `error` is required",
    ),
    (r#"{"error":"internal"}"#, "field `error` must be an object"),
    (r#"{"error":[]}"#, "field `error` must be an object"),
    (r#"{"error":5}"#, "field `error` must be an object"),
    (r#"{"error":{}}"#, "field `error.kind` is required"),
    (
        r#"{"error":{"message":"m"}}"#,
        "field `error.kind` is required",
    ),
    (
        r#"{"error":{"kind":null,"message":"m"}}"#,
        "field `error.kind` is required",
    ),
    (
        r#"{"error":{"Kind":"internal","message":"m"}}"#,
        "field `error.kind` is required",
    ),
    (
        r#"{"error":{"kind":500,"message":"m"}}"#,
        "field `error.kind` must be a string",
    ),
    (
        r#"{"error":{"kind":["internal"],"message":"m"}}"#,
        "field `error.kind` must be a string",
    ),
    (
        r#"{"error":{"kind":"internal"}}"#,
        "field `error.message` is required",
    ),
    (
        r#"{"error":{"kind":"internal","message":null}}"#,
        "field `error.message` is required",
    ),
    (
        r#"{"error":{"kind":"internal","Message":"m"}}"#,
        "field `error.message` is required",
    ),
    (
        r#"{"error":{"kind":"internal","message":5}}"#,
        "field `error.message` must be a string",
    ),
    (
        r#"{"error":{"kind":"internal","message":{}}}"#,
        "field `error.message` must be a string",
    ),
    (
        r#"{"error":{"kind":"rate_limited"}}"#,
        "field `error.message` is required",
    ),
    (
        "[]",
        "invalid type: sequence, expected a JSON object at line 1 column 0",
    ),
    ("", "EOF while parsing a value at line 1 column 0"),
    (
        "<html>Bad Gateway</html>",
        "expected value at line 1 column 1",
    ),
    (
        r#"{"error":{"kind":"internal","message":"m"}} {}"#,
        "trailing characters at line 1 column 45",
    ),
];

#[test]
fn given_a_body_without_the_stated_shape_then_it_is_refused() {
    for &(json, wanted) in SHAPE_REFUSALS {
        assert_eq!(
            refusal(500, json),
            format!("not an error body: {wanted}"),
            "{json}"
        );
    }
}

// Section 2 and decision W14: sequences in error bodies are not bounded as
// those of success responses are. Section 5 gives 0 for a key repeated
// inside a batch; section 9 gives the sequence a request asked for.
#[test]
fn given_a_sequence_out_of_the_success_range_in_an_error_body_then_it_is_kept() {
    for sequence in [0, -1, i64::MIN, 9_007_199_254_740_992, i64::MAX] {
        let kinds = [
            (
                "event_not_found",
                format!(r#","sequence":{sequence}"#),
                ErrorKind::EventNotFound { sequence },
            ),
            (
                "event_already_exists",
                format!(r#","sequence":{sequence},"position":3"#),
                ErrorKind::EventAlreadyExists {
                    sequence,
                    position: Some(3),
                },
            ),
            (
                "idempotency_conflict",
                format!(r#","sequence":{sequence},"reason":"payload differs""#),
                ErrorKind::IdempotencyConflict {
                    sequence,
                    reason: WireName::from(IdempotencyConflictReason::PayloadDiffers),
                    position: None,
                },
            ),
        ];
        for (name, extra, wanted) in kinds {
            let json = body(name, &extra);
            let decoded = ErrorBody::decode(code(409), json.as_bytes()).expect(&json);
            assert_eq!(decoded.kind, wanted, "{json}");
        }
    }
}

// Section 10: a proxy may answer 413 with no error body; a client reads it
// as a body that is not of the protocol's form, and keeps the status
// itself.
#[test]
fn given_a_413_from_a_proxy_without_an_error_body_then_it_is_refused() {
    for json in ["", "<html>413 Request Entity Too Large</html>", "{}"] {
        assert!(
            ErrorBody::decode(code(413), json.as_bytes()).is_err(),
            "{json}"
        );
    }
}

// Section 10 and decisions W9 and W10: the status is a function of the
// kind, and for a kind the table holds the kind decides.
#[test]
fn given_body_too_large_with_another_status_then_the_kind_decides() {
    let json = body("body_too_large", "");
    for status in [400, 413, 500] {
        let decoded = ErrorBody::decode(code(status), json.as_bytes()).expect("it decodes");
        assert_eq!(decoded.kind, ErrorKind::BodyTooLarge);
        assert_eq!(decoded.kind.status(), 413);
    }
}

// Section 10: a kind the client does not know is kept as the text sent,
// and an empty kind is such a kind. Section 2: a field written twice in a
// response is read as its last value.
#[test]
fn given_an_empty_kind_or_a_field_written_twice_then_the_body_decodes() {
    let empty = ErrorBody::decode(code(502), br#"{"error":{"kind":"","message":"m"}}"#)
        .expect("it decodes");
    assert_eq!(
        empty.kind,
        ErrorKind::Unknown {
            status: code(502),
            kind: String::new()
        }
    );
    let twice = br#"{"error":{"kind":"internal","message":"a","kind":"not_found","message":"b","x":1,"x":2},"error":{"kind":"store_closed","message":"c"},"y":1,"y":2}"#;
    let decoded = ErrorBody::decode(code(503), twice).expect("it decodes");
    assert_eq!(decoded.kind, ErrorKind::StoreClosed);
    assert_eq!(decoded.message, "c");
    let inner = br#"{"error":{"kind":"internal","message":"a","kind":"not_found","message":"b"}}"#;
    let decoded = ErrorBody::decode(code(404), inner).expect("it decodes");
    assert_eq!(decoded.kind, ErrorKind::NotFound);
    assert_eq!(decoded.message, "b");
}

// Founder decision 8: a sequence written `7.0`, `1e0` or `-0` is refused.
// Each sequence of an error body must be a JSON integer, and these three
// are not, so the body is malformed.
#[test]
fn given_a_sequence_written_as_a_number_that_is_not_an_integer_then_the_body_is_refused() {
    for written in ["7.0", "1e0", "-0", "0.0", "1E2"] {
        for (name, field, extra) in [
            ("event_not_found", "sequence", ""),
            ("event_already_exists", "sequence", r#","position":1"#),
            (
                "idempotency_conflict",
                "sequence",
                r#","reason":"payload differs""#,
            ),
            ("sequence_not_committed", "wanted", r#","highest":3"#),
            ("sequence_not_committed", "highest", r#","wanted":3"#),
            (
                "replica_behind",
                "wanted",
                r#","endpoint":"replica-1","reached":3"#,
            ),
            (
                "replica_behind",
                "reached",
                r#","endpoint":"replica-1","wanted":3"#,
            ),
        ] {
            let json = body(name, &format!(r#","{field}":{written}{extra}"#));
            let wanted = format!("not an error body: field `error.{field}` must be an integer");
            assert_eq!(refusal(409, &json), wanted, "{json}");
        }
    }
}

// Founder decision 33: `7.0`, `1e0` and `-0` are refused wherever the
// protocol carries an integer, a position included.
#[test]
fn given_a_position_written_7_0_1e0_or_minus_0_then_the_body_is_refused() {
    for written in ["7.0", "1e0", "-0"] {
        for (name, extra) in [
            ("invalid_seq_ref", String::new()),
            ("event_already_exists", r#","sequence":9"#.to_owned()),
            (
                "idempotency_conflict",
                r#","sequence":12,"reason":"payload differs""#.to_owned(),
            ),
        ] {
            let json = body(name, &format!(r#"{extra},"position":{written}"#));
            let wanted = "not an error body: field `error.position` must be a non-negative integer";
            assert_eq!(refusal(409, &json), wanted, "{json}");
        }
    }
}
