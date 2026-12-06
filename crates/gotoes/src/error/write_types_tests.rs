//! Go's error types (`errors.go`): their texts, kinds and details, and the
//! details read through wrappers. Ported from `errors_test.go`,
//! `errors_classify_test.go` and `replica_behind_error_test.go` at
//! `d9c89c7`.

use super::{
    EventAlreadyExists, EventEvicted, EventNotFound, IdempotencyConflict, NotSupported,
    ReplicaBehind, SequenceNotCommitted, StoreError, StoreErrorDetail, StoreErrorKind,
};
use crate::store::SnapshotError;
use crate::{BackoffError, IdempotencyConflictReason, Seq};

fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence")
}

// Go: TestErrEventAlreadyExists ("error message", "error message with zero
// sequence"; Go's negative case has no Rust form, decision 25).
#[test]
fn given_an_existing_event_then_the_text_names_its_sequence_or_0_for_none() {
    let error = EventAlreadyExists::new(Some(seq(42)));
    assert_eq!(error.to_string(), "event already exists at sequence 42");
    assert_eq!(
        EventAlreadyExists::new(None).to_string(),
        "event already exists at sequence 0"
    );
}

#[test]
fn given_an_existing_event_then_its_kind_sequence_and_detail_are_its_own() {
    let error = EventAlreadyExists::new(Some(seq(42)));
    assert_eq!(error.seq, Some(seq(42)));
    assert_eq!(error.kind(), StoreErrorKind::EventAlreadyExists);
    assert!(error.is_event_already_exists());
    assert_eq!(error.existing_seq(), Some(seq(42)));
    assert_eq!(error.conflict_reason(), None);
    assert_eq!(
        error.detail(),
        Some(StoreErrorDetail::EventAlreadyExists(&error))
    );
}

// Go: TestErrIdempotencyConflict_GivenASequenceAndReason_WhenFormatted_ThenDescribesTheConflict,
// TestIsIdempotencyConflict_GivenAConflict_WhenInspected_ThenReturnsItsTypedFields.
#[test]
fn given_a_conflict_then_the_text_names_the_sequence_and_reason_and_both_are_read_back() {
    let error = IdempotencyConflict::new(Some(seq(42)), IdempotencyConflictReason::PayloadDiffers);
    assert_eq!(
        error.to_string(),
        "idempotency key conflicts with event at sequence 42: payload differs"
    );
    let in_batch = IdempotencyConflict::new(None, IdempotencyConflictReason::SchemaTypeDiffers);
    assert_eq!(
        in_batch.to_string(),
        "idempotency key conflicts with event at sequence 0: schema type differs"
    );
    assert_eq!(in_batch.existing_seq(), None);
    assert_eq!(error.kind(), StoreErrorKind::IdempotencyConflict);
    assert_eq!(error.existing_seq(), Some(seq(42)));
    assert_eq!(
        in_batch.conflict_reason(),
        Some(IdempotencyConflictReason::SchemaTypeDiffers)
    );
    assert_eq!(
        error.detail(),
        Some(StoreErrorDetail::IdempotencyConflict(&error))
    );
}

#[test]
fn given_a_sequence_with_no_event_then_the_text_is_gos() {
    let error = EventNotFound::new(seq(7));
    assert_eq!(error.to_string(), "event with sequence 7 not found");
    assert_eq!(error.seq, seq(7));
    assert_eq!(error.kind(), StoreErrorKind::EventNotFound);
    assert_eq!(error.existing_seq(), None);
    assert_eq!(
        error.detail(),
        Some(StoreErrorDetail::EventNotFound(&error))
    );
}

#[test]
fn given_an_operation_then_the_text_says_it_is_not_supported() {
    let error = NotSupported::new("a quote start");
    assert_eq!(error.to_string(), "a quote start is not supported");
    assert_eq!(error.operation, "a quote start");
    assert_eq!(error.kind(), StoreErrorKind::NotSupported);
    assert_eq!(error.detail(), Some(StoreErrorDetail::NotSupported(&error)));
}

// Go: TestErrEventEvicted ("error message"; the zero and negative cases
// have no Rust form, decision 25).
#[test]
fn given_an_evicted_event_then_the_text_names_it_and_the_oldest() {
    let error = EventEvicted::new(seq(10), seq(20));
    assert_eq!(
        error.to_string(),
        "event 10 has been evicted from buffer (oldest available: 20)"
    );
    assert_eq!((error.requested_seq, error.oldest_seq), (seq(10), seq(20)));
    assert_eq!(error.kind(), StoreErrorKind::EventEvicted);
    assert_eq!(error.detail(), Some(StoreErrorDetail::EventEvicted(&error)));
}

// Go: TestReplicaBehindError_GivenAMissedRead_ThenItNamesTheEndpointBothSequencesAndIsErrReplicaBehind.
#[test]
fn given_a_replica_behind_then_the_text_names_the_endpoint_and_both_sequences() {
    let error = ReplicaBehind::new("replica 1", seq(12), Some(seq(9)));
    assert_eq!(
        error.to_string(),
        "endpoint replica 1 had reached sequence 9 when the read's deadline passed; the read asked for at least 12"
    );
    assert_eq!(
        ReplicaBehind::new("replica 2", seq(3), None).to_string(),
        "endpoint replica 2 had reached sequence 0 when the read's deadline passed; the read asked for at least 3"
    );
    assert_eq!(
        (error.endpoint.as_str(), error.wanted, error.reached),
        ("replica 1", seq(12), Some(seq(9)))
    );
    assert!(error.is_replica_behind());
    assert!(!error.is_sequence_not_committed());
    assert_eq!(
        error.detail(),
        Some(StoreErrorDetail::ReplicaBehind(&error))
    );
}

// Go: TestSequenceNotCommittedError_GivenASequenceAboveTheHighest_ThenItNamesBothAndIsErrSequenceNotCommitted.
#[test]
fn given_a_sequence_above_the_highest_then_the_text_names_both() {
    let error = SequenceNotCommitted::new(seq(40), Some(seq(31)));
    assert_eq!(
        error.to_string(),
        "the read asked for at least sequence 40, and the highest sequence the store has assigned is 31"
    );
    assert_eq!(
        SequenceNotCommitted::new(seq(1), None).to_string(),
        "the read asked for at least sequence 1, and the highest sequence the store has assigned is 0"
    );
    assert_eq!((error.wanted, error.highest), (seq(40), Some(seq(31))));
    assert!(error.is_sequence_not_committed());
    assert!(!error.is_replica_behind());
    assert_eq!(
        error.detail(),
        Some(StoreErrorDetail::SequenceNotCommitted(&error))
    );
}

#[test]
fn given_any_of_the_types_then_it_has_no_source_and_no_batch_position() {
    let errors: [&dyn StoreError; 7] = [
        &EventAlreadyExists::new(None),
        &IdempotencyConflict::new(None, IdempotencyConflictReason::PayloadDiffers),
        &EventNotFound::new(seq(1)),
        &NotSupported::new("x"),
        &EventEvicted::new(seq(1), seq(2)),
        &ReplicaBehind::new("r", seq(1), None),
        &SequenceNotCommitted::new(seq(1), None),
    ];
    for error in errors {
        assert!(error.source().is_none(), "{error}");
        assert_eq!(error.batch_position(), None, "{error}");
        assert!(error.held_store_error().is_none(), "{error}");
    }
}

/// A store error of the stream, held by `BackoffError::Stream`.
type Backoff<E> = BackoffError<E>;

// Go: TestIsEventAlreadyExists_GivenDirectWrappedOrUnrelatedErrors_WhenClassified_ThenOnlyANonNilErrorInTheChainMatches
// ("direct value", "wrapped value", "twice wrapped value", "unrelated
// error", "the other idempotency error"; the nil, pointer and joined
// cases have no Rust form).
#[test]
fn given_an_existing_event_directly_once_or_twice_wrapped_then_its_detail_and_sequence_are_read() {
    let error = EventAlreadyExists::new(Some(seq(9)));
    let once = Backoff::Stream(error.clone());
    let twice: SnapshotError<Backoff<EventAlreadyExists>, std::fmt::Error> =
        SnapshotError::Store(Backoff::Stream(error.clone()));
    let wrapped: [&dyn StoreError; 3] = [&error, &once, &twice];
    for each in wrapped {
        assert_eq!(
            each.detail(),
            Some(StoreErrorDetail::EventAlreadyExists(&error))
        );
        assert_eq!(each.existing_seq(), Some(seq(9)));
        assert_eq!(each.kind(), StoreErrorKind::EventAlreadyExists);
    }
}

// Go: the same test's "unrelated error" and "the other idempotency error".
#[test]
fn given_another_error_wrapped_then_it_has_no_existing_event_detail() {
    let other = Backoff::Stream(IdempotencyConflict::new(
        Some(seq(9)),
        IdempotencyConflictReason::PayloadDiffers,
    ));
    assert!(!matches!(
        other.detail(),
        Some(StoreErrorDetail::EventAlreadyExists(_))
    ));
    let unrelated: Backoff<EventAlreadyExists> = Backoff::RetriesExceeded;
    assert_eq!(unrelated.detail(), None);
    assert_eq!(unrelated.existing_seq(), None);
}

// Go: TestIsIdempotencyConflict_GivenDirectWrappedOrUnrelatedErrors_WhenClassified_ThenOnlyANonNilErrorInTheChainMatches.
#[test]
fn given_a_conflict_directly_once_or_twice_wrapped_then_its_detail_and_reason_are_read() {
    let error =
        IdempotencyConflict::new(Some(seq(11)), IdempotencyConflictReason::SchemaTypeDiffers);
    let once = Backoff::Stream(error.clone());
    let twice: SnapshotError<Backoff<IdempotencyConflict>, std::fmt::Error> =
        SnapshotError::Store(Backoff::Stream(error.clone()));
    let wrapped: [&dyn StoreError; 3] = [&error, &once, &twice];
    for each in wrapped {
        assert_eq!(
            each.detail(),
            Some(StoreErrorDetail::IdempotencyConflict(&error))
        );
        assert_eq!(each.existing_seq(), Some(seq(11)));
        assert_eq!(
            each.conflict_reason(),
            Some(IdempotencyConflictReason::SchemaTypeDiffers)
        );
    }
    let other = Backoff::Stream(EventAlreadyExists::new(Some(seq(7))));
    assert_eq!(other.conflict_reason(), None);
    let built: SnapshotError<EventAlreadyExists, std::fmt::Error> =
        SnapshotError::Build(std::fmt::Error);
    assert_eq!(built.detail(), None);
    assert_eq!(built.conflict_reason(), None);
}

#[test]
fn given_a_wrapped_read_error_then_its_detail_is_the_held_one() {
    let behind = ReplicaBehind::new("replica 1", seq(12), Some(seq(9)));
    let wrapped = Backoff::Stream(behind.clone());
    assert_eq!(
        wrapped.detail(),
        Some(StoreErrorDetail::ReplicaBehind(&behind))
    );
    assert!(wrapped.is_replica_behind());
    let held = wrapped.held_store_error().expect("the stream's error");
    assert_eq!(held.to_string(), behind.to_string());
    assert_eq!(
        held.detail(),
        Some(StoreErrorDetail::ReplicaBehind(&behind))
    );
}

/// Whether `detail` lends exactly `held`, not a copy of it.
fn lends(detail: Option<StoreErrorDetail<'_>>, held: &EventAlreadyExists) -> bool {
    matches!(detail, Some(StoreErrorDetail::EventAlreadyExists(lent)) if std::ptr::eq(lent, held))
}

// Go: TestIsEventAlreadyExists ("with ErrEventAlreadyExists",
// `assert.Same`), TestIsEventAlreadyExists_GivenAWrappedPointer_WhenClassified_ThenReturnsThatSamePointer
// and TestIsIdempotencyConflict_GivenAConflict_WhenInspected_ThenReturnsItsTypedFields:
// the error found is the one held, not a copy.
#[test]
fn given_an_error_held_directly_once_or_twice_then_detail_lends_that_value() {
    let direct = EventAlreadyExists::new(Some(seq(100)));
    assert!(lends(direct.detail(), &direct));

    let once = Backoff::Stream(EventAlreadyExists::new(Some(seq(3))));
    let Backoff::Stream(held) = &once else {
        panic!("held")
    };
    assert!(lends(once.detail(), held));

    let twice: SnapshotError<Backoff<EventAlreadyExists>, std::fmt::Error> =
        SnapshotError::Store(Backoff::Stream(EventAlreadyExists::new(Some(seq(3)))));
    let SnapshotError::Store(Backoff::Stream(held)) = &twice else {
        panic!("held")
    };
    assert!(lends(twice.detail(), held));
    assert!(!lends(
        twice.detail(),
        &EventAlreadyExists::new(Some(seq(3)))
    ));

    let conflict =
        IdempotencyConflict::new(Some(seq(42)), IdempotencyConflictReason::SchemaTypeDiffers);
    let Some(StoreErrorDetail::IdempotencyConflict(lent)) = conflict.detail() else {
        panic!("a conflict")
    };
    assert!(std::ptr::eq(lent, &raw const conflict));
}
