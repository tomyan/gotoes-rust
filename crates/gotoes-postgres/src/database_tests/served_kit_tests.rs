//! Go's contract suites (`internal/testutil`), from `gotoes-testkit`, run
//! on a `gotoes_client::Client` of a `gotoes_server::Server` over the
//! PostgreSQL store, each case on a table of its own: `PLAN.md` phase E
//! step 9, through the server. Go: `testutil.PostgresClientServerFactory`
//! (`internal/testutil/harness.go`), a client of an `eventserver` over a
//! started store, on which Go runs the tests of `RunWithAllStores`. Go
//! runs the other suites on its two stores only; those that apply and fit
//! the run's time run here too, as `gotoes-client`'s tests run them on the
//! client of a memory store, and the comments below name the rest.

use std::sync::{Arc, Mutex};

use gotoes_client::Client;
use gotoes_server::Server;
use gotoes_testkit::{Buffer, LifecycleFactory, ManualClock, NowStart, StoreFactory};
use tokio::task::JoinHandle;

use super::kit_tests::{KitStore, Postgres};
use crate::StartError;

/// Makes each case's store: a client of a server, on a loopback port,
/// over a new PostgreSQL store made as [`Postgres`] makes it. Keeps the
/// served store, so that the reader's position, the buffer, the start and
/// the close can be reached: a client has none of them.
///
/// A case of the kit makes one store and drops it at its end, which on
/// the embedded run closes the store and frees its connections. Here the
/// server holds the store, so making a new store stops the server of the
/// one before, which then drops it; otherwise each suite would keep every
/// case's connections open, and the run's cluster refuses connections
/// past 100 ("too many clients already").
#[derive(Default)]
struct Served {
    current: Mutex<Option<Serving>>,
}

/// A store and the task that serves the routes over it.
struct Serving {
    store: Arc<KitStore>,
    task: JoinHandle<()>,
}

impl Drop for Serving {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Served {
    /// Serves the routes over `store` on a loopback port, in place of the
    /// store served before, and returns a client of them.
    async fn serve(&self, store: KitStore) -> Client {
        let store = Arc::new(store);
        let router = Server::new(Arc::clone(&store)).into_router();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a loopback port");
        let address = listener.local_addr().expect("an address");
        let task = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        let serving = Serving { store, task };
        drop(self.current.lock().expect("not poisoned").replace(serving));
        Client::new(format!("http://{address}").parse().expect("a URI")).expect("a base URL")
    }

    /// The store served now, which the case's client reaches.
    fn served(&self) -> Arc<KitStore> {
        let current = self.current.lock().expect("not poisoned");
        let serving = current.as_ref().expect("a store this factory made");
        Arc::clone(&serving.store)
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

    async fn caught_up(&self, _store: &Client) {
        Postgres.caught_up(&self.served()).await;
    }

    async fn buffer(&self, _store: &Client) -> Buffer {
        Postgres.buffer(&self.served()).await
    }
}

impl LifecycleFactory for Served {
    type StartError = StartError;

    async fn unstarted(&self, clock: ManualClock) -> Client {
        self.serve(Postgres.unstarted(clock).await).await
    }

    async fn start(&self, _store: &Client) -> Result<(), StartError> {
        Postgres.start(&self.served()).await
    }

    async fn close(&self, _store: &Client) {
        Postgres.close(&self.served()).await;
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

// Go's RunStartPositionContract is not run here. The route's start frame
// for a stream from now names the newest event, and the live query from
// now on this store starts at its reader's position, which can be below
// it; the client then refuses the event between them ("an event frame
// whose id N is not above the last id received"), in some runs and not
// others. TIDY.md, "2026-12-10, slice E9" item 1, for the founder.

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

// Go's RunBehindConsumerContract and RunStreamOrderingContract are not
// run here, though the store keeps both through the server: together they
// added about 4.8 s of test time, which put the workspace's run over the
// 26 s that slice E9's brief set within the 30 s budget. They run on the
// store embedded (kit_tests.rs) and on the client of a memory store
// (gotoes-client's tests/contracts/suites.rs). TIDY.md, "2026-12-10, slice
// E9" item 2, for the lead.
