//! The read-filter rules on the forms of `Owners` and of the namespace
//! that Go's lists and strings cannot write (slice I6): an empty
//! `Owners::Only` and a namespace `Some("")`. Go's own forms are checked by
//! `table_tests.rs` against `golden/read_filters.json`.

use gotoes::{Filter, Owners};

use super::tests::support::{narrow, strings, validate_client_filters, validate_read_grant};
use crate::ReadFilterError;

#[test]
fn given_a_grant_with_any_owner_or_an_empty_list_then_it_is_refused_as_having_no_owner() {
    for owners in [Owners::Any, Owners::Only(Vec::new())] {
        let grant = [
            Filter::default().with_owners(Owners::Only(strings(&["owner-a"]))),
            Filter::default().with_owners(owners.clone()),
        ];
        assert_eq!(
            validate_read_grant(&grant),
            Err(ReadFilterError::GrantFilterWithoutOwner { branch: 1 }),
            "{owners:?}"
        );
    }
}

#[test]
fn given_a_grant_listing_an_empty_or_wildcard_owner_then_it_is_refused_as_non_concrete() {
    for owner in ["", Owners::WILDCARD] {
        for list in [vec!["owner-a", owner], vec![owner, "owner-a"], vec![owner]] {
            let grant = [Filter::default().with_owners(Owners::Only(strings(&list)))];
            assert_eq!(
                validate_read_grant(&grant),
                Err(ReadFilterError::GrantFilterNonConcreteOwner { branch: 0 }),
                "{list:?}"
            );
        }
    }
    let grant = [Filter::default().with_owners(Owners::Only(strings(&["**", "owner:*"])))];
    assert_eq!(validate_read_grant(&grant), Ok(()));
}

#[test]
fn given_a_client_filter_with_any_list_of_owners_then_it_is_refused_as_naming_owners() {
    for list in [vec![], vec![Owners::WILDCARD], vec!["owner-a"]] {
        let narrowing = [
            Filter::default(),
            Filter::default().with_owners(Owners::Only(strings(&list))),
        ];
        assert_eq!(
            validate_client_filters(&narrowing),
            Err(ReadFilterError::ClientFilterWithOwners { branch: 1 }),
            "{list:?}"
        );
    }
    assert_eq!(validate_client_filters(&[Filter::default()]), Ok(()));
}

#[test]
fn given_an_empty_namespace_value_then_it_intersects_as_a_value() {
    let owned = Filter::default().with_owners(Owners::Only(strings(&["owner-a"])));
    let empty = |mut filter: Filter| {
        filter.namespace = Some(String::new());
        filter
    };
    let in_orders = owned.clone().with_namespace("orders");

    assert_eq!(
        narrow(&[empty(owned.clone())], &[Filter::default()]),
        Ok(vec![empty(owned.clone())])
    );
    assert_eq!(
        narrow(std::slice::from_ref(&owned), &[empty(Filter::default())]),
        Ok(vec![empty(owned.clone())])
    );
    assert_eq!(
        narrow(&[empty(owned.clone())], &[empty(Filter::default())]),
        Ok(vec![empty(owned.clone())])
    );
    assert_eq!(
        narrow(&[in_orders], &[empty(Filter::default())]),
        Err(ReadFilterError::EmptyIntersection)
    );
    assert_eq!(
        narrow(
            &[empty(owned)],
            &[Filter::default().with_namespace("orders")]
        ),
        Err(ReadFilterError::EmptyIntersection)
    );
}
