//! Tests Go did not need of the intersection, each written against one
//! wrong implementation: a union in place of an intersection, a changed
//! order, a kept duplicate, a comparison by prefix or without regard to
//! case, a selector ignored, a result that shares the grant, the branch
//! limit checked on the number of pairs. What each asserts is what Go
//! returns; the same cases are in `golden/read_filters.json`.

use gotoes::Filter;

use super::intersect_read_filters;
use super::tests::{in_namespace, of_schema_types, owned_by, owned_in, strings};
use crate::ReadFilterError;

type Values = &'static [&'static str];

fn of_aggregate_ids(aggregate_ids: Vec<String>) -> Filter {
    Filter {
        aggregate_ids,
        ..Filter::default()
    }
}

fn of_aggregate_type(aggregate_type: &str) -> Filter {
    Filter {
        aggregate_type: Some(aggregate_type.to_owned()),
        ..Filter::default()
    }
}

fn with_owner(filter: Filter) -> Filter {
    Filter {
        owners: strings(&["owner-a"]),
        ..filter
    }
}

#[test]
fn given_no_client_filter_then_the_result_is_the_grant_unchecked_and_unshared() {
    let invalid = vec![in_namespace("orders"); 70];
    assert_eq!(intersect_read_filters(&invalid, &[]), Ok(invalid.clone()));
    assert_eq!(intersect_read_filters(&[], &[]), Ok(Vec::new()));
    let grant = vec![Filter {
        owners: strings(&["owner-b", "owner-a", "owner-b"]),
        namespace: "orders".to_owned(),
        schema_types: strings(&["b", "a", "b"]),
        aggregate_type: Some("order".to_owned()),
        aggregate_ids: strings(&["2", "1", "2"]),
    }];
    let mut copy = intersect_read_filters(&grant, &[]).expect("a grant is its own scope");
    assert_eq!(copy, grant, "every field, in order, duplicates kept");
    copy[0].owners.push("owner-c".to_owned());
    copy[0].aggregate_type = None;
    assert_eq!(grant[0].owners.len(), 3);
    assert_eq!(grant[0].aggregate_type.as_deref(), Some("order"));
}

#[test]
fn given_a_grant_that_is_not_valid_then_intersection_does_not_refuse_it() {
    let unowned = in_namespace("orders");
    let narrowing = [of_schema_types(&["a"])];
    let wanted = Filter {
        namespace: "orders".to_owned(),
        ..of_schema_types(&["a"])
    };
    assert_eq!(
        intersect_read_filters(&[unowned], &narrowing),
        Ok(vec![wanted])
    );
    assert_eq!(
        intersect_read_filters(&[], &narrowing),
        Err(ReadFilterError::EmptyIntersection)
    );
}

#[test]
fn given_two_lists_then_the_result_is_what_both_hold_in_the_grants_order_once_each() {
    let cases: [(Values, Values, Option<Values>); 12] = [
        (&["a", "b"], &["b", "c"], Some(&["b"])),
        (&["a", "b", "c"], &["c", "b", "a"], Some(&["a", "b", "c"])),
        (&["c", "b", "a"], &["a", "b", "c"], Some(&["c", "b", "a"])),
        (&["b", "a", "b", "c", "a"], &["a", "b"], Some(&["b", "a"])),
        (&["a", "a"], &["a"], Some(&["a"])),
        (&["a"], &["a", "a"], Some(&["a"])),
        (&["a", "a"], &[], Some(&["a", "a"])),
        (&[], &["b", "a", "b"], Some(&["b", "a", "b"])),
        (&[], &[], Some(&[])),
        (&["a", "b"], &["c", "d"], None),
        (&["order-1"], &["order-10"], None),
        (&["a"], &["A"], None),
    ];
    for (granted, requested, wanted) in cases {
        let grant = [with_owner(of_schema_types(granted))];
        let result = intersect_read_filters(&grant, &[of_schema_types(requested)]);
        let wanted_types = wanted
            .map(|values| vec![with_owner(of_schema_types(values))])
            .ok_or(ReadFilterError::EmptyIntersection);
        assert_eq!(
            result, wanted_types,
            "schema types {granted:?} {requested:?}"
        );
        let grant = [with_owner(of_aggregate_ids(strings(granted)))];
        let result = intersect_read_filters(&grant, &[of_aggregate_ids(strings(requested))]);
        let wanted_ids = wanted
            .map(|values| vec![with_owner(of_aggregate_ids(strings(values)))])
            .ok_or(ReadFilterError::EmptyIntersection);
        assert_eq!(
            result, wanted_ids,
            "aggregate IDs {granted:?} {requested:?}"
        );
    }
}

#[test]
fn given_two_namespaces_then_they_meet_only_when_equal_or_one_is_empty() {
    let cases = [
        ("", "", Some("")),
        ("orders", "", Some("orders")),
        ("", "orders", Some("orders")),
        ("orders", "orders", Some("orders")),
        ("orders", "billing", None),
        ("orders", "Orders", None),
        ("orders", "orders-eu", None),
        ("orders-eu", "orders", None),
        ("orders", " orders", None),
    ];
    for (granted, requested, wanted) in cases {
        let result = intersect_read_filters(
            &[owned_in(&["owner-a"], granted)],
            &[in_namespace(requested)],
        );
        let wanted = wanted
            .map(|namespace| vec![owned_in(&["owner-a"], namespace)])
            .ok_or(ReadFilterError::EmptyIntersection);
        assert_eq!(result, wanted, "{granted:?} with {requested:?}");
    }
}

#[test]
fn given_two_aggregate_types_then_they_meet_only_when_equal_or_one_is_absent() {
    let cases = [
        (None, None, Some(None)),
        (Some("order"), None, Some(Some("order"))),
        (None, Some("order"), Some(Some("order"))),
        (Some("order"), Some("order"), Some(Some("order"))),
        (Some("order"), Some("quote"), None),
        (Some("order"), Some("Order"), None),
        (Some("order"), Some("orders"), None),
        // An aggregate type that is present and empty is a value, not absence.
        (Some(""), None, Some(Some(""))),
        (None, Some(""), Some(Some(""))),
        (Some(""), Some(""), Some(Some(""))),
        (Some(""), Some("order"), None),
        (Some("order"), Some(""), None),
    ];
    let filter = |aggregate_type: Option<&str>| {
        aggregate_type.map_or_else(Filter::default, of_aggregate_type)
    };
    for (granted, requested, wanted) in cases {
        let result = intersect_read_filters(&[with_owner(filter(granted))], &[filter(requested)]);
        let wanted = wanted
            .map(|aggregate_type| vec![with_owner(filter(aggregate_type))])
            .ok_or(ReadFilterError::EmptyIntersection);
        assert_eq!(result, wanted, "{granted:?} with {requested:?}");
    }
}

/// A filter with every selector set, which one selector of a request can
/// contradict while the others agree.
fn full() -> Filter {
    Filter {
        owners: Vec::new(),
        namespace: "orders".to_owned(),
        schema_types: strings(&["created_v1"]),
        aggregate_type: Some("order".to_owned()),
        aggregate_ids: strings(&["order-1"]),
    }
}

#[test]
fn given_one_selector_that_cannot_be_met_then_the_others_do_not_save_the_conjunction() {
    let grant = [with_owner(full())];
    assert_eq!(
        intersect_read_filters(&grant, &[full()]),
        Ok(grant.to_vec())
    );
    let contradictions = [
        Filter {
            namespace: "billing".to_owned(),
            ..full()
        },
        Filter {
            schema_types: strings(&["charged_v1"]),
            ..full()
        },
        Filter {
            aggregate_type: Some("quote".to_owned()),
            ..full()
        },
        Filter {
            aggregate_ids: strings(&["order-2"]),
            ..full()
        },
    ];
    for requested in contradictions {
        let result = intersect_read_filters(&grant, std::slice::from_ref(&requested));
        assert_eq!(
            result,
            Err(ReadFilterError::EmptyIntersection),
            "{requested:?}"
        );
    }
}

#[test]
fn given_several_filters_on_each_side_then_the_result_is_in_order_of_grant_then_request() {
    let grant = [
        owned_by(&["owner-a"]),
        owned_in(&["owner-b"], "billing"),
        owned_by(&["owner-c"]),
    ];
    let narrowing = [
        of_schema_types(&["x"]),
        in_namespace("orders"),
        of_schema_types(&["x"]),
    ];
    let pair = |owner: &str, namespace: &str, schema_types: &[&str]| Filter {
        schema_types: strings(schema_types),
        ..owned_in(&[owner], namespace)
    };
    let wanted = vec![
        pair("owner-a", "", &["x"]),
        pair("owner-a", "orders", &[]),
        pair("owner-a", "", &["x"]),
        pair("owner-b", "billing", &["x"]),
        pair("owner-b", "billing", &["x"]),
        pair("owner-c", "", &["x"]),
        pair("owner-c", "orders", &[]),
        pair("owner-c", "", &["x"]),
    ];
    assert_eq!(intersect_read_filters(&grant, &narrowing), Ok(wanted));
}

#[test]
fn given_an_intersection_at_the_branch_limit_then_it_is_accepted_and_one_more_is_refused() {
    let limit = Err(ReadFilterError::IntersectionBranchLimit { limit: 64 });
    let one = owned_by(&["owner-a"]);
    let any = of_schema_types(&["schema_v1"]);
    for (granted, requested, branches) in [(64, 1, Some(64)), (8, 8, Some(64)), (32, 2, Some(64))] {
        let result =
            intersect_read_filters(&vec![one.clone(); granted], &vec![any.clone(); requested]);
        assert_eq!(result.map(|filters| filters.len()).ok(), branches);
    }
    for (granted, requested) in [(65, 1), (13, 5), (33, 2), (64, 2), (9, 8), (64, 64)] {
        let result =
            intersect_read_filters(&vec![one.clone(); granted], &vec![any.clone(); requested]);
        assert_eq!(result, limit, "{granted} by {requested}");
    }
}

#[test]
fn given_pairs_that_cannot_be_met_then_they_do_not_count_towards_the_branch_limit() {
    let orders = owned_in(&["owner-a"], "orders");
    let narrowing = [in_namespace("billing"), in_namespace("orders")];
    let result = intersect_read_filters(&vec![orders.clone(); 64], &narrowing);
    assert_eq!(
        result,
        Ok(vec![orders.clone(); 64]),
        "128 pairs, 64 possible"
    );
    let result = intersect_read_filters(&vec![orders.clone(); 65], &narrowing);
    let limit = ReadFilterError::IntersectionBranchLimit { limit: 64 };
    assert_eq!(result, Err(limit), "130 pairs, 65 possible");
    let none = vec![in_namespace("billing"); 64];
    let result = intersect_read_filters(&vec![orders; 64], &none);
    assert_eq!(
        result,
        Err(ReadFilterError::EmptyIntersection),
        "4096 pairs, none possible"
    );
}
