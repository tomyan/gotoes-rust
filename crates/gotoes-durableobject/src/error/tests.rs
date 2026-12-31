//! The texts, kinds and positions of the store's error where they differ
//! from the `SQLite` store's, and the conversions to and from the shared
//! machinery's error. The cases the variants share with the memory store
//! are its tests (Go: `errors_test.go`, `errors_classify_test.go`), run on
//! the `SQLite` store, whose variants these are; the held errors and the
//! source are checked here again, as in the memory store's tests, since
//! that file also checks the `SQLite` store's sequence limit.

use std::error::Error as _;

use gotoes::{
    EventAlreadyExists, EventNotFound, IdempotencyConflict, IdempotencyConflictReason,
    NotSupported, SeqRefError, SequenceNotCommitted, StoreError, StoreErrorDetail, StoreErrorKind,
};
use gotoes_testkit::seq;

use crate::{EVENT_SIZE_LIMIT, Error};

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

    assert_eq!(error.kind(), StoreErrorKind::InvalidSeqRef);
    assert_eq!(
        error.source().map(ToString::to_string),
        Some(refusal.to_string())
    );
}
