//! Tests of the erase scope: Go's `store.ValidateEraseScope`
//! (`internal/store/erase.go`), which has no Go test of its own; Go's
//! stores' erasure tests check the refusal through `EraseAggregateEvents`
//! and are ported with the stores.

use super::{EraseScope, EraseScopeError};
use crate::{StoreError, StoreErrorKind};

#[test]
fn given_four_values_when_a_scope_is_made_then_it_holds_each() {
    let scope = EraseScope::new("team:demo", "quotes", "delivery", "delivery-1").unwrap();

    assert_eq!(scope.owner(), "team:demo");
    assert_eq!(scope.namespace(), "quotes");
    assert_eq!(scope.aggregate_type(), "delivery");
    assert_eq!(scope.aggregate_id(), "delivery-1");
}

#[test]
fn given_one_empty_value_when_a_scope_is_made_then_that_value_is_refused_with_gos_text() {
    let cases = [
        (
            ["", "q", "d", "1"],
            EraseScopeError::Owner,
            "erase owner is required",
        ),
        (
            ["o", "", "d", "1"],
            EraseScopeError::Namespace,
            "erase namespace is required",
        ),
        (
            ["o", "q", "", "1"],
            EraseScopeError::AggregateType,
            "erase aggregate type is required",
        ),
        (
            ["o", "q", "d", ""],
            EraseScopeError::AggregateId,
            "erase aggregate ID is required",
        ),
    ];
    for ([owner, namespace, aggregate_type, aggregate_id], refusal, text) in cases {
        let made = EraseScope::new(owner, namespace, aggregate_type, aggregate_id);

        assert_eq!(
            made,
            Err(refusal),
            "{owner:?} {namespace:?} {aggregate_type:?} {aggregate_id:?}"
        );
        assert_eq!(refusal.to_string(), text);
        assert_eq!(refusal.kind(), StoreErrorKind::Other);
    }
}

#[test]
fn given_several_empty_values_when_a_scope_is_made_then_the_first_in_gos_order_is_named() {
    let cases = [
        (["", "", "", ""], EraseScopeError::Owner),
        (["o", "", "", ""], EraseScopeError::Namespace),
        (["o", "q", "", ""], EraseScopeError::AggregateType),
        (["", "q", "d", ""], EraseScopeError::Owner),
        (["o", "", "d", ""], EraseScopeError::Namespace),
        (["o", "q", "", "1"], EraseScopeError::AggregateType),
    ];
    for ([owner, namespace, aggregate_type, aggregate_id], refusal) in cases {
        assert_eq!(
            EraseScope::new(owner, namespace, aggregate_type, aggregate_id),
            Err(refusal),
            "{owner:?} {namespace:?} {aggregate_type:?} {aggregate_id:?}"
        );
    }
}

#[test]
fn given_values_of_white_space_when_a_scope_is_made_then_they_are_accepted_as_go_accepts_them() {
    let scope = EraseScope::new(" ", "\t", "\n", " x ").unwrap();

    assert_eq!(
        [
            scope.owner(),
            scope.namespace(),
            scope.aggregate_type(),
            scope.aggregate_id()
        ],
        [" ", "\t", "\n", " x "]
    );
}

#[test]
fn given_each_refusal_then_it_is_an_error_with_no_source() {
    let refusal: &dyn std::error::Error = &EraseScopeError::AggregateId;

    assert!(refusal.source().is_none());
    assert_eq!(EraseScopeError::AggregateId.existing_seq(), None);
}
