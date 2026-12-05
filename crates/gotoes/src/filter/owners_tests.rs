//! `Owners` and the filter setters. Go's filter holds its owners as a list
//! (`internal/store/filter_match.go`, `matchesOwner`); these tests check the
//! Rust form against that rule, and the forms Go cannot write.

use super::tests::only;
use super::{Filter, Owners};
use crate::fixture_tests::quote_event;

#[test]
fn given_any_owners_then_every_owner_matches_and_none_is_listed() {
    for owner in ["team:demo", "", "*", "carrier:acme"] {
        assert!(Owners::Any.matches(owner), "{owner:?}");
    }
    assert_eq!(Owners::Any.listed(), None);
    assert_eq!(Owners::default(), Owners::Any);
}

#[test]
fn given_listed_owners_then_only_those_match_and_they_are_listed() {
    let owners = only(&["carrier:acme", "team:demo"]);
    assert!(owners.matches("carrier:acme"));
    assert!(owners.matches("team:demo"));
    assert!(!owners.matches("carrier:north"));
    assert!(!owners.matches(""));
    assert!(!owners.matches("*"));
    assert!(!owners.matches("carrier:acm"));
    let listed: Vec<&str> = owners
        .listed()
        .expect("a list")
        .iter()
        .map(String::as_str)
        .collect();
    assert_eq!(listed, ["carrier:acme", "team:demo"]);
}

#[test]
fn given_a_list_holding_the_wildcard_anywhere_then_every_owner_matches_and_none_is_listed() {
    assert_eq!(Owners::WILDCARD, "*");
    for length in 1..=6 {
        for position in 0..length {
            let mut values: Vec<String> = (0..length)
                .map(|index| format!("carrier:{index}"))
                .collect();
            values[position] = Owners::WILDCARD.to_owned();
            let owners = Owners::Only(values);
            assert!(owners.matches("team:demo"), "{owners:?}");
            assert!(owners.matches(""), "{owners:?}");
            assert_eq!(owners.listed(), None, "{owners:?}");
        }
    }
}

#[test]
fn given_an_empty_list_then_no_owner_matches_and_the_empty_list_is_listed() {
    let owners = Owners::Only(Vec::new());
    for owner in ["team:demo", "", "*"] {
        assert!(!owners.matches(owner), "{owner:?}");
    }
    assert_eq!(owners.listed(), Some(&[][..]));
    let filter = Filter::default().with_owners(owners);
    assert!(!filter.matches(&quote_event()));
}

#[test]
fn given_a_wildcard_that_is_part_of_an_owner_then_it_is_not_the_wildcard() {
    let owners = only(&["**", "* ", "team:*"]);
    assert!(!owners.matches("team:demo"));
    assert_eq!(owners.listed().map(<[String]>::len), Some(3));
}

#[test]
fn given_each_setter_then_it_sets_its_field_and_leaves_the_others() {
    let filter = Filter::default()
        .with_owners(only(&["team:demo"]))
        .with_namespace("delivery")
        .with_schema_types(["quote_received_v1", "quote_accepted_v1"])
        .with_aggregate_type("quote")
        .with_aggregate_ids(vec!["quote-123".to_owned(), "quote-456".to_owned()]);
    assert_eq!(
        filter,
        Filter {
            owners: only(&["team:demo"]),
            namespace: Some("delivery".to_owned()),
            schema_types: vec![
                "quote_received_v1".to_owned(),
                "quote_accepted_v1".to_owned()
            ],
            aggregate_type: Some("quote".to_owned()),
            aggregate_ids: vec!["quote-123".to_owned(), "quote-456".to_owned()],
        }
    );
    assert!(filter.matches(&quote_event()));
}

#[test]
fn given_a_setter_called_twice_then_the_second_value_replaces_the_first() {
    let filter = Filter::default()
        .with_owners(only(&["team:other"]))
        .with_owners(Owners::Any)
        .with_namespace("billing")
        .with_namespace("delivery")
        .with_schema_types(["invoice_paid_v1"])
        .with_schema_types(["quote_received_v1"])
        .with_aggregate_type("invoice")
        .with_aggregate_type("quote")
        .with_aggregate_ids(["invoice-1"])
        .with_aggregate_ids(["quote-123"]);
    assert_eq!(filter.owners, Owners::Any);
    assert_eq!(filter.schema_types, ["quote_received_v1"]);
    assert_eq!(filter.aggregate_ids, ["quote-123"]);
    assert!(filter.matches(&quote_event()));
}

#[test]
fn given_an_empty_namespace_to_the_setter_then_every_namespace_matches() {
    let filter = Filter::default()
        .with_namespace("billing")
        .with_namespace("");
    assert_eq!(filter.namespace, None);
    assert!(filter.matches(&quote_event()));
    assert_eq!(
        Filter::default().with_aggregate_type("").aggregate_type,
        Some(String::new()),
        "an empty aggregate type is a value, as Go's pointer to an empty string"
    );
}

#[test]
fn given_an_empty_namespace_written_in_the_field_then_only_the_empty_namespace_matches() {
    let filter = Filter {
        namespace: Some(String::new()),
        ..Filter::default()
    };
    assert!(!filter.matches(&quote_event()));
    let mut no_namespace = quote_event();
    no_namespace.namespace = String::new();
    assert!(filter.matches(&no_namespace));
}

#[test]
fn given_empty_lists_from_the_setters_then_every_value_matches() {
    let none: [&str; 0] = [];
    let filter = Filter::default()
        .with_schema_types(none)
        .with_aggregate_ids(none);
    assert_eq!(filter, Filter::default());
    assert!(filter.matches(&quote_event()));
}
