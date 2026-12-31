//! The mapping from a store's error to an error body (`PROTOCOL.md`
//! section 10). No Go test: Go has no server of this protocol.

use gotoes::{IdempotencyConflictReason, Seq, StoreError, StoreErrorKind};
use gotoes_protocol::{ErrorKind, WireName};

use super::error_body::{Request, store_error_body};

/// A store error of any kind, with the details a test gives it.
#[derive(Debug, Clone, Default)]
pub(super) struct Refused {
    pub(super) kind: Option<StoreErrorKind>,
    pub(super) seq: Option<i64>,
    pub(super) reason: Option<IdempotencyConflictReason>,
    pub(super) position: Option<usize>,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "the quote store refused: {:?}", self.kind)
    }
}

impl std::error::Error for Refused {}

impl StoreError for Refused {
    fn kind(&self) -> StoreErrorKind {
        self.kind.unwrap_or(StoreErrorKind::Other)
    }

    fn existing_seq(&self) -> Option<Seq> {
        self.seq.map(|value| Seq::try_from(value).unwrap())
    }

    fn conflict_reason(&self) -> Option<IdempotencyConflictReason> {
        self.reason
    }

    fn batch_position(&self) -> Option<usize> {
        self.position
    }
}

fn of(kind: StoreErrorKind) -> Refused {
    Refused {
        kind: Some(kind),
        ..Refused::default()
    }
}

fn kind_of(error: &Refused, request: Request) -> ErrorKind {
    let body = store_error_body(error, request);
    assert_eq!(body.message, error.to_string());
    body.kind
}

#[test]
fn given_a_kind_section_10_names_with_no_field_then_it_is_that_kind() {
    let cases = [
        (StoreErrorKind::ReservedKey, ErrorKind::ReservedKey),
        (StoreErrorKind::StoreReadOnly, ErrorKind::StoreReadOnly),
        (
            StoreErrorKind::PrimaryUnavailable,
            ErrorKind::PrimaryUnavailable,
        ),
        (StoreErrorKind::StoreNotStarted, ErrorKind::StoreNotStarted),
        (StoreErrorKind::StoreClosed, ErrorKind::StoreClosed),
    ];
    for (store, wire) in cases {
        for request in [Request::Single, Request::Batch] {
            assert_eq!(kind_of(&of(store), request), wire, "{store}");
        }
    }
}

#[test]
fn given_a_kind_whose_fields_the_error_does_not_give_or_with_no_row_then_it_is_internal() {
    for store in [
        StoreErrorKind::SequenceNotCommitted,
        StoreErrorKind::ReplicaBehind,
        StoreErrorKind::NotSupported,
        StoreErrorKind::EventNotFound,
        StoreErrorKind::StreamClosed,
        StoreErrorKind::EventEvicted,
        StoreErrorKind::Other,
    ] {
        for request in [Request::Single, Request::Batch] {
            assert_eq!(kind_of(&of(store), request), ErrorKind::Internal, "{store}");
        }
    }
}

#[test]
fn given_an_existing_event_then_its_sequence_is_sent_and_its_position_only_on_a_batch() {
    let error = Refused {
        seq: Some(7),
        position: Some(2),
        ..of(StoreErrorKind::EventAlreadyExists)
    };
    assert_eq!(
        kind_of(&error, Request::Single),
        ErrorKind::EventAlreadyExists {
            sequence: 7,
            position: None
        }
    );
    assert_eq!(
        kind_of(&error, Request::Batch),
        ErrorKind::EventAlreadyExists {
            sequence: 7,
            position: Some(2)
        }
    );
}

#[test]
fn given_an_existing_event_without_a_sequence_then_it_is_0_in_a_batch_and_internal_alone() {
    let error = of(StoreErrorKind::EventAlreadyExists);
    assert_eq!(
        kind_of(&error, Request::Batch),
        ErrorKind::EventAlreadyExists {
            sequence: 0,
            position: None
        }
    );
    assert_eq!(kind_of(&error, Request::Single), ErrorKind::Internal);
}

#[test]
fn given_a_conflict_then_it_carries_the_reason_and_its_position_on_a_batch() {
    let error = Refused {
        seq: Some(4),
        reason: Some(IdempotencyConflictReason::SchemaTypeDiffers),
        position: Some(1),
        ..of(StoreErrorKind::IdempotencyConflict)
    };
    let reason = WireName::from(IdempotencyConflictReason::SchemaTypeDiffers);
    assert_eq!(
        kind_of(&error, Request::Batch),
        ErrorKind::IdempotencyConflict {
            sequence: 4,
            reason: reason.clone(),
            position: Some(1)
        }
    );
    assert_eq!(
        kind_of(&error, Request::Single),
        ErrorKind::IdempotencyConflict {
            sequence: 4,
            reason,
            position: None
        }
    );
}

#[test]
fn given_a_conflict_without_a_reason_or_alone_without_a_sequence_then_it_is_internal() {
    let no_reason = Refused {
        seq: Some(4),
        ..of(StoreErrorKind::IdempotencyConflict)
    };
    assert_eq!(kind_of(&no_reason, Request::Batch), ErrorKind::Internal);
    let no_seq_alone = Refused {
        seq: None,
        reason: Some(IdempotencyConflictReason::PayloadDiffers),
        ..of(StoreErrorKind::IdempotencyConflict)
    };
    assert_eq!(kind_of(&no_seq_alone, Request::Single), ErrorKind::Internal);
    assert_eq!(
        kind_of(&no_seq_alone, Request::Batch),
        ErrorKind::IdempotencyConflict {
            sequence: 0,
            reason: WireName::from(IdempotencyConflictReason::PayloadDiffers),
            position: None
        }
    );
}

#[test]
fn given_an_invalid_reference_then_its_position_is_the_errors_in_a_batch_and_0_alone() {
    let error = Refused {
        position: Some(3),
        ..of(StoreErrorKind::InvalidSeqRef)
    };
    assert_eq!(
        kind_of(&error, Request::Batch),
        ErrorKind::InvalidSeqRef { position: 3 }
    );
    assert_eq!(
        kind_of(&error, Request::Single),
        ErrorKind::InvalidSeqRef { position: 0 }
    );
    let unknown = of(StoreErrorKind::InvalidSeqRef);
    assert_eq!(kind_of(&unknown, Request::Batch), ErrorKind::Internal);
    assert_eq!(
        kind_of(&unknown, Request::Single),
        ErrorKind::InvalidSeqRef { position: 0 }
    );
}

// Finding 86: the server's mapping agrees with the protocol's pairing of
// a wire kind with a store kind, for every kind it does not answer
// `internal`.
#[test]
fn given_each_store_kind_with_its_details_then_the_wire_kind_stands_for_it() {
    for store in [
        StoreErrorKind::EventAlreadyExists,
        StoreErrorKind::IdempotencyConflict,
        StoreErrorKind::InvalidSeqRef,
        StoreErrorKind::ReservedKey,
        StoreErrorKind::StoreReadOnly,
        StoreErrorKind::PrimaryUnavailable,
        StoreErrorKind::StoreNotStarted,
        StoreErrorKind::StoreClosed,
        StoreErrorKind::WaitTimeout,
    ] {
        let error = Refused {
            kind: Some(store),
            seq: Some(5),
            reason: Some(IdempotencyConflictReason::PayloadDiffers),
            position: Some(1),
        };
        for request in [Request::Single, Request::Batch] {
            assert_eq!(
                kind_of(&error, request).store_error_kind(),
                store,
                "{store}"
            );
        }
    }
}
