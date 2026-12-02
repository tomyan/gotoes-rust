//! Uses the crate as an application does: only through its public items.
//! Every other test but `examples.rs` is inside the crate and would still
//! pass if an item here stopped being public.

use std::time::Duration;

use gotoes::ErasureConfig;
use gotoes_protocol::{
    AppendRequest, AppendResponse, BatchEvent, BatchRequest, BatchResponse,
    DEFAULT_WAIT_TIMEOUT_MS, ErrorBody, ErrorDecodeError, ErrorKind, FRAME_WRITE_TIMEOUT,
    HEARTBEAT_INTERVAL, HealthReason, HealthResponse, MARKER_MAX, MARKER_MIN, MAX_BATCH_EVENTS,
    MAX_FILTER_VALUES, MAX_LIVE_CONNECTION, MAX_QUERY_FILTERS, MAX_REQUEST_BODY_BYTES,
    MAX_SEQUENCE, MAX_WAIT_TIMEOUT_MS, REASON_PAYLOAD_DIFFERS, REASON_SCHEMA_TYPE_DIFFERS, SeqRef,
    SeqRefError, SeqRefProblem, wait_timeout_ms,
};
use serde_json::value::RawValue;
use time::OffsetDateTime;

fn request(data: &str) -> Result<AppendRequest, serde_json::Error> {
    Ok(AppendRequest {
        id: Some("quote-event-1".to_owned()),
        owner: Some("team:demo".to_owned()),
        namespace: Some("delivery".to_owned()),
        aggregate_type: "quote".to_owned(),
        aggregate_id: "quote-1".to_owned(),
        schema_type: "quote_received_v1".to_owned(),
        data: RawValue::from_string(data.to_owned())?,
        erasure: Some(ErasureConfig {
            expires_at: Some(OffsetDateTime::UNIX_EPOCH),
        }),
    })
}

#[test]
fn given_only_public_items_then_an_append_is_built_encoded_and_decoded() {
    let encoded = serde_json::to_string(&request(r#"{"price":12.5}"#).expect("the data is JSON"))
        .expect("it encodes");
    assert_eq!(
        encoded,
        r#"{"id":"quote-event-1","owner":"team:demo","namespace":"delivery","aggregate_type":"quote","aggregate_id":"quote-1","schema_type":"quote_received_v1","data":{"price":12.5},"erasure":{"expires_at":"1970-01-01T00:00:00Z"}}"#
    );
    let decoded: AppendRequest = serde_json::from_str(&encoded).expect("it decodes");
    let cloned = decoded.clone();
    assert_eq!(format!("{cloned:?}"), format!("{decoded:?}"));
    let response = AppendResponse { seq: 7 };
    let copied = response;
    let encoded = serde_json::to_string(&response).expect("it encodes");
    assert_eq!(
        serde_json::from_str::<AppendResponse>(&encoded).ok(),
        Some(copied)
    );
}

#[test]
fn given_only_public_items_then_a_batch_is_built_checked_encoded_and_decoded() {
    let seq_ref = SeqRef {
        marker: MARKER_MIN,
        batch_index: 0,
    };
    let batch = BatchRequest {
        events: vec![
            BatchEvent {
                event: request("1").expect("the data is JSON"),
                seq_refs: Vec::new(),
            },
            BatchEvent {
                event: request("1000000000000000").expect("the data is JSON"),
                seq_refs: vec![seq_ref],
            },
        ],
    };
    assert_eq!(batch.validate_seq_refs(), Ok(()));
    let encoded = serde_json::to_string(&batch.clone()).expect("it encodes");
    let decoded: BatchRequest = serde_json::from_str(&encoded).expect("it decodes");
    assert_eq!(decoded.events[1].seq_refs, [seq_ref]);
    assert!(format!("{decoded:?}").contains("BatchEvent"));
    let response = BatchResponse { seqs: vec![8, 9] };
    let encoded = serde_json::to_string(&response).expect("it encodes");
    assert_eq!(
        serde_json::from_str::<BatchResponse>(&encoded).ok(),
        Some(response.clone())
    );
}

#[test]
fn given_only_public_items_then_a_refused_reference_is_read() {
    let mut batch = BatchRequest {
        events: vec![BatchEvent {
            event: request("1").expect("the data is JSON"),
            seq_refs: vec![SeqRef {
                marker: MARKER_MAX + 1,
                batch_index: 0,
            }],
        }],
    };
    let error: SeqRefError = batch.validate_seq_refs().expect_err("it is refused");
    assert_eq!(error.position, 0);
    let marker = MARKER_MAX + 1;
    assert_eq!(error.problem, SeqRefProblem::MarkerOutOfRange { marker });
    assert!(error.to_string().starts_with("event 0: marker "));
    batch.events[0].seq_refs[0].marker = MARKER_MAX;
    let error = batch.validate_seq_refs().expect_err("it is refused");
    assert_eq!(error.problem, SeqRefProblem::NotEarlier { batch_index: 0 });
    let repeated = SeqRefProblem::MarkerRepeated { marker: MARKER_MAX };
    let copied = SeqRefError {
        position: 1,
        problem: repeated,
    };
    assert_eq!(copied, copied.clone());
    assert!(format!("{copied:?}").contains("MarkerRepeated"));
    let as_error: &dyn std::error::Error = &copied;
    assert!(as_error.source().is_none());
}

#[test]
fn given_only_public_items_then_a_health_body_is_built_encoded_and_decoded() {
    let health = HealthResponse {
        state: "degraded".to_owned(),
        since: OffsetDateTime::UNIX_EPOCH,
        reasons: vec![HealthReason {
            condition: "hole_open".to_owned(),
            since: OffsetDateTime::UNIX_EPOCH,
            detail: "a sentence".to_owned(),
        }],
    };
    let encoded = serde_json::to_string(&health).expect("it encodes");
    let decoded: HealthResponse = serde_json::from_str(&encoded).expect("it decodes");
    assert_eq!(decoded, health.clone());
    assert!(format!("{decoded:?}").contains("HealthReason"));
}

fn every_kind() -> Vec<ErrorKind> {
    vec![
        ErrorKind::InvalidRequest,
        ErrorKind::InvalidQueryOptions,
        ErrorKind::InvalidSeqRef { position: 1 },
        ErrorKind::ReservedKey,
        ErrorKind::Unauthenticated,
        ErrorKind::Forbidden,
        ErrorKind::NotFound,
        ErrorKind::EventNotFound { sequence: 2 },
        ErrorKind::WaitTimeout,
        ErrorKind::BodyTooLarge,
        ErrorKind::StoreReadOnly,
        ErrorKind::PrimaryUnavailable,
        ErrorKind::StoreNotStarted,
        ErrorKind::StoreClosed,
        ErrorKind::Internal,
        ErrorKind::IdempotencyConflict {
            sequence: 3,
            reason: REASON_PAYLOAD_DIFFERS.to_owned(),
            position: Some(4),
        },
        ErrorKind::IdempotencyConflict {
            sequence: 3,
            reason: REASON_SCHEMA_TYPE_DIFFERS.to_owned(),
            position: None,
        },
    ]
}

fn kinds_with_fields() -> Vec<ErrorKind> {
    vec![
        ErrorKind::EventAlreadyExists {
            sequence: 5,
            position: Some(6),
        },
        ErrorKind::EventAlreadyExists {
            sequence: 5,
            position: None,
        },
        ErrorKind::SequenceNotCommitted {
            wanted: 7,
            highest: 8,
        },
        ErrorKind::NotSupported {
            operation: "AddEventBatch".to_owned(),
        },
        ErrorKind::ReplicaBehind {
            endpoint: "replica-1".to_owned(),
            wanted: 9,
            reached: 10,
        },
        ErrorKind::Unknown {
            status: 429,
            kind: "rate_limited".to_owned(),
        },
    ]
}

#[test]
fn given_only_public_items_then_every_error_kind_is_built_encoded_and_decoded() {
    for kind in every_kind().into_iter().chain(kinds_with_fields()) {
        let error = ErrorBody {
            kind: kind.clone(),
            message: "a sentence".to_owned(),
        };
        let encoded = serde_json::to_vec(&error).expect("it encodes");
        let decoded = ErrorBody::decode(kind.status(), &encoded).expect("it decodes");
        assert_eq!(decoded, error.clone());
        assert_eq!(decoded.kind.name(), kind.name());
        assert!(format!("{decoded:?}").contains("ErrorBody"));
    }
}

#[test]
fn given_only_public_items_then_a_refused_error_body_is_read() {
    let refused: ErrorDecodeError = ErrorBody::decode(500, b"[]").expect_err("it is refused");
    assert!(refused.to_string().starts_with("not an error body: "));
    assert_eq!(refused.clone(), refused);
    assert!(format!("{refused:?}").contains("ErrorDecodeError"));
    let as_error: &dyn std::error::Error = &refused;
    assert!(as_error.source().is_none());
}

#[test]
fn given_only_public_items_then_the_limits_are_read() {
    assert_eq!(MAX_SEQUENCE, MARKER_MAX);
    assert_eq!(MAX_REQUEST_BODY_BYTES, 16 * 1024 * 1024);
    assert_eq!(MAX_BATCH_EVENTS, 1_000);
    assert_eq!(MAX_QUERY_FILTERS, 64);
    assert_eq!(MAX_FILTER_VALUES, 100);
}

#[test]
fn given_only_public_items_then_the_time_limits_are_read() {
    assert_eq!(wait_timeout_ms(None), DEFAULT_WAIT_TIMEOUT_MS);
    assert_eq!(wait_timeout_ms(Some(u64::MAX)), MAX_WAIT_TIMEOUT_MS);
    assert_eq!(MAX_LIVE_CONNECTION, Duration::from_mins(5));
    assert_eq!(HEARTBEAT_INTERVAL, FRAME_WRITE_TIMEOUT);
}

/// Decodes `json` as `T` from a string, a byte slice, a reader and a
/// `serde_json::Value`, and gives each result encoded again.
fn decoded_four_ways<T: serde::de::DeserializeOwned + serde::Serialize>(
    json: &str,
) -> Result<[String; 4], serde_json::Error> {
    let value: serde_json::Value = serde_json::from_str(json)?;
    let encode = |decoded: Result<T, serde_json::Error>| serde_json::to_string(&decoded?);
    Ok([
        encode(serde_json::from_str(json))?,
        encode(serde_json::from_slice(json.as_bytes()))?,
        encode(serde_json::from_reader(json.as_bytes()))?,
        encode(serde_json::from_value(value))?,
    ])
}

// An application may decode a body from a reader, as a blocking HTTP client
// does, or from a `serde_json::Value` it has already parsed. Each gives what
// a string gives. The field names in the request are written with JSON
// escapes, which name the same fields.
#[test]
fn given_a_reader_or_a_value_then_each_type_decodes_as_from_a_string() {
    let append = r#"{"\u0069d":"quote-event-1","aggregate_type":"quote","aggregate_id":"quote-1","schema_type":"quote_received_v1","data":{"price":12.5},"erasure":{"expires_at":"1970-01-01T00:00:00Z"}}"#;
    let batch = r#"{"events":[{"aggregate_type":"quote","aggregate_id":"quote-1","schema_type":"quote_received_v1","data":{}},{"aggregate_type":"quote","aggregate_id":"quote-1","schema_type":"quote_accepted_v1","data":{"received":{"batch_index":1000000000000000}},"seq_r\u0065fs":[{"marker":1000000000000000,"batch_index":0}]}]}"#;
    let health = r#"{"state":"degraded","since":"2026-11-29T10:00:00Z","reasons":[{"condition":"hole_open","since":"2026-11-29T10:00:00Z","detail":"d"}]}"#;
    let cases: [(&str, Result<[String; 4], serde_json::Error>); 5] = [
        (append, decoded_four_ways::<AppendRequest>(append)),
        (batch, decoded_four_ways::<BatchRequest>(batch)),
        (
            r#"{"seq":7}"#,
            decoded_four_ways::<AppendResponse>(r#"{"seq":7}"#),
        ),
        (
            r#"{"seqs":[7,8]}"#,
            decoded_four_ways::<BatchResponse>(r#"{"seqs":[7,8]}"#),
        ),
        (health, decoded_four_ways::<HealthResponse>(health)),
    ];
    for (json, decoded) in cases {
        let [from_str, from_slice, from_reader, from_value] =
            decoded.expect("it decodes four ways");
        let wanted: serde_json::Value = serde_json::from_str(json).expect("it is JSON");
        let got: serde_json::Value = serde_json::from_str(&from_str).expect("it is JSON");
        assert_eq!(got, wanted, "{json}");
        assert!(!from_str.contains('\\'), "{from_str}");
        assert_eq!(from_slice, from_str, "{json}");
        assert_eq!(from_reader, from_str, "{json}");
        assert_eq!(from_value, from_str, "{json}");
    }
}
