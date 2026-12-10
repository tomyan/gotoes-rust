//! The tests Go runs on every store. Go: `internal/testutil/eventstore_test.go`
//! and `example_migration_test.go`, under `testutil.RunWithAllStores`
//! (`internal/testutil/harness.go`). Slice B5 ported them in
//! `gotoes-client`'s tests; slice TK2 moved them here, so that
//! every store's tests run them.

use std::future::poll_fn;
use std::sync::Arc;
use std::time::Duration;

use futures_core::Stream;

use gotoes::{
    Delivery, Event, EventParams, EventStore, Filter, QueryOptions, Seq, Start, StoreError,
    StoreErrorDetail,
};
use serde_json::json;

mod payloads;

use payloads::{CustomerCreated, ExampleEvent, OrderCreated, test_event};

use super::support::{Events, append, named, open};
use crate::{ManualClock, StoreFactory, next_within};

/// Go's `TestStreaming` reads for at most 2 s: the deadline of its reading
/// as a whole, and of each read of a historical stream. Go's wait for an
/// appended sequence, and its join of the writer, have no deadline; here
/// they have this one, since every wait has a deadline (`CLAUDE.md`).
const ITEM_DEADLINE: Duration = Duration::from_secs(2);

/// How long Go's `TestStreaming` writer sleeps before its first append,
/// and between appends.
const STREAM_WRITER_START: Duration = Duration::from_millis(50);
const STREAM_WRITER_GAP: Duration = Duration::from_millis(10);

/// How long the wait for a sequence not yet appended may take before it
/// counts as failed: Go's `TestWaitForSequence` sets 100 ms.
const LATER_WAIT: Duration = Duration::from_millis(100);

/// Runs Go's tests of every store, each on a new store from `factory`.
/// Go: the tests of `internal/testutil/eventstore_test.go` and
/// `TestExample_NewStyle`, which Go runs with `testutil.RunWithAllStores`.
///
/// Runs on either flavour of the Tokio runtime: the one case with a writer
/// beside its reader (`TestStreaming`) spawns the writer, which runs while
/// the reader awaits.
///
/// # Panics
///
/// When a store breaks a case; the panic names the case.
pub async fn assert_all_stores<F: StoreFactory>(factory: &F) {
    two_appends(factory).await;
    identical_retry(factory).await;
    namespace_query(factory).await;
    aggregate_type_query(factory).await;
    waits(factory).await;
    streamed(factory).await;
    example(factory).await;
}

/// Every event a historical query of `store` returns, in order, until the
/// stream ends.
async fn historical<S: EventStore>(store: &S, filters: Vec<Filter>) -> Vec<Event> {
    let mut events = open(store, filters, QueryOptions::default()).await;
    let mut read = Vec::new();
    while let Some(item) = next_within(&mut events, ITEM_DEADLINE).await {
        match item {
            Ok(item) => read.push(item.event),
            Err(error) => panic!("the query failed: {error}"),
        }
    }
    read
}

// Go: TestAddEvent (internal/testutil/eventstore_test.go)
pub(super) async fn two_appends<F: StoreFactory>(factory: &F) {
    named("TestAddEvent", async {
        let store = factory.store(ManualClock::default()).await;
        let hello = json!({"message": "hello"});
        let first = append(&store, test_event("test-event-1", "test", "test-1", hello)).await;
        let world = json!({"message": "world"});
        let second = append(&store, test_event("test-event-2", "test", "test-2", world)).await;
        assert!(second > first, "{second} after {first}");
    })
    .await;
}

// Go: TestIdempotency (internal/testutil/eventstore_test.go). Go accepts
// either form of the identical retry: success with the first sequence, or
// the typed ErrEventAlreadyExists carrying it.
pub(super) async fn identical_retry<F: StoreFactory>(factory: &F) {
    named("TestIdempotency", async {
        let store = factory.store(ManualClock::default()).await;
        let params = || {
            let data = json!({"message": "idempotent"});
            test_event("idempotent-event", "test", "test-1", data)
        };
        let first = append(&store, params()).await;
        match store.add_event(params()).await {
            Ok(again) => assert_eq!(again, first, "the retry's sequence"),
            Err(error) => {
                let Some(StoreErrorDetail::EventAlreadyExists(exists)) = error.detail() else {
                    panic!("neither success nor EventAlreadyExists: {error}")
                };
                assert_eq!(exists.seq, Some(first), "{error}");
                assert_eq!(error.existing_seq(), Some(first), "{error}");
            }
        }
    })
    .await;
}

// Go: TestQueryEvents (internal/testutil/eventstore_test.go)
pub(super) async fn namespace_query<F: StoreFactory>(factory: &F) {
    named("TestQueryEvents", async {
        let store = factory.store(ManualClock::default()).await;
        for index in 0..5 {
            let id = format!("query-test-{index}");
            let aggregate = format!("test-{index}");
            let data = json!({"index": index});
            append(&store, test_event(&id, "query-test", &aggregate, data)).await;
        }
        let filter = Filter::default().with_namespace("query-test");
        let events = historical(&store, vec![filter]).await;
        let ids: Vec<&str> = events
            .iter()
            .map(|event| event.metadata.id.as_str())
            .collect();
        let expected = [
            "query-test-0",
            "query-test-1",
            "query-test-2",
            "query-test-3",
            "query-test-4",
        ];
        assert_eq!(ids, expected, "the events read");
        for event in &events {
            assert_eq!(event.metadata.namespace, "query-test");
        }
    })
    .await;
}

// Go: TestQueryWithFilters (internal/testutil/eventstore_test.go)
pub(super) async fn aggregate_type_query<F: StoreFactory>(factory: &F) {
    named("TestQueryWithFilters", async {
        let store = factory.store(ManualClock::default()).await;
        for index in 0..3 {
            let order = format!("order-{index}");
            let params = EventParams::new("order", &order, OrderCreated(json!({})));
            append(&store, params.with_id(&order).with_namespace("filter-test")).await;
            let customer = format!("customer-{index}");
            let params = EventParams::new("customer", &customer, CustomerCreated(json!({})));
            append(
                &store,
                params.with_id(&customer).with_namespace("filter-test"),
            )
            .await;
        }
        let filter = Filter::default()
            .with_namespace("filter-test")
            .with_aggregate_type("order");
        let orders = historical(&store, vec![filter]).await;
        assert_eq!(orders.len(), 3, "{orders:?}");
        for event in &orders {
            assert_eq!(event.metadata.aggregate_type, "order");
        }
    })
    .await;
}

// Go: TestWaitForSequence (internal/testutil/eventstore_test.go): a wait for
// an appended sequence returns; a wait for one 1000 later fails within Go's
// 100 ms deadline, by the store's refusal or by the deadline.
pub(super) async fn waits<F: StoreFactory>(factory: &F) {
    named("TestWaitForSequence", async {
        let store = factory.store(ManualClock::default()).await;
        let seq = append(&store, test_event("wait-test", "test", "test-1", json!({}))).await;
        let returned = tokio::time::timeout(ITEM_DEADLINE, store.wait_for_sequence(seq)).await;
        assert!(matches!(returned, Ok(Ok(()))), "the wait for {seq} returns");
        let later = Seq::try_from(seq.get() + 1000).expect("a sequence");
        let waited = tokio::time::timeout(LATER_WAIT, store.wait_for_sequence(later)).await;
        assert!(!matches!(waited, Ok(Ok(()))), "the wait for {later} fails");
    })
    .await;
}

// Go: TestStreaming (internal/testutil/eventstore_test.go). A writer beside
// the reader appends 50 ms after the open and then 10 ms apart, as Go's
// goroutine does, so that a reader already waiting is woken by an append.
// The reading ends, without failing, at three events, at an error or the
// stream's end, or 2 s after it began, as Go's loop ends on any error of
// Next under its one context; the writer is then joined, within 2 s, and a
// refused append fails the case with its cause, before the stream's error. Go wants at least one of the three; the port wants all
// three, in order.
pub(super) async fn streamed<F: StoreFactory>(factory: &F) {
    named("TestStreaming", async {
        let store = Arc::new(factory.store(ManualClock::default()).await);
        let filters = vec![Filter::default().with_namespace("streaming-test")];
        let options = QueryOptions::default()
            .with_start(Start::Beginning)
            .with_delivery(Delivery::Live);
        let mut events = open(&*store, filters, options).await;
        let writing = tokio::spawn(write_streamed(Arc::clone(&store)));
        let reading_ends = tokio::time::Instant::now() + ITEM_DEADLINE;
        let (read, failed) = read_streamed::<F::Store>(&mut events, reading_ends).await;
        let written = tokio::time::timeout(ITEM_DEADLINE, writing).await;
        let written =
            written.unwrap_or_else(|_| panic!("the writer still runs after {ITEM_DEADLINE:?}"));
        let appended = written.expect("the writer does not panic");
        let appended = appended.unwrap_or_else(|refused| panic!("{refused}"));
        if let Some(error) = failed {
            panic!("the stream failed after {read:?}: {error}");
        }
        assert_eq!(read, appended, "the sequences delivered");
    })
    .await;
}

/// The sequences [`streamed`] reads from `events` until it has three, the
/// stream yields an error or ends, or `reading_ends` passes; and the
/// error's text when one ended it.
async fn read_streamed<S: EventStore>(
    events: &mut Events<S>,
    reading_ends: tokio::time::Instant,
) -> (Vec<Seq>, Option<String>) {
    let mut read = Vec::new();
    while read.len() < 3 {
        let next = poll_fn(|context| events.as_mut().poll_next(context));
        match tokio::time::timeout_at(reading_ends, next).await {
            Ok(Some(Ok(item))) => read.push(item.event.metadata.seq),
            Ok(Some(Err(error))) => return (read, Some(error.to_string())),
            Ok(None) | Err(_) => break,
        }
    }
    (read, None)
}

/// The writer of [`streamed`]: Go's goroutine, which sleeps 50 ms and then
/// appends three events 10 ms apart. The sequences appended, or the first
/// refusal.
async fn write_streamed<S: EventStore>(store: Arc<S>) -> Result<Vec<Seq>, String> {
    tokio::time::sleep(STREAM_WRITER_START).await;
    let mut appended = Vec::new();
    for index in 0..3 {
        let id = format!("stream-event-{index}");
        let aggregate = format!("test-{index}");
        let params = test_event(&id, "streaming-test", &aggregate, json!({}));
        let seq = store.add_event(params).await;
        appended.push(seq.map_err(|error| format!("append {id}: {error}"))?);
        tokio::time::sleep(STREAM_WRITER_GAP).await;
    }
    Ok(appended)
}

// Go: TestExample_NewStyle (internal/testutil/example_migration_test.go)
pub(super) async fn example<F: StoreFactory>(factory: &F) {
    named("TestExample_NewStyle", async {
        let store = factory.store(ManualClock::default()).await;
        let data = json!({"order_id": "order-123", "customer_id": "cust-456", "total": 99.99});
        let params =
            EventParams::new("order", "order-123", ExampleEvent(data)).with_namespace("test");
        // Go's require.Greater(seq, 0): a `Seq` is 1 or above.
        append(&store, params).await;
    })
    .await;
}
