//! The texts, sources and kinds of the crate's error. Go: the cases of
//! `errors_test.go` and `errors_classify_test.go` for the error types the
//! memory store returns.

use std::error::Error as _;

use gotoes::{IdempotencyConflictReason, SeqRefError, StoreError, StoreErrorKind};

use crate::fixture_tests::seq;
use crate::{EraseScopeError, Error};

// Go: TestErrEventAlreadyExists, "error message" and "error message with zero sequence"
#[test]
fn given_an_event_that_already_exists_then_the_text_names_its_sequence_or_0() {
    assert_eq!(
        Error::EventAlreadyExists { seq: Some(seq(42)) }.to_string(),
        "event already exists at sequence 42"
    );
    assert_eq!(
        Error::EventAlreadyExists { seq: None }.to_string(),
        "event already exists at sequence 0"
    );
}

// Go: TestErrIdempotencyConflict_GivenASequenceAndReason_WhenFormatted_ThenDescribesTheConflict
#[test]
fn given_a_conflict_then_the_text_names_its_sequence_and_reason() {
    let conflict = |seq, reason| Error::IdempotencyConflict { seq, reason };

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
            Error::EventNotFound { seq: seq(7) },
            "event with sequence 7 not found",
            StoreErrorKind::EventNotFound,
        ),
        (
            Error::SequenceNotCommitted {
                wanted: seq(9),
                highest: Some(seq(4)),
            },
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
            Error::NotSupported {
                operation: "this start",
            },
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
    let exists = Error::EventAlreadyExists {
        seq: Some(seq(100)),
    };
    let conflict = Error::IdempotencyConflict {
        seq: Some(seq(42)),
        reason: IdempotencyConflictReason::SchemaTypeDiffers,
    };

    assert!(exists.is_event_already_exists());
    assert!(!exists.is_idempotency_conflict());
    assert!(conflict.is_idempotency_conflict());
    assert!(!conflict.is_event_already_exists());
    assert!(Error::StoreNotStarted.is_store_not_started());
    assert!(!Error::EventNotFound { seq: seq(1) }.is_event_already_exists());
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

#[test]
fn given_an_erase_scope_refusal_then_the_error_passes_its_text_source_and_kind_through() {
    let error = Error::from(EraseScopeError::NamespaceRequired);

    assert_eq!(error, Error::EraseScope(EraseScopeError::NamespaceRequired));
    assert_eq!(error.to_string(), "erase namespace is required");
    assert_eq!(error.kind(), StoreErrorKind::Other);
    assert!(error.source().is_none());
}
