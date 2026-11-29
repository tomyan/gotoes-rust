//! Uses the crate as the server crate and the authorised client will: only
//! through its public items. Every other test is inside the crate and
//! would still pass if an item here stopped being public.

use gotoes::Filter;
use gotoes_authorise::{
    MAX_FILTER_BRANCHES, MAX_SELECTOR_VALUES, ReadFilterError, intersect_read_filters,
    validate_client_filters, validate_read_grant,
};

fn owned_by(owner: &str) -> Filter {
    Filter {
        owners: vec![owner.to_owned()],
        ..Filter::default()
    }
}

fn in_namespace(namespace: &str) -> Filter {
    Filter {
        namespace: namespace.to_owned(),
        ..Filter::default()
    }
}

#[test]
fn given_only_public_items_then_the_limits_are_numbers_of_filters_and_values() {
    let branches: usize = MAX_FILTER_BRANCHES;
    let values: usize = MAX_SELECTOR_VALUES;
    assert_eq!((branches, values), (64, 100));
}

#[test]
fn given_only_public_items_then_a_grant_and_a_client_list_are_validated_and_intersected() {
    let grant: &[Filter] = &[owned_by("team:demo")];
    let narrowing: &[Filter] = &[in_namespace("delivery")];
    let granted: Result<(), ReadFilterError> = validate_read_grant(grant);
    assert_eq!(granted, Ok(()));
    let requested: Result<(), ReadFilterError> = validate_client_filters(narrowing);
    assert_eq!(requested, Ok(()));
    let effective: Result<Vec<Filter>, ReadFilterError> = intersect_read_filters(grant, narrowing);
    let wanted = Filter {
        namespace: "delivery".to_owned(),
        ..owned_by("team:demo")
    };
    assert_eq!(effective, Ok(vec![wanted]));
}

/// The numbers and names of a refusal, reached by naming every variant and
/// every field with its type.
fn describe(error: &ReadFilterError) -> (&'static str, Vec<usize>) {
    match error {
        ReadFilterError::EmptyGrant => ("empty grant", vec![]),
        ReadFilterError::GrantBranchLimit { branches, limit } => {
            let (branches, limit): (&usize, &usize) = (branches, limit);
            ("grant branches", vec![*branches, *limit])
        }
        ReadFilterError::GrantFilterWithoutOwner { branch } => {
            let branch: &usize = branch;
            ("no owner", vec![*branch])
        }
        ReadFilterError::GrantFilterNonConcreteOwner { branch } => {
            let branch: &usize = branch;
            ("non-concrete owner", vec![*branch])
        }
        ReadFilterError::ClientBranchLimit { branches, limit } => {
            let (branches, limit): (&usize, &usize) = (branches, limit);
            ("client branches", vec![*branches, *limit])
        }
        ReadFilterError::ClientFilterWithOwners { branch } => {
            let branch: &usize = branch;
            ("client owners", vec![*branch])
        }
        ReadFilterError::SelectorLimit {
            source,
            branch,
            selector,
            values,
            limit,
        } => {
            let (source, selector): (&&'static str, &&'static str) = (source, selector);
            let numbers: [&usize; 3] = [branch, values, limit];
            assert_eq!((*source, *selector), ("client", "schema types"));
            ("selector", numbers.into_iter().copied().collect())
        }
        ReadFilterError::IntersectionBranchLimit { limit } => {
            let limit: &usize = limit;
            ("intersection branches", vec![*limit])
        }
        ReadFilterError::EmptyIntersection => ("empty intersection", vec![]),
    }
}

#[test]
fn given_each_refusal_of_a_grant_then_its_variant_and_fields_can_be_matched() {
    let refusals = [
        (validate_read_grant(&[]), "empty grant", vec![]),
        (
            validate_read_grant(&vec![owned_by("team:demo"); 65]),
            "grant branches",
            vec![65, 64],
        ),
        (
            validate_read_grant(&[owned_by("team:demo"), in_namespace("delivery")]),
            "no owner",
            vec![1],
        ),
        (
            validate_read_grant(&[owned_by("*")]),
            "non-concrete owner",
            vec![0],
        ),
    ];
    for (result, name, numbers) in refusals {
        let error = result.expect_err(name);
        assert_eq!(describe(&error), (name, numbers));
    }
}

#[test]
fn given_each_refusal_of_a_client_list_then_its_variant_and_fields_can_be_matched() {
    let many_types = Filter {
        schema_types: vec!["quote_received_v1".to_owned(); 101],
        ..Filter::default()
    };
    let refusals = [
        (
            validate_client_filters(&vec![in_namespace("delivery"); 66]),
            "client branches",
            vec![66, 64],
        ),
        (
            validate_client_filters(&[owned_by("team:other")]),
            "client owners",
            vec![0],
        ),
        (
            validate_client_filters(&[in_namespace("delivery"), many_types]),
            "selector",
            vec![1, 101, 100],
        ),
    ];
    for (result, name, numbers) in refusals {
        let error = result.expect_err(name);
        assert_eq!(describe(&error), (name, numbers));
    }
}

#[test]
fn given_each_refusal_of_an_intersection_then_its_variant_and_fields_can_be_matched() {
    let too_many = intersect_read_filters(&vec![owned_by("team:demo"); 65], &[Filter::default()])
        .expect_err("65 branches");
    assert_eq!(describe(&too_many), ("intersection branches", vec![64]));
    let grant = [Filter {
        namespace: "delivery".to_owned(),
        ..owned_by("team:demo")
    }];
    let outside =
        intersect_read_filters(&grant, &[in_namespace("billing")]).expect_err("another namespace");
    assert_eq!(describe(&outside), ("empty intersection", vec![]));
    let unnarrowed = intersect_read_filters(&grant, &[]);
    assert_eq!(unnarrowed, Ok(grant.to_vec()));
}

#[test]
fn given_a_refusal_then_it_is_a_standard_error_with_gos_text() {
    let error = validate_read_grant(&[]).expect_err("an empty grant is refused");
    let as_standard: &dyn std::error::Error = &error;
    assert_eq!(
        as_standard.to_string(),
        "read grant must contain at least one filter"
    );
    assert!(as_standard.source().is_none());
}

fn assert_value_type<T: Clone + std::fmt::Debug + PartialEq + Eq + Send + Sync + 'static>() {}

#[test]
fn given_the_error_type_then_it_has_the_traits_an_application_relies_on() {
    assert_value_type::<ReadFilterError>();
    let error = ReadFilterError::SelectorLimit {
        source: "read grant",
        branch: 2,
        selector: "owners",
        values: 101,
        limit: 100,
    };
    let copy = error.clone();
    assert_eq!(copy, error);
    assert_ne!(copy, ReadFilterError::EmptyGrant);
    assert!(format!("{error:?}").contains("SelectorLimit"));
}
