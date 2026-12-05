//! A wire filter read as Go reads its `Filter` (`internal/store/filter_match.go`
//! at d9c89c7): an empty list or namespace matches every value, and an
//! aggregate type that is present is a value (`MAPPING.md`, area A, the
//! `Owners` row; founder decision 42).

use gotoes::{Filter, Owners};

use super::QueryFilter;

#[test]
fn given_an_empty_wire_filter_then_it_is_the_filter_that_matches_every_event() {
    assert_eq!(Filter::from(QueryFilter::default()), Filter::default());
    let empty_namespace = QueryFilter {
        namespace: Some(String::new()),
        ..QueryFilter::default()
    };
    assert_eq!(Filter::from(empty_namespace), Filter::default());
}

// Go's `Filter.AggregateType` is a pointer: present and empty matches only
// the empty type (`internal/store/filter_match.go:33`).
#[test]
fn given_an_empty_aggregate_type_then_it_is_kept_as_a_value() {
    let wire = QueryFilter {
        aggregate_type: Some(String::new()),
        ..QueryFilter::default()
    };
    assert_eq!(Filter::from(wire).aggregate_type.as_deref(), Some(""));
}

#[test]
fn given_each_field_then_the_filter_holds_it() {
    let wire = QueryFilter {
        owners: vec!["carrier:acme".to_owned(), "carrier:swift".to_owned()],
        namespace: Some("quotes".to_owned()),
        schema_types: vec!["quote_received_v1".to_owned()],
        aggregate_type: Some("delivery".to_owned()),
        aggregate_ids: vec!["delivery-1".to_owned(), "delivery-2".to_owned()],
    };
    let filter = Filter::from(wire);
    assert_eq!(
        filter.owners,
        Owners::Only(vec!["carrier:acme".to_owned(), "carrier:swift".to_owned()])
    );
    assert_eq!(filter.namespace.as_deref(), Some("quotes"));
    assert_eq!(filter.schema_types, ["quote_received_v1"]);
    assert_eq!(filter.aggregate_type.as_deref(), Some("delivery"));
    assert_eq!(filter.aggregate_ids, ["delivery-1", "delivery-2"]);
}

#[test]
fn given_the_owner_wildcard_then_it_stays_a_listed_owner() {
    let wire = QueryFilter {
        owners: vec!["*".to_owned()],
        ..QueryFilter::default()
    };
    let filter = Filter::from(wire);
    assert_eq!(
        filter.owners,
        Owners::Only(vec![Owners::WILDCARD.to_owned()])
    );
    assert!(filter.owners.matches("carrier:any"));
}
