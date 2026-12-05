//! Go's own tests of the read-filter rules. In Go they go through
//! `authorise.Client.QueryEvents`, which validates the grant and then
//! intersects it with the client's filters; `effective_scope` does those
//! two steps in that order.

use gotoes::{Filter, Owners};

use crate::{ClientFilters, FilterSource, ReadFilterError, ReadGrant, Selector};

/// The owners of a Go filter's list, as Go reads it: an empty list is
/// every owner.
pub(super) fn go_owners(owners: Vec<String>) -> Owners {
    if owners.is_empty() {
        Owners::Any
    } else {
        Owners::Only(owners)
    }
}

pub(super) fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

/// A filter that names only owners.
pub(super) fn owned_by(owners: &[&str]) -> Filter {
    Filter::default().with_owners(go_owners(strings(owners)))
}

/// A filter that names owners and a namespace.
pub(super) fn owned_in(owners: &[&str], namespace: &str) -> Filter {
    owned_by(owners).with_namespace(namespace.to_owned())
}

pub(super) fn in_namespace(namespace: &str) -> Filter {
    owned_in(&[], namespace)
}

pub(super) fn of_schema_types(schema_types: &[&str]) -> Filter {
    Filter::default().with_schema_types(strings(schema_types))
}

/// `count` distinct values: `prefix-0`, `prefix-1` and so on.
pub(super) fn numbered(count: usize, prefix: &str) -> Vec<String> {
    (0..count)
        .map(|index| format!("{prefix}-{index}"))
        .collect()
}

/// `ReadGrant::try_from` with a copy of `filters`, and on success a check
/// that the grant holds them as they were given.
pub(super) fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
    let grant = ReadGrant::try_from(filters.to_vec())?;
    assert_eq!(grant.filters(), filters);
    Ok(())
}

/// `ClientFilters::try_from` with a copy of `filters`, and on success a
/// check that the list holds them as they were given.
pub(super) fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError> {
    let client = ClientFilters::try_from(filters.to_vec())?;
    assert_eq!(client.filters(), filters);
    Ok(())
}

/// What Go's `intersectReadFilters` does with a grant Go's client has
/// already validated: the client's filters are validated, then the two are
/// intersected. A grant that is not valid fails the test. Every result is
/// checked against the grant rules, as Go's client checks it again.
pub(super) fn narrow(
    grant: &[Filter],
    narrowing: &[Filter],
) -> Result<Vec<Filter>, ReadFilterError> {
    let grant = ReadGrant::try_from(grant.to_vec()).expect("the test's grant is valid");
    let narrowed = grant.narrow(&ClientFilters::try_from(narrowing.to_vec())?)?;
    assert_eq!(validate_read_grant(narrowed.filters()), Ok(()));
    Ok(narrowed.filters().to_vec())
}

/// What Go's client does before it queries: the grant is validated, then
/// intersected with the client's filters, which are validated first; the
/// result is validated as a grant again (authorise/client.go:74).
fn effective_scope(grant: &[Filter], narrowing: &[Filter]) -> Result<Vec<Filter>, ReadFilterError> {
    let grant = ReadGrant::try_from(grant.to_vec())?;
    let narrowed = grant.narrow(&ClientFilters::try_from(narrowing.to_vec())?)?;
    assert_eq!(validate_read_grant(narrowed.filters()), Ok(()));
    Ok(narrowed.filters().to_vec())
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
    let grant = [Filter::default()
        .with_owners(go_owners(strings(&["owner-a", "owner-b"])))
        .with_namespace("orders".to_owned())
        .with_schema_types(strings(&["order_created_v1", "order_updated_v1"]))
        .with_aggregate_type("order".to_owned())
        .with_aggregate_ids(strings(&["order-1", "order-2"]))];
    let narrowing = [Filter::default()
        .with_owners(go_owners(Vec::new()))
        .with_namespace("orders".to_owned())
        .with_schema_types(strings(&["order_updated_v1", "order_cancelled_v1"]))
        .with_aggregate_type("order".to_owned())
        .with_aggregate_ids(strings(&["order-2", "order-3"]))];
    let wanted = Filter::default()
        .with_owners(go_owners(strings(&["owner-a", "owner-b"])))
        .with_namespace("orders".to_owned())
        .with_schema_types(strings(&["order_updated_v1"]))
        .with_aggregate_type("order".to_owned())
        .with_aggregate_ids(strings(&["order-2"]));
    assert_eq!(effective_scope(&grant, &narrowing), Ok(vec![wanted]));
}

// Go: the same test, "OR sets produce matching conjunctions".
#[test]
fn given_two_branches_on_each_side_then_only_the_possible_conjunctions_remain() {
    let grant = [
        owned_in(&["owner-a"], "orders"),
        owned_in(&["owner-b"], "billing"),
    ];
    let request = |namespace: &str, schema_type: &str| {
        of_schema_types(&[schema_type]).with_namespace(namespace.to_owned())
    };
    let narrowing = [
        request("orders", "created_v1"),
        request("billing", "charged_v1"),
    ];
    let wanted = vec![
        request("orders", "created_v1").with_owners(go_owners(strings(&["owner-a"]))),
        request("billing", "charged_v1").with_owners(go_owners(strings(&["owner-b"]))),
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
    let grant = vec![owned_by(&["owner-a"]); ReadGrant::MAX_BRANCHES + 1];
    let error = effective_scope(&grant, &[]).expect_err("65 granted branches are refused");
    assert_eq!(error.to_string(), "read grant has 65 branches; limit is 64");
    let narrowing = vec![of_schema_types(&["schema_v1"]); ClientFilters::MAX_BRANCHES + 1];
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
    let grant = [Filter::default().with_owners(go_owners(numbered(
        ReadGrant::MAX_SELECTOR_VALUES + 1,
        "owner",
    )))];
    let error = effective_scope(&grant, &[]).expect_err("101 owners are refused");
    assert_eq!(
        error.to_string(),
        "read grant filter 0 owners has 101 values; limit is 100"
    );
    let narrowing = [Filter::default()
        .with_schema_types(numbered(ClientFilters::MAX_SELECTOR_VALUES + 1, "schema"))];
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
    Filter::default().with_schema_types(vec![
        "schema".to_owned();
        ReadGrant::MAX_SELECTOR_VALUES + 1
    ])
}

fn schema_types_limit(from: FilterSource) -> ReadFilterError {
    ReadFilterError::SelectorLimit {
        from,
        branch: 0,
        selector: Selector::SchemaTypes,
        values: 101,
        limit: 100,
    }
}

// Go: sse TestHandler_GivenOverCapGrantOrNarrowing_WhenSubscriberConnects_ThenReturnsHTTPErrorBeforeStreaming,
// "grant branches" and "grant selector values". The handler answers 403 for
// each; the refusals are these rules'.
#[test]
fn given_a_grant_over_a_limit_then_it_is_refused() {
    let branches = ReadGrant::MAX_BRANCHES + 1;
    let grant = vec![owned_by(&["owner-a"]); branches];
    let wanted = ReadFilterError::BranchLimit {
        from: FilterSource::Grant,
        branches,
        limit: 64,
    };
    assert_eq!(effective_scope(&grant, &[]), Err(wanted));
    let grant = [repeated_schema_types().with_owners(go_owners(strings(&["owner-a"])))];
    let wanted = schema_types_limit(FilterSource::Grant);
    assert_eq!(effective_scope(&grant, &[]), Err(wanted));
}

// Go: the same test, "narrowing branches" and "narrowing selector values".
#[test]
fn given_a_narrowing_over_a_limit_then_it_is_refused() {
    let grant = [owned_by(&["owner-a"])];
    let branches = ClientFilters::MAX_BRANCHES + 1;
    let narrowing = vec![of_schema_types(&["schema"]); branches];
    let wanted = ReadFilterError::BranchLimit {
        from: FilterSource::Client,
        branches,
        limit: 64,
    };
    assert_eq!(effective_scope(&grant, &narrowing), Err(wanted));
    let wanted = schema_types_limit(FilterSource::Client);
    assert_eq!(
        effective_scope(&grant, &[repeated_schema_types()]),
        Err(wanted)
    );
}
