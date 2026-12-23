//! The tests Go runs on every store. Go: `internal/testutil/eventstore_test.go`
//! and `example_migration_test.go`, under `testutil.RunWithAllStores`
//! (`internal/testutil/harness.go`). Slice B5 ported them in
//! `gotoes-client`'s tests; slice TK2 moved them here, so that
//! every store's tests run them.

use std::time::Duration;

use gotoes::{EventParams, EventStore, Filter, QueryOptions, Seq, StoreError, StoreErrorDetail};
use serde_json::json;

mod payloads;
mod streamed;

use payloads::{CustomerCreated, ExampleEvent, OrderCreated, test_event};
pub(super) use streamed::streamed;

use super::limit::limit;
use super::query_start::assert_query_start;
use super::support::{append, named, read_events};
use super::window::window;
use crate::{LifecycleFactory, ManualClock, StoreFactory};

/// Go's `TestStreaming` reads for at most 2 s: the deadline of its reading
/// as a whole, and of each read of a historical stream. Go's wait for an
/// appended sequence, and its join of the writer, have no deadline; here
/// they have this one, since every wait has a deadline (`CLAUDE.md`).
const ITEM_DEADLINE: Duration = Duration::from_secs(2);

/// How long the wait for a sequence not yet appended may take before it
/// counts as failed: Go's `TestWaitForSequence` sets 100 ms.
const LATER_WAIT: Duration = Duration::from_millis(100);

/// Runs Go's tests of every store, each on a new store from `factory`.
/// Go: the tests of `internal/testutil/eventstore_test.go` and
/// `TestExample_NewStyle`, which Go runs with `testutil.RunWithAllStores`;
/// then the cases of the query option `limit`, which Go does not have
/// (founder decision 87), and of the window of a `LatestN` query (founder
/// decision 90).
/// Then runs [`assert_query_start`](crate::assert_query_start), whose case
/// of a store not started is why `factory` is a [`LifecycleFactory`]
/// (founder decision 85).
///
/// Runs on either flavour of the Tokio runtime: the one case with a writer
/// beside its reader (`TestStreaming`) spawns the writer, which runs while
/// the reader awaits.
///
/// # Panics
///
/// When a store breaks a case; the panic names the case.
pub async fn assert_all_stores<F: LifecycleFactory>(factory: &F) {
    go_tests(factory).await;
    limit(factory).await;
    window(factory).await;
    assert_query_start(factory).await;
}

/// Go's seven tests of every store, in turn.
async fn go_tests<F: StoreFactory>(factory: &F) {
    two_appends(factory).await;
    identical_retry(factory).await;
    namespace_query(factory).await;
    aggregate_type_query(factory).await;
    waits(factory).await;
    streamed(factory).await;
    example(factory).await;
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
        let events =
            read_events(&store, vec![filter], QueryOptions::default(), ITEM_DEADLINE).await;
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
        let orders =
            read_events(&store, vec![filter], QueryOptions::default(), ITEM_DEADLINE).await;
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
