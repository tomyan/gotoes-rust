//! Go's contract suites (`internal/testutil`), from `gotoes-testkit`, run
//! on the `SQLite` prototype (spike SQ0), as the memory store's tests run
//! them, which are Go's `memorystore` tests
//! (`memorystore/start_position_test.go`, `from_latest_schema_type_test.go`,
//! `stream_ordering_test.go`, `store_lifecycle_test.go`,
//! `behind_consumer_test.go`, `seq_ref_encoding_test.go`), and the tests
//! Go runs on every store, its memory store among them
//! (`internal/testutil/eventstore_test.go`, under `RunWithAllStores`).

#![expect(
    clippy::expect_used,
    reason = "test support: a store that does not open, or a sequence out of range, fails the test"
)]

use gotoes_sqlite::{SqliteStore, StartError};
use gotoes_testkit::{LifecycleFactory, ManualClock, NowStart, StoreFactory};

/// New stores for the suites: each on the clock the suite gives it.
struct Sqlite;

impl StoreFactory for Sqlite {
    type Store = SqliteStore<ManualClock>;

    // Go: memorystore/start_position_test.go passes FromNowAfterNewest.
    const NOW_START: NowStart = NowStart::AfterNewest;

    async fn store(&self, clock: ManualClock) -> Self::Store {
        let store = SqliteStore::with_clock(clock).expect("a store in memory opens");
        let started = store.start();
        assert!(started.is_ok(), "a new store starts: {started:?}");
        store
    }
}

impl LifecycleFactory for Sqlite {
    type StartError = StartError;

    async fn unstarted(&self, clock: ManualClock) -> Self::Store {
        SqliteStore::with_clock(clock).expect("a store in memory opens")
    }

    async fn start(&self, store: &Self::Store) -> Result<(), StartError> {
        store.start()
    }

    async fn close(&self, store: &Self::Store) {
        store.close();
    }
}

// The kit's query start contract, as the memory store's kit test runs it
// (gotoes-testkit/tests/memory_store.rs)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_query_start_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_query_start(&Sqlite).await;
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
// and TestExample_NewStyle (example_migration_test.go), on RunWithAllStores's
// memory store
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_tests_of_every_store_then_the_store_keeps_them() {
    gotoes_testkit::assert_all_stores(&Sqlite).await;
}
