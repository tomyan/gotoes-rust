//! The texts, sources and kinds of the crate's error. Go: the cases of
//! `errors_test.go` and `errors_classify_test.go` for the error types the
//! memory store returns.

use std::error::Error as _;

use gotoes::{IdempotencyConflictReason, SeqRefError, StoreError, StoreErrorKind};

use crate::Error;
use crate::fixture_tests::seq;

// Go: TestErrEventAlreadyExists, "error message" and "error message with zero sequence"
#[test]
fn given_an_event_that_already_exists_then_the_text_names_its_sequence_or_0() {
    assert_eq!(
        Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(Some(seq(42)))).to_string(),
        "event already exists at sequence 42"
    );
    assert_eq!(
        Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(None)).to_string(),
        "event already exists at sequence 0"
    );
}

// Go: TestErrIdempotencyConflict_GivenASequenceAndReason_WhenFormatted_ThenDescribesTheConflict
#[test]
fn given_a_conflict_then_the_text_names_its_sequence_and_reason() {
    let conflict =
        |seq, reason| Error::IdempotencyConflict(gotoes::IdempotencyConflict::new(seq, reason));

    assert_eq!(
        conflict(Some(seq(42)), IdempotencyConflictReason::PayloadDiffers).to_string(),
        "idempotency key conflicts with event at sequence 42: payload differs"
    );
    assert_eq!(
        conflict(None, IdempotencyConflictReason::SchemaTypeDiffers).to_string(),
        "idempotency key conflicts with event at sequence 0: schema type differs"
    );
}

/// Each error with no source, its text and its kind.
fn sourceless() -> [(Error, &'static str, StoreErrorKind); 6] {
    [
        (
            Error::EventNotFound(gotoes::EventNotFound::new(seq(7))),
            "event with sequence 7 not found",
            StoreErrorKind::EventNotFound,
        ),
        (
            Error::SequenceNotCommitted(gotoes::SequenceNotCommitted::new(seq(9), Some(seq(4)))),
            "the read asked for at least sequence 9, and the highest sequence the store has assigned is 4",
            StoreErrorKind::SequenceNotCommitted,
        ),
        (
            Error::SequencesExhausted,
            "the store has assigned every sequence up to 9223372036854775807",
            StoreErrorKind::Other,
        ),
        (
            Error::StoreNotStarted,
            "store not started",
            StoreErrorKind::StoreNotStarted,
        ),
        (
            Error::NotSupported(gotoes::NotSupported::new("this start")),
            "this start is not supported",
            StoreErrorKind::NotSupported,
        ),
        (
            Error::PatchedData {
                position: 3,
                detail: "expected value at line 1 column 1".to_owned(),
            },
            "prepare event 3: the payload with its sequences is not JSON: expected value at line 1 column 1",
            StoreErrorKind::Other,
        ),
    ]
}

#[test]
fn given_each_error_then_its_text_and_kind_are_gos() {
    for (error, text, kind) in sourceless() {
        assert_eq!(error.to_string(), text);
        assert_eq!(error.kind(), kind, "{text}");
        assert!(error.source().is_none(), "{text}");
    }
}

// Go: TestIsEventAlreadyExists and TestIsIdempotencyConflict_GivenAConflict_WhenInspected_ThenReturnsItsTypedFields
#[test]
fn given_each_error_then_exactly_its_own_classification_answers_true() {
    let exists = Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(Some(seq(100))));
    let conflict = Error::IdempotencyConflict(gotoes::IdempotencyConflict::new(
        Some(seq(42)),
        IdempotencyConflictReason::SchemaTypeDiffers,
    ));

    assert!(exists.is_event_already_exists());
    assert!(!exists.is_idempotency_conflict());
    assert!(conflict.is_idempotency_conflict());
    assert!(!conflict.is_event_already_exists());
    assert!(Error::StoreNotStarted.is_store_not_started());
    assert!(!Error::EventNotFound(gotoes::EventNotFound::new(seq(1))).is_event_already_exists());
}

#[test]
fn given_a_refused_reference_then_the_text_names_the_position_and_the_source_is_the_refusal() {
    let refusal = SeqRefError::MarkerMissing {
        batch_index: 0,
        marker: 1_234_567_890_123_456,
    };
    let error = Error::SeqRef {
        position: 1,
        source: refusal.clone(),
    };

    assert_eq!(error.to_string(), format!("prepare event 1: {refusal}"));
    assert_eq!(error.kind(), StoreErrorKind::InvalidSeqRef);
    assert_eq!(
        error.source().map(ToString::to_string),
        Some(refusal.to_string())
    );
}

// Slice B1: the details an error body carries (`PROTOCOL.md` section 10).
#[test]
fn given_a_duplicate_or_a_refused_reference_then_its_conflict_reason_and_batch_position_are_those_it_holds()
 {
    let conflict = Error::IdempotencyConflict(gotoes::IdempotencyConflict::new(
        Some(seq(4)),
        IdempotencyConflictReason::SchemaTypeDiffers,
    ));
    assert_eq!(
        conflict.conflict_reason(),
        Some(IdempotencyConflictReason::SchemaTypeDiffers)
    );
    assert_eq!(conflict.batch_position(), None);
    let exists = Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(Some(seq(4))));
    assert_eq!(exists.conflict_reason(), None);
    assert_eq!(exists.batch_position(), None);
    let refused = Error::SeqRef {
        position: 3,
        source: SeqRefError::MarkerMissing {
            batch_index: 0,
            marker: 1_234_567_890_123_456,
        },
    };
    assert_eq!(refused.batch_position(), Some(3));
    assert_eq!(refused.conflict_reason(), None);
}

// Slice B1: the position a preparing error names.
#[test]
fn given_a_preparing_error_then_its_batch_position_is_the_events() {
    let unprepared = gotoes::PreparedEvent::prepare(
        2,
        gotoes::EventParams::new("", "delivery-1", Empty),
        &mut gotoes::BatchContext::new("", time::OffsetDateTime::UNIX_EPOCH, no_marker),
    )
    .unwrap_err();
    assert_eq!(Error::Prepare(unprepared).batch_position(), Some(2));
    assert_eq!(Error::StoreClosed.batch_position(), None);
}

#[derive(serde::Serialize)]
struct Empty;

impl gotoes::Payload for Empty {
    const SCHEMA_TYPE: &'static str = "quote_requested_v1";
}

fn no_marker() -> Result<i64, gotoes::DrawMarkerError> {
    Err(gotoes::DrawMarkerError::MarkerSourceRepeats)
}

// Slice B2 (finding 99): the variants hold `gotoes`'s types, and the
// error's details are the held type's, through `held_store_error`.
#[test]
fn given_a_variant_holding_one_of_gos_types_then_its_detail_is_the_held_one() {
    use gotoes::{
        EventAlreadyExists, EventNotFound, IdempotencyConflict, NotSupported, SequenceNotCommitted,
        StoreErrorDetail,
    };
    let exists = EventAlreadyExists::new(Some(seq(3)));
    let conflict = IdempotencyConflict::new(None, IdempotencyConflictReason::PayloadDiffers);
    let missing = EventNotFound::new(seq(4));
    let ahead = SequenceNotCommitted::new(seq(9), Some(seq(4)));
    let unknown = NotSupported::new("this start");
    let cases = [
        (
            Error::EventAlreadyExists(exists.clone()),
            StoreErrorDetail::EventAlreadyExists(&exists),
        ),
        (
            Error::IdempotencyConflict(conflict.clone()),
            StoreErrorDetail::IdempotencyConflict(&conflict),
        ),
        (
            Error::EventNotFound(missing.clone()),
            StoreErrorDetail::EventNotFound(&missing),
        ),
        (
            Error::SequenceNotCommitted(ahead.clone()),
            StoreErrorDetail::SequenceNotCommitted(&ahead),
        ),
        (
            Error::NotSupported(unknown.clone()),
            StoreErrorDetail::NotSupported(&unknown),
        ),
    ];
    for (error, detail) in &cases {
        holds(error, *detail);
    }
    assert_eq!(cases[0].0.existing_seq(), Some(seq(3)));
    assert_eq!(
        cases[1].0.conflict_reason(),
        Some(IdempotencyConflictReason::PayloadDiffers)
    );
}

fn holds(error: &Error, detail: gotoes::StoreErrorDetail<'_>) {
    assert_eq!(error.detail(), Some(detail), "{error}");
    let held = error.held_store_error().expect("a held error");
    assert_eq!(held.to_string(), error.to_string());
    assert_eq!(held.kind(), error.kind());
    assert!(error.source().is_none());
    assert_eq!(error.batch_position(), None);
}

#[test]
fn given_a_sentinel_then_it_has_no_detail_and_holds_nothing() {
    for sentinel in [
        Error::StoreClosed,
        Error::StoreNotStarted,
        Error::StreamClosed,
    ] {
        assert_eq!(sentinel.detail(), None);
        assert!(sentinel.held_store_error().is_none());
    }
}
