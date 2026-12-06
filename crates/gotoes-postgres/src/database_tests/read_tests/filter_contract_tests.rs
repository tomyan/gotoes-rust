//! The filter contract of `golden/filter_contract.json`, which
//! `golden/gen/main.go` writes from Go's `internal/filtercontract`, read
//! historically from the store.

use gotoes::{EventParams, Filter, Owners, Payload, QueryOptions};
use serde::{Deserialize, Serialize};

use super::ReadTable;

const FILTER_CONTRACT: &str = include_str!("../../../../../golden/filter_contract.json");

#[derive(Deserialize)]
struct Contract {
    fixtures: Vec<Fixture>,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Fixture {
    id: String,
    owner: String,
    schema_type: String,
    aggregate_type: String,
    aggregate_id: String,
    namespace: String,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    filters: Vec<GoFilter>,
    want_ids: Vec<String>,
}

/// A Go `Filter` as the generator writes it: a nil slice is `null`, and
/// an empty namespace is none.
#[derive(Deserialize)]
struct GoFilter {
    owners: Option<Vec<String>>,
    namespace: String,
    schema_types: Option<Vec<String>>,
    aggregate_type: Option<String>,
    aggregate_ids: Option<Vec<String>>,
}

impl From<GoFilter> for Filter {
    /// Go's reading of a filter: no owners is every owner, an empty
    /// namespace is none.
    fn from(filter: GoFilter) -> Self {
        let owners = filter.owners.unwrap_or_default();
        let owners = if owners.is_empty() {
            Owners::Any
        } else {
            Owners::Only(owners)
        };
        let mut converted = Self::default()
            .with_owners(owners)
            .with_schema_types(filter.schema_types.unwrap_or_default())
            .with_aggregate_ids(filter.aggregate_ids.unwrap_or_default());
        if !filter.namespace.is_empty() {
            converted = converted.with_namespace(filter.namespace);
        }
        if let Some(aggregate_type) = filter.aggregate_type {
            converted = converted.with_aggregate_type(aggregate_type);
        }
        converted
    }
}

#[derive(Serialize)]
struct Alpha {}

impl Payload for Alpha {
    const SCHEMA_TYPE: &'static str = "filter_contract_alpha_v1";
}

#[derive(Serialize)]
struct Beta {}

impl Payload for Beta {
    const SCHEMA_TYPE: &'static str = "filter_contract_beta_v1";
}

fn params<P>(fixture: &Fixture, payload: P) -> EventParams<P> {
    EventParams::new(
        fixture.aggregate_type.clone(),
        fixture.aggregate_id.clone(),
        payload,
    )
    .with_owner(fixture.owner.clone())
    .with_namespace(fixture.namespace.clone())
    .with_id(fixture.id.clone())
}

async fn append(table: &ReadTable, fixture: &Fixture) {
    let appended = match fixture.schema_type.as_str() {
        Alpha::SCHEMA_TYPE => table.store.add_event(params(fixture, Alpha {})).await,
        Beta::SCHEMA_TYPE => table.store.add_event(params(fixture, Beta {})).await,
        other => panic!("a schema type the contract does not use: {other}"),
    };
    appended.expect("appended");
}

// Go: TestFilterContract_GivenAPostgresStore_WhenQueriedHistorically_ThenItSelectsTheContractsEvents
#[tokio::test]
async fn given_the_contracts_fixtures_when_each_case_is_read_historically_then_it_selects_its_events()
 {
    let contract: Contract = serde_json::from_str(FILTER_CONTRACT).expect("the contract decodes");
    assert_eq!(
        contract.cases.len(),
        15,
        "the cases internal/filtercontract defines"
    );
    let table = ReadTable::new().await;
    for fixture in &contract.fixtures {
        append(&table, fixture).await;
    }
    for case in contract.cases {
        let filters = case.filters.into_iter().map(Filter::from).collect();
        let got = table.ids(filters, QueryOptions::default()).await;
        assert_eq!(got, case.want_ids, "case {}", case.name);
    }
}
