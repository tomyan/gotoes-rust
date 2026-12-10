//! Every suite of the kit that a remote store keeps, on the client. Go
//! runs none of them on its client-server factories; phase B step 5 asks
//! for them.

use crate::remote::Remote;

// Go: TestAddEvent, TestIdempotency, TestQueryEvents, TestQueryWithFilters,
// TestWaitForSequence, TestStreaming (internal/testutil/eventstore_test.go)
// and TestExample_NewStyle (example_migration_test.go), under
// RunWithAllStores, whose memory-client-server store this is. Go's memory
// store runs them in gotoes-memorystore's tests/contracts.rs.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_tests_of_every_store_then_the_client_keeps_them() {
    gotoes_testkit::assert_all_stores(&Remote::default()).await;
}

// Go: RunStartPositionContract (internal/testutil/start_position_contract.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_start_position_contract_then_the_client_keeps_it() {
    gotoes_testkit::assert_start_position(&Remote::default()).await;
}

// Go: RunTimeErasureContract (internal/testutil/time_erasure_contract.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_time_erasure_contract_then_the_client_keeps_it() {
    gotoes_testkit::assert_time_erasure(&Remote::default()).await;
}

// Go: RunFromLatestSchemaTypeContract (internal/testutil/from_latest_schema_type_contract.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_latest_schema_type_contract_then_the_client_keeps_it() {
    gotoes_testkit::assert_latest_schema_type(&Remote::default()).await;
}

// Go: RunReservedKeyContract (internal/testutil/reserved_key_contract.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_reserved_key_contract_then_the_client_keeps_it() {
    gotoes_testkit::assert_reserved_keys(&Remote::default()).await;
}

// Go: RunSeqRefEncodingContract (internal/testutil/seq_ref_encoding_contract.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_seq_ref_encoding_contract_then_the_client_keeps_it() {
    gotoes_testkit::assert_seq_ref_encoding(&Remote::default()).await;
}

// Go: RunSnapshotAppendContract (internal/testutil/snapshot_append_contract.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_snapshot_append_contract_then_the_client_keeps_it() {
    gotoes_testkit::assert_snapshot_append(&Remote::default()).await;
}

// Go: RunBehindConsumerContract (internal/testutil/behind_consumer_contract.go),
// unbuffered: the client keeps no buffer
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_behind_consumer_contract_then_the_client_keeps_it() {
    gotoes_testkit::assert_behind_consumer(&Remote::default()).await;
}

// Go: RunStreamOrderingContract (internal/testutil/stream_ordering_contract.go),
// the cases that need no append in flight
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_stream_ordering_contract_then_the_client_keeps_it() {
    gotoes_testkit::assert_stream_ordering(&Remote::default()).await;
}
