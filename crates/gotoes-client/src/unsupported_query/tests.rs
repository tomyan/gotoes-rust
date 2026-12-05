//! The text and the `NotSupported` detail of each reason a query cannot be
//! carried. The adversary review of slice B2 (`reviews/B2/adversary.md`)
//! found that the unknown start's and unknown delivery's texts could be
//! swapped unnoticed: no request reaches them while `gotoes`'s `Start` and
//! `Delivery` have no variant this client does not know. No Go test: Go's
//! `eventclient` names the operation in its own words.

use gotoes::{StoreError, StoreErrorDetail, StoreErrorKind};

use super::{UnsupportedQuery, UnsupportedReason};

fn assert_refuses(reason: UnsupportedReason, operation: &str) {
    let error = UnsupportedQuery::new(reason);
    assert_eq!(error.reason(), reason);
    assert_eq!(error.to_string(), format!("{operation} is not supported"));
    assert_eq!(error.kind(), StoreErrorKind::NotSupported);
    let Some(StoreErrorDetail::NotSupported(detail)) = error.detail() else {
        panic!("no detail for {reason:?}")
    };
    assert_eq!(detail.operation, operation);
}

#[test]
fn given_a_start_this_client_does_not_know_then_the_operation_names_a_start() {
    assert_refuses(
        UnsupportedReason::UnknownStart,
        "a query start this client does not know",
    );
}

#[test]
fn given_a_delivery_this_client_does_not_know_then_the_operation_names_a_delivery() {
    assert_refuses(
        UnsupportedReason::UnknownDelivery,
        "a query delivery this client does not know",
    );
}

#[test]
fn given_a_filter_the_wire_cannot_carry_then_the_operation_names_the_filter() {
    assert_refuses(
        UnsupportedReason::NoOwners { filter: 2 },
        "a filter listing no owners (filter 2)",
    );
    assert_refuses(
        UnsupportedReason::EmptyNamespace { filter: 0 },
        "a filter whose namespace is empty (filter 0)",
    );
}
