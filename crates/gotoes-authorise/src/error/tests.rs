//! The crate's error enum: each refusal is a variant, and the error's
//! text, source and kind are the refusal's (founder decision 43).

use std::error::Error as _;

use gotoes::{StoreError, StoreErrorKind};

use super::Error;
use crate::{EmptyScope, FilterSource, ReadFilterError, Selector, WriteGrant};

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
        let Error::ReadFilter(held) = Error::from(refusal.clone()) else {
            panic!("a read-filter refusal is held as one");
        };
        assert_eq!(held, refusal);
    }
}

#[test]
fn given_a_read_filter_refusal_then_its_text_and_source_are_the_refusal_s() {
    for refusal in refusals() {
        let error = Error::from(refusal.clone());
        assert_eq!(error.to_string(), refusal.to_string());
        assert_eq!(error.source().is_none(), refusal.source().is_none());
        assert!(error.source().is_none(), "{error:?}");
    }
}

// The formatter is passed on: a refusal's text is written whole whatever
// the width or precision, as `ReadFilterError` writes it.
#[test]
fn given_a_width_and_a_precision_then_the_error_is_written_as_the_refusal_is() {
    for refusal in refusals() {
        let error = Error::from(refusal.clone());
        assert_eq!(format!("{error:>200.3}"), format!("{refusal:>200.3}"));
        assert_eq!(format!("{error:<200}"), refusal.to_string());
    }
    let error = Error::from(ReadFilterError::EmptyGrant);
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

// Go: "write authorisation failed: scope is required" (authorise/client.go:106),
// without the prefix the client writes.
#[test]
fn given_an_empty_scope_then_the_error_holds_it_with_its_text_kind_and_no_source() {
    let refusal = WriteGrant::new("").expect_err("an empty scope is refused");
    let error = Error::from(refusal);
    assert!(matches!(error, Error::EmptyScope(EmptyScope)), "{error:?}");
    assert_eq!(error.to_string(), "scope is required");
    assert_eq!(format!("{error:>40}"), format!("{refusal:>40}"));
    assert!(format!("{error:?}").contains("EmptyScope"));
}

#[test]
fn given_an_empty_scope_then_the_error_has_no_source_and_kind_other() {
    let refusal = WriteGrant::new("").expect_err("an empty scope is refused");
    let error = Error::from(refusal);
    assert!(error.source().is_none());
    assert_eq!(error.kind(), StoreErrorKind::Other);
    assert_eq!(answers(&error), [false; 9]);
    assert_eq!(answers(&refusal), [false; 9]);
}
