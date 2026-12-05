//! Tests for filter matching. `golden/filter_contract.json` is Go's
//! `internal/filtercontract` table: the fixture events and, for each filter
//! list, the IDs every read path must deliver.

use serde::Deserialize;
use time::macros::datetime;

use super::{Filter, Owners, matches_filters};
use crate::{EventMetadata, Origin, Seq};

const GOLDEN: &str = include_str!("../../../../golden/filter_contract.json");

#[derive(Deserialize)]
struct Contract {
    fixtures: Vec<EventMetadata>,
    cases: Vec<ContractCase>,
}

#[derive(Deserialize)]
struct ContractCase {
    name: String,
    filters: Vec<ContractFilter>,
    want_ids: Vec<String>,
}

/// A Go `Filter` as `golden/gen/main.go` writes it: a nil slice is `null`.
#[derive(Deserialize)]
struct ContractFilter {
    owners: Option<Vec<String>>,
    namespace: String,
    schema_types: Option<Vec<String>>,
    aggregate_type: Option<String>,
    aggregate_ids: Option<Vec<String>>,
}

impl From<ContractFilter> for Filter {
    fn from(filter: ContractFilter) -> Self {
        Self {
            owners: go_owners(filter.owners.unwrap_or_default()),
            namespace: Some(filter.namespace).filter(|namespace| !namespace.is_empty()),
            schema_types: filter.schema_types.unwrap_or_default(),
            aggregate_type: filter.aggregate_type,
            aggregate_ids: filter.aggregate_ids.unwrap_or_default(),
        }
    }
}

// Go: internal/store/filter_match_test.go,
// TestMatchesFilters_GivenTheFilterContract_WhenEachFixtureIsTested_ThenItSelectsTheContractsEvents.
#[test]
fn given_the_filter_contract_when_each_fixture_is_tested_then_it_selects_the_contracts_events() {
    let contract: Contract = serde_json::from_str(GOLDEN).expect("the contract decodes");
    assert_eq!(
        contract.fixtures.len(),
        5,
        "the fixtures internal/filtercontract defines"
    );
    assert_eq!(
        contract.cases.len(),
        15,
        "the cases internal/filtercontract defines"
    );
    for case in contract.cases {
        let filters: Vec<Filter> = case.filters.into_iter().map(Filter::from).collect();
        let selected: Vec<&str> = contract
            .fixtures
            .iter()
            .filter(|fixture| matches_filters(fixture, &filters))
            .map(|fixture| fixture.id.as_str())
            .collect();
        assert_eq!(selected, case.want_ids, "case {:?}", case.name);
    }
}

pub(super) fn quote_event() -> EventMetadata {
    EventMetadata {
        seq: Seq::try_from(1).expect("1 is a sequence"),
        id: "test-1".to_owned(),
        owner: "team:demo".to_owned(),
        created: datetime!(2026-10-11 0:00 UTC),
        schema_type: "quote_received_v1".to_owned(),
        aggregate_type: "quote".to_owned(),
        aggregate_id: "quote-123".to_owned(),
        namespace: "delivery".to_owned(),
        erasure: None,
        origin: Origin::default(),
    }
}

/// The owners of a Go filter's list, as Go reads it: an empty list is
/// every owner.
pub(super) fn go_owners(owners: Vec<String>) -> Owners {
    if owners.is_empty() {
        Owners::Any
    } else {
        Owners::Only(owners)
    }
}

/// `Owners::Only` holding `values`.
pub(super) fn only(values: &[&str]) -> Owners {
    Owners::Only(strings(values))
}

pub(super) fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

/// Checks each named filter against the quote event.
pub(super) fn assert_matches(cases: &[(&str, Filter, bool)]) {
    for (name, filter, expected) in cases {
        assert_eq!(filter.matches(&quote_event()), *expected, "case {name:?}");
    }
}

pub(super) fn namespace(name: &str) -> Filter {
    Filter {
        namespace: Some(name.to_owned()),
        ..Filter::default()
    }
}

pub(super) fn schema_types(values: &[&str]) -> Filter {
    Filter {
        schema_types: strings(values),
        ..Filter::default()
    }
}

pub(super) fn aggregate_type(name: &str) -> Filter {
    Filter {
        aggregate_type: Some(name.to_owned()),
        ..Filter::default()
    }
}

pub(super) fn aggregate_ids(values: &[&str]) -> Filter {
    Filter {
        aggregate_ids: strings(values),
        ..Filter::default()
    }
}

// The next five tests are the cases of Go's
// internal/store/filter_match_cases_test.go, TestMatchesFilter_GivenOneFilter,
// under the Go case names.
#[test]
fn given_an_empty_filter_or_a_namespace_when_matched_then_the_namespace_decides() {
    assert_matches(&[
        ("Empty filter matches all", Filter::default(), true),
        ("Namespace match", namespace("delivery"), true),
        ("Namespace mismatch", namespace("billing"), false),
    ]);
}

#[test]
fn given_schema_types_when_matched_then_the_events_must_be_listed() {
    assert_matches(&[
        (
            "Schema type match",
            schema_types(&["quote_received_v1", "quote_accepted_v1"]),
            true,
        ),
        (
            "Schema type mismatch",
            schema_types(&["invoice_paid_v1"]),
            false,
        ),
    ]);
}

#[test]
fn given_an_aggregate_type_when_matched_then_it_must_equal_the_events() {
    assert_matches(&[
        ("Aggregate type match", aggregate_type("quote"), true),
        ("Aggregate type mismatch", aggregate_type("invoice"), false),
    ]);
}

#[test]
fn given_aggregate_ids_when_matched_then_the_events_must_be_listed() {
    assert_matches(&[
        (
            "Aggregate ID match",
            aggregate_ids(&["quote-123", "quote-456"]),
            true,
        ),
        (
            "Aggregate ID mismatch",
            aggregate_ids(&["quote-456", "quote-789"]),
            false,
        ),
    ]);
}

#[test]
fn given_several_fields_in_one_filter_when_matched_then_all_must_match() {
    let all_match = Filter {
        owners: Owners::Any,
        namespace: Some("delivery".to_owned()),
        schema_types: strings(&["quote_received_v1"]),
        aggregate_type: Some("quote".to_owned()),
        aggregate_ids: strings(&["quote-123"]),
    };
    let schema_type_differs = Filter {
        schema_types: strings(&["invoice_paid_v1"]),
        ..all_match.clone()
    };
    assert_matches(&[
        ("Combined filter all match (AND logic)", all_match, true),
        (
            "Combined filter partial match (AND logic)",
            schema_type_differs,
            false,
        ),
    ]);
}

// Go: internal/store/filter_match_cases_test.go, TestMatchesFilters_GivenSeveralFilters.
#[test]
fn given_several_filters_when_matched_then_any_one_matching_is_enough() {
    let cases = [
        ("No filters matches all", vec![], true),
        ("Single filter match", vec![namespace("delivery")], true),
        (
            "Multiple filters, first matches (OR logic)",
            vec![namespace("delivery"), namespace("billing")],
            true,
        ),
        (
            "Multiple filters, second matches (OR logic)",
            vec![namespace("billing"), schema_types(&["quote_received_v1"])],
            true,
        ),
        (
            "Multiple filters, none match",
            vec![namespace("billing"), aggregate_type("invoice")],
            false,
        ),
    ];
    for (name, filters, expected) in cases {
        assert_eq!(
            matches_filters(&quote_event(), &filters),
            expected,
            "case {name:?}"
        );
    }
}

#[test]
fn given_owners_when_matched_then_the_wildcard_or_a_listed_owner_matches() {
    let owners = |values: &[&str]| Filter {
        owners: only(values),
        ..Filter::default()
    };
    let cases = [
        ("the event's owner", owners(&["team:demo"]), true),
        ("another owner", owners(&["team:other"]), false),
        ("the wildcard", owners(&[Owners::WILDCARD]), true),
        (
            "another owner and the wildcard",
            owners(&["team:other", "*"]),
            true,
        ),
        (
            "the event's owner among others",
            owners(&["team:other", "team:demo"]),
            true,
        ),
    ];
    for (name, filter, expected) in cases {
        assert_eq!(filter.matches(&quote_event()), expected, "case {name:?}");
    }
}

/// A filter with every field set to the quote event's own values.
fn exact_filter() -> Filter {
    Filter {
        owners: only(&["team:demo"]),
        namespace: Some("delivery".to_owned()),
        schema_types: strings(&["quote_received_v1"]),
        aggregate_type: Some("quote".to_owned()),
        aggregate_ids: strings(&["quote-123"]),
    }
}

pub(super) fn owners(values: &[&str]) -> Filter {
    Filter {
        owners: go_owners(strings(values)),
        ..Filter::default()
    }
}

/// The exact filter with one change.
fn exact_but(change: impl FnOnce(&mut Filter)) -> Filter {
    let mut filter = exact_filter();
    change(&mut filter);
    filter
}

#[test]
fn given_every_field_set_when_one_field_alone_differs_then_the_filter_does_not_match() {
    assert_matches(&[
        ("every field equal", exact_filter(), true),
        (
            "owner differs",
            exact_but(|f| f.owners = only(&["team:other"])),
            false,
        ),
        (
            "namespace differs",
            exact_but(|f| f.namespace = Some("billing".to_owned())),
            false,
        ),
        (
            "schema type differs",
            exact_but(|f| f.schema_types = strings(&["invoice_paid_v1"])),
            false,
        ),
        (
            "aggregate type differs",
            exact_but(|f| f.aggregate_type = Some("invoice".to_owned())),
            false,
        ),
        (
            "aggregate ID differs",
            exact_but(|f| f.aggregate_ids = strings(&["quote-456"])),
            false,
        ),
    ]);
}

#[test]
fn given_a_value_that_is_a_prefix_of_the_events_then_it_does_not_match() {
    assert_matches(&[
        ("owner prefix", owners(&["team:dem"]), false),
        ("namespace prefix", namespace("deliver"), false),
        (
            "schema type prefix",
            schema_types(&["quote_received"]),
            false,
        ),
        ("aggregate type prefix", aggregate_type("quot"), false),
        ("aggregate ID prefix", aggregate_ids(&["quote-12"]), false),
    ]);
}

#[test]
fn given_a_value_that_differs_only_in_case_then_it_does_not_match() {
    assert_matches(&[
        ("owner", owners(&["Team:Demo"]), false),
        ("namespace", namespace("Delivery"), false),
        ("schema type", schema_types(&["Quote_Received_V1"]), false),
        ("aggregate type", aggregate_type("Quote"), false),
        ("aggregate ID", aggregate_ids(&["QUOTE-123"]), false),
    ]);
}

#[test]
fn given_an_owner_that_contains_the_wildcard_character_then_it_is_not_the_wildcard() {
    assert_matches(&[
        ("team:*", owners(&["team:*"]), false),
        ("**", owners(&["**"]), false),
    ]);
}

#[test]
fn given_an_empty_aggregate_type_that_is_set_then_only_an_empty_aggregate_type_matches() {
    let empty = aggregate_type("");
    assert!(
        !empty.matches(&quote_event()),
        "an empty type that is set must not match \"quote\""
    );
    let untyped = EventMetadata {
        aggregate_type: String::new(),
        ..quote_event()
    };
    assert!(
        empty.matches(&untyped),
        "an empty type that is set must match an empty type"
    );
}

#[test]
fn given_three_filters_when_only_the_last_matches_then_the_event_is_selected() {
    let filters = [
        namespace("billing"),
        aggregate_type("invoice"),
        aggregate_ids(&["quote-123"]),
    ];
    assert!(matches_filters(&quote_event(), &filters));
    assert!(!matches_filters(&quote_event(), &filters[..2]));
}

#[test]
fn given_the_matching_value_as_the_third_of_a_list_then_the_filter_matches() {
    assert_matches(&[
        ("owners", owners(&["team:a", "team:b", "team:demo"]), true),
        (
            "aggregate IDs",
            aggregate_ids(&["quote-1", "quote-2", "quote-123"]),
            true,
        ),
        (
            "schema types",
            schema_types(&["a_v1", "b_v1", "quote_received_v1"]),
            true,
        ),
        (
            "the wildcard between two owners",
            owners(&["team:a", "*", "team:b"]),
            true,
        ),
    ]);
}

#[test]
fn given_an_event_with_an_empty_field_then_a_filter_naming_a_value_does_not_match() {
    let cases = [
        (
            "owner",
            EventMetadata {
                owner: String::new(),
                ..quote_event()
            },
            owners(&["team:demo"]),
        ),
        (
            "namespace",
            EventMetadata {
                namespace: String::new(),
                ..quote_event()
            },
            namespace("delivery"),
        ),
        (
            "aggregate ID",
            EventMetadata {
                aggregate_id: String::new(),
                ..quote_event()
            },
            aggregate_ids(&["quote-123"]),
        ),
        (
            "schema type",
            EventMetadata {
                schema_type: String::new(),
                ..quote_event()
            },
            schema_types(&["quote_received_v1"]),
        ),
    ];
    for (name, event, filter) in cases {
        assert!(
            !filter.matches(&event),
            "an empty {name} must not match a named value"
        );
    }
}

#[test]
fn given_a_value_with_white_space_around_it_then_it_does_not_match() {
    assert_matches(&[
        ("owner", owners(&[" team:demo "]), false),
        ("namespace", namespace(" delivery"), false),
        ("schema type", schema_types(&["quote_received_v1 "]), false),
        ("aggregate type", aggregate_type(" quote "), false),
        ("aggregate ID", aggregate_ids(&["\tquote-123"]), false),
    ]);
}

#[test]
fn given_a_value_that_is_a_suffix_of_the_events_or_empty_then_it_does_not_match() {
    assert_matches(&[
        ("owner suffix", owners(&["demo"]), false),
        ("empty owner", owners(&[""]), false),
        ("namespace suffix", namespace("very"), false),
        ("schema type suffix", schema_types(&["received_v1"]), false),
        ("empty schema type", schema_types(&[""]), false),
        ("aggregate type suffix", aggregate_type("uote"), false),
        ("aggregate ID suffix", aggregate_ids(&["123"]), false),
        ("empty aggregate ID", aggregate_ids(&[""]), false),
    ]);
}

#[test]
fn given_the_wildcard_character_in_a_field_other_than_owners_then_it_is_an_ordinary_value() {
    assert_matches(&[
        ("namespace", namespace("*"), false),
        ("schema types", schema_types(&["*"]), false),
        ("aggregate type", aggregate_type("*"), false),
        ("aggregate IDs", aggregate_ids(&["*"]), false),
    ]);
}
