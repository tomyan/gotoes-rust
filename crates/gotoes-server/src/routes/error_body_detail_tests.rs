//! The four kinds slice B2 answers from a store error's details
//! (`TIDY.md`, "2026-12-05, slice B1", item 6): `event_not_found`,
//! `sequence_not_committed`, `replica_behind` and `not_supported`, with
//! the fields of `gotoes`'s types of Go's errors. No Go test: Go has no
//! server of this protocol.

use gotoes::{
    BackoffError, EventEvicted, EventNotFound, NotSupported, ReplicaBehind, Seq,
    SequenceNotCommitted, StoreError, StoreErrorDetail, StoreErrorKind,
};
use gotoes_protocol::ErrorKind;

use super::error_body::{Request, store_error_body};

fn seq(value: i64) -> Seq {
    Seq::try_from(value).unwrap()
}

/// The body's kind for `error` on both routes, which must agree; the
/// message is the error's text.
fn kind_of(error: &impl StoreError) -> ErrorKind {
    let single = store_error_body(error, Request::Single);
    let batch = store_error_body(error, Request::Batch);
    assert_eq!(single, batch, "{error}");
    assert_eq!(single.message, error.to_string());
    single.kind
}

#[test]
fn given_a_sequence_with_no_event_then_it_is_event_not_found_with_the_sequence() {
    assert_eq!(
        kind_of(&EventNotFound::new(seq(42))),
        ErrorKind::EventNotFound { sequence: 42 }
    );
}

#[test]
fn given_a_sequence_not_committed_then_both_sequences_are_sent_and_none_is_0() {
    assert_eq!(
        kind_of(&SequenceNotCommitted::new(seq(40), Some(seq(31)))),
        ErrorKind::SequenceNotCommitted {
            wanted: 40,
            highest: 31
        }
    );
    assert_eq!(
        kind_of(&SequenceNotCommitted::new(seq(3), None)),
        ErrorKind::SequenceNotCommitted {
            wanted: 3,
            highest: 0
        }
    );
}

#[test]
fn given_a_replica_behind_then_its_endpoint_and_sequences_are_sent_and_none_is_0() {
    assert_eq!(
        kind_of(&ReplicaBehind::new("replica 1", seq(12), Some(seq(9)))),
        ErrorKind::ReplicaBehind {
            endpoint: "replica 1".to_owned(),
            wanted: 12,
            reached: 9
        }
    );
    assert_eq!(
        kind_of(&ReplicaBehind::new("replica 2", seq(5), None)),
        ErrorKind::ReplicaBehind {
            endpoint: "replica 2".to_owned(),
            wanted: 5,
            reached: 0
        }
    );
}

#[test]
fn given_an_operation_not_supported_then_it_is_sent() {
    assert_eq!(
        kind_of(&NotSupported::new("this start")),
        ErrorKind::NotSupported {
            operation: "this start".to_owned()
        }
    );
}

#[test]
fn given_a_detail_held_by_a_wrapper_then_the_wrappers_body_carries_it() {
    let wrapped = BackoffError::Stream(SequenceNotCommitted::new(seq(8), Some(seq(2))));
    assert_eq!(
        kind_of(&wrapped),
        ErrorKind::SequenceNotCommitted {
            wanted: 8,
            highest: 2
        }
    );
}

#[test]
fn given_an_evicted_event_then_it_is_internal() {
    assert_eq!(
        kind_of(&EventEvicted::new(seq(1), seq(5))),
        ErrorKind::Internal
    );
}

/// An error whose kind is `kind` and whose detail is `detail`'s, which no
/// store of this workspace makes: the two disagree.
#[derive(Debug)]
struct Disagreeing {
    kind: StoreErrorKind,
    detail: SequenceNotCommitted,
}

impl std::fmt::Display for Disagreeing {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "a quote store's {} error", self.kind)
    }
}

impl std::error::Error for Disagreeing {}

impl StoreError for Disagreeing {
    fn kind(&self) -> StoreErrorKind {
        self.kind
    }

    fn detail(&self) -> Option<StoreErrorDetail<'_>> {
        Some(StoreErrorDetail::SequenceNotCommitted(&self.detail))
    }
}

#[test]
fn given_a_detail_of_another_kind_then_no_field_is_taken_from_it_and_it_is_internal() {
    for kind in [
        StoreErrorKind::EventNotFound,
        StoreErrorKind::ReplicaBehind,
        StoreErrorKind::NotSupported,
    ] {
        let error = Disagreeing {
            kind,
            detail: SequenceNotCommitted::new(seq(4), None),
        };
        assert_eq!(kind_of(&error), ErrorKind::Internal, "{kind}");
    }
    let agreeing = Disagreeing {
        kind: StoreErrorKind::SequenceNotCommitted,
        detail: SequenceNotCommitted::new(seq(4), None),
    };
    assert_eq!(
        kind_of(&agreeing),
        ErrorKind::SequenceNotCommitted {
            wanted: 4,
            highest: 0
        }
    );
}
