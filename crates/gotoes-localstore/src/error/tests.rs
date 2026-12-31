//! The texts and sources of the machinery's errors: each store's texts,
//! which each store's own error gives after converting them.

use std::error::Error as _;
use std::fmt;

use gotoes::{
    EncodedPayload, EventAlreadyExists, EventBatch, EventParams, IdempotencyConflict,
    IdempotencyConflictReason, NotSupported, SeqRefError, SeqRefMarker, SequenceNotCommitted,
};
use serde_json::value::RawValue;

use crate::fixture_tests::{appended_at, seq};
use crate::{Error, StartError, StoredKeys, accept_batch};

/// A store's failure of a read, with a source of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DiskError;

impl fmt::Display for DiskError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("sqlite: disk I/O error")
    }
}

impl std::error::Error for DiskError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&SeqRefError::MarkerMissing {
            batch_index: 0,
            marker: 1,
        })
    }
}

/// Each error that holds no source, and its text.
fn sourceless() -> Vec<(Error<DiskError>, &'static str)> {
    vec![
        (
            Error::EventAlreadyExists(EventAlreadyExists::new(Some(seq(42)))),
            "event already exists at sequence 42",
        ),
        (
            Error::IdempotencyConflict(IdempotencyConflict::new(
                None,
                IdempotencyConflictReason::PayloadDiffers,
            )),
            "idempotency key conflicts with event at sequence 0: payload differs",
        ),
        (
            Error::SequenceNotCommitted(SequenceNotCommitted::new(seq(9), Some(seq(4)))),
            "the read asked for at least sequence 9, and the highest sequence the store has assigned is 4",
        ),
        (
            Error::PatchedData {
                position: 3,
                detail: "expected value at line 1 column 1".to_owned(),
            },
            "prepare event 3: the payload with its sequences is not JSON: expected value at line 1 column 1",
        ),
        (
            Error::SequencesExhausted,
            "the store has assigned every sequence up to 9223372036854775807",
        ),
        (Error::StoreNotStarted, "store not started"),
        (Error::StoreClosed, "store closed"),
        (Error::StreamClosed, "stream closed"),
        (
            Error::NotSupported(NotSupported::new("this start")),
            "this start is not supported",
        ),
    ]
}

// The memory store's texts (its `error/tests.rs`, from Go's errors_test.go).
#[test]
fn given_each_error_without_a_source_then_its_text_is_the_stores() {
    for (error, text) in sourceless() {
        assert_eq!(error.to_string(), text);
        assert!(error.source().is_none(), "{text}");
    }
}

#[test]
fn given_a_refused_reference_then_the_text_names_the_position_and_the_source_is_the_refusal() {
    let refusal = SeqRefError::MarkerMissing {
        batch_index: 0,
        marker: 1_234_567_890_123_456,
    };
    let error: Error = Error::SeqRef {
        position: 1,
        source: refusal.clone(),
    };

    assert_eq!(error.to_string(), format!("prepare event 1: {refusal}"));
    assert_eq!(
        error.source().map(ToString::to_string),
        Some(refusal.to_string())
    );
}

#[test]
fn given_a_stores_own_failure_then_its_text_and_source_are_the_failures() {
    let error = Error::Store(DiskError);

    assert_eq!(error.to_string(), "sqlite: disk I/O error");
    assert_eq!(
        error.source().map(ToString::to_string),
        DiskError.source().map(ToString::to_string)
    );
}

/// No key is stored.
struct NoKeys;

impl StoredKeys for NoKeys {
    type Error = DiskError;

    fn stored(&self, _key: &gotoes::EventKey) -> Result<Option<crate::StoredEvent<'_>>, DiskError> {
        Ok(None)
    }
}

/// The refusal of an encoded event whose marker is not in its data.
fn unprepared() -> Error<DiskError> {
    let data = RawValue::from_string(r#"{"quote":7}"#.to_owned()).expect("JSON");
    let reference = SeqRefMarker {
        marker: 1_000_000_000_000_000,
        batch_index: 0,
        ..SeqRefMarker::default()
    };
    let mut batch = EventBatch::new();
    batch.push_encoded(EventParams::new(
        "delivery",
        "delivery-1",
        EncodedPayload::new("quote_accepted_v1", data.clone(), Vec::new()),
    ));
    batch.push_encoded(EventParams::new(
        "delivery",
        "delivery-1",
        EncodedPayload::new("quote_accepted_v1", data, vec![reference]),
    ));
    accept_batch(batch, &NoKeys, None, appended_at(), || Ok(1)).expect_err("the marker is missing")
}

#[test]
fn given_a_preparing_error_then_its_text_and_source_are_the_held_errors() {
    let error = unprepared();
    let Error::Prepare(held) = &error else {
        panic!("not a preparing error: {error:?}");
    };

    assert_eq!(error.to_string(), held.to_string());
    assert!(held.source().is_some());
    assert_eq!(
        error.source().map(ToString::to_string),
        held.source().map(ToString::to_string)
    );
}

// The stores' texts without the store's name, which each store's own
// `StartError` puts before them.
#[test]
fn given_each_refused_start_then_its_text_is_the_stores_without_its_name() {
    assert_eq!(
        StartError::AlreadyStarted.to_string(),
        "store already started"
    );
    assert_eq!(
        StartError::Closed.to_string(),
        "store closed; a closed store cannot be started"
    );
    assert_eq!(
        StartError::NoRuntime.to_string(),
        "start needs a Tokio runtime to run the erasure of expired events on"
    );
    assert!(StartError::NoRuntime.source().is_none());
}
