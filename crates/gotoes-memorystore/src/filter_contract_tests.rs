//! The filter contract of `golden/filter_contract.json`, which
//! `golden/gen/main.go` writes from Go's `internal/filtercontract`: its
//! fixtures, its cases, and how a fixture is appended. Go:
//! `memorystore/filter_contract_test.go` reads it historically and
//! streamed.

use gotoes::{Clock, EventParams, Filter, Owners, Payload};
use serde::{Deserialize, Serialize};

use crate::MemoryStore;
use crate::fixture_tests::Blocking;

const FILTER_CONTRACT: &str = include_str!("../../../golden/filter_contract.json");

/// The contract, decoded, with the fifteen cases Go defines.
pub(crate) fn filter_contract() -> Contract {
    let contract: Contract = serde_json::from_str(FILTER_CONTRACT).expect("the contract decodes");
    assert_eq!(
        contract.cases.len(),
        15,
        "the cases internal/filtercontract defines"
    );
    contract
}

#[derive(Deserialize)]
pub(crate) struct Contract {
    pub(crate) fixtures: Vec<ContractFixture>,
    pub(crate) cases: Vec<ContractCase>,
}

#[derive(Deserialize)]
pub(crate) struct ContractFixture {
    pub(crate) id: String,
    pub(crate) owner: String,
    pub(crate) schema_type: String,
    pub(crate) aggregate_type: String,
    pub(crate) aggregate_id: String,
    pub(crate) namespace: String,
}

#[derive(Deserialize)]
pub(crate) struct ContractCase {
    pub(crate) name: String,
    pub(crate) filters: Vec<ContractFilter>,
    pub(crate) want_ids: Vec<String>,
}

/// A Go `Filter` as `golden/gen/main.go` writes it: a nil slice is `null`.
#[derive(Clone, Deserialize)]
pub(crate) struct ContractFilter {
    pub(crate) owners: Option<Vec<String>>,
    pub(crate) namespace: String,
    pub(crate) schema_types: Option<Vec<String>>,
    pub(crate) aggregate_type: Option<String>,
    pub(crate) aggregate_ids: Option<Vec<String>>,
}

impl From<ContractFilter> for Filter {
    /// Go's reading of a filter: an empty owner list is every owner.
    fn from(filter: ContractFilter) -> Self {
        let owners = filter.owners.unwrap_or_default();
        let mut converted = Filter::default()
            .with_owners(if owners.is_empty() {
                Owners::Any
            } else {
                Owners::Only(owners)
            })
            .with_namespace(filter.namespace)
            .with_schema_types(filter.schema_types.unwrap_or_default())
            .with_aggregate_ids(filter.aggregate_ids.unwrap_or_default());
        if let Some(aggregate_type) = filter.aggregate_type {
            converted = converted.with_aggregate_type(aggregate_type);
        }
        converted
    }
}

/// The fixtures' two payload types.
#[derive(Serialize)]
pub(crate) struct Alpha {}

impl Payload for Alpha {
    const SCHEMA_TYPE: &'static str = "filter_contract_alpha_v1";
}

#[derive(Serialize)]
pub(crate) struct Beta {}

impl Payload for Beta {
    const SCHEMA_TYPE: &'static str = "filter_contract_beta_v1";
}

/// The parameters of `fixture` with `payload`.
fn fixture_params<P>(fixture: &ContractFixture, payload: P) -> EventParams<P> {
    EventParams::new(
        fixture.aggregate_type.clone(),
        fixture.aggregate_id.clone(),
        payload,
    )
    .with_owner(fixture.owner.clone())
    .with_namespace(fixture.namespace.clone())
    .with_id(fixture.id.clone())
}

pub(crate) fn append_fixture<C: Clock + 'static>(
    store: &MemoryStore<C>,
    fixture: &ContractFixture,
) {
    let appended = match fixture.schema_type.as_str() {
        Alpha::SCHEMA_TYPE => store.add_event_now(fixture_params(fixture, Alpha {})),
        Beta::SCHEMA_TYPE => store.add_event_now(fixture_params(fixture, Beta {})),
        other => panic!("a schema type the contract does not use: {other}"),
    };
    appended.expect("appended");
}

/// The event a streamed case appends last: one its first filter accepts.
/// Go: `filtercontract.Sentinel`.
pub(crate) fn sentinel(case: &ContractCase) -> ContractFixture {
    let mut sentinel = ContractFixture {
        id: "sentinel".to_owned(),
        owner: "sentinel-owner".to_owned(),
        namespace: "sentinel-namespace".to_owned(),
        aggregate_type: "sentinel".to_owned(),
        aggregate_id: "sentinel-1".to_owned(),
        schema_type: Alpha::SCHEMA_TYPE.to_owned(),
    };
    let Some(filter) = case.filters.first() else {
        return sentinel;
    };
    if let Some(owner) = filter.owners.iter().flatten().find(|owner| *owner != "*") {
        sentinel.owner.clone_from(owner);
    }
    if !filter.namespace.is_empty() {
        sentinel.namespace.clone_from(&filter.namespace);
    }
    if let Some(aggregate_type) = &filter.aggregate_type {
        sentinel.aggregate_type.clone_from(aggregate_type);
    }
    if let Some(aggregate_id) = filter.aggregate_ids.iter().flatten().next() {
        sentinel.aggregate_id.clone_from(aggregate_id);
    }
    if let Some(schema_type) = filter.schema_types.iter().flatten().next() {
        sentinel.schema_type.clone_from(schema_type);
    }
    sentinel
}
