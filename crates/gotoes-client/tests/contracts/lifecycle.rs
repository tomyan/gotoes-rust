//! Go's store lifecycle contract on the client, with the served memory
//! store started and closed. The case a remote store cannot meet is
//! recorded here, by a test that passes only while the suite fails at it.

use crate::remote::Remote;

// Go: RunStoreLifecycleContract (internal/testutil/store_lifecycle_contract.go).
// PROTOCOL.md section 10 has no kind for ErrStreamClosed, so the server
// answers a closed store's StreamClosed with a gotoes.error frame of kind
// internal, which the client yields as kind Other; the three close cases
// want StreamClosed. The cases before the first of them pass: a live query
// is refused before a start and after a close, with StoreNotStarted and
// StoreClosed carried by the wire, and a stream opened while started
// delivers. TIDY.md, "2026-12-07, slice B5" item 1, for the founder.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[should_panic(
    expected = "contract case failed: Given a live stream blocked in Next, when the store is closed, then Next returns ErrStreamClosed within the wake bound and so does the next read: the blocked read: Some(Err(Other)), want Some(Err(StreamClosed))"
)]
async fn given_the_store_lifecycle_contract_then_the_client_fails_only_where_the_wire_has_no_stream_closed()
 {
    gotoes_testkit::assert_store_lifecycle(&Remote::default()).await;
}
