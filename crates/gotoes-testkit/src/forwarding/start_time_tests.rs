//! The forwarding store's stream passes on the start time the store's
//! stream reports (founder decision 92). No Go test: Go has no such store;
//! the case below is new.

use std::time::Duration;

use gotoes::{EventStore, QueryOptions, QueryStart, Start};
use gotoes_memorystore::MemoryStore;
use time::macros::datetime;

use crate::ForwardingStore;

/// How long the case waits for the start time: the store is in memory, so
/// this is far above the time taken.
const DEADLINE: Duration = Duration::from_secs(2);

// New: a stream from a time reports the time it starts from, as the store's stream does.
#[tokio::test]
async fn given_a_stream_from_a_time_then_it_passes_on_the_start_time() {
    let store = MemoryStore::new();
    store.start().expect("a new store starts");
    let store = ForwardingStore::new(store);
    let from = datetime!(2026-12-01 9:00 UTC);
    let options = QueryOptions::default().with_start(Start::Time(from));
    let mut stream = store.query_events(Vec::new(), options).await;

    let time = tokio::time::timeout(DEADLINE, stream.start_time()).await;

    assert_eq!(time.expect("within the deadline"), Ok(Some(from)));
}
