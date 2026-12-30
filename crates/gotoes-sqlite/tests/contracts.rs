//! Go's contract suites (`internal/testutil`), from `gotoes-testkit`, run
//! on this store, as Go's `memorystore` tests run them
//! (`memorystore/start_position_test.go`, `from_latest_schema_type_test.go`,
//! `stream_ordering_test.go`, `store_lifecycle_test.go`,
//! `behind_consumer_test.go`, `seq_ref_encoding_test.go`), and the tests
//! Go runs on every store (`internal/testutil/eventstore_test.go`, under
//! `RunWithAllStores`). Go has no `SQLite` store; each suite runs here as on
//! the memory store, on a new database in memory.

use gotoes_sqlite::{OpenOptions, SqliteStore, StartError};
use gotoes_testkit::{LifecycleFactory, ManualClock, NowStart, StoreFactory};

/// New stores for the suites: each a new database in memory, on the clock
/// the suite gives it.
struct Sqlite;

/// A new store in memory on `clock`, not started.
#[expect(
    clippy::expect_used,
    reason = "the kit's factory methods return a store, not a result: a database in memory that does not open fails the suite here"
)]
fn open(clock: ManualClock) -> SqliteStore<ManualClock> {
    OpenOptions::new()
        .clock(clock)
        .open_in_memory()
        .expect("a new database opens")
}

impl StoreFactory for Sqlite {
    type Store = SqliteStore<ManualClock>;

    // As the memory store: Go's memorystore/start_position_test.go passes
    // FromNowAfterNewest.
    const NOW_START: NowStart = NowStart::AfterNewest;

    async fn store(&self, clock: ManualClock) -> Self::Store {
        let store = open(clock);
        let started = store.start();
        assert!(started.is_ok(), "a new store starts: {started:?}");
        store
    }
}

impl LifecycleFactory for Sqlite {
    type StartError = StartError;

    async fn unstarted(&self, clock: ManualClock) -> Self::Store {
        open(clock)
    }

    async fn start(&self, store: &Self::Store) -> Result<(), StartError> {
        store.start()
    }

    async fn close(&self, store: &Self::Store) {
        store.close();
    }
}

// Go: TestStartPositionContract (memorystore/start_position_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_start_position_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_start_position(&Sqlite).await;
}

// Go: TestTimeErasureContract (memorystore/start_position_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_time_erasure_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_time_erasure(&Sqlite).await;
}

// Go: TestFromLatestSchemaTypeContract (memorystore/from_latest_schema_type_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_latest_schema_type_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_latest_schema_type(&Sqlite).await;
}

// Go: TestReservedKeyContract (memorystore/stream_ordering_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_reserved_key_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_reserved_keys(&Sqlite).await;
}

// Go: TestSeqRefEncodingContract (memorystore/seq_ref_encoding_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_seq_ref_encoding_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_seq_ref_encoding(&Sqlite).await;
}

// Go: TestSnapshotAppendContract (memorystore/stream_ordering_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_snapshot_append_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_snapshot_append(&Sqlite).await;
}

// Go: TestStoreLifecycleContract (memorystore/store_lifecycle_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_store_lifecycle_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_store_lifecycle(&Sqlite).await;
}

// Go: TestBehindConsumerContract (memorystore/behind_consumer_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_behind_consumer_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_behind_consumer(&Sqlite).await;
}

// Go: TestStreamOrderingContract (memorystore/stream_ordering_test.go), the cases that need no
// append in flight
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_stream_ordering_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_stream_ordering(&Sqlite).await;
}

// Go: TestAddEvent, TestIdempotency, TestQueryEvents, TestQueryWithFilters,
// TestWaitForSequence, TestStreaming (internal/testutil/eventstore_test.go)
// and TestExample_NewStyle (example_migration_test.go), as on RunWithAllStores's
// memory store
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_tests_of_every_store_then_the_store_keeps_them() {
    gotoes_testkit::assert_all_stores(&Sqlite).await;
}
