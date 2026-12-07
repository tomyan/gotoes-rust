//! Tests for the error body and the table of kinds (`PROTOCOL.md`
//! section 10). The reference is the specification's table; the reasons
//! are Go's `internal/store/idempotency.go`.

use gotoes::{IdempotencyConflictReason, StoreError, StoreErrorKind};

use super::{ErrorBody, ErrorDecodeError, ErrorKind};
use crate::support_tests::code;
use crate::wire_name::{WireName, read};

/// A kind of the table: the value, its name, its status and its extra
/// fields as they are written after `message`.
type Row = (ErrorKind, &'static str, u16, &'static str);

/// The kinds with no extra field.
const PLAIN: [Row; 13] = [
    (ErrorKind::InvalidRequest, "invalid_request", 400, ""),
    (
        ErrorKind::InvalidQueryOptions,
        "invalid_query_options",
        400,
        "",
    ),
    (ErrorKind::ReservedKey, "reserved_key", 400, ""),
    (ErrorKind::Unauthenticated, "unauthenticated", 401, ""),
    (ErrorKind::Forbidden, "forbidden", 403, ""),
    (ErrorKind::NotFound, "not_found", 404, ""),
    (ErrorKind::WaitTimeout, "wait_timeout", 408, ""),
    (ErrorKind::BodyTooLarge, "body_too_large", 413, ""),
    (ErrorKind::StoreReadOnly, "store_read_only", 503, ""),
    (
        ErrorKind::PrimaryUnavailable,
        "primary_unavailable",
        503,
        "",
    ),
    (ErrorKind::StoreNotStarted, "store_not_started", 503, ""),
    (ErrorKind::StoreClosed, "store_closed", 503, ""),
    (ErrorKind::Internal, "internal", 500, ""),
];

/// The kinds that carry a sequence or a position.
fn append_kinds() -> Vec<Row> {
    let conflict = |position| ErrorKind::IdempotencyConflict {
        sequence: 12,
        reason: WireName::from(IdempotencyConflictReason::PayloadDiffers),
        position,
    };
    let conflict_fields = r#","sequence":12,"reason":"payload differs""#;
    let in_batch = r#","sequence":12,"reason":"payload differs","position":2"#;
    let at_first = r#","sequence":12,"reason":"payload differs","position":0"#;
    let exists = |sequence, position| ErrorKind::EventAlreadyExists { sequence, position };
    let retried = r#","sequence":9"#;
    let exists_in_batch = r#","sequence":9,"position":4"#;
    let repeated_in_batch = r#","sequence":0,"position":0"#;
    let seq_ref = ErrorKind::InvalidSeqRef { position: 3 };
    let not_found = ErrorKind::EventNotFound { sequence: 41 };
    vec![
        (seq_ref, "invalid_seq_ref", 400, r#","position":3"#),
        (not_found, "event_not_found", 404, r#","sequence":41"#),
        (conflict(None), "idempotency_conflict", 409, conflict_fields),
        (conflict(Some(2)), "idempotency_conflict", 409, in_batch),
        (conflict(Some(0)), "idempotency_conflict", 409, at_first),
        (exists(9, None), "event_already_exists", 409, retried),
        (
            exists(9, Some(4)),
            "event_already_exists",
            409,
            exists_in_batch,
        ),
        (
            exists(0, Some(0)),
            "event_already_exists",
            409,
            repeated_in_batch,
        ),
    ]
}

/// The kinds a read or an unsupported operation gives.
fn read_kinds() -> Vec<Row> {
    let not_committed = ErrorKind::SequenceNotCommitted {
        wanted: 50,
        highest: 44,
    };
    let not_supported = ErrorKind::NotSupported {
        operation: "AddEventBatch".to_owned(),
    };
    let behind = ErrorKind::ReplicaBehind {
        endpoint: "replica-1".to_owned(),
        wanted: 70,
        reached: 66,
    };
    let behind_fields = r#","endpoint":"replica-1","wanted":70,"reached":66"#;
    vec![
        (
            not_committed,
            "sequence_not_committed",
            409,
            r#","wanted":50,"highest":44"#,
        ),
        (
            not_supported,
            "not_supported",
            501,
            r#","operation":"AddEventBatch""#,
        ),
        (behind, "replica_behind", 503, behind_fields),
    ]
}

/// Every kind of the table of section 10.
fn table() -> Vec<Row> {
    let mut table = PLAIN.to_vec();
    table.extend(append_kinds());
    table.extend(read_kinds());
    table
}

fn body(name: &str, extra: &str) -> String {
    format!(r#"{{"error":{{"kind":"{name}","message":"a sentence for people"{extra}}}}}"#)
}

#[test]
fn given_the_table_of_section_10_then_each_kind_has_its_name_and_status() {
    let table = table();
    let names: std::collections::BTreeSet<&str> = table.iter().map(|row| row.1).collect();
    assert_eq!(names.len(), 20, "the table of section 10 has 20 kinds");
    for (kind, name, status, _) in table {
        assert_eq!(kind.name(), name);
        assert_eq!(kind.to_string(), name);
        assert_eq!(kind.status(), status, "{name}");
    }
}

#[test]
fn given_each_kind_when_encoded_then_the_body_holds_kind_message_and_the_extra_fields() {
    for (kind, name, _, extra) in table() {
        let error = ErrorBody {
            kind,
            message: "a sentence for people".to_owned(),
        };
        let encoded = serde_json::to_string(&error).expect("an error body encodes");
        assert_eq!(encoded, body(name, extra));
    }
}

#[test]
fn given_each_kind_when_decoded_then_it_is_the_typed_kind_whatever_the_status() {
    for (kind, name, status, extra) in table() {
        let wanted = ErrorBody {
            kind,
            message: "a sentence for people".to_owned(),
        };
        let json = body(name, extra);
        assert_eq!(
            ErrorBody::decode(code(status), json.as_bytes()).as_ref(),
            Ok(&wanted),
            "{json}"
        );
        for other in [200, 400, 404, 409, 418, 500, 503] {
            assert_eq!(
                ErrorBody::decode(code(other), json.as_bytes()).as_ref(),
                Ok(&wanted),
                "{json}"
            );
        }
    }
}

#[test]
fn given_a_kind_the_table_does_not_hold_then_it_decodes_to_unknown_with_status_kind_and_message() {
    for status in [200, 204, 302, 400, 404, 409, 429, 500, 503] {
        for name in [
            "rate_limited",
            "Invalid_Request",
            "invalid-request",
            "invalid_request ",
            "idempotency_conflicts",
            "event_not_found_v2",
            "x",
        ] {
            let json = body(
                name,
                r#","sequence":12,"reason":"payload differs","retry_after_ms":50"#,
            );
            let decoded = ErrorBody::decode(code(status), json.as_bytes()).expect("it decodes");
            let kind = ErrorKind::Unknown {
                status: code(status),
                kind: name.to_owned(),
            };
            assert_eq!(
                decoded,
                ErrorBody {
                    kind,
                    message: "a sentence for people".to_owned()
                }
            );
            assert_eq!(decoded.kind.status(), status);
            assert_eq!(decoded.kind.name(), name);
        }
    }
}

#[test]
fn given_an_unknown_kind_when_encoded_then_the_body_holds_its_text_and_message_only() {
    let kind = ErrorKind::Unknown {
        status: code(429),
        kind: "rate_limited".to_owned(),
    };
    let error = ErrorBody {
        kind,
        message: "a sentence for people".to_owned(),
    };
    let encoded = serde_json::to_string(&error).expect("it encodes");
    assert_eq!(encoded, body("rate_limited", ""));
    assert_eq!(ErrorBody::decode(code(429), encoded.as_bytes()), Ok(error));
}

#[test]
fn given_the_reasons_then_they_are_go_s_text() {
    for (text, reason) in [
        (
            "schema type differs",
            IdempotencyConflictReason::SchemaTypeDiffers,
        ),
        ("payload differs", IdempotencyConflictReason::PayloadDiffers),
    ] {
        let fields = format!(r#","sequence":1,"reason":"{text}""#);
        let json = body("idempotency_conflict", &fields);
        let decoded = ErrorBody::decode(code(409), json.as_bytes()).expect("it decodes");
        let kind = ErrorKind::IdempotencyConflict {
            sequence: 1,
            reason: WireName::from(reason),
            position: None,
        };
        assert_eq!(decoded.kind, kind);
        let encoded = serde_json::to_string(&decoded).expect("it encodes");
        assert_eq!(encoded, json);
    }
}

// Section 10 and decision W12: "a client must not refuse a reason it does
// not know"; it is kept as the text sent and written back as it was.
#[test]
fn given_a_reason_go_does_not_define_then_it_is_kept_as_the_text_sent() {
    for text in ["owner differs", "Payload differs", "payload differs "] {
        let fields = format!(r#","sequence":5,"reason":"{text}","position":1"#);
        let json = body("idempotency_conflict", &fields);
        let decoded = ErrorBody::decode(code(409), json.as_bytes()).expect("it decodes");
        let ErrorKind::IdempotencyConflict { reason, .. } = &decoded.kind else {
            panic!("{json} is not a conflict");
        };
        assert_eq!(
            (reason.known(), reason.to_string()),
            (None, text.to_owned())
        );
        let encoded = serde_json::to_string(&decoded).expect("it encodes");
        assert_eq!(encoded, json);
    }
}

#[test]
fn given_extra_fields_that_are_null_or_empty_text_then_null_is_absent_and_empty_text_is_kept() {
    let json = body(
        "idempotency_conflict",
        r#","sequence":12,"reason":"","position":null"#,
    );
    let decoded = ErrorBody::decode(code(409), json.as_bytes()).expect("it decodes");
    let kind = ErrorKind::IdempotencyConflict {
        sequence: 12,
        reason: read(String::new()),
        position: None,
    };
    assert_eq!(decoded.kind, kind);
    let json = body(
        "replica_behind",
        r#","endpoint":"","wanted":-1,"reached":0"#,
    );
    let decoded = ErrorBody::decode(code(503), json.as_bytes()).expect("it decodes");
    let kind = ErrorKind::ReplicaBehind {
        endpoint: String::new(),
        wanted: -1,
        reached: 0,
    };
    assert_eq!(decoded.kind, kind);
    let json = body("not_supported", r#","operation":"""#);
    let decoded = ErrorBody::decode(code(501), json.as_bytes()).expect("it decodes");
    assert_eq!(
        decoded.kind,
        ErrorKind::NotSupported {
            operation: String::new()
        }
    );
}

#[test]
fn given_fields_the_kind_does_not_carry_then_they_are_ignored() {
    let json = r#"{"error":{"kind":"not_found","message":"m","sequence":"not a number","trace":[1]},"request_id":"r-1"}"#;
    let decoded = ErrorBody::decode(code(404), json.as_bytes()).expect("it decodes");
    assert_eq!(
        decoded,
        ErrorBody {
            kind: ErrorKind::NotFound,
            message: "m".to_owned()
        }
    );
}

#[test]
fn given_an_empty_message_then_it_is_kept() {
    let json = r#"{"error":{"kind":"internal","message":""}}"#;
    let decoded = ErrorBody::decode(code(500), json.as_bytes()).expect("it decodes");
    assert_eq!(
        decoded,
        ErrorBody {
            kind: ErrorKind::Internal,
            message: String::new()
        }
    );
    assert_eq!(serde_json::to_string(&decoded).expect("it encodes"), json);
}

#[test]
fn given_a_decode_error_then_it_is_an_error_with_no_source() {
    let error: ErrorDecodeError = ErrorBody::decode(code(500), b"{}").expect_err("it is refused");
    let as_error: &dyn std::error::Error = &error;
    assert!(as_error.source().is_none());
    assert_eq!(error.clone(), error);
    assert_eq!(error.kind(), StoreErrorKind::Other);
}

#[test]
fn given_a_kind_and_a_message_then_new_makes_the_body() {
    let body = ErrorBody::new(ErrorKind::WaitTimeout, "sequence 7 was not visible in time");
    assert_eq!(body.kind, ErrorKind::WaitTimeout);
    assert_eq!(body.message, "sequence 7 was not visible in time");
    let owned = ErrorBody::new(ErrorKind::Internal, String::from("the store failed"));
    assert_eq!(owned.message, "the store failed");
}

#[test]
fn given_a_width_then_the_kind_s_name_is_padded() {
    let unknown = ErrorKind::Unknown {
        status: code(429),
        kind: "rate_limited".to_owned(),
    };
    assert_eq!(format!("[{unknown:>14}]"), "[  rate_limited]");
    // TIDY "2026-12-04, slice I2" item 6 (the adversary's survivor ek4):
    // with no width, an unknown kind is its name alone, without its status.
    assert_eq!(unknown.to_string(), "rate_limited");
    assert_eq!(format!("[{:<10}]", ErrorKind::Internal), "[internal  ]");
    assert_eq!(format!("[{:.3}]", ErrorKind::NotFound), "[not]");
}

/// The kinds of section 10 whose Go error `gotoes` has a kind for, under
/// the same name.
fn paired_kinds() -> Vec<ErrorKind> {
    let reason = crate::WireName::from(gotoes::IdempotencyConflictReason::PayloadDiffers);
    let operation = "append".to_owned();
    let endpoint = "replica-1".to_owned();
    let (sequence, wanted, highest, reached) = (1, 2, 1, 1);
    vec![
        ErrorKind::InvalidSeqRef { position: 0 },
        ErrorKind::ReservedKey,
        ErrorKind::EventNotFound { sequence },
        ErrorKind::IdempotencyConflict {
            sequence,
            reason,
            position: None,
        },
        ErrorKind::EventAlreadyExists {
            sequence,
            position: None,
        },
        ErrorKind::SequenceNotCommitted { wanted, highest },
        ErrorKind::NotSupported { operation },
        ErrorKind::StoreReadOnly,
        ErrorKind::PrimaryUnavailable,
        ErrorKind::ReplicaBehind {
            endpoint,
            wanted,
            reached,
        },
        ErrorKind::StoreNotStarted,
        ErrorKind::StoreClosed,
        // Founder decision 55 (slice T12): a store's own wait deadline.
        ErrorKind::WaitTimeout,
    ]
}

/// The kinds of section 10 that stand for no Go error of `gotoes`, and a
/// kind this crate does not know that is written as a known one.
fn other_kinds() -> Vec<ErrorKind> {
    vec![
        ErrorKind::InvalidRequest,
        ErrorKind::InvalidQueryOptions,
        ErrorKind::Unauthenticated,
        ErrorKind::Forbidden,
        ErrorKind::NotFound,
        ErrorKind::BodyTooLarge,
        ErrorKind::Internal,
        ErrorKind::Unknown {
            status: http::StatusCode::IM_A_TEAPOT,
            kind: "store_closed".to_owned(),
        },
    ]
}

// Finding 86: the pairing of a wire kind with a Go sentinel, written once;
// and finding 64: where both are paired, the two names are the same.
#[test]
fn given_each_kind_then_its_store_kind_is_the_go_error_section_10_names() {
    let paired = paired_kinds();
    assert_eq!(paired.len(), 13);
    for kind in paired {
        let store = kind.store_error_kind();
        assert_ne!(store, gotoes::StoreErrorKind::Other, "{kind}");
        assert_eq!(store.as_str(), kind.name(), "{kind}");
    }
    for kind in other_kinds() {
        assert_eq!(
            kind.store_error_kind(),
            gotoes::StoreErrorKind::Other,
            "{kind}"
        );
    }
}
