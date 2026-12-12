//! Go's contract suites (`internal/testutil`), from `gotoes-testkit`, run
//! on a `gotoes_client::Client` of a `gotoes_server::Server` over the
//! PostgreSQL store, each case on a table of its own: `PLAN.md` phase E
//! step 9, through the server. Go: `testutil.PostgresClientServerFactory`
//! (`internal/testutil/harness.go`), a client of an `eventserver` over a
//! started store, on which Go runs the tests of `RunWithAllStores`. Go
//! runs the other suites on its two stores only; those that apply and fit
//! the run's time run here too, as `gotoes-client`'s tests run them on the
//! client of a memory store, and the comments below name the rest.

use std::sync::{Arc, Mutex, Weak};

use gotoes_client::Client;
use gotoes_server::Server;
use gotoes_testkit::{Buffer, LifecycleFactory, ManualClock, NowStart, StoreFactory};
use tokio::task::JoinHandle;

use super::kit_tests::{KitStore, Postgres};
use crate::StartError;

/// Makes each case's store: a client of a server, on a loopback port,
/// over a new PostgreSQL store made as [`Postgres`] makes it. Finds the
/// store a client reaches by the client's base URL, so that the reader's
/// position, the buffer, the start and the close can be reached: a client
/// has none of them.
///
/// The server's tasks hold the store, and the factory holds it only
/// weakly. Making a new store stops the earlier servers accepting
/// connections, so that their routers are left only with the connections
/// already open; each earlier store is dropped once its client's
/// connections close, which a case's end does by dropping the client. A
/// case of the kit makes one store, so this frees each case's connections
/// as the embedded run frees them; with every store kept, the run's
/// cluster refused connections past 100 ("too many clients already"). A
/// case that made two stores would find the first one's server no longer
/// accepting new connections.
#[derive(Default)]
struct Served {
    served: Mutex<Vec<Serving>>,
}

/// A served store, the base URL of its client and the task that accepts
/// connections to its routes.
struct Serving {
    base: String,
    store: Weak<KitStore>,
    accepting: JoinHandle<()>,
}

impl Served {
    /// Serves the routes over `store` on a loopback port, stops the
    /// earlier servers accepting, and returns a client of the routes.
    async fn serve(&self, store: KitStore) -> Client {
        let store = Arc::new(store);
        let router = Server::new(Arc::clone(&store)).into_router();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a loopback port");
        let address = listener.local_addr().expect("an address");
        let accepting = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        let client =
            Client::new(format!("http://{address}").parse().expect("a URI")).expect("a base URL");
        let mut served = self.served.lock().expect("not poisoned");
        served.retain(|earlier| earlier.store.strong_count() > 0);
        for earlier in served.iter() {
            earlier.accepting.abort();
        }
        served.push(Serving {
            base: client.base_url().to_string(),
            store: Arc::downgrade(&store),
            accepting,
        });
        client
    }

    /// The store `client` reaches.
    fn served(&self, client: &Client) -> Arc<KitStore> {
        let base = client.base_url().to_string();
        let served = self.served.lock().expect("not poisoned");
        let serving = served
            .iter()
            .find(|serving| serving.base == base)
            .expect("a client this factory made");
        serving
            .store
            .upgrade()
            .expect("the client's store is still served")
    }
}

impl StoreFactory for Served {
    type Store = Client;

    // The server opens a live stream from now on the PostgreSQL store,
    // which starts after its reader's position (Go:
    // postgresstore/start_position_test.go passes FromNowAfterReaderPosition).
    const NOW_START: NowStart = NowStart::AfterReaderPosition;

    async fn store(&self, clock: ManualClock) -> Client {
        self.serve(Postgres.store(clock).await).await
    }

    async fn caught_up(&self, store: &Client) {
        Postgres.caught_up(&self.served(store)).await;
    }

    async fn buffer(&self, store: &Client) -> Buffer {
        Postgres.buffer(&self.served(store)).await
    }
}

impl LifecycleFactory for Served {
    type StartError = StartError;

    async fn unstarted(&self, clock: ManualClock) -> Client {
        self.serve(Postgres.unstarted(clock).await).await
    }

    async fn start(&self, store: &Client) -> Result<(), StartError> {
        Postgres.start(&self.served(store)).await
    }

    async fn close(&self, store: &Client) {
        Postgres.close(&self.served(store)).await;
    }
}

// Go: TestAddEvent, TestIdempotency, TestQueryEvents, TestQueryWithFilters,
// TestWaitForSequence, TestStreaming (internal/testutil/eventstore_test.go)
// and TestExample_NewStyle (example_migration_test.go), under
// RunWithAllStores, whose postgres-client-server store this is
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_tests_of_every_store_then_the_served_store_keeps_them() {
    gotoes_testkit::assert_all_stores(&Served::default()).await;
}

// Go: RunStartPositionContract (internal/testutil/start_position_contract.go),
// which Go runs on its two stores only. Through the server since slice B6:
// the start frame is where the store's live stream starts (founder decision
// 77; TIDY.md "2026-12-10, slice E9" item 1).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_start_position_contract_then_the_served_store_keeps_it() {
    gotoes_testkit::assert_start_position(&Served::default()).await;
}

// Go: RunTimeErasureContract (internal/testutil/time_erasure_contract.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_time_erasure_contract_then_the_served_store_keeps_it() {
    gotoes_testkit::assert_time_erasure(&Served::default()).await;
}

// Go: RunFromLatestSchemaTypeContract (internal/testutil/from_latest_schema_type_contract.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_latest_schema_type_contract_then_the_served_store_keeps_it() {
    gotoes_testkit::assert_latest_schema_type(&Served::default()).await;
}

// Go: RunReservedKeyContract (internal/testutil/reserved_key_contract.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_reserved_key_contract_then_the_served_store_keeps_it() {
    gotoes_testkit::assert_reserved_keys(&Served::default()).await;
}

// Go: RunSeqRefEncodingContract (internal/testutil/seq_ref_encoding_contract.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_seq_ref_encoding_contract_then_the_served_store_keeps_it() {
    gotoes_testkit::assert_seq_ref_encoding(&Served::default()).await;
}

// Go: RunSnapshotAppendContract (internal/testutil/snapshot_append_contract.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_snapshot_append_contract_then_the_served_store_keeps_it() {
    gotoes_testkit::assert_snapshot_append(&Served::default()).await;
}

// Go: RunStoreLifecycleContract (internal/testutil/store_lifecycle_contract.go).
// As on the client of a memory store (gotoes-client's
// tests/contracts/lifecycle.rs): PROTOCOL.md section 10 has no kind for
// ErrStreamClosed, so the server answers a closed store's StreamClosed with
// a gotoes.error frame of kind internal, which the client yields as kind
// Other; the three close cases want StreamClosed. The cases before the
// first of them pass. TIDY.md, "2026-12-07, slice B5" item 1, for the
// founder.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[should_panic(
    expected = "contract case failed: Given a live stream blocked in Next, when the store is closed, then Next returns ErrStreamClosed within the wake bound and so does the next read: the blocked read: Some(Err(Other)), want Some(Err(StreamClosed))"
)]
async fn given_the_store_lifecycle_contract_then_the_served_store_fails_only_where_the_wire_has_no_stream_closed()
 {
    gotoes_testkit::assert_store_lifecycle(&Served::default()).await;
}

// Go: RunBehindConsumerContract (internal/testutil/behind_consumer_contract.go).
// Left out by slice E9 for the test budget (TIDY.md, "2026-12-10, slice
// E9" item 2); back since the dev profile's opt-level 1 (factoring finding
// 132).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_behind_consumer_contract_then_the_served_store_keeps_it() {
    gotoes_testkit::assert_behind_consumer(&Served::default()).await;
}

// Go: RunStreamOrderingContract (internal/testutil/stream_ordering_contract.go),
// the cases that need no append held in flight. Back as the
// behind-consumer contract is.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_stream_ordering_contract_then_the_served_store_keeps_it() {
    gotoes_testkit::assert_stream_ordering(&Served::default()).await;
}
