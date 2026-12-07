//! The filter contract of `golden/filter_contract.json`, which
//! `golden/gen/main.go` writes from Go's `internal/filtercontract`, read
//! historically and live from the store.

use std::pin::Pin;
use std::time::Duration;

use gotoes::{Delivery, EventParams, EventStore, Filter, Owners, Payload, QueryOptions, Start};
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
#[derive(Deserialize, Clone)]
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

/// The event a streamed case appends last: one its first filter accepts.
/// Go: `filtercontract.Sentinel`.
fn sentinel(case: &Case) -> Fixture {
    let mut sentinel = Fixture {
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

/// How long a live case may take, from the store's start to the sentinel:
/// a notified stream delivers in milliseconds, a polled one within 100 ms.
/// Go's `filterContractWait` is 10 s, headroom for a loaded `-race` host;
/// 2 s is ours, within the run's 30 s.
const LIVE_CASE: Duration = Duration::from_secs(2);

/// The ids a live stream of `case` delivers before its sentinel, on a
/// table of its own holding the contract's fixtures.
async fn streamed(fixtures: &[Fixture], case: &Case, filters: Vec<Filter>) -> Vec<String> {
    let table = ReadTable::new().await;
    for fixture in fixtures {
        append(&table, fixture).await;
    }
    table.store.start().await.expect("the store starts");
    let options = QueryOptions::default()
        .with_delivery(Delivery::Live)
        .with_start(Start::Beginning);
    let mut events = table.store.query_events(filters, options).await;
    let sentinel = sentinel(case);
    append(&table, &sentinel).await;
    ids_before(&mut events, &sentinel.id).await
}

/// The ids `events` delivers before `sentinel`.
async fn ids_before(events: &mut crate::StoreStream, sentinel: &str) -> Vec<String> {
    let mut ids = Vec::new();
    loop {
        let item = std::future::poll_fn(|context| {
            futures_core::Stream::poll_next(Pin::new(&mut *events), context)
        })
        .await;
        let id = item
            .expect("the stream has not ended")
            .unwrap_or_else(|error| panic!("an event before the sentinel (have {ids:?}): {error}"))
            .event
            .metadata
            .id;
        if id == sentinel {
            return ids;
        }
        ids.push(id);
    }
}

// Go: TestFilterContract_GivenAPostgresStore_WhenStreamed_ThenItSelectsTheContractsEventsBeforeTheSentinel
#[tokio::test]
async fn given_the_contracts_fixtures_when_each_case_is_streamed_then_it_selects_its_events_before_the_sentinel()
 {
    let contract: Contract = serde_json::from_str(FILTER_CONTRACT).expect("the contract decodes");
    for case in &contract.cases {
        let filters = case
            .filters
            .iter()
            .map(|filter| Filter::from(filter.clone()))
            .collect();
        let got = tokio::time::timeout(LIVE_CASE, streamed(&contract.fixtures, case, filters))
            .await
            .unwrap_or_else(|_| panic!("case {} reached its sentinel in time", case.name));
        assert_eq!(got, case.want_ids, "case {}", case.name);
    }
}
