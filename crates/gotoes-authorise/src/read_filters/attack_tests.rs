//! Tests Go did not need of the two validations, each written against one
//! wrong implementation: a limit off by one, a check made at the wrong
//! moment, an owner check that misses a case, a field ignored when another
//! is set. What each asserts is what Go returns; the same cases are in
//! `golden/read_filters.json`.

use gotoes::Filter;

use super::tests::{
    in_namespace, narrow, numbered, of_schema_types, owned_by, strings, validate_client_filters,
    validate_read_grant,
};
use crate::{ClientFilters, FilterSource, ReadFilterError, ReadGrant, Selector};

/// Builds a filter that holds the given values in one selector.
type Build = fn(Vec<String>) -> Filter;

fn of_aggregate_ids(aggregate_ids: Vec<String>) -> Filter {
    Filter {
        aggregate_ids,
        ..Filter::default()
    }
}

fn with_owner(filter: Filter) -> Filter {
    Filter {
        owners: strings(&["owner-a"]),
        ..filter
    }
}

fn selector_limit(from: FilterSource, branch: usize, selector: Selector) -> ReadFilterError {
    ReadFilterError::SelectorLimit {
        from,
        branch,
        selector,
        values: 101,
        limit: 100,
    }
}

#[test]
fn given_the_limits_then_they_are_gos() {
    assert_eq!(ReadGrant::MAX_BRANCHES, 64);
    assert_eq!(ReadGrant::MAX_SELECTOR_VALUES, 100);
    assert_eq!(ClientFilters::MAX_BRANCHES, 64);
    assert_eq!(ClientFilters::MAX_SELECTOR_VALUES, 100);
}

#[test]
fn given_a_grant_at_the_branch_limit_then_it_is_accepted_and_one_more_is_refused() {
    for count in [1, 2, 63, 64] {
        let grant = vec![owned_by(&["owner-a"]); count];
        assert_eq!(validate_read_grant(&grant), Ok(()), "{count} branches");
    }
    for branches in [65, 66, 200] {
        let grant = vec![owned_by(&["owner-a"]); branches];
        let wanted = ReadFilterError::BranchLimit {
            from: FilterSource::Grant,
            branches,
            limit: 64,
        };
        assert_eq!(validate_read_grant(&grant), Err(wanted));
    }
}

#[test]
fn given_a_grant_selector_at_the_limit_then_it_is_accepted_and_one_more_is_refused() {
    let build: [(Selector, Build); 3] = [
        (Selector::Owners, |owners| Filter {
            owners,
            ..Filter::default()
        }),
        (Selector::SchemaTypes, |schema_types| {
            with_owner(Filter {
                schema_types,
                ..Filter::default()
            })
        }),
        (Selector::AggregateIds, |ids| {
            with_owner(of_aggregate_ids(ids))
        }),
    ];
    for (selector, filter) in build {
        let at_limit = [filter(numbered(100, "value"))];
        assert_eq!(validate_read_grant(&at_limit), Ok(()), "{selector}");
        let over = [owned_by(&["owner-a"]), filter(numbered(101, "value"))];
        let wanted = selector_limit(FilterSource::Grant, 1, selector);
        assert_eq!(validate_read_grant(&over), Err(wanted));
        let repeated = [filter(vec!["value".to_owned(); 101])];
        let wanted = selector_limit(FilterSource::Grant, 0, selector);
        assert_eq!(
            validate_read_grant(&repeated),
            Err(wanted),
            "duplicates count"
        );
    }
}

#[test]
fn given_several_faults_in_a_grant_then_the_refusal_is_the_one_go_reaches_first() {
    let no_owner = in_namespace("orders");
    let too_many_owners = Filter {
        owners: numbered(101, "owner"),
        ..Filter::default()
    };
    // The number of branches is checked before any branch.
    let mut grant = vec![no_owner.clone(); 65];
    let wanted = ReadFilterError::BranchLimit {
        from: FilterSource::Grant,
        branches: 65,
        limit: 64,
    };
    assert_eq!(validate_read_grant(&grant), Err(wanted));
    // An earlier branch is reported before a later one.
    grant = vec![no_owner.clone(), too_many_owners.clone()];
    let wanted = ReadFilterError::GrantFilterWithoutOwner { branch: 0 };
    assert_eq!(validate_read_grant(&grant), Err(wanted));
    grant = vec![too_many_owners, no_owner];
    let wanted = selector_limit(FilterSource::Grant, 0, Selector::Owners);
    assert_eq!(validate_read_grant(&grant), Err(wanted));
    // In one branch, the selector limit comes before the owner checks.
    let unowned = of_schema_types(&[]);
    grant = vec![Filter {
        schema_types: numbered(101, "schema"),
        ..unowned
    }];
    let wanted = selector_limit(FilterSource::Grant, 0, Selector::SchemaTypes);
    assert_eq!(validate_read_grant(&grant), Err(wanted));
    let mut owners = numbered(100, "owner");
    owners.push("*".to_owned());
    grant = vec![Filter {
        owners,
        ..Filter::default()
    }];
    let wanted = selector_limit(FilterSource::Grant, 0, Selector::Owners);
    assert_eq!(validate_read_grant(&grant), Err(wanted));
}

#[test]
fn given_several_selectors_over_the_limit_then_the_first_in_gos_order_is_named() {
    let filter = Filter {
        owners: numbered(103, "owner"),
        namespace: String::new(),
        schema_types: numbered(102, "schema"),
        aggregate_type: None,
        aggregate_ids: numbered(101, "quote"),
    };
    let named = |filter: &Filter| match validate_read_grant(std::slice::from_ref(filter)) {
        Err(ReadFilterError::SelectorLimit {
            selector, values, ..
        }) => (selector, values),
        other => panic!("not a selector refusal: {other:?}"),
    };
    assert_eq!(named(&filter), (Selector::Owners, 103));
    let filter = with_owner(filter);
    assert_eq!(named(&filter), (Selector::SchemaTypes, 102));
    let filter = Filter {
        schema_types: Vec::new(),
        ..filter
    };
    assert_eq!(named(&filter), (Selector::AggregateIds, 101));
}

#[test]
fn given_an_empty_or_wildcard_owner_anywhere_in_a_grant_then_it_is_refused() {
    let refused: [&[&str]; 9] = [
        &[""],
        &["*"],
        &["owner-a", ""],
        &["owner-a", "*"],
        &["", "owner-a"],
        &["*", "owner-a"],
        &["owner-a", "", "owner-b"],
        &["owner-a", "*", "owner-b"],
        &["owner-a", "owner-b", "owner-c", "*"],
    ];
    for owners in refused {
        let grant = [owned_by(&["owner-a"]), owned_by(owners)];
        let wanted = ReadFilterError::GrantFilterNonConcreteOwner { branch: 1 };
        assert_eq!(validate_read_grant(&grant), Err(wanted), "{owners:?}");
    }
}

#[test]
fn given_an_owner_that_only_resembles_the_wildcard_then_the_grant_is_accepted() {
    for owner in [
        " ", "\t", "**", "*a", "team:*", " * ", "\t*", "*\t", "* ", "owner-a",
    ] {
        let grant = [owned_by(&[owner]), owned_by(&["owner-a", owner])];
        assert_eq!(validate_read_grant(&grant), Ok(()), "{owner:?}");
    }
}

#[test]
fn given_a_grant_filter_without_owners_then_no_other_field_makes_it_acceptable() {
    let full = Filter {
        owners: Vec::new(),
        namespace: "orders".to_owned(),
        schema_types: strings(&["created_v1"]),
        aggregate_type: Some("order".to_owned()),
        aggregate_ids: strings(&["order-1"]),
    };
    for filter in [Filter::default(), full.clone()] {
        let grant = [owned_by(&["owner-a"]), owned_by(&["owner-b"]), filter];
        let wanted = ReadFilterError::GrantFilterWithoutOwner { branch: 2 };
        assert_eq!(validate_read_grant(&grant), Err(wanted));
    }
    assert_eq!(validate_read_grant(&[with_owner(full)]), Ok(()));
}

#[test]
fn given_a_client_list_at_the_branch_limit_then_it_is_accepted_and_one_more_is_refused() {
    for count in [0, 1, 63, 64] {
        let narrowing = vec![of_schema_types(&["schema_v1"]); count];
        assert_eq!(validate_client_filters(&narrowing), Ok(()), "{count}");
    }
    for branches in [65, 66] {
        // The number of filters is checked before any filter.
        let narrowing = vec![owned_by(&["owner-b"]); branches];
        let wanted = ReadFilterError::BranchLimit {
            from: FilterSource::Client,
            branches,
            limit: 64,
        };
        assert_eq!(validate_client_filters(&narrowing), Err(wanted));
    }
}

#[test]
fn given_a_client_selector_at_the_limit_then_it_is_accepted_and_one_more_is_refused() {
    let build: [(Selector, Build); 2] = [
        (Selector::SchemaTypes, |schema_types| Filter {
            schema_types,
            ..Filter::default()
        }),
        (Selector::AggregateIds, of_aggregate_ids),
    ];
    for (selector, filter) in build {
        let at_limit = [filter(numbered(100, "value"))];
        assert_eq!(validate_client_filters(&at_limit), Ok(()), "{selector}");
        let over = [Filter::default(), filter(numbered(101, "value"))];
        let wanted = selector_limit(FilterSource::Client, 1, selector);
        assert_eq!(validate_client_filters(&over), Err(wanted.clone()));
        let granted = [owned_by(&["owner-a"])];
        assert_eq!(narrow(&granted, &over), Err(wanted));
    }
}

#[test]
fn given_client_owners_then_they_are_refused_whatever_else_the_filter_holds() {
    let full = Filter {
        owners: strings(&["owner-a"]),
        namespace: "orders".to_owned(),
        schema_types: strings(&["created_v1"]),
        aggregate_type: Some("order".to_owned()),
        aggregate_ids: strings(&["order-1"]),
    };
    let many = Filter {
        owners: numbered(101, "owner"),
        schema_types: numbered(101, "schema"),
        ..Filter::default()
    };
    for filter in [
        owned_by(&["owner-a"]),
        owned_by(&[""]),
        owned_by(&["*"]),
        owned_by(&[" "]),
        owned_by(&["\t"]),
        full,
        many,
    ] {
        let narrowing = [of_schema_types(&["a"]), Filter::default(), filter];
        let wanted = ReadFilterError::ClientFilterWithOwners { branch: 2 };
        assert_eq!(validate_client_filters(&narrowing), Err(wanted.clone()));
        // Naming the granted owner is refused too, and so is naming it
        // against any other grant.
        let granted = [owned_by(&["owner-a"])];
        assert_eq!(narrow(&granted, &narrowing), Err(wanted.clone()));
        let other = [owned_by(&["owner-b"]), owned_by(&["owner-c"])];
        assert_eq!(narrow(&other, &narrowing), Err(wanted));
    }
}

#[test]
fn given_two_faulty_client_filters_then_the_earlier_one_is_reported() {
    let over = of_aggregate_ids(numbered(101, "quote"));
    let narrowing = [over.clone(), owned_by(&["owner-b"])];
    let wanted = selector_limit(FilterSource::Client, 0, Selector::AggregateIds);
    assert_eq!(validate_client_filters(&narrowing), Err(wanted));
    let narrowing = [owned_by(&["owner-b"]), over];
    let wanted = ReadFilterError::ClientFilterWithOwners { branch: 0 };
    assert_eq!(validate_client_filters(&narrowing), Err(wanted));
}
