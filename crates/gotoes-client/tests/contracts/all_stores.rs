//! Go's tests of every store (`internal/testutil/eventstore_test.go` and
//! `example_migration_test.go`, under `RunWithAllStores`), each run on the
//! memory store and on the client of a server over a memory store: Go's
//! `memory` and `memory-client-server` stores. The PostgreSQL pair is
//! phase E step 9. `TestWaitForSequence`'s client-server form is also slice
//! B4's, in `gotoes-server`'s `tests/reads/read.rs`.

use std::future::poll_fn;
use std::pin::pin;
use std::time::Duration;

use futures_core::Stream;
use gotoes::{
    Delivery, Event, EventParams, EventStore, Filter, Payload, QueryOptions, Seq, Start,
    StoreError, StoreErrorDetail,
};
use gotoes_memorystore::MemoryStore;
use gotoes_testkit::{ManualClock, StoreFactory};
use serde::Serialize;
use serde_json::{Value, json};

use crate::remote::Remote;

/// How long a test waits for one item of a stream. Go's `TestStreaming`
/// reads for at most 2 s; the store is in memory on a loopback socket.
const ITEM_DEADLINE: Duration = Duration::from_secs(2);

/// Go's `TestEvent` and the `RawEventPayload` data of each test, as JSON
/// under the test's schema type.
#[derive(Serialize)]
#[serde(transparent)]
struct TestEvent(Value);

impl Payload for TestEvent {
    const SCHEMA_TYPE: &'static str = "test_event_v1";
}

#[derive(Serialize)]
#[serde(transparent)]
struct OrderCreated(Value);

impl Payload for OrderCreated {
    const SCHEMA_TYPE: &'static str = "order_created_v1";
}

#[derive(Serialize)]
#[serde(transparent)]
struct CustomerCreated(Value);

impl Payload for CustomerCreated {
    const SCHEMA_TYPE: &'static str = "customer_created_v1";
}

#[derive(Serialize)]
#[serde(transparent)]
struct ExampleEvent(Value);

impl Payload for ExampleEvent {
    const SCHEMA_TYPE: &'static str = "example_event_v1";
}

/// Go's `MemoryStoreFactory`: a started memory store.
fn memory() -> MemoryStore<ManualClock> {
    let store = MemoryStore::with_clock(ManualClock::default());
    let started = store.start();
    assert!(started.is_ok(), "a new store starts: {started:?}");
    store
}

/// Go's `MemoryClientServerFactory`: a client of a server over a started
/// memory store.
async fn remote() -> gotoes_client::Client {
    Remote::default().store(ManualClock::default()).await
}

fn test_event(
    id: &str,
    namespace: &str,
    aggregate_id: &str,
    data: Value,
) -> EventParams<TestEvent> {
    EventParams::new("test", aggregate_id, TestEvent(data))
        .with_id(id)
        .with_namespace(namespace)
}

/// Every event a historical query of `store` returns, in order, until the
/// stream ends.
async fn historical<S: EventStore>(store: &S, filters: Vec<Filter>) -> Vec<Event> {
    let mut events = pin!(store.query_events(filters, QueryOptions::default()).await);
    let mut read = Vec::new();
    loop {
        let next = poll_fn(|context| events.as_mut().poll_next(context));
        let item = tokio::time::timeout(ITEM_DEADLINE, next)
            .await
            .expect("an item within the deadline");
        match item {
            Some(Ok(item)) => read.push(item.event),
            Some(Err(error)) => panic!("the query failed: {error}"),
            None => return read,
        }
    }
}

// Go: TestAddEvent (internal/testutil/eventstore_test.go)
async fn two_appends<S: EventStore>(store: &S) {
    let first = store
        .add_event(test_event(
            "test-event-1",
            "test",
            "test-1",
            json!({"message": "hello"}),
        ))
        .await
        .expect("appended");
    let second = store
        .add_event(test_event(
            "test-event-2",
            "test",
            "test-2",
            json!({"message": "world"}),
        ))
        .await
        .expect("appended");
    assert!(second > first, "{second} after {first}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_two_appends_on_every_store_then_the_second_sequence_is_above_the_first() {
    two_appends(&memory()).await;
    two_appends(&remote().await).await;
}

// Go: TestIdempotency (internal/testutil/eventstore_test.go). Go accepts
// either form of the identical retry: success with the first sequence, or
// the typed ErrEventAlreadyExists carrying it.
async fn identical_retry<S: EventStore>(store: &S) {
    let params = || {
        test_event(
            "idempotent-event",
            "test",
            "test-1",
            json!({"message": "idempotent"}),
        )
    };
    let first = store.add_event(params()).await.expect("appended");
    match store.add_event(params()).await {
        Ok(again) => assert_eq!(again, first),
        Err(error) => {
            let Some(StoreErrorDetail::EventAlreadyExists(exists)) = error.detail() else {
                panic!("neither success nor EventAlreadyExists: {error}")
            };
            assert_eq!(exists.seq, Some(first), "{error}");
            assert_eq!(error.existing_seq(), Some(first), "{error}");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_an_identical_retry_on_every_store_then_it_reports_the_first_sequence() {
    identical_retry(&memory()).await;
    identical_retry(&remote().await).await;
}

// Go: TestQueryEvents (internal/testutil/eventstore_test.go)
async fn namespace_query<S: EventStore>(store: &S) {
    for index in 0..5 {
        let id = format!("query-test-{index}");
        let aggregate = format!("test-{index}");
        let params = test_event(&id, "query-test", &aggregate, json!({"index": index}));
        store.add_event(params).await.expect("appended");
    }
    let events = historical(store, vec![Filter::default().with_namespace("query-test")]).await;
    let ids: Vec<&str> = events
        .iter()
        .map(|event| event.metadata.id.as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "query-test-0",
            "query-test-1",
            "query-test-2",
            "query-test-3",
            "query-test-4"
        ]
    );
    for event in &events {
        assert_eq!(event.metadata.namespace, "query-test");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_five_events_of_a_namespace_on_every_store_then_a_query_returns_them_in_order() {
    namespace_query(&memory()).await;
    namespace_query(&remote().await).await;
}

// Go: TestQueryWithFilters (internal/testutil/eventstore_test.go)
async fn aggregate_type_query<S: EventStore>(store: &S) {
    for index in 0..3 {
        let order = format!("order-{index}");
        let params = EventParams::new("order", &order, OrderCreated(json!({})))
            .with_id(&order)
            .with_namespace("filter-test");
        store.add_event(params).await.expect("appended");
        let customer = format!("customer-{index}");
        let params = EventParams::new("customer", &customer, CustomerCreated(json!({})))
            .with_id(&customer)
            .with_namespace("filter-test");
        store.add_event(params).await.expect("appended");
    }
    let filter = Filter::default()
        .with_namespace("filter-test")
        .with_aggregate_type("order");
    let orders = historical(store, vec![filter]).await;
    assert_eq!(orders.len(), 3, "{orders:?}");
    for event in &orders {
        assert_eq!(event.metadata.aggregate_type, "order");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_two_aggregate_types_on_every_store_then_a_filter_returns_only_one() {
    aggregate_type_query(&memory()).await;
    aggregate_type_query(&remote().await).await;
}

// Go: TestWaitForSequence (internal/testutil/eventstore_test.go): a wait for
// an appended sequence returns; a wait for one 1000 later fails within Go's
// 100 ms deadline, by the store's refusal or by the deadline.
async fn waits<S: EventStore>(store: &S) {
    let params = test_event("wait-test", "test", "test-1", json!({}));
    let seq = store.add_event(params).await.expect("appended");
    let returned = tokio::time::timeout(ITEM_DEADLINE, store.wait_for_sequence(seq)).await;
    assert!(matches!(returned, Ok(Ok(()))), "the wait for {seq} returns");
    let later = Seq::try_from(seq.get() + 1000).expect("a sequence");
    let waited =
        tokio::time::timeout(Duration::from_millis(100), store.wait_for_sequence(later)).await;
    assert!(!matches!(waited, Ok(Ok(()))), "the wait for {later} fails");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_an_appended_sequence_on_every_store_then_its_wait_returns_and_a_later_one_fails() {
    waits(&memory()).await;
    waits(&remote().await).await;
}

// Go: TestStreaming (internal/testutil/eventstore_test.go). Go appends 50 ms
// after the open and 10 ms apart, and wants at least one of the three; the
// port wants all three, in order.
async fn streamed<S: EventStore>(store: &S) {
    let filters = vec![Filter::default().with_namespace("streaming-test")];
    let options = QueryOptions::default()
        .with_start(Start::Beginning)
        .with_delivery(Delivery::Live);
    let mut events = pin!(store.query_events(filters, options).await);
    let mut appended: Vec<Seq> = Vec::new();
    for index in 0..3 {
        let id = format!("stream-event-{index}");
        let aggregate = format!("test-{index}");
        let params = test_event(&id, "streaming-test", &aggregate, json!({}));
        appended.push(store.add_event(params).await.expect("appended"));
    }
    let mut read = Vec::new();
    while read.len() < 3 {
        let next = poll_fn(|context| events.as_mut().poll_next(context));
        let item = tokio::time::timeout(ITEM_DEADLINE, next)
            .await
            .expect("an event within the deadline");
        let Some(Ok(item)) = item else {
            panic!("not an event: {item:?}")
        };
        read.push(item.event.metadata.seq);
    }
    assert_eq!(read, appended);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_live_stream_on_every_store_then_events_appended_after_it_opened_are_delivered() {
    streamed(&memory()).await;
    streamed(&remote().await).await;
}

// Go: TestExample_NewStyle (internal/testutil/example_migration_test.go)
async fn example<S: EventStore>(store: &S) {
    let data = json!({"order_id": "order-123", "customer_id": "cust-456", "total": 99.99});
    let params = EventParams::new("order", "order-123", ExampleEvent(data)).with_namespace("test");
    // Go's require.Greater(seq, 0): a `Seq` is 1 or above.
    store.add_event(params).await.expect("appended");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_example_event_on_every_store_then_it_is_appended() {
    example(&memory()).await;
    example(&remote().await).await;
}
