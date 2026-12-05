//! Filter tests over ranges: the matching value at every position of lists
//! of every length up to eight, and an event with each field empty.

use super::tests::{aggregate_ids, aggregate_type, namespace, owners, schema_types};
use super::{Filter, Owners, matches_filters};
use crate::EventMetadata;
use crate::fixture_tests::quote_event;

/// A list of `length` values that match nothing, with `value` at `position`.
fn list_with(value: &str, position: usize, length: usize) -> Vec<String> {
    (0..length)
        .map(|index| {
            if index == position {
                value.to_owned()
            } else {
                format!("other-{index}")
            }
        })
        .collect()
}

#[test]
fn given_the_matching_value_at_each_position_of_lists_up_to_eight_then_the_filter_matches() {
    for length in 1..=8 {
        for position in 0..length {
            let list = |value| list_with(value, position, length);
            let cases = [
                Filter {
                    owners: Owners::Only(list("team:demo")),
                    ..Filter::default()
                },
                Filter {
                    owners: Owners::Only(list("*")),
                    ..Filter::default()
                },
                Filter {
                    aggregate_ids: list("quote-123"),
                    ..Filter::default()
                },
                Filter {
                    schema_types: list("quote_received_v1"),
                    ..Filter::default()
                },
            ];
            for filter in cases {
                assert!(
                    filter.matches(&quote_event()),
                    "position {position} of {length}: {filter:?}"
                );
            }
        }
        let none = Filter {
            owners: Owners::Only(list_with("unused", length, length)),
            ..Filter::default()
        };
        assert!(
            !none.matches(&quote_event()),
            "a list of {length} values without a match"
        );
    }
}

/// The quote event with one field emptied.
fn quote_without(empty: impl FnOnce(&mut EventMetadata)) -> EventMetadata {
    let mut event = quote_event();
    empty(&mut event);
    event
}

#[test]
fn given_an_event_with_each_field_empty_then_a_filter_naming_a_value_does_not_match() {
    let cases = [
        (
            quote_without(|event| event.owner.clear()),
            owners(&["team:demo"]),
        ),
        (
            quote_without(|event| event.namespace.clear()),
            namespace("delivery"),
        ),
        (
            quote_without(|event| event.aggregate_type.clear()),
            aggregate_type("quote"),
        ),
        (
            quote_without(|event| event.aggregate_id.clear()),
            aggregate_ids(&["quote-123"]),
        ),
        (
            quote_without(|event| event.schema_type.clear()),
            schema_types(&["quote_received_v1"]),
        ),
    ];
    for (event, filter) in cases {
        assert!(
            !filter.matches(&event),
            "{filter:?} must not match an event with that field empty"
        );
    }
}

/// Filters that name no value an emptied field could fail to equal.
fn filters_that_match_an_event_with(emptied: &str) -> Vec<Filter> {
    let mut filters = vec![Filter::default(), owners(&["*"])];
    if emptied != "namespace" {
        filters.push(namespace("delivery"));
    }
    if emptied != "aggregate_type" {
        filters.push(aggregate_type("quote"));
    }
    filters
}

#[test]
fn given_an_event_with_a_field_empty_then_filters_that_do_not_name_that_field_still_match() {
    let cases = [
        ("owner", quote_without(|event| event.owner.clear())),
        ("namespace", quote_without(|event| event.namespace.clear())),
        (
            "aggregate_type",
            quote_without(|event| event.aggregate_type.clear()),
        ),
        (
            "aggregate_id",
            quote_without(|event| event.aggregate_id.clear()),
        ),
        (
            "schema_type",
            quote_without(|event| event.schema_type.clear()),
        ),
    ];
    for (emptied, event) in cases {
        assert!(matches_filters(&event, &[]), "no filters, {emptied} empty");
        for filter in filters_that_match_an_event_with(emptied) {
            assert!(
                filter.matches(&event),
                "{emptied} empty: {filter:?} must match"
            );
        }
    }
}

#[test]
fn given_an_event_with_every_text_field_empty_then_the_filters_that_match_everything_match_it() {
    let empty = quote_without(|event| {
        for field in [
            &mut event.id,
            &mut event.owner,
            &mut event.schema_type,
            &mut event.aggregate_type,
            &mut event.aggregate_id,
            &mut event.namespace,
        ] {
            field.clear();
        }
    });
    assert!(matches_filters(&empty, &[]));
    assert!(Filter::default().matches(&empty));
    assert!(owners(&["*"]).matches(&empty));
    assert!(owners(&["team:other", "*"]).matches(&empty));
    assert!(aggregate_type("").matches(&empty));
}
