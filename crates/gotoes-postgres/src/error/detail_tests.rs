//! Tests of what `Error` passes through `held_store_error`: the details of
//! Go's error types, and the three variants that hold nothing.

use gotoes::{
    EventAlreadyExists, EventNotFound, IdempotencyConflict, IdempotencyConflictReason,
    NotSupported, SequenceNotCommitted, StoreError, StoreErrorDetail, StoreErrorKind,
};

use crate::Error;
use crate::fixture_tests::seq;

// Go: `IsEventAlreadyExists`, `IsIdempotencyConflict` and `errors.As` on
// the store's errors, which the test kit's time-erasure and
// sequence-reference cases read (TIDY.md, "2026-12-05, slice TK1", item
// 16). Each of the five types held is lent by `detail()`, with its kind
// and its text.
#[test]
fn given_each_go_error_type_held_then_detail_lends_it() {
    let reason = IdempotencyConflictReason::SchemaTypeDiffers;
    let exists = EventAlreadyExists::new(Some(seq(3)));
    let conflict = IdempotencyConflict::new(None, reason);
    let missing = EventNotFound::new(seq(4));
    let uncommitted = SequenceNotCommitted::new(seq(9), Some(seq(5)));
    let unsupported = NotSupported::new("this start");
    let errors = [
        Error::EventAlreadyExists(exists.clone()),
        Error::IdempotencyConflict(conflict.clone()),
        Error::EventNotFound(missing.clone()),
        Error::SequenceNotCommitted(uncommitted.clone()),
        Error::NotSupported(unsupported.clone()),
    ];
    let lent = [
        StoreErrorDetail::EventAlreadyExists(&exists),
        StoreErrorDetail::IdempotencyConflict(&conflict),
        StoreErrorDetail::EventNotFound(&missing),
        StoreErrorDetail::SequenceNotCommitted(&uncommitted),
        StoreErrorDetail::NotSupported(&unsupported),
    ];
    for (error, lent) in errors.iter().zip(lent) {
        assert_eq!(error.detail(), Some(lent), "{error}");
    }
    assert_eq!(errors[0].existing_seq(), Some(seq(3)));
    assert_eq!(errors[1].conflict_reason(), Some(reason));
    assert_eq!(
        errors.each_ref().map(StoreError::kind),
        [
            StoreErrorKind::EventAlreadyExists,
            StoreErrorKind::IdempotencyConflict,
            StoreErrorKind::EventNotFound,
            StoreErrorKind::SequenceNotCommitted,
            StoreErrorKind::NotSupported,
        ]
    );
    assert_eq!(errors[2].to_string(), missing.to_string());
}

// Go: `ErrStoreNotStarted`, `ErrStoreClosed` and `ErrStreamClosed`, their
// texts and their sentinels through the kind; none has a detail.
#[test]
fn given_the_three_sentinels_then_each_has_go_s_text_its_kind_and_no_detail() {
    let errors = [
        Error::StoreNotStarted,
        Error::StoreClosed,
        Error::StreamClosed,
    ];
    assert_eq!(
        errors.each_ref().map(ToString::to_string),
        ["store not started", "store closed", "stream closed"]
    );
    assert_eq!(
        errors.each_ref().map(StoreError::kind),
        [
            StoreErrorKind::StoreNotStarted,
            StoreErrorKind::StoreClosed,
            StoreErrorKind::StreamClosed,
        ]
    );
    for error in &errors {
        assert!(error.detail().is_none(), "{error}");
        assert!(std::error::Error::source(error).is_none(), "{error}");
    }
}
