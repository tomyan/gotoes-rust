//! Historical reads with filters, reads by sequence, and what an expiry
//! hides. Go: `memorystore/store_extended_test.go`,
//! `memorystore/filter_contract_test.go`, `memorystore/get_by_seq_test.go`,
//! `memorystore/from_primary_test.go`, and `RunTimeErasureContract`
//! (`internal/testutil/time_erasure_contract.go`).

use gotoes::{
    Delivery, ErasureConfig, EventParams, Filter, HistoricalRead, Owners, Payload, QueryOptions,
    Seq, StoreError, StoreErrorKind,
};
use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime, UtcOffset};

use crate::fixture_tests::{QuoteRevised, all_events, ids, quote, quote_received, seq};
use crate::{Error, MemoryStore};

const FILTER_CONTRACT: &str = include_str!("../../../../golden/filter_contract.json");

/// A historical read with no start, from the beginning.
fn history() -> QueryOptions {
    QueryOptions::default()
}

/// Go's two events of `TestStore_EventMatchesSingleFilter`, and their
/// sequences.
fn two_events() -> (MemoryStore, Seq, Seq) {
    let store = MemoryStore::new();
    let first = store
        .add_event(
            EventParams::new("order", "order-123", quote_received("acme", "12.50"))
                .with_namespace("namespace1"),
        )
        .expect("appended");
    let second = store
        .add_event(
            EventParams::new(
                "user",
                "user-456",
                QuoteRevised {
                    carrier: "swift".to_owned(),
                    price: "42".to_owned(),
                },
            )
            .with_namespace("namespace2"),
        )
        .expect("appended");
    (store, first, second)
}

/// A case: its name, a filter, the sequence it is tested on, and whether
/// the read returns that event.
type FilterCase = (&'static str, Filter, Seq, bool);

/// Go's cases of a namespace and of schema types.
fn namespace_and_schema_cases(first: Seq, second: Seq) -> [FilterCase; 4] {
    [
        (
            "namespace",
            Filter::default().with_namespace("namespace1"),
            first,
            true,
        ),
        (
            "namespace, no match",
            Filter::default().with_namespace("namespace2"),
            first,
            false,
        ),
        (
            "schema type",
            Filter::default().with_schema_types(["quote_received_v1"]),
            first,
            true,
        ),
        (
            "schema types",
            Filter::default().with_schema_types(["quote_revised_v1", "quote_received_v1"]),
            second,
            true,
        ),
    ]
}

/// Go's cases of the aggregate, and of several fields at once.
fn aggregate_cases(first: Seq) -> [FilterCase; 5] {
    [
        (
            "aggregate type",
            Filter::default().with_aggregate_type("order"),
            first,
            true,
        ),
        (
            "aggregate IDs",
            Filter::default().with_aggregate_ids(["order-123", "order-456"]),
            first,
            true,
        ),
        (
            "aggregate IDs, no match",
            Filter::default().with_aggregate_ids(["order-789"]),
            first,
            false,
        ),
        (
            "all must match",
            Filter::default()
                .with_namespace("namespace1")
                .with_aggregate_type("order")
                .with_aggregate_ids(["order-123"]),
            first,
            true,
        ),
        (
            "one does not match",
            Filter::default()
                .with_namespace("namespace1")
                .with_aggregate_type("user"),
            first,
            false,
        ),
    ]
}

// Go: TestStore_EventMatchesSingleFilter (memorystore/store_extended_test.go)
#[test]
fn given_two_events_when_read_with_each_filter_then_the_filter_decides_which_is_returned() {
    let (store, first, second) = two_events();
    let cases = namespace_and_schema_cases(first, second)
        .into_iter()
        .chain(aggregate_cases(first));
    for (name, filter, sequence, matches) in cases {
        let events = store.query_events(&[filter], &history()).expect("read");
        let found = events.iter().any(|event| event.metadata.seq == sequence);
        assert_eq!(found, matches, "case {name}");
    }
}

// Go: TestQueryEvents_MultipleFilters (memorystore/store_extended_test.go)
#[test]
fn given_two_filters_when_read_then_events_either_accepts_are_returned_in_order() {
    let store = MemoryStore::new();
    for (namespace, id) in [("ns1", "id1"), ("ns2", "id2"), ("ns3", "id3")] {
        store
            .add_event(
                EventParams::new("type", id, quote_received("acme", "1"))
                    .with_namespace(namespace)
                    .with_id(id),
            )
            .expect("appended");
    }

    let events = store
        .query_events(
            &[
                Filter::default().with_namespace("ns1"),
                Filter::default().with_namespace("ns2"),
            ],
            &history(),
        )
        .expect("read");

    assert_eq!(ids(&events), ["id1", "id2"]);
}

#[derive(Deserialize)]
struct Contract {
    fixtures: Vec<ContractFixture>,
    cases: Vec<ContractCase>,
}

#[derive(Deserialize)]
struct ContractFixture {
    id: String,
    owner: String,
    schema_type: String,
    aggregate_type: String,
    aggregate_id: String,
    namespace: String,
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
struct Alpha {}

impl Payload for Alpha {
    const SCHEMA_TYPE: &'static str = "filter_contract_alpha_v1";
}

#[derive(Serialize)]
struct Beta {}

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

fn append_fixture(store: &MemoryStore, fixture: &ContractFixture) {
    let appended = match fixture.schema_type.as_str() {
        Alpha::SCHEMA_TYPE => store.add_event(fixture_params(fixture, Alpha {})),
        Beta::SCHEMA_TYPE => store.add_event(fixture_params(fixture, Beta {})),
        other => panic!("a schema type the contract does not use: {other}"),
    };
    appended.expect("appended");
}

// Go: TestFilterContract_GivenAMemoryStore_WhenQueriedHistorically_ThenItSelectsTheContractsEvents
// (memorystore/filter_contract_test.go), against golden/filter_contract.json
#[test]
fn given_the_filter_contract_when_each_case_is_read_historically_then_it_returns_the_contracts_events()
 {
    let contract: Contract = serde_json::from_str(FILTER_CONTRACT).expect("the contract decodes");
    assert_eq!(
        contract.cases.len(),
        15,
        "the cases internal/filtercontract defines"
    );
    let store = MemoryStore::new();
    for fixture in &contract.fixtures {
        append_fixture(&store, fixture);
    }

    for case in contract.cases {
        let filters: Vec<Filter> = case.filters.into_iter().map(Filter::from).collect();
        let events = store.query_events(&filters, &history()).expect("read");
        assert_eq!(ids(&events), case.want_ids, "case {:?}", case.name);
    }
}

// Go: TestFromPrimary_GivenAHistoricalQuery_ThenItReadsAsWithout (memorystore/from_primary_test.go)
#[test]
fn given_a_read_from_the_primary_then_it_reads_as_without() {
    let store = MemoryStore::new();
    store.add_event(quote("quote-1", "acme")).expect("appended");
    let from_primary = history().with_delivery(Delivery::Historical(
        HistoricalRead::default().with_from_primary(true),
    ));

    let events = store.query_events(&[], &from_primary).expect("read");

    assert_eq!(ids(&events), ["quote-1"]);
}

#[test]
fn given_a_live_query_then_it_is_refused_as_the_store_is_not_started() {
    let store = MemoryStore::new();
    store.add_event(quote("quote-1", "acme")).expect("appended");

    let refused = store
        .query_events(&[], &history().with_delivery(Delivery::Live))
        .expect_err("refused");

    assert_eq!(refused, Error::StoreNotStarted);
    assert_eq!(refused.kind(), StoreErrorKind::StoreNotStarted);
    assert_eq!(refused.to_string(), "store not started");
}

#[test]
fn given_a_read_then_each_event_returned_is_a_copy_the_store_does_not_share() {
    let store = MemoryStore::new();
    store.add_event(quote("quote-1", "acme")).expect("appended");

    let mut events = all_events(&store);
    events[0].metadata.id = "changed".to_owned();

    assert_eq!(ids(&all_events(&store)), ["quote-1"]);
}

// Go: TestGetEventBySeq_GivenAStoredEvent_WhenReadBySequence_ThenReturnsIt (memorystore/get_by_seq_test.go)
#[test]
fn given_a_stored_event_when_read_by_sequence_then_it_is_returned() {
    let store = MemoryStore::new();
    store.add_event(quote("first", "acme")).expect("appended");
    let second = store
        .add_event(quote("stored-event", "swift"))
        .expect("appended");
    store.add_event(quote("third", "acme")).expect("appended");

    let stored = store.event_by_seq(second).expect("stored");

    assert_eq!(stored.metadata.seq, second);
    assert_eq!(stored.metadata.id, "stored-event");
    assert_eq!(stored.data.get(), r#"{"carrier":"swift","price":"12.50"}"#);
}

// Go: TestGetEventBySeq_GivenAMissingSequence_WhenRead_ThenReturnsTypedNotFound (memorystore/get_by_seq_test.go)
#[test]
fn given_a_missing_sequence_when_read_then_it_is_not_found() {
    let store = MemoryStore::new();
    store.add_event(quote("first", "acme")).expect("appended");

    let missing = store.event_by_seq(seq(42)).expect_err("missing");

    assert_eq!(missing, Error::EventNotFound { seq: seq(42) });
    assert_eq!(missing.kind(), StoreErrorKind::EventNotFound);
    assert_eq!(missing.to_string(), "event with sequence 42 not found");
}

fn expiring(
    id: &str,
    expires_at: OffsetDateTime,
) -> EventParams<crate::fixture_tests::QuoteReceived> {
    quote(id, "acme").with_erasure(ErasureConfig {
        expires_at: Some(expires_at),
    })
}

// Go: TestGetEventBySeq_GivenAnExpiredEvent_WhenRead_ThenReturnsTypedNotFound (memorystore/get_by_seq_test.go)
#[test]
fn given_an_expired_event_when_read_by_sequence_then_it_is_not_found() {
    let store = MemoryStore::new();
    let expired = store
        .add_event(expiring(
            "expired-event",
            OffsetDateTime::now_utc() - Duration::minutes(1),
        ))
        .expect("appended");

    assert_eq!(
        store.event_by_seq(expired).map(|event| event.metadata.seq),
        Err(Error::EventNotFound { seq: expired })
    );
}

// Go: RunTimeErasureContract, "Given an expired event expressed in a non-UTC location when read
// then it is hidden by sequence and query" (internal/testutil/time_erasure_contract.go)
#[test]
fn given_an_expired_event_written_in_another_zone_when_read_then_it_is_hidden_by_sequence_and_query()
 {
    let store = MemoryStore::new();
    let expires_at = (OffsetDateTime::now_utc() - Duration::minutes(1))
        .to_offset(UtcOffset::from_hms(9, 0, 0).expect("an offset"));
    let seq = store
        .add_event(expiring("expired-non-UTC", expires_at))
        .expect("appended");

    assert_eq!(
        store.event_by_seq(seq).map(|event| event.metadata.seq),
        Err(Error::EventNotFound { seq })
    );
    assert!(all_events(&store).is_empty());
}

#[test]
fn given_an_event_expiring_later_when_read_then_it_is_returned_by_sequence_and_query() {
    let store = MemoryStore::new();
    let seq = store
        .add_event(expiring(
            "later",
            OffsetDateTime::now_utc() + Duration::minutes(1),
        ))
        .expect("appended");

    assert_eq!(
        store.event_by_seq(seq).map(|event| event.metadata.seq),
        Ok(seq)
    );
    assert_eq!(ids(&all_events(&store)), ["later"]);
}
