//! The crate's error enum: each refusal is a variant, and is the error's
//! source.

use std::error::Error as _;

use gotoes::{StoreError, StoreErrorKind};

use super::Error;
use crate::{FilterSource, ReadFilterError, Selector};

fn refusals() -> [ReadFilterError; 8] {
    [
        ReadFilterError::EmptyGrant,
        ReadFilterError::BranchLimit {
            from: FilterSource::Client,
            branches: 65,
            limit: 64,
        },
        ReadFilterError::GrantFilterWithoutOwner { branch: 3 },
        ReadFilterError::GrantFilterNonConcreteOwner { branch: 4 },
        ReadFilterError::ClientFilterWithOwners { branch: 5 },
        ReadFilterError::SelectorLimit {
            from: FilterSource::Grant,
            branch: 6,
            selector: Selector::AggregateIds,
            values: 101,
            limit: 100,
        },
        ReadFilterError::IntersectionBranchLimit { limit: 64 },
        ReadFilterError::EmptyIntersection,
    ]
}

#[test]
fn given_a_read_filter_refusal_then_the_error_holds_it_unchanged() {
    for refusal in refusals() {
        let Error::ReadFilter(held) = Error::from(refusal.clone());
        assert_eq!(held, refusal);
    }
}

#[test]
fn given_a_read_filter_refusal_then_it_is_the_source_and_its_text_is_not_repeated() {
    for refusal in refusals() {
        let text = refusal.to_string();
        let error = Error::from(refusal.clone());
        assert_eq!(error.to_string(), "read filters refused");
        let source = error.source().expect("the refusal is the source");
        assert_eq!(source.to_string(), text);
        let held = source.downcast_ref::<ReadFilterError>();
        assert_eq!(held, Some(&refusal));
        assert!(source.source().is_none(), "{error:?}");
    }
}

#[test]
fn given_a_width_and_a_precision_then_the_error_is_written_whole_and_unpadded() {
    let error = Error::from(ReadFilterError::EmptyGrant);
    assert_eq!(format!("{error:>80.3}"), "read filters refused");
    assert!(format!("{error:?}").contains("EmptyGrant"));
}

/// Every `is_*` method of `StoreError`, so that none can answer true.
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

// A read-filter refusal is an untyped error in Go (authorise/filters.go):
// none of Go's error values in errors.go stands for it.
#[test]
fn given_a_read_filter_refusal_then_its_kind_is_other_and_no_go_value_matches() {
    for refusal in refusals() {
        assert_eq!(refusal.kind(), StoreErrorKind::Other, "{refusal:?}");
        assert_eq!(answers(&refusal), [false; 9], "{refusal:?}");
        let error = Error::from(refusal);
        assert_eq!(error.kind(), StoreErrorKind::Other, "{error:?}");
        assert_eq!(answers(&error), [false; 9], "{error:?}");
    }
}
