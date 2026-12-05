//! Tests of an encoded payload prepared in a batch: the checks and their
//! order are `PreparedEvent::prepare`'s (Go's `PrepareBatchEvent`,
//! `internal/store/prepare_batch_event.go` at d9c89c7), except that the
//! markers are the payload's own. Go has no encoded payload, so no Go test
//! is ported here; the rule that a reference names an earlier event is
//! Go's `TestPrepareBatchEvent` reference cases, which `prepare/tests.rs`
//! ports for typed payloads.

use serde_json::value::RawValue;
use time::OffsetDateTime;
use time::macros::datetime;

use super::EncodedPayload;
use crate::{
    BatchContext, DrawMarkerError, ErasureConfig, EventBatch, EventParams, MIN_SEQ_REF_MARKER,
    PrepareCause, PrepareError, PreparedEvent, ReservedKeyError, SeqRefError, SeqRefMarker,
    StoreError, StoreErrorKind,
};

const NOW: OffsetDateTime = datetime!(2026-12-05 10:15:00.5 UTC);
const MARKER: i64 = MIN_SEQ_REF_MARKER + 7;

fn raw(text: &str) -> Box<RawValue> {
    RawValue::from_string(text.to_owned()).unwrap()
}

fn reference(marker: i64, batch_index: usize) -> SeqRefMarker {
    SeqRefMarker {
        marker,
        batch_index,
        ..SeqRefMarker::default()
    }
}

fn quote(data: &str, seq_refs: Vec<SeqRefMarker>) -> EventParams<EncodedPayload> {
    EventParams::new(
        "delivery",
        "delivery-1",
        EncodedPayload::new("quote_received_v1", raw(data), seq_refs),
    )
}

/// A marker source that fails on every draw: an encoded payload draws none.
fn no_draws() -> Result<i64, DrawMarkerError> {
    Err(DrawMarkerError::MarkerOutOfRange(0))
}

fn prepare(events: Vec<EventParams<EncodedPayload>>) -> Result<Vec<PreparedEvent>, PrepareError> {
    let mut batch = EventBatch::new();
    for params in events {
        batch.push_encoded(params);
    }
    let mut context = BatchContext::new("shipper-1", NOW, no_draws);
    batch.prepare(&mut context).collect()
}

fn refusal(events: Vec<EventParams<EncodedPayload>>) -> (usize, PrepareCause) {
    let error = prepare(events).unwrap_err();
    (error.position(), error.cause().clone())
}

#[test]
fn given_an_encoded_payload_when_prepared_then_its_schema_type_and_data_are_kept_as_given() {
    let data = r#"{ "carrier" : "acme", "price": "12.50" }"#;
    let params = quote(data, vec![])
        .with_id("quote-1")
        .with_namespace("quotes");

    let prepared = prepare(vec![params]).unwrap();

    assert_eq!(prepared.len(), 1);
    let event = &prepared[0];
    assert_eq!(event.schema_type, "quote_received_v1");
    assert_eq!(event.data, data);
    assert_eq!(event.key.id, "quote-1");
    assert_eq!(event.key.owner, "shipper-1");
    assert_eq!(event.key.namespace, "quotes");
    assert!(event.markers.is_empty());
}

#[test]
fn given_an_encoded_payload_without_an_id_when_prepared_then_it_is_given_a_ulid_of_the_batch_time()
{
    let prepared = prepare(vec![quote("{}", vec![])]).unwrap();
    let id = &prepared[0].key.id;
    assert_eq!(id.len(), 26, "{id}");
    let ulid = ulid::Ulid::from_string(id).unwrap();
    let millis = NOW.unix_timestamp_nanos() / 1_000_000;
    assert_eq!(i128::from(ulid.timestamp_ms()), millis);
}

#[test]
fn given_references_to_earlier_events_when_prepared_then_the_payloads_own_markers_are_located() {
    let first = quote(r#"{"carrier":"acme"}"#, vec![]);
    let second_data = format!(r#"{{"quote":{MARKER},"request":{}}}"#, MARKER + 1);
    let second = quote(
        &second_data,
        vec![reference(MARKER, 0), reference(MARKER + 1, 0)],
    );
    let third_data = format!(r#"{{"acceptance":"{}"}}"#, MARKER + 2);
    let third = quote(&third_data, vec![reference(MARKER + 2, 1)]);

    let prepared = prepare(vec![first, second, third]).unwrap();

    assert_eq!(prepared[1].data, second_data);
    let digits = MARKER.to_string().len();
    let start = second_data.find(&MARKER.to_string()).unwrap();
    let second_start = second_data.find(&(MARKER + 1).to_string()).unwrap();
    assert_eq!(
        prepared[1].markers,
        vec![
            SeqRefMarker {
                marker: MARKER,
                batch_index: 0,
                start,
                end: start + digits,
            },
            SeqRefMarker {
                marker: MARKER + 1,
                batch_index: 0,
                start: second_start,
                end: second_start + digits,
            },
        ]
    );
    let third_start = third_data.find(&(MARKER + 2).to_string()).unwrap();
    assert_eq!(
        prepared[2].markers,
        vec![SeqRefMarker {
            marker: MARKER + 2,
            batch_index: 1,
            start: third_start,
            end: third_start + digits,
        }]
    );
}

#[test]
fn given_a_given_start_and_end_when_prepared_then_they_are_replaced_by_where_the_marker_is() {
    let data = format!(r#"{{"quote":{MARKER}}}"#);
    let given = SeqRefMarker {
        marker: MARKER,
        batch_index: 0,
        start: 1,
        end: 2,
    };
    let prepared = prepare(vec![quote("{}", vec![]), quote(&data, vec![given])]).unwrap();
    let start = data.find(&MARKER.to_string()).unwrap();
    assert_eq!(prepared[1].markers[0].start, start);
    assert_eq!(prepared[1].markers[0].end, data.len() - 1);
}

#[test]
fn given_a_reference_to_its_own_or_a_later_position_when_prepared_then_it_is_refused_with_gos_text()
{
    let data = format!(r#"{{"quote":{MARKER}}}"#);
    for (batch_index, position) in [(1, 1), (2, 1), (0, 0), (usize::MAX, 1)] {
        let mut events: Vec<_> = (0..position).map(|_| quote("{}", vec![])).collect();
        events.push(quote(&data, vec![reference(MARKER, batch_index)]));
        let (at, cause) = refusal(events);
        assert_eq!(at, position, "{batch_index}");
        let expected = i64::try_from(batch_index).unwrap_or(i64::MAX);
        assert!(
            matches!(cause, PrepareCause::BatchIndexOutOfBounds { batch_index, sequences }
                if batch_index == expected && sequences == position),
            "{cause:?}"
        );
        assert_eq!(
            cause.to_string(),
            format!(
                "failed to resolve sequence references: batch index {expected} out of bounds (have {position} sequences)"
            )
        );
    }
}

#[test]
fn given_a_later_reference_out_of_bounds_when_prepared_then_the_first_bad_one_in_order_is_refused()
{
    let data = format!(r#"{{"a":{MARKER},"b":{}}}"#, MARKER + 1);
    let refs = vec![reference(MARKER, 0), reference(MARKER + 1, 3)];
    let (at, cause) = refusal(vec![quote("{}", vec![]), quote(&data, refs)]);
    assert_eq!(at, 1);
    assert!(
        matches!(
            cause,
            PrepareCause::BatchIndexOutOfBounds {
                batch_index: 3,
                sequences: 1
            }
        ),
        "{cause:?}"
    );
}

#[test]
fn given_a_marker_missing_repeated_or_inside_a_longer_token_when_prepared_then_it_is_refused() {
    let cases = [
        (r#"{"quote":12}"#.to_owned(), "missing"),
        (format!(r#"{{"a":{MARKER},"b":{MARKER}}}"#), "repeated"),
        (format!(r#"{{"a":{MARKER}.5}}"#), "longer"),
    ];
    for (data, case) in cases {
        let (at, cause) = refusal(vec![
            quote("{}", vec![]),
            quote(&data, vec![reference(MARKER, 0)]),
        ]);
        assert_eq!(at, 1, "{case}");
        let found = match cause {
            PrepareCause::Markers(SeqRefError::MarkerMissing { marker, .. }) => {
                (marker == MARKER).then_some("missing")
            }
            PrepareCause::Markers(SeqRefError::MarkerRepeated { marker, count, .. }) => {
                (marker == MARKER && count == 2).then_some("repeated")
            }
            PrepareCause::Markers(SeqRefError::MarkerInsideLongerToken { marker, .. }) => {
                (marker == MARKER).then_some("longer")
            }
            _ => None,
        };
        assert_eq!(found, Some(case), "{data}");
    }
}

#[test]
fn given_a_reserved_key_and_a_bad_reference_when_prepared_then_the_reserved_key_is_refused_first() {
    let params = quote("{}", vec![reference(MARKER, 5)])
        .with_namespace("system")
        .with_id("quote-1");
    let mut params = params;
    params.aggregate_type = "watermark".to_owned();
    let (at, cause) = refusal(vec![params]);
    assert_eq!(at, 0);
    assert!(
        matches!(cause, PrepareCause::ReservedKey(ReservedKeyError { .. })),
        "{cause:?}"
    );
}

#[test]
fn given_an_empty_aggregate_and_a_bad_reference_when_prepared_then_the_aggregate_is_refused_first()
{
    let mut no_type = quote("{}", vec![reference(MARKER, 5)]);
    no_type.aggregate_type = String::new();
    assert!(matches!(
        refusal(vec![no_type]).1,
        PrepareCause::AggregateTypeRequired
    ));
    let mut no_id = quote("{}", vec![reference(MARKER, 5)]);
    no_id.aggregate_id = String::new();
    assert!(matches!(
        refusal(vec![no_id]).1,
        PrepareCause::AggregateIdRequired
    ));
}

#[test]
fn given_a_bad_reference_and_a_marker_missing_when_prepared_then_the_reference_is_refused_first() {
    let (_, cause) = refusal(vec![quote("{}", vec![reference(MARKER, 0)])]);
    assert!(
        matches!(cause, PrepareCause::BatchIndexOutOfBounds { .. }),
        "{cause:?}"
    );
}

#[test]
fn given_an_expiry_with_an_offset_when_prepared_then_it_is_in_utc() {
    let expires = datetime!(2027-01-01 01:00 +01:00);
    let params = quote("{}", vec![]).with_erasure(ErasureConfig::at(expires));
    let prepared = prepare(vec![params]).unwrap();
    assert_eq!(
        prepared[0].erasure_expires_at,
        Some(datetime!(2027-01-01 00:00 UTC))
    );
    assert!(prepared[0].erasure_expires_at.unwrap().offset().is_utc());
}

#[test]
fn given_a_typed_event_then_an_encoded_one_referring_to_it_when_prepared_then_both_are_prepared() {
    #[derive(serde::Serialize)]
    struct QuoteRequested {
        weight_grams: u32,
    }
    impl crate::Payload for QuoteRequested {
        const SCHEMA_TYPE: &'static str = "quote_requested_v1";
    }
    let mut batch = EventBatch::new();
    batch.push(EventParams::new(
        "delivery",
        "delivery-1",
        QuoteRequested { weight_grams: 1200 },
    ));
    let data = format!(r#"{{"request":{MARKER}}}"#);
    batch.push_encoded(quote(&data, vec![reference(MARKER, 0)]));
    assert_eq!(
        format!("{batch:?}"),
        r#"["quote_requested_v1", "quote_received_v1"]"#
    );
    let mut context = BatchContext::new("shipper-1", NOW, no_draws);
    let prepared: Vec<_> = batch
        .prepare(&mut context)
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(prepared[0].data, r#"{"weight_grams":1200}"#);
    assert_eq!(prepared[1].data, data);
    assert_eq!(prepared[1].markers[0].batch_index, 0);
}

#[test]
fn given_a_preparing_error_then_its_batch_position_is_the_events() {
    let (_, cause) = refusal(vec![
        quote("{}", vec![]),
        quote("{}", vec![reference(MARKER, 4)]),
    ]);
    let error = prepare(vec![
        quote("{}", vec![]),
        quote("{}", vec![reference(MARKER, 4)]),
    ])
    .unwrap_err();
    assert_eq!(error.batch_position(), Some(1));
    assert_eq!(error.kind(), StoreErrorKind::InvalidSeqRef);
    assert!(matches!(cause, PrepareCause::BatchIndexOutOfBounds { .. }));
    let wrapped = crate::Error::from(error);
    assert_eq!(wrapped.batch_position(), Some(1));
    assert_eq!(wrapped.conflict_reason(), None);
    let other = crate::Error::from(crate::Seq::try_from(0).unwrap_err());
    assert_eq!(other.batch_position(), None);
}

#[test]
fn given_an_encoded_payload_then_its_parts_are_as_given() {
    let refs = vec![reference(MARKER, 2)];
    let payload = EncodedPayload::new("quote_received_v1", raw(r#"{"a":1}"#), refs.clone());
    assert_eq!(payload.schema_type(), "quote_received_v1");
    assert_eq!(payload.data().get(), r#"{"a":1}"#);
    assert_eq!(payload.seq_refs(), refs.as_slice());
}

#[test]
fn given_one_marker_for_two_references_of_an_event_when_prepared_then_it_is_refused() {
    let data = format!(r#"{{"quote":{MARKER}}}"#);
    let refs = vec![reference(MARKER, 0), reference(MARKER, 1)];
    let events = vec![quote("{}", vec![]), quote("{}", vec![]), quote(&data, refs)];
    let error = prepare(events).unwrap_err();
    assert_eq!(error.position(), 2);
    assert_eq!(error.batch_position(), Some(2));
    assert_eq!(crate::Error::from(error.clone()).batch_position(), Some(2));
    assert_eq!(
        error.cause(),
        &PrepareCause::MarkerRepeated { marker: MARKER }
    );
    assert_eq!(error.kind(), StoreErrorKind::InvalidSeqRef);
    assert_eq!(
        error.cause().to_string(),
        format!("marker {MARKER} is given for more than one reference")
    );
}

#[test]
fn given_a_repeated_marker_and_a_later_bad_reference_when_prepared_then_the_first_in_order_is_refused()
 {
    let refs = vec![reference(MARKER, 0), reference(MARKER, 9)];
    let (_, cause) = refusal(vec![quote("{}", vec![]), quote("{}", refs)]);
    assert!(
        matches!(
            cause,
            PrepareCause::BatchIndexOutOfBounds { batch_index: 9, .. }
        ),
        "{cause:?}"
    );
    let refs = vec![
        reference(MARKER, 0),
        reference(MARKER, 0),
        reference(MARKER + 1, 9),
    ];
    let (_, cause) = refusal(vec![quote("{}", vec![]), quote("{}", refs)]);
    assert_eq!(cause, PrepareCause::MarkerRepeated { marker: MARKER });
}

/// A store's conflict, carrying the reason and the position.
#[derive(Debug)]
struct Conflict;

impl std::fmt::Display for Conflict {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("quote-1 holds another quote")
    }
}

impl std::error::Error for Conflict {}

impl StoreError for Conflict {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::IdempotencyConflict
    }

    fn conflict_reason(&self) -> Option<crate::IdempotencyConflictReason> {
        Some(crate::IdempotencyConflictReason::PayloadDiffers)
    }

    fn batch_position(&self) -> Option<usize> {
        Some(3)
    }
}

/// The reason and the position an error gives.
fn details(error: &impl StoreError) -> (Option<crate::IdempotencyConflictReason>, Option<usize>) {
    (error.conflict_reason(), error.batch_position())
}

#[test]
fn given_an_error_holding_a_store_error_then_it_passes_its_reason_and_position_through() {
    use crate::{BackoffError, IdempotencyConflictReason, SnapshotError};
    let held = (Some(IdempotencyConflictReason::PayloadDiffers), Some(3));
    assert_eq!(details(&BackoffError::Stream(Conflict)), held);
    let snapshot: SnapshotError<Conflict, std::fmt::Error> = SnapshotError::Store(Conflict);
    assert_eq!(details(&snapshot), held);
    let exceeded: BackoffError<Conflict> = BackoffError::RetriesExceeded;
    assert_eq!(details(&exceeded), (None, None));
    let built: SnapshotError<Conflict, std::fmt::Error> = SnapshotError::Build(std::fmt::Error);
    assert_eq!(details(&built), (None, None));
    assert_eq!(Conflict.to_string(), "quote-1 holds another quote");
}

#[test]
fn given_an_error_of_this_crate_then_it_has_no_conflict_reason() {
    let error = crate::Error::from(crate::Seq::try_from(0).unwrap_err());
    assert_eq!(error.conflict_reason(), None);
    assert_eq!(error.existing_seq(), None);
}

/// A store error that gives only its kind.
#[derive(Debug)]
struct KindOnly;

impl std::fmt::Display for KindOnly {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("the quote store refused")
    }
}

impl std::error::Error for KindOnly {}

impl StoreError for KindOnly {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::IdempotencyConflict
    }
}

#[test]
fn given_an_error_that_gives_only_its_kind_then_it_has_no_reason_and_no_position() {
    assert_eq!(details(&KindOnly), (None, None));
    assert_eq!(KindOnly.existing_seq(), None);
    assert_eq!(KindOnly.to_string(), "the quote store refused");
}

#[test]
fn given_a_marker_repeated_after_another_reference_when_prepared_then_it_is_refused() {
    let data = format!(r#"{{"a":{MARKER},"b":{}}}"#, MARKER + 1);
    let refs = vec![
        reference(MARKER, 0),
        reference(MARKER + 1, 0),
        reference(MARKER, 0),
    ];
    let (at, cause) = refusal(vec![quote("{}", vec![]), quote(&data, refs)]);
    assert_eq!(at, 1);
    assert_eq!(cause, PrepareCause::MarkerRepeated { marker: MARKER });
}
