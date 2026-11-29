//! Tests for filter matching. `golden/filter_contract.json` is Go's
//! `internal/filtercontract` table: the fixture events and, for each filter
//! list, the IDs every read path must deliver.

use serde::Deserialize;
use time::macros::datetime;

use super::{Filter, OWNER_WILDCARD, matches_filters};
use crate::{EventMetadata, Origin};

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
            owners: filter.owners.unwrap_or_default(),
            namespace: filter.namespace,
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

fn quote_event() -> EventMetadata {
    EventMetadata {
        seq: 1,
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

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

/// Checks each named filter against the quote event.
fn assert_matches(cases: &[(&str, Filter, bool)]) {
    for (name, filter, expected) in cases {
        assert_eq!(filter.matches(&quote_event()), *expected, "case {name:?}");
    }
}

fn namespace(name: &str) -> Filter {
    Filter {
        namespace: name.to_owned(),
        ..Filter::default()
    }
}

fn schema_types(values: &[&str]) -> Filter {
    Filter {
        schema_types: strings(values),
        ..Filter::default()
    }
}

fn aggregate_type(name: &str) -> Filter {
    Filter {
        aggregate_type: Some(name.to_owned()),
        ..Filter::default()
    }
}

fn aggregate_ids(values: &[&str]) -> Filter {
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
        owners: Vec::new(),
        namespace: "delivery".to_owned(),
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
        owners: strings(values),
        ..Filter::default()
    };
    let cases = [
        ("the event's owner", owners(&["team:demo"]), true),
        ("another owner", owners(&["team:other"]), false),
        ("the wildcard", owners(&[OWNER_WILDCARD]), true),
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
