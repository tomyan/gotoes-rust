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

pub(super) fn of_aggregate_ids(aggregate_ids: Vec<String>) -> Filter {
    Filter {
        aggregate_ids,
        ..Filter::default()
    }
}

pub(super) fn of_aggregate_type(aggregate_type: &str) -> Filter {
    Filter {
        aggregate_type: Some(aggregate_type.to_owned()),
        ..Filter::default()
    }
}

pub(super) fn with_owner(filter: Filter) -> Filter {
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

// A granted filter written twice gives its conjunctions twice, whatever
// its number of owners.
#[test]
fn given_the_same_granted_filter_twice_then_its_conjunctions_are_in_the_result_twice() {
    let shared = owned_in(&["owner-a", "owner-b"], "orders");
    let grant = [shared.clone(), owned_by(&["owner-c"]), shared.clone()];
    let narrowing = [of_schema_types(&["x"]), in_namespace("orders")];
    let narrowed = Filter {
        schema_types: strings(&["x"]),
        ..shared.clone()
    };
    let wanted = vec![
        narrowed.clone(),
        shared.clone(),
        Filter {
            schema_types: strings(&["x"]),
            ..owned_by(&["owner-c"])
        },
        owned_in(&["owner-c"], "orders"),
        narrowed,
        shared.clone(),
    ];
    assert_eq!(intersect_read_filters(&grant, &narrowing), Ok(wanted));
    let twice = [shared.clone(), shared];
    assert_eq!(intersect_read_filters(&twice, &[]), Ok(twice.to_vec()));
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
    // The limit is checked when a pair is added, not before the next pair:
    // 64 results followed by pairs that cannot be met are accepted.
    let last_impossible = [in_namespace("orders"), in_namespace("billing")];
    let result = intersect_read_filters(&vec![orders.clone(); 64], &last_impossible);
    assert_eq!(
        result,
        Ok(vec![orders.clone(); 64]),
        "the last pair impossible"
    );
    let mut grant = vec![orders.clone(); 64];
    grant.extend(vec![owned_in(&["owner-a"], "billing"); 10]);
    let result = intersect_read_filters(&grant, &[in_namespace("orders")]);
    assert_eq!(
        result,
        Ok(vec![orders.clone(); 64]),
        "ten impossible pairs after 64"
    );
    let none = vec![in_namespace("billing"); 64];
    let result = intersect_read_filters(&vec![orders; 64], &none);
    assert_eq!(
        result,
        Err(ReadFilterError::EmptyIntersection),
        "4096 pairs, none possible"
    );
}
