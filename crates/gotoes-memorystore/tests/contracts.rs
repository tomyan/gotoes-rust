//! Go's contract suites (`internal/testutil`), from `gotoes-testkit`, run
//! on this store, as Go's `memorystore` tests run them
//! (`memorystore/start_position_test.go`, `from_latest_schema_type_test.go`,
//! `stream_ordering_test.go`, `store_lifecycle_test.go`,
//! `behind_consumer_test.go`, `seq_ref_encoding_test.go`), and the tests
//! Go runs on every store, its memory store among them
//! (`internal/testutil/eventstore_test.go`, under `RunWithAllStores`).

use gotoes_memorystore::{MemoryStore, StartError};
use gotoes_testkit::{LifecycleFactory, ManualClock, NowStart, StoreFactory};

/// New stores for the suites: each on the clock the suite gives it.
struct Memory;

impl StoreFactory for Memory {
    type Store = MemoryStore<ManualClock>;

    // Go: memorystore/start_position_test.go passes FromNowAfterNewest.
    const NOW_START: NowStart = NowStart::AfterNewest;

    async fn store(&self, clock: ManualClock) -> Self::Store {
        let store = MemoryStore::with_clock(clock);
        let started = store.start();
        assert!(started.is_ok(), "a new store starts: {started:?}");
        store
    }
}

impl LifecycleFactory for Memory {
    type StartError = StartError;

    async fn unstarted(&self, clock: ManualClock) -> Self::Store {
        MemoryStore::with_clock(clock)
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
    gotoes_testkit::assert_start_position(&Memory).await;
}

// Go: TestTimeErasureContract (memorystore/start_position_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_time_erasure_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_time_erasure(&Memory).await;
}

// Go: TestFromLatestSchemaTypeContract (memorystore/from_latest_schema_type_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_latest_schema_type_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_latest_schema_type(&Memory).await;
}

// Go: TestReservedKeyContract (memorystore/stream_ordering_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_reserved_key_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_reserved_keys(&Memory).await;
}

// Go: TestSeqRefEncodingContract (memorystore/seq_ref_encoding_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_seq_ref_encoding_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_seq_ref_encoding(&Memory).await;
}

// Go: TestSnapshotAppendContract (memorystore/stream_ordering_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_snapshot_append_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_snapshot_append(&Memory).await;
}

// Go: TestStoreLifecycleContract (memorystore/store_lifecycle_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_store_lifecycle_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_store_lifecycle(&Memory).await;
}

// Go: TestBehindConsumerContract (memorystore/behind_consumer_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_behind_consumer_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_behind_consumer(&Memory).await;
}

// Go: TestStreamOrderingContract (memorystore/stream_ordering_test.go), the cases that need no
// append in flight
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_stream_ordering_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_stream_ordering(&Memory).await;
}

// Go: TestAddEvent, TestIdempotency, TestQueryEvents, TestQueryWithFilters,
// TestWaitForSequence, TestStreaming (internal/testutil/eventstore_test.go)
// and TestExample_NewStyle (example_migration_test.go), on RunWithAllStores's
// memory store
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_tests_of_every_store_then_the_store_keeps_them() {
    gotoes_testkit::assert_all_stores(&Memory).await;
}
