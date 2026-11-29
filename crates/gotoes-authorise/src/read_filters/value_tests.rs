//! Tests Go did not need of how two selectors meet: the namespace, the
//! aggregate type, and the lists of schema types and aggregate IDs. Go
//! compares values byte for byte: a blank value, a padded one and `"*"`
//! are ordinary values outside the owners. What each row asserts is what
//! Go returns; the same cases are in `golden/read_filters.json`.

use gotoes::Filter;

use super::intersect_read_filters;
use super::intersection_tests::{of_aggregate_ids, of_aggregate_type, with_owner};
use super::tests::{in_namespace, of_schema_types, owned_in, strings};
use crate::ReadFilterError;

type Values = &'static [&'static str];

/// Each row: the granted list, the requested list, and the list of the
/// result, or `None` when the intersection is refused as empty. Every row
/// is tried as schema types and as aggregate IDs.
fn assert_lists(cases: &[(Values, Values, Option<Values>)]) {
    for &(granted, requested, wanted) in cases {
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
fn given_two_lists_then_the_result_is_what_both_hold_in_the_grants_order_once_each() {
    assert_lists(&[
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
    ]);
}

#[test]
fn given_two_equal_lists_with_a_value_twice_then_the_result_holds_it_once() {
    assert_lists(&[
        (&["a", "a", "b"], &["a", "a", "b"], Some(&["a", "b"])),
        (&["a", "a"], &["a", "a"], Some(&["a"])),
        (&["b", "a", "b"], &["b", "a", "b"], Some(&["b", "a"])),
    ]);
}

#[test]
fn given_a_blank_or_padded_list_value_then_it_is_a_value_like_any_other() {
    assert_lists(&[
        (&[" "], &["a"], None),
        (&["a"], &[" "], None),
        (&["\t"], &["a"], None),
        (&["a"], &["\t"], None),
        (&[" "], &["\t"], None),
        (&[" "], &[" "], Some(&[" "])),
        (&[" "], &[], Some(&[" "])),
        (&[], &[" "], Some(&[" "])),
        (&[""], &["a"], None),
        (&["a"], &[""], None),
        (&["a"], &[" a"], None),
        (&[" a"], &["a"], None),
        (&["a"], &["a "], None),
        (&["a "], &["a"], None),
        (&["a"], &["a/"], None),
        (&["a"], &["a\0x"], None),
        (&["a\0x"], &["a\0y"], None),
    ]);
}

#[test]
fn given_the_owner_wildcard_in_a_list_then_it_is_a_value_like_any_other() {
    assert_lists(&[
        (&["*"], &["a"], None),
        (&["a"], &["*"], None),
        (&["*", "a"], &["a", "b"], Some(&["a"])),
        (&["a", "b"], &["*", "a"], Some(&["a"])),
        (&["*"], &["*"], Some(&["*"])),
        (&["*", "a"], &["b", "*"], Some(&["*"])),
    ]);
}

#[test]
fn given_long_list_values_that_differ_in_the_last_byte_then_they_do_not_meet() {
    let first: Values = &["quote-0123456789-0123456789-01234-a"];
    let second: Values = &["quote-0123456789-0123456789-01234-b"];
    assert_lists(&[(first, second, None), (first, first, Some(first))]);
    let granted: Vec<String> = (0..200).map(|index| format!("quote-{index}")).collect();
    let grant = [with_owner(of_aggregate_ids(granted))];
    let requested = of_aggregate_ids(strings(&["quote-199", "quote-150", "quote-0"]));
    let wanted = with_owner(of_aggregate_ids(strings(&[
        "quote-0",
        "quote-150",
        "quote-199",
    ])));
    assert_eq!(
        intersect_read_filters(&grant, &[requested]),
        Ok(vec![wanted])
    );
}

/// Each row: the granted namespace, the requested one, and the namespace
/// of the result, or `None` when the intersection is refused as empty.
fn assert_namespaces(cases: &[(&str, &str, Option<&str>)]) {
    for &(granted, requested, wanted) in cases {
        let grant = [owned_in(&["owner-a"], granted)];
        let result = intersect_read_filters(&grant, &[in_namespace(requested)]);
        let wanted = wanted
            .map(|namespace| vec![owned_in(&["owner-a"], namespace)])
            .ok_or(ReadFilterError::EmptyIntersection);
        assert_eq!(result, wanted, "{granted:?} with {requested:?}");
    }
}

#[test]
fn given_two_namespaces_then_they_meet_only_when_equal_or_one_is_empty() {
    assert_namespaces(&[
        ("", "", Some("")),
        ("orders", "", Some("orders")),
        ("", "orders", Some("orders")),
        ("orders", "orders", Some("orders")),
        ("orders", "billing", None),
        ("orders", "Orders", None),
        ("orders", "orders-eu", None),
        ("orders-eu", "orders", None),
        ("orders-0123456789-a", "orders-0123456789-b", None),
    ]);
}

#[test]
fn given_a_blank_padded_or_wildcard_namespace_then_it_is_a_value_like_any_other() {
    assert_namespaces(&[
        (" ", "orders", None),
        ("orders", " ", None),
        ("\t", "orders", None),
        ("orders", "\t", None),
        (" ", "", Some(" ")),
        ("", " ", Some(" ")),
        (" ", " ", Some(" ")),
        (" ", "\t", None),
        ("orders", " orders", None),
        (" orders", "orders", None),
        ("orders", "orders ", None),
        ("orders ", "orders", None),
        ("orders", "orders/", None),
        ("orders/", "orders", None),
        ("orders", "orders\0x", None),
        ("orders\0x", "orders\0y", None),
        ("*", "orders", None),
        ("orders", "*", None),
        ("*", "", Some("*")),
    ]);
}

type Optional = Option<&'static str>;

/// Each row: the granted aggregate type, the requested one, and the
/// aggregate type of the result, or `None` when the intersection is
/// refused as empty.
fn assert_aggregate_types(cases: &[(Optional, Optional, Option<Optional>)]) {
    let filter =
        |aggregate_type: Optional| aggregate_type.map_or_else(Filter::default, of_aggregate_type);
    for &(granted, requested, wanted) in cases {
        let result = intersect_read_filters(&[with_owner(filter(granted))], &[filter(requested)]);
        let wanted = wanted
            .map(|aggregate_type| vec![with_owner(filter(aggregate_type))])
            .ok_or(ReadFilterError::EmptyIntersection);
        assert_eq!(result, wanted, "{granted:?} with {requested:?}");
    }
}

#[test]
fn given_two_aggregate_types_then_they_meet_only_when_equal_or_one_is_absent() {
    assert_aggregate_types(&[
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
    ]);
}

#[test]
fn given_a_blank_padded_or_wildcard_aggregate_type_then_it_is_a_value_like_any_other() {
    assert_aggregate_types(&[
        (Some(" "), Some("order"), None),
        (Some(" "), None, Some(Some(" "))),
        (Some("order"), Some(" "), None),
        (None, Some(" "), Some(Some(" "))),
        (Some("\t"), Some(" "), None),
        (Some("order"), Some("order "), None),
        (Some(" order"), Some("order"), None),
        (Some("order"), Some("order\0x"), None),
        // The owner wildcard is no wildcard here.
        (Some("*"), Some("order"), None),
        (Some("order"), Some("*"), None),
        (Some("*"), None, Some(Some("*"))),
        (None, Some("*"), Some(Some("*"))),
        (Some("*"), Some("*"), Some(Some("*"))),
    ]);
}
