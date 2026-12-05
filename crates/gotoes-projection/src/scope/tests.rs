//! The scope rules of Go's `validateExactScope` (`projection/writer.go` at
//! d9c89c7), which Go's tests do not exercise one by one: each rule
//! refused on its own, in Go's order, with Go's text.

use gotoes::{Filter, Owners};

use super::{ProjectionScope, ScopeError};

fn exact() -> Filter {
    Filter::default()
        .with_owners(Owners::Only(vec!["team:demo".to_owned()]))
        .with_namespace("quotes")
        .with_aggregate_type("delivery")
        .with_aggregate_ids(["delivery-1"])
        .with_schema_types(["quote_received_v1", "quote_withdrawn_v1"])
}

/// [`exact`] with `change` made to it: `Filter` is `#[non_exhaustive]`, so
/// its fields are set on a value, not in a literal.
fn changed(change: impl FnOnce(&mut Filter)) -> Filter {
    let mut filter = exact();
    change(&mut filter);
    filter
}

fn owners(list: &[&str]) -> Owners {
    Owners::Only(list.iter().map(|owner| (*owner).to_owned()).collect())
}

#[test]
fn an_exact_filter_is_a_scope_with_its_values() {
    let scope = ProjectionScope::try_from(exact()).expect("an exact scope");

    assert_eq!(scope.owner(), "team:demo");
    assert_eq!(scope.namespace(), "quotes");
    assert_eq!(scope.aggregate_type(), "delivery");
    assert_eq!(scope.aggregate_id(), "delivery-1");
    assert_eq!(
        scope.source_schema_types(),
        ["quote_received_v1", "quote_withdrawn_v1"]
    );
    assert_eq!(scope.filter(), &exact());
    assert_eq!(Filter::from(scope), exact());
}

fn assert_refused(cases: Vec<(Filter, ScopeError)>) {
    for (filter, expected) in cases {
        assert_eq!(
            ProjectionScope::try_from(filter.clone()),
            Err(expected),
            "{filter:?}"
        );
    }
}

#[test]
fn owners_other_than_one_concrete_owner_are_refused() {
    let lists: [&[&str]; 4] = [&[], &[""], &["*"], &["a", "b"]];
    let mut cases = vec![(exact().with_owners(Owners::Any), ScopeError::Owner)];
    cases.extend(lists.map(|list| (exact().with_owners(owners(list)), ScopeError::Owner)));
    assert_refused(cases);
}

#[test]
fn each_other_rule_is_refused_with_its_error() {
    let cases = vec![
        (
            changed(|filter| filter.namespace = None),
            ScopeError::Namespace,
        ),
        (
            changed(|filter| filter.namespace = Some(String::new())),
            ScopeError::Namespace,
        ),
        (
            changed(|filter| filter.aggregate_type = None),
            ScopeError::AggregateType,
        ),
        (exact().with_aggregate_type(""), ScopeError::AggregateType),
        (
            exact().with_aggregate_ids(Vec::<String>::new()),
            ScopeError::AggregateId,
        ),
        (exact().with_aggregate_ids([""]), ScopeError::AggregateId),
        (
            exact().with_aggregate_ids(["a", "b"]),
            ScopeError::AggregateId,
        ),
        (
            exact().with_schema_types(Vec::<String>::new()),
            ScopeError::NoSourceSchemaTypes,
        ),
        (
            exact().with_schema_types(["quote_received_v1", ""]),
            ScopeError::EmptySourceSchemaType,
        ),
    ];
    assert_refused(cases);
}

#[test]
fn the_first_rule_broken_in_go_order_is_the_one_named() {
    let nothing = Filter::default();
    assert_eq!(ProjectionScope::try_from(nothing), Err(ScopeError::Owner));

    let owned = Filter::default().with_owners(owners(&["team:demo"]));
    assert_eq!(
        ProjectionScope::try_from(owned.clone()),
        Err(ScopeError::Namespace)
    );

    let named = owned.with_namespace("quotes");
    assert_eq!(
        ProjectionScope::try_from(named.clone()),
        Err(ScopeError::AggregateType)
    );

    let typed = named.with_aggregate_type("delivery");
    assert_eq!(
        ProjectionScope::try_from(typed.clone()),
        Err(ScopeError::AggregateId)
    );

    let identified = typed.with_aggregate_ids(["delivery-1"]);
    assert_eq!(
        ProjectionScope::try_from(identified.with_schema_types(["", ""])),
        Err(ScopeError::EmptySourceSchemaType)
    );
}

#[test]
fn each_error_has_gos_text() {
    let texts = [
        (
            ScopeError::Owner,
            "rollup scope must contain one concrete owner",
        ),
        (ScopeError::Namespace, "rollup scope namespace is required"),
        (
            ScopeError::AggregateType,
            "rollup scope aggregate type is required",
        ),
        (
            ScopeError::AggregateId,
            "rollup scope must contain one aggregate ID",
        ),
        (
            ScopeError::NoSourceSchemaTypes,
            "rollup scope must list its source schema types",
        ),
        (
            ScopeError::EmptySourceSchemaType,
            "rollup scope source schema types must not be empty",
        ),
    ];
    for (error, text) in texts {
        assert_eq!(error.to_string(), text);
    }
}
