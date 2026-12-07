//! Tests for the crate's error and the trait every crate's error
//! implements. Go's callers test an error with `errors.Is` against the
//! values of `errors.go`, and with its functions `IsEventAlreadyExists`
//! and `IsIdempotencyConflict`.

use std::error::Error as _;
use std::fmt;

use super::{Error, StoreError, StoreErrorKind};
use crate::{
    DrawMarkerError, HealthState, IdempotencyConflictReason, ParseConflictReasonError,
    ParseSeqError, RandomSourceError, Seq, SeqRefError, check_reserved_key, find_seq_ref_markers,
};

/// Every kind, in declaration order, with its name.
const KINDS: [(StoreErrorKind, &str); 16] = [
    (StoreErrorKind::StreamClosed, "stream_closed"),
    (StoreErrorKind::StoreNotStarted, "store_not_started"),
    (StoreErrorKind::StoreClosed, "store_closed"),
    (StoreErrorKind::StoreReadOnly, "store_read_only"),
    (StoreErrorKind::PrimaryUnavailable, "primary_unavailable"),
    (StoreErrorKind::ReplicaBehind, "replica_behind"),
    (
        StoreErrorKind::SequenceNotCommitted,
        "sequence_not_committed",
    ),
    (StoreErrorKind::EventAlreadyExists, "event_already_exists"),
    (StoreErrorKind::IdempotencyConflict, "idempotency_conflict"),
    (StoreErrorKind::EventNotFound, "event_not_found"),
    (StoreErrorKind::NotSupported, "not_supported"),
    (StoreErrorKind::EventEvicted, "event_evicted"),
    (StoreErrorKind::ReservedKey, "reserved_key"),
    (StoreErrorKind::InvalidSeqRef, "invalid_seq_ref"),
    (StoreErrorKind::WaitTimeout, "wait_timeout"),
    (StoreErrorKind::Other, "other"),
];

/// An error of another crate that writes only `kind`.
#[derive(Debug)]
struct OfKind(StoreErrorKind);

impl fmt::Display for OfKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "an error of kind {}", self.0)
    }
}

impl std::error::Error for OfKind {}

impl StoreError for OfKind {
    fn kind(&self) -> StoreErrorKind {
        self.0
    }
}

/// The answers of the nine `is_*` methods, in declaration order.
fn answers(error: &dyn StoreError) -> [bool; 9] {
    [
        error.is_stream_closed(),
        error.is_store_not_started(),
        error.is_store_closed(),
        error.is_store_read_only(),
        error.is_primary_unavailable(),
        error.is_replica_behind(),
        error.is_sequence_not_committed(),
        error.is_event_already_exists(),
        error.is_idempotency_conflict(),
    ]
}

#[test]
fn given_each_kind_then_exactly_its_own_is_method_answers_true() {
    for (position, (kind, name)) in KINDS.into_iter().enumerate() {
        let error = OfKind(kind);
        let mut expected = [false; 9];
        if let Some(answer) = expected.get_mut(position) {
            *answer = true;
        }
        assert_eq!(answers(&error), expected, "{name}");
        assert_eq!(error.kind(), kind);
    }
}

#[test]
fn given_each_kind_then_its_name_is_the_variant_in_snake_case() {
    let mut seen = Vec::new();
    for (kind, name) in KINDS {
        assert_eq!(kind.as_str(), name);
        assert_eq!(kind.to_string(), name);
        assert!(!seen.contains(&kind), "{name} is listed twice");
        seen.push(kind);
    }
    assert_eq!(format!("{:>8}|", StoreErrorKind::Other), "   other|");
    assert_eq!(format!("{:.5}", StoreErrorKind::StoreClosed), "store");
}

#[test]
fn given_a_reserved_key_then_its_error_is_of_kind_reserved_key() {
    let refused = check_reserved_key("system", "system").expect_err("reserved");
    assert_eq!(refused.kind(), StoreErrorKind::ReservedKey);
    let wrapped = Error::from(refused.clone());
    assert_eq!(wrapped, Error::ReservedKey(refused.clone()));
    assert_eq!(wrapped.kind(), StoreErrorKind::ReservedKey);
    assert_eq!(wrapped.to_string(), refused.to_string());
    assert!(wrapped.source().is_none());
}

/// One refusal of each reference kind.
fn refused_references() -> [SeqRefError; 6] {
    [
        SeqRefError::MarkerMissing {
            batch_index: 0,
            marker: 1,
        },
        SeqRefError::MarkerRepeated {
            batch_index: 0,
            marker: 1,
            count: 2,
        },
        SeqRefError::MarkerInsideLongerToken {
            batch_index: 0,
            marker: 1,
        },
        SeqRefError::NoSequence {
            batch_index: 3,
            assigned: 1,
        },
        SeqRefError::SpanOutsideData {
            batch_index: 0,
            start: 4,
            end: 2,
        },
        SeqRefError::SpanHoldsOtherBytes {
            batch_index: 0,
            found: b"12".to_vec(),
            start: 0,
            end: 2,
            marker: 1,
        },
    ]
}

#[test]
fn given_a_refused_reference_then_its_kind_is_invalid_seq_ref() {
    for error in refused_references() {
        assert_eq!(error.kind(), StoreErrorKind::InvalidSeqRef, "{error:?}");
        assert_eq!(
            Error::from(error.clone()).kind(),
            StoreErrorKind::InvalidSeqRef
        );
    }
    let marker = crate::SeqRefMarker {
        marker: crate::MIN_SEQ_REF_MARKER,
        ..crate::SeqRefMarker::default()
    };
    let missing = find_seq_ref_markers(b"{}", &[marker]).expect_err("not in the data");
    assert_eq!(missing.kind(), StoreErrorKind::InvalidSeqRef);
}

/// The refusal of a random source that failed.
fn random_source_failed() -> DrawMarkerError {
    DrawMarkerError::RandomSource(RandomSourceError::new(getrandom::Error::UNSUPPORTED))
}

#[test]
fn given_a_failure_of_the_marker_source_then_its_kind_is_other() {
    let source_failures = [
        random_source_failed(),
        DrawMarkerError::MarkerOutOfRange(7),
        DrawMarkerError::MarkerSourceRepeats,
    ];
    for error in source_failures {
        assert_eq!(error.kind(), StoreErrorKind::Other, "{error:?}");
        assert_eq!(Error::from(error.clone()).kind(), StoreErrorKind::Other);
    }
}

#[test]
fn given_each_wrapped_error_then_it_converts_and_its_kind_is_its_own() {
    let out_of_range = Seq::try_from(0).expect_err("below 1");
    let not_an_integer = "x".parse::<Seq>().expect_err("not an integer");
    let unknown = "unwell".parse::<HealthState>().expect_err("not a state");
    let wrapped = [
        (Error::from(out_of_range), Error::Seq(out_of_range)),
        (
            Error::from(not_an_integer.clone()),
            Error::ParseSeq(not_an_integer),
        ),
        (Error::from(unknown.clone()), Error::ParseHealth(unknown)),
        (
            Error::from(random_source_failed()),
            Error::DrawMarker(random_source_failed()),
        ),
        (
            Error::from(unknown_reason()),
            Error::ParseConflictReason(unknown_reason()),
        ),
    ];
    for (converted, built) in &wrapped {
        assert_eq!(converted, built);
        assert_eq!(converted.kind(), StoreErrorKind::Other);
        assert!(!converted.is_store_closed());
    }
}

#[test]
fn given_a_wrapped_error_then_its_text_and_source_are_the_wrapped_errors() {
    let out_of_range = Error::from(Seq::try_from(0).expect_err("below 1"));
    assert_eq!(out_of_range.to_string(), "sequence 0 is below 1");
    assert!(out_of_range.source().is_none());
    assert_eq!(format!("{out_of_range:>30}"), "sequence 0 is below 1");
    let parsed = "x".parse::<Seq>().expect_err("not an integer");
    let ParseSeqError::NotAnInteger(cause) = &parsed else {
        panic!("x is not an integer");
    };
    let cause = cause.to_string();
    let not_an_integer = Error::from(parsed);
    assert_eq!(
        not_an_integer.to_string(),
        "not a decimal integer that fits 64 signed bits"
    );
    let source = not_an_integer.source().expect("the parser's error");
    assert_eq!(source.to_string(), cause);
    let unknown = Error::from("unwell".parse::<HealthState>().expect_err("not a state"));
    assert_eq!(unknown.to_string(), r#"unknown health state "unwell""#);
    assert!(unknown.source().is_none());
}

#[test]
fn given_a_wrapped_reason_refusal_then_its_text_is_the_refusals() {
    let reason = Error::from(unknown_reason());
    assert_eq!(
        reason.to_string(),
        r#"unknown idempotency conflict reason "price differs""#
    );
    assert!(reason.source().is_none());
    assert_eq!(reason.kind(), StoreErrorKind::Other);
}

/// The refusal of a text that is not a conflict reason.
fn unknown_reason() -> ParseConflictReasonError {
    "price differs"
        .parse::<IdempotencyConflictReason>()
        .expect_err("not a reason")
}

#[test]
fn given_a_wrapped_draw_failure_then_its_text_and_source_are_the_draw_failures() {
    let drawn = Error::from(random_source_failed());
    assert_eq!(drawn.to_string(), random_source_failed().to_string());
    let source = drawn.source().expect("the random source's error");
    assert_eq!(
        source.downcast_ref::<RandomSourceError>(),
        Some(&RandomSourceError::new(getrandom::Error::UNSUPPORTED))
    );
    assert_eq!(drawn.kind(), StoreErrorKind::Other);
    let repeats = Error::from(DrawMarkerError::MarkerSourceRepeats);
    assert!(repeats.source().is_none());
}

#[test]
fn given_errors_of_this_crate_then_each_is_a_store_error_behind_a_reference() {
    let errors: Vec<Box<dyn StoreError>> = vec![
        Box::new(Error::from(Seq::try_from(-1).expect_err("below 1"))),
        Box::new(check_reserved_key("system", "watermark").expect_err("reserved")),
        Box::new(DrawMarkerError::MarkerSourceRepeats),
    ];
    let kinds: Vec<StoreErrorKind> = errors.iter().map(|error| error.kind()).collect();
    assert_eq!(
        kinds,
        [
            StoreErrorKind::Other,
            StoreErrorKind::ReservedKey,
            StoreErrorKind::Other
        ]
    );
}
