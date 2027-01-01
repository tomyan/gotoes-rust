//! The texts, kinds and positions of the store's error where they differ
//! from the `SQLite` store's, and the conversions to and from the shared
//! machinery's error. The cases the variants share with the memory store
//! are its tests (Go: `errors_test.go`, `errors_classify_test.go`), run on
//! the `SQLite` store, whose variants these are; the held errors and the
//! source are checked here again, as in the memory store's tests, since
//! that file also checks the `SQLite` store's sequence limit.

use std::error::Error as _;

use gotoes::{
    BatchContext, DrawMarkerError, EventAlreadyExists, EventNotFound, EventParams,
    IdempotencyConflict, IdempotencyConflictReason, NotSupported, Payload, PreparedEvent,
    SeqRefError, SequenceNotCommitted, StoreError, StoreErrorDetail, StoreErrorKind,
};
use gotoes_testkit::seq;
use time::OffsetDateTime;

use crate::{EVENT_SIZE_LIMIT, Error, UnusableDatabase};

#[test]
fn given_the_variants_this_store_words_differently_then_their_texts_and_kinds() {
    let cases = [
        (
            Error::SequencesExhausted,
            "the store has assigned every sequence up to 9007199254740991",
            StoreErrorKind::Other,
        ),
        (
            Error::Storage {
                detail: "Error: no such table: gotoes_events".to_owned(),
            },
            "durable object: Error: no such table: gotoes_events",
            StoreErrorKind::Other,
        ),
        (
            Error::Unusable(UnusableDatabase::CounterBelowSeed { last: 4, seed: 5 }),
            "durable object: the sequence counter holds 4, below its seed 5",
            StoreErrorKind::Other,
        ),
        (
            Error::SequenceNotAvailable { seq: seq(9) },
            "sequence 9 not yet available",
            StoreErrorKind::Other,
        ),
        (
            Error::EventTooLarge {
                position: 0,
                size: 8_000_001,
                limit: EVENT_SIZE_LIMIT,
            },
            "event 0 is 8000001 bytes, above the Durable Object limit of 8000000 bytes",
            StoreErrorKind::Other,
        ),
    ];

    for (error, text, kind) in cases {
        assert_eq!(error.to_string(), text);
        assert_eq!(error.kind(), kind, "{text}");
        assert!(error.source().is_none(), "{text}");
        assert!(error.held_store_error().is_none(), "{text}");
    }
}

#[test]
fn given_an_event_too_large_then_its_position_is_the_batch_position() {
    let error = Error::EventTooLarge {
        position: 4,
        size: 9_000_000,
        limit: EVENT_SIZE_LIMIT,
    };

    assert_eq!(error.batch_position(), Some(4));
    assert_eq!(Error::SequencesExhausted.batch_position(), None);
}

#[test]
fn given_the_stores_own_variants_then_they_pass_through_the_machinery_unchanged() {
    let own = [
        Error::EventTooLarge {
            position: 2,
            size: 8_000_100,
            limit: EVENT_SIZE_LIMIT,
        },
        Error::Storage {
            detail: "refused".to_owned(),
        },
        Error::Unusable(UnusableDatabase::NoCounter),
        Error::EventNotFound(EventNotFound::new(seq(7))),
        Error::SequenceNotAvailable { seq: seq(9) },
    ];

    for error in own {
        let local = error.clone().into_local();

        assert!(
            matches!(local, gotoes_localstore::Error::Store(_)),
            "{error}"
        );
        assert_eq!(Error::from_local(local), error);
    }
}

#[test]
fn given_the_machinerys_variants_then_they_convert_to_the_same_name_and_back() {
    let shared = [
        Error::SequencesExhausted,
        Error::StoreNotStarted,
        Error::StoreClosed,
        Error::StreamClosed,
        Error::NotSupported(NotSupported::new("this start")),
    ];

    for error in shared {
        let local = error.clone().into_local();

        assert!(
            !matches!(local, gotoes_localstore::Error::Store(_)),
            "{error}"
        );
        assert_eq!(Error::from_local(local), error);
    }
}

// As the memory store's
// `given_a_variant_holding_one_of_gos_types_then_its_detail_is_the_held_one`
// (slice B2, finding 99).
#[test]
fn given_a_variant_holding_one_of_gos_types_then_it_gives_the_held_error() {
    let exists = EventAlreadyExists::new(Some(seq(3)));
    let conflict = IdempotencyConflict::new(None, IdempotencyConflictReason::PayloadDiffers);
    let missing = EventNotFound::new(seq(4));
    let ahead = SequenceNotCommitted::new(seq(9), Some(seq(4)));
    let unknown = NotSupported::new("this start");
    let cases = [
        (
            Error::EventAlreadyExists(exists.clone()),
            StoreErrorDetail::EventAlreadyExists(&exists),
            StoreErrorKind::EventAlreadyExists,
        ),
        (
            Error::IdempotencyConflict(conflict.clone()),
            StoreErrorDetail::IdempotencyConflict(&conflict),
            StoreErrorKind::IdempotencyConflict,
        ),
        (
            Error::EventNotFound(missing.clone()),
            StoreErrorDetail::EventNotFound(&missing),
            StoreErrorKind::EventNotFound,
        ),
        (
            Error::SequenceNotCommitted(ahead.clone()),
            StoreErrorDetail::SequenceNotCommitted(&ahead),
            StoreErrorKind::SequenceNotCommitted,
        ),
        (
            Error::NotSupported(unknown.clone()),
            StoreErrorDetail::NotSupported(&unknown),
            StoreErrorKind::NotSupported,
        ),
    ];
    for (error, detail, kind) in &cases {
        gives_held(error, *detail, *kind);
    }
}

/// `error` holds one of `gotoes`'s errors, with `detail` and `kind`.
fn gives_held(error: &Error, detail: StoreErrorDetail<'_>, kind: StoreErrorKind) {
    assert_eq!(error.detail(), Some(detail), "{error}");
    assert_eq!(error.kind(), kind, "{error}");
    let held = error.held_store_error().expect("a held error");
    assert_eq!(held.to_string(), error.to_string());
    assert_eq!(held.kind(), kind);
    assert!(error.source().is_none(), "{error}");
}

#[test]
fn given_a_variant_holding_none_of_gos_types_then_it_gives_no_held_error() {
    for error in [Error::StoreClosed, Error::SequencesExhausted] {
        assert!(error.held_store_error().is_none(), "{error}");
    }
}

// As the memory store's
// `given_a_refused_reference_then_the_text_names_the_position_and_the_source_is_the_refusal`.
#[test]
fn given_a_refused_reference_then_its_source_is_the_refusal() {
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
    assert_eq!(error.batch_position(), Some(1));
    assert_eq!(
        error.source().map(ToString::to_string),
        Some(refusal.to_string())
    );
}

// As the memory store's
// `given_a_preparing_error_then_its_batch_position_is_the_events` (slice
// B1): a quote without an ID, refused while its batch was prepared, gives
// the text, kind, source and position of the `PrepareError` it holds.
#[test]
fn given_an_event_refused_while_prepared_then_it_gives_the_prepare_error() {
    let unprepared = PreparedEvent::prepare(
        2,
        EventParams::new("", "delivery-1", Requested),
        &mut BatchContext::new("", OffsetDateTime::UNIX_EPOCH, no_marker),
    )
    .unwrap_err();
    let error = Error::Prepare(unprepared.clone());

    assert_eq!(error.to_string(), unprepared.to_string());
    assert_eq!(error.kind(), unprepared.kind());
    assert_eq!(
        error.source().map(ToString::to_string),
        unprepared.source().map(ToString::to_string)
    );
    let held = error.held_store_error().expect("a held error");
    assert_eq!(held.to_string(), unprepared.to_string());
    assert_eq!(error.batch_position(), Some(2));
    assert_ne!(error.to_string(), "");
}

#[derive(serde::Serialize)]
struct Requested;

impl Payload for Requested {
    const SCHEMA_TYPE: &'static str = "quote_requested_v1";
}

fn no_marker() -> Result<i64, DrawMarkerError> {
    Err(DrawMarkerError::MarkerSourceRepeats)
}

#[test]
fn given_a_patched_payload_that_is_not_json_then_its_text_kind_and_position() {
    let error = Error::PatchedData {
        position: 2,
        detail: "expected value at line 1 column 1".to_owned(),
    };

    assert_eq!(
        error.to_string(),
        "prepare event 2: the payload with its sequences is not JSON: expected value at line 1 column 1"
    );
    assert_eq!(error.kind(), StoreErrorKind::Other);
    // As the memory and SQLite stores', whose `batch_position` names only a
    // refused reference's position and a held error's.
    assert_eq!(error.batch_position(), None);
    assert!(error.source().is_none());
    assert!(error.held_store_error().is_none());
}
