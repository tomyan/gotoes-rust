//! Go's own tests of the read-filter rules. In Go they go through
//! `authorise.Client.QueryEvents`, which validates the grant and then
//! intersects it with the client's filters; `effective_scope` does those
//! two steps in that order.

use gotoes::Filter;

use super::{
    MAX_FILTER_BRANCHES, MAX_SELECTOR_VALUES, intersect_read_filters, validate_read_grant,
};
use crate::ReadFilterError;

pub(super) fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

/// A filter that names only owners.
pub(super) fn owned_by(owners: &[&str]) -> Filter {
    Filter {
        owners: strings(owners),
        ..Filter::default()
    }
}

/// A filter that names owners and a namespace.
pub(super) fn owned_in(owners: &[&str], namespace: &str) -> Filter {
    Filter {
        namespace: namespace.to_owned(),
        ..owned_by(owners)
    }
}

pub(super) fn in_namespace(namespace: &str) -> Filter {
    owned_in(&[], namespace)
}

pub(super) fn of_schema_types(schema_types: &[&str]) -> Filter {
    Filter {
        schema_types: strings(schema_types),
        ..Filter::default()
    }
}

/// `count` distinct values: `prefix-0`, `prefix-1` and so on.
pub(super) fn numbered(count: usize, prefix: &str) -> Vec<String> {
    (0..count)
        .map(|index| format!("{prefix}-{index}"))
        .collect()
}

/// What Go's client does before it queries: the grant is validated, then
/// intersected with the client's filters.
fn effective_scope(grant: &[Filter], narrowing: &[Filter]) -> Result<Vec<Filter>, ReadFilterError> {
    validate_read_grant(grant)?;
    intersect_read_filters(grant, narrowing)
}

// Go: TestClient_GivenGrantAndClientFilters_WhenQuerying_ThenIntersectsEveryORBranch,
// "single-branch grant without client narrowing".
#[test]
fn given_a_single_branch_grant_and_no_client_filter_then_the_grant_is_the_scope() {
    let grant = [owned_in(&["owner-a"], "orders")];
    assert_eq!(effective_scope(&grant, &[]), Ok(grant.to_vec()));
}

// Go: the same test, "multi-branch OR grant".
#[test]
fn given_a_grant_of_two_branches_and_no_client_filter_then_both_are_the_scope() {
    let grant = [
        owned_in(&["owner-a"], "orders"),
        owned_in(&["owner-b"], "billing"),
    ];
    assert_eq!(effective_scope(&grant, &[]), Ok(grant.to_vec()));
}

// Go: the same test, "namespace schema and aggregate selectors narrow a grant".
#[test]
fn given_selectors_on_both_sides_then_each_is_narrowed_to_what_both_hold() {
    let grant = [Filter {
        owners: strings(&["owner-a", "owner-b"]),
        namespace: "orders".to_owned(),
        schema_types: strings(&["order_created_v1", "order_updated_v1"]),
        aggregate_type: Some("order".to_owned()),
        aggregate_ids: strings(&["order-1", "order-2"]),
    }];
    let narrowing = [Filter {
        owners: Vec::new(),
        namespace: "orders".to_owned(),
        schema_types: strings(&["order_updated_v1", "order_cancelled_v1"]),
        aggregate_type: Some("order".to_owned()),
        aggregate_ids: strings(&["order-2", "order-3"]),
    }];
    let wanted = Filter {
        owners: strings(&["owner-a", "owner-b"]),
        namespace: "orders".to_owned(),
        schema_types: strings(&["order_updated_v1"]),
        aggregate_type: Some("order".to_owned()),
        aggregate_ids: strings(&["order-2"]),
    };
    assert_eq!(effective_scope(&grant, &narrowing), Ok(vec![wanted]));
}

// Go: the same test, "OR sets produce matching conjunctions".
#[test]
fn given_two_branches_on_each_side_then_only_the_possible_conjunctions_remain() {
    let grant = [
        owned_in(&["owner-a"], "orders"),
        owned_in(&["owner-b"], "billing"),
    ];
    let request = |namespace: &str, schema_type: &str| Filter {
        namespace: namespace.to_owned(),
        ..of_schema_types(&[schema_type])
    };
    let narrowing = [
        request("orders", "created_v1"),
        request("billing", "charged_v1"),
    ];
    let wanted = vec![
        Filter {
            owners: strings(&["owner-a"]),
            ..request("orders", "created_v1")
        },
        Filter {
            owners: strings(&["owner-b"]),
            ..request("billing", "charged_v1")
        },
    ];
    assert_eq!(effective_scope(&grant, &narrowing), Ok(wanted));
}

// Go: the same test, "client owners cannot widen the resolved grant".
#[test]
fn given_a_client_filter_with_owners_then_it_is_refused() {
    let result = effective_scope(&[owned_by(&["owner-a"])], &[owned_by(&["owner-b"])]);
    assert_eq!(
        result,
        Err(ReadFilterError::ClientFilterWithOwners { branch: 0 })
    );
}

// Go: the same test, "empty intersection is denied".
#[test]
fn given_a_client_filter_outside_the_grant_then_the_empty_intersection_is_refused() {
    let result = effective_scope(
        &[owned_in(&["owner-a"], "orders")],
        &[in_namespace("billing")],
    );
    assert_eq!(result, Err(ReadFilterError::EmptyIntersection));
}

// Go: TestClient_GivenInvalidGrant_WhenQuerying_ThenReturnsErrorWithoutCallingRawStore.
// Go: sse TestHandler_GivenInvalidReadGrant_WhenSubscriberConnects_ThenRejectsBeforeQuery
// has the same six cases, with the namespace "tests" where this has "orders";
// the handler answers an HTTP error for each.
// Go asserts only that there is an error; the variants are what the Go code
// returns for each case.
#[test]
fn given_an_invalid_grant_then_it_is_refused() {
    let without_owner = |branch| ReadFilterError::GrantFilterWithoutOwner { branch };
    let non_concrete = ReadFilterError::GrantFilterNonConcreteOwner { branch: 0 };
    let cases = [
        ("empty grant", vec![], ReadFilterError::EmptyGrant),
        (
            "branch without owners",
            vec![in_namespace("orders")],
            without_owner(0),
        ),
        (
            "branch with empty owner",
            vec![owned_by(&[""])],
            non_concrete.clone(),
        ),
        (
            "branch with wildcard owner",
            vec![owned_by(&["*"])],
            non_concrete.clone(),
        ),
        (
            "wildcard alongside concrete owner",
            vec![owned_by(&["owner-a", "*"])],
            non_concrete,
        ),
        (
            "invalid branch alongside valid branch",
            vec![owned_by(&["owner-a"]), in_namespace("orders")],
            without_owner(1),
        ),
    ];
    for (name, grant, wanted) in cases {
        assert_eq!(effective_scope(&grant, &[]), Err(wanted), "{name}");
    }
}

// Go: TestClient_GivenQueryLimitExceeded_WhenQuerying_ThenReportsTheLimitWithoutCallingRawStore,
// "grant branch cap" and "client branch cap".
#[test]
fn given_more_branches_than_the_limit_then_the_refusal_reports_the_limit() {
    let grant = vec![owned_by(&["owner-a"]); MAX_FILTER_BRANCHES + 1];
    let error = effective_scope(&grant, &[]).expect_err("65 granted branches are refused");
    assert_eq!(error.to_string(), "read grant has 65 branches; limit is 64");
    let narrowing = vec![of_schema_types(&["schema_v1"]); MAX_FILTER_BRANCHES + 1];
    let error = effective_scope(&[owned_by(&["owner-a"])], &narrowing)
        .expect_err("65 requested branches are refused");
    assert_eq!(
        error.to_string(),
        "client read has 65 branches; limit is 64"
    );
}

// Go: the same test, "grant selector cap" and "client selector cap".
#[test]
fn given_more_selector_values_than_the_limit_then_the_refusal_reports_the_limit() {
    let grant = [Filter {
        owners: numbered(MAX_SELECTOR_VALUES + 1, "owner"),
        ..Filter::default()
    }];
    let error = effective_scope(&grant, &[]).expect_err("101 owners are refused");
    assert_eq!(
        error.to_string(),
        "read grant filter 0 owners has 101 values; limit is 100"
    );
    let narrowing = [Filter {
        schema_types: numbered(MAX_SELECTOR_VALUES + 1, "schema"),
        ..Filter::default()
    }];
    let error = effective_scope(&[owned_by(&["owner-a"])], &narrowing)
        .expect_err("101 schema types are refused");
    assert_eq!(
        error.to_string(),
        "client filter 0 schema types has 101 values; limit is 100"
    );
}

// Go: the same test, "intersection branch cap".
#[test]
fn given_nine_granted_and_eight_requested_branches_then_the_intersection_is_refused() {
    let grant = vec![owned_by(&["owner-a"]); 9];
    let narrowing = vec![of_schema_types(&["schema_v1"]); 8];
    let error = effective_scope(&grant, &narrowing).expect_err("72 branches are refused");
    assert_eq!(
        error.to_string(),
        "read filter intersection exceeds the 64-branch limit"
    );
}

/// 101 times the same schema type, as Go's `repeatedHardeningStrings`.
fn repeated_schema_types() -> Filter {
    Filter {
        schema_types: vec!["schema".to_owned(); MAX_SELECTOR_VALUES + 1],
        ..Filter::default()
    }
}

fn schema_types_limit(source: &'static str) -> ReadFilterError {
    ReadFilterError::SelectorLimit {
        source,
        branch: 0,
        selector: "schema types",
        values: 101,
        limit: 100,
    }
}

// Go: sse TestHandler_GivenOverCapGrantOrNarrowing_WhenSubscriberConnects_ThenReturnsHTTPErrorBeforeStreaming,
// "grant branches" and "grant selector values". The handler answers 403 for
// each; the refusals are these rules'.
#[test]
fn given_a_grant_over_a_limit_then_it_is_refused() {
    let branches = MAX_FILTER_BRANCHES + 1;
    let grant = vec![owned_by(&["owner-a"]); branches];
    let wanted = ReadFilterError::GrantBranchLimit {
        branches,
        limit: 64,
    };
    assert_eq!(effective_scope(&grant, &[]), Err(wanted));
    let grant = [Filter {
        owners: strings(&["owner-a"]),
        ..repeated_schema_types()
    }];
    let wanted = schema_types_limit("read grant");
    assert_eq!(effective_scope(&grant, &[]), Err(wanted));
}

// Go: the same test, "narrowing branches" and "narrowing selector values".
#[test]
fn given_a_narrowing_over_a_limit_then_it_is_refused() {
    let grant = [owned_by(&["owner-a"])];
    let branches = MAX_FILTER_BRANCHES + 1;
    let narrowing = vec![of_schema_types(&["schema"]); branches];
    let wanted = ReadFilterError::ClientBranchLimit {
        branches,
        limit: 64,
    };
    assert_eq!(effective_scope(&grant, &narrowing), Err(wanted));
    let wanted = schema_types_limit("client");
    assert_eq!(
        effective_scope(&grant, &[repeated_schema_types()]),
        Err(wanted)
    );
}
