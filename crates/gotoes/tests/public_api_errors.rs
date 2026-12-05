//! Uses the crate as an application does: only through its public items,
//! here the crate's error, the trait every crate's error implements, its
//! kinds, and the traits A-8 adds to the small enums. Every other test is
//! inside the crate and would still pass if an item here stopped being
//! public.

use std::collections::HashSet;
use std::fmt;

use gotoes::{
    DrawMarkerError, EraseScopeError, Error, HealthCondition, HealthState,
    IdempotencyConflictReason, ParseConflictReasonError, ParseHealthError, ParseSeqError,
    ReservedKeyError, Seq, SeqOutOfRange, SeqRefError, StoreError, StoreErrorKind, ZeroBackoff,
    check_reserved_key,
};

#[path = "support/assert_copy_type.rs"]
mod assert_copy_type;
#[path = "support/assert_value_type.rs"]
mod assert_value_type;

use assert_copy_type::assert_copy_type;
use assert_value_type::assert_value_type;

/// The name of each kind, reached by naming every variant.
fn kind_name(kind: StoreErrorKind) -> &'static str {
    match kind {
        StoreErrorKind::StreamClosed => "stream_closed",
        StoreErrorKind::StoreNotStarted => "store_not_started",
        StoreErrorKind::StoreClosed => "store_closed",
        StoreErrorKind::StoreReadOnly => "store_read_only",
        StoreErrorKind::PrimaryUnavailable => "primary_unavailable",
        StoreErrorKind::ReplicaBehind => "replica_behind",
        StoreErrorKind::SequenceNotCommitted => "sequence_not_committed",
        StoreErrorKind::EventAlreadyExists => "event_already_exists",
        StoreErrorKind::IdempotencyConflict => "idempotency_conflict",
        StoreErrorKind::EventNotFound => "event_not_found",
        StoreErrorKind::NotSupported => "not_supported",
        StoreErrorKind::EventEvicted => "event_evicted",
        StoreErrorKind::ReservedKey => "reserved_key",
        StoreErrorKind::InvalidSeqRef => "invalid_seq_ref",
        StoreErrorKind::Other => "other",
        _ => "a kind this test does not name",
    }
}

/// What each error of the crate holds, reached by naming every variant and
/// the type each holds.
fn held(error: &Error) -> String {
    match error {
        Error::Seq(refused) => {
            let refused: &SeqOutOfRange = refused;
            format!("seq {}", refused.value())
        }
        Error::ParseSeq(refused) => {
            let refused: &ParseSeqError = refused;
            match refused {
                ParseSeqError::NotAnInteger(cause) => format!("parse {cause}"),
                ParseSeqError::OutOfRange(range) => format!("parse {}", range.value()),
                _ => "a refusal this test does not name".to_owned(),
            }
        }
        Error::ReservedKey(refused) => {
            let refused: &ReservedKeyError = refused;
            format!("reserved {}", refused.aggregate_type())
        }
        Error::SeqRef(refused) => {
            let refused: &SeqRefError = refused;
            format!("seq ref {refused}")
        }
        Error::DrawMarker(failed) => {
            let failed: &DrawMarkerError = failed;
            format!("draw {failed}")
        }
        Error::ParseConflictReason(refused) => {
            let refused: &ParseConflictReasonError = refused;
            format!("reason {refused}")
        }
        Error::ParseHealth(refused) => match refused {
            ParseHealthError::UnknownState(name) => format!("state {name}"),
            ParseHealthError::UnknownCondition(name) => format!("condition {name}"),
            _ => "a refusal this test does not name".to_owned(),
        },
        _ => held_by_store_types(error),
    }
}

/// What each error of the store types (slice A8) holds.
fn held_by_store_types(error: &Error) -> String {
    match error {
        Error::EraseScope(refused) => {
            let refused: &EraseScopeError = refused;
            format!("scope {refused}")
        }
        Error::ZeroBackoff(refused) => {
            let refused: &ZeroBackoff = refused;
            format!("backoff {refused}")
        }
        _ => "an error this test does not name".to_owned(),
    }
}

/// A carrier's error, in an application's own crate.
#[derive(Debug)]
struct CarrierUnreachable;

impl fmt::Display for CarrierUnreachable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the carrier did not answer")
    }
}

impl std::error::Error for CarrierUnreachable {}

impl StoreError for CarrierUnreachable {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::StoreClosed
    }
}

#[test]
fn given_a_type_outside_the_crate_then_it_implements_the_trait_with_kind_alone() {
    let error = CarrierUnreachable;
    assert!(error.is_store_closed());
    assert!(!error.is_stream_closed());
    assert!(!error.is_idempotency_conflict());
    let kind: StoreErrorKind = error.kind();
    assert_eq!(kind_name(kind), "store_closed");
    assert_eq!(kind.as_str(), "store_closed");
    assert_eq!(kind.to_string(), "store_closed");
}

/// Checks that `error` converts to the crate's error holding `name`, of
/// kind `kind`.
fn assert_converts(error: impl Into<Error>, name: &str, kind: StoreErrorKind) {
    let error: Error = error.into();
    assert_eq!(held(&error), name);
    assert_eq!(error.kind(), kind, "{name}");
    let as_standard: &dyn std::error::Error = &error;
    assert!(!as_standard.to_string().is_empty(), "{name}");
}

#[test]
fn given_each_sequence_refusal_then_it_converts_to_the_crate_error_and_keeps_its_kind() {
    let out_of_range = Seq::try_from(0).expect_err("below 1");
    assert_converts(out_of_range, "seq 0", StoreErrorKind::Other);
    let parsed = "-3".parse::<Seq>().expect_err("below 1");
    assert_converts(parsed, "parse -3", StoreErrorKind::Other);
    let not_an_integer = "three".parse::<Seq>().expect_err("not an integer");
    assert_converts(
        not_an_integer,
        "parse invalid digit found in string",
        StoreErrorKind::Other,
    );
}

#[test]
fn given_each_other_error_of_the_crate_then_it_converts_to_the_crate_error_and_keeps_its_kind() {
    let reserved = check_reserved_key("system", "system").expect_err("reserved");
    assert_converts(reserved, "reserved system", StoreErrorKind::ReservedKey);
    assert_converts(
        DrawMarkerError::MarkerSourceRepeats,
        "draw the sequence reference marker source returned a marker already in use 8 times in a row",
        StoreErrorKind::Other,
    );
    assert_converts(
        SeqRefError::MarkerMissing {
            batch_index: 2,
            marker: 77,
        },
        "seq ref reference to batch position 2: its marker 77 is missing from the encoded data",
        StoreErrorKind::InvalidSeqRef,
    );
    let reason = "price differs"
        .parse::<IdempotencyConflictReason>()
        .expect_err("not a reason");
    assert_converts(
        reason,
        r#"reason unknown idempotency conflict reason "price differs""#,
        StoreErrorKind::Other,
    );
    let state = "Ok".parse::<HealthState>().expect_err("not a state");
    assert_converts(state, "state Ok", StoreErrorKind::Other);
    let condition = "open"
        .parse::<HealthCondition>()
        .expect_err("not a condition");
    assert_converts(condition, "condition open", StoreErrorKind::Other);
}

#[test]
fn given_each_refusal_of_the_store_types_then_it_converts_to_the_crate_error_and_keeps_its_kind() {
    let scope = gotoes::EraseScope::new("team:demo", "quotes", "", "delivery-1")
        .expect_err("an empty aggregate type");
    assert_converts(
        scope,
        "scope erase aggregate type is required",
        StoreErrorKind::Other,
    );
    let zero = gotoes::BackoffOptions::default()
        .with_max_backoff(std::time::Duration::ZERO)
        .expect_err("a zero back-off");
    assert_converts(
        zero,
        "backoff a back-off must be longer than zero",
        StoreErrorKind::Other,
    );
}

#[test]
fn given_the_small_enums_then_they_can_be_copied_and_kept_in_a_set() {
    let states: HashSet<HealthState> = [HealthState::Ok, HealthState::Failed, HealthState::Ok]
        .into_iter()
        .collect();
    assert_eq!(states.len(), 2);
    let conditions: HashSet<HealthCondition> =
        [HealthCondition::HoleOpen, HealthCondition::HoleOpen]
            .into_iter()
            .collect();
    assert_eq!(conditions.len(), 1);
    let reason = IdempotencyConflictReason::PayloadDiffers;
    let copy = reason;
    let reasons: HashSet<IdempotencyConflictReason> =
        [reason, copy, IdempotencyConflictReason::SchemaTypeDiffers]
            .into_iter()
            .collect();
    assert_eq!(reasons.len(), 2);
    let kinds: HashSet<StoreErrorKind> = [StoreErrorKind::Other, StoreErrorKind::Other]
        .into_iter()
        .collect();
    assert_eq!(kinds.len(), 1);
}

#[test]
fn given_each_error_type_then_it_has_the_traits_an_application_relies_on() {
    assert_value_type::<Error>();
    assert_value_type::<StoreErrorKind>();
    assert_copy_type::<StoreErrorKind>();
}
