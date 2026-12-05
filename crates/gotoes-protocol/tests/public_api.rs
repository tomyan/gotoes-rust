//! Uses the crate as an application does: only through its public items.
//! Every other test but `examples.rs` is inside the crate and would still
//! pass if an item here stopped being public.

use std::time::Duration;

use gotoes::{
    ErasureConfig, Health, HealthCondition, HealthReason, HealthState, IdempotencyConflictReason,
    MAX_SEQ_REF_MARKER, MIN_SEQ_REF_MARKER, Seq, SeqRefMarker, StoreError, StoreErrorKind,
};
use gotoes_protocol::{
    AppendRequest, AppendResponse, BatchEvent, BatchRequest, BatchResponse, BatchSeqRefError,
    CheckedBatch, CheckedEvent, DEFAULT_WAIT_TIMEOUT, Error, ErrorBody, ErrorDecodeError,
    ErrorKind, HEARTBEAT_INTERVAL, HealthEntry, HealthResponse, MAX_BATCH_EVENTS,
    MAX_FILTER_VALUES, MAX_QUERY_FILTERS, MAX_REQUEST_BODY_BYTES, MAX_SEQUENCE, MAX_WAIT_TIMEOUT,
    SeqRef, SeqRefProblem, WireName, wait_timeout,
};
use http::StatusCode;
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
    let seven = Seq::try_from(7).expect("7 is a sequence");
    let response = AppendResponse::from(seven);
    assert_eq!(response.seq, seven);
    let copied = response;
    let encoded = serde_json::to_string(&response).expect("it encodes");
    assert_eq!(
        serde_json::from_str::<AppendResponse>(&encoded).ok(),
        Some(copied)
    );
}

/// A batch of two events, the second referring to the first.
fn two_events() -> Result<BatchRequest, serde_json::Error> {
    Ok(BatchRequest {
        events: vec![
            BatchEvent {
                event: request("1")?,
                seq_refs: Vec::new(),
            },
            BatchEvent {
                event: request("1000000000000000")?,
                seq_refs: vec![SeqRef {
                    marker: MIN_SEQ_REF_MARKER,
                    batch_index: 0,
                }],
            },
        ],
    })
}

#[test]
fn given_only_public_items_then_a_batch_is_built_encoded_and_decoded() {
    let batch = two_events().expect("the data is JSON");
    let encoded = serde_json::to_string(&batch.clone()).expect("it encodes");
    let decoded: BatchRequest = serde_json::from_str(&encoded).expect("it decodes");
    assert_eq!(decoded.events[1].seq_refs, batch.events[1].seq_refs);
    assert_eq!(decoded.events[1].seq_refs[0].marker, MIN_SEQ_REF_MARKER);
    assert!(format!("{decoded:?}").contains("BatchEvent"));
    let seqs = vec![Seq::try_from(8), Seq::try_from(9)];
    let seqs: Vec<Seq> = seqs
        .into_iter()
        .collect::<Result<_, _>>()
        .expect("sequences");
    let response = BatchResponse::from(seqs.clone());
    assert_eq!(response.seqs, seqs);
    let encoded = serde_json::to_string(&response).expect("it encodes");
    assert_eq!(
        serde_json::from_str::<BatchResponse>(&encoded).ok(),
        Some(response.clone())
    );
}

#[test]
fn given_only_public_items_then_a_batch_is_checked_and_taken_apart() {
    let checked = CheckedBatch::try_from(two_events().expect("the data is JSON"))
        .expect("the references pass");
    assert_eq!((checked.len(), checked.is_empty()), (2, false));
    assert!(format!("{:?}", checked.clone()).contains("CheckedBatch"));
    let marker = SeqRefMarker {
        marker: MIN_SEQ_REF_MARKER,
        batch_index: 0,
        start: 0,
        end: 0,
    };
    assert_eq!(checked.events()[1].seq_refs(), [marker]);
    assert_eq!(checked.events()[1].event().aggregate_id, "quote-1");
    let events: Vec<CheckedEvent> = checked.into_events();
    let (event, seq_refs) = events[1].clone().into_parts();
    assert_eq!(
        (event.data.get(), seq_refs),
        ("1000000000000000", vec![marker])
    );
}

#[test]
fn given_only_public_items_then_a_refused_reference_is_read() {
    let mut batch = BatchRequest {
        events: vec![BatchEvent {
            event: request("1").expect("the data is JSON"),
            seq_refs: vec![SeqRef {
                marker: MAX_SEQ_REF_MARKER + 1,
                batch_index: 0,
            }],
        }],
    };
    let error: BatchSeqRefError = CheckedBatch::try_from(batch.clone()).expect_err("it is refused");
    assert_eq!(error.position, 0);
    let marker = MAX_SEQ_REF_MARKER + 1;
    assert_eq!(error.problem, SeqRefProblem::MarkerOutOfRange { marker });
    assert!(error.to_string().starts_with("event 0: marker "));
    assert_eq!(error.kind(), StoreErrorKind::InvalidSeqRef);
    batch.events[0].seq_refs[0].marker = MAX_SEQ_REF_MARKER;
    let error = CheckedBatch::try_from(batch).expect_err("it is refused");
    assert_eq!(error.problem, SeqRefProblem::NotEarlier { batch_index: 0 });
}

#[test]
fn given_only_public_items_then_a_repeated_marker_is_read_through_the_crate_error() {
    let mut batch = two_events().expect("the data is JSON");
    batch.events.push(batch.events[1].clone());
    let repeated = CheckedBatch::try_from(batch).expect_err("it is refused");
    let problem = SeqRefProblem::MarkerRepeated {
        marker: MIN_SEQ_REF_MARKER,
    };
    assert_eq!((repeated.position, repeated.problem), (2, problem));
    assert_eq!(repeated, repeated.clone());
    assert!(format!("{repeated:?}").contains("MarkerRepeated"));
    let as_error: &dyn std::error::Error = &repeated;
    assert!(as_error.source().is_none());
    let crate_error = Error::from(repeated);
    assert_eq!(crate_error, Error::SeqRef(repeated));
    assert_eq!(crate_error.kind(), StoreErrorKind::InvalidSeqRef);
}

#[test]
fn given_only_public_items_then_a_health_body_is_built_encoded_and_decoded() {
    let since = OffsetDateTime::UNIX_EPOCH;
    let reason = HealthReason::new(HealthCondition::HoleOpen, since, "a sentence".to_owned());
    let health = HealthResponse::from(&Health::new(
        HealthState::Degraded,
        vec![reason.clone()],
        since,
    ));
    assert_eq!(health.state, WireName::from(HealthState::Degraded));
    assert_eq!(health.since, since);
    let entry: &HealthEntry = &health.reasons[0];
    assert_eq!(*entry, HealthEntry::from(&reason));
    assert_eq!(entry.condition.known(), Some(&HealthCondition::HoleOpen));
    assert_eq!((entry.since, entry.detail.as_str()), (since, "a sentence"));
    let encoded = serde_json::to_string(&health).expect("it encodes");
    let decoded: HealthResponse = serde_json::from_str(&encoded).expect("it decodes");
    assert_eq!(decoded, health.clone());
    assert!(format!("{decoded:?}").contains("HealthEntry"));
}

#[test]
fn given_only_public_items_then_a_condition_this_crate_does_not_know_is_kept() {
    let encoded = r#"{"state":"degraded","since":"1970-01-01T00:00:00Z","reasons":[{"condition":"hole_open","since":"1970-01-01T00:00:00Z","detail":"a sentence"}]}"#;
    let newer = encoded.replace("hole_open", "quotes_stale");
    let decoded: HealthResponse = serde_json::from_str(&newer).expect("it decodes");
    let condition: &WireName<HealthCondition> = &decoded.reasons[0].condition;
    assert_eq!(
        (condition.known(), condition.to_string()),
        (None, "quotes_stale".to_owned())
    );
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
            reason: WireName::from(IdempotencyConflictReason::PayloadDiffers),
            position: Some(4),
        },
        ErrorKind::IdempotencyConflict {
            sequence: 3,
            reason: WireName::from(IdempotencyConflictReason::SchemaTypeDiffers),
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
            status: StatusCode::TOO_MANY_REQUESTS,
            kind: "rate_limited".to_owned(),
        },
    ]
}

#[test]
fn given_only_public_items_then_every_error_kind_is_built_encoded_and_decoded() {
    for kind in every_kind().into_iter().chain(kinds_with_fields()) {
        let error = ErrorBody::new(kind.clone(), "a sentence");
        assert_eq!((&error.kind, error.message.as_str()), (&kind, "a sentence"));
        let encoded = serde_json::to_vec(&error).expect("it encodes");
        let decoded = ErrorBody::decode(kind.status(), &encoded).expect("it decodes");
        assert_eq!(decoded, error.clone());
        assert_eq!(decoded.kind.name(), kind.name());
        assert!(format!("{decoded:?}").contains("ErrorBody"));
    }
}

#[test]
fn given_only_public_items_then_a_refused_error_body_is_read() {
    let status = StatusCode::INTERNAL_SERVER_ERROR;
    let refused: ErrorDecodeError = ErrorBody::decode(status, b"[]").expect_err("it is refused");
    assert_eq!(refused.kind(), StoreErrorKind::Other);
    let crate_error = Error::from(refused.clone());
    assert_eq!(crate_error, Error::MalformedErrorBody(refused.clone()));
    assert_eq!(crate_error.to_string(), refused.to_string());
    assert!(refused.to_string().starts_with("not an error body: "));
    assert_eq!(refused.clone(), refused);
    assert!(format!("{refused:?}").contains("ErrorDecodeError"));
    let as_error: &dyn std::error::Error = &refused;
    assert!(as_error.source().is_none());
}

#[test]
fn given_only_public_items_then_the_limits_are_read() {
    assert_eq!(MAX_SEQUENCE, MAX_SEQ_REF_MARKER);
    assert_eq!(MAX_REQUEST_BODY_BYTES, 16 * 1024 * 1024);
    assert_eq!(MAX_BATCH_EVENTS, 1_000);
    assert_eq!(MAX_QUERY_FILTERS, 64);
    assert_eq!(MAX_FILTER_VALUES, 100);
}

#[test]
fn given_only_public_items_then_the_time_limits_are_read() {
    assert_eq!(wait_timeout(None), DEFAULT_WAIT_TIMEOUT);
    assert_eq!(wait_timeout(Some(Duration::MAX)), MAX_WAIT_TIMEOUT);
    assert_eq!(HEARTBEAT_INTERVAL, Duration::from_secs(15));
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
