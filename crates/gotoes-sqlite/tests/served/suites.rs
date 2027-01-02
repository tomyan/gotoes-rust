//! Go's contract suites, from `gotoes-testkit`, through the server on this
//! store: the suites `gotoes-postgres`'s `served_kit_tests.rs` runs
//! through the server on the PostgreSQL store. Go runs
//! `RunWithAllStores` through its server; it runs the other suites on its
//! two stores only.

use crate::factory::Served;

// Go: TestAddEvent, TestIdempotency, TestQueryEvents, TestQueryWithFilters,
// TestWaitForSequence, TestStreaming (internal/testutil/eventstore_test.go)
// and TestExample_NewStyle (example_migration_test.go), under
// RunWithAllStores, whose client-server stores this stands beside
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_tests_of_every_store_then_the_served_store_keeps_them() {
    gotoes_testkit::assert_all_stores(&Served::default()).await;
}

// Go: RunStartPositionContract (internal/testutil/start_position_contract.go)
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
// As on the client of the memory and PostgreSQL stores: PROTOCOL.md
// section 10 has no kind for ErrStreamClosed, so the server answers a
// closed store's StreamClosed with a gotoes.error frame of kind internal,
// which the client yields as kind Other; the three close cases want
// StreamClosed. The cases before the first of them pass. TIDY.md,
// "2026-12-07, slice B5" item 1, for the founder.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[should_panic(
    expected = "contract case failed: Given a live stream blocked in Next, when the store is closed, then Next returns ErrStreamClosed within the wake bound and so does the next read: the blocked read: Some(Err(Other)), want Some(Err(StreamClosed))"
)]
async fn given_the_store_lifecycle_contract_then_the_served_store_fails_only_where_the_wire_has_no_stream_closed()
 {
    gotoes_testkit::assert_store_lifecycle(&Served::default()).await;
}

// Go: RunBehindConsumerContract (internal/testutil/behind_consumer_contract.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_behind_consumer_contract_then_the_served_store_keeps_it() {
    gotoes_testkit::assert_behind_consumer(&Served::default()).await;
}

// Go: RunStreamOrderingContract (internal/testutil/stream_ordering_contract.go),
// the cases that need no append held in flight
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_stream_ordering_contract_then_the_served_store_keeps_it() {
    gotoes_testkit::assert_stream_ordering(&Served::default()).await;
}
