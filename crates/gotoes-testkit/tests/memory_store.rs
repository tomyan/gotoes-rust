//! Every suite of the kit, run on the memory store through the kit's
//! public items, as a store crate runs them: the proof that the suites
//! pass on a store that keeps Go's contracts. The latest schema type
//! suite is the one left out: the kit's fault test
//! `latest_schema_type_keeps_the_memory_store` runs it on the memory store
//! with no fault, and `gotoes-memorystore`'s contract tests run it through
//! the public items (factoring finding 173 b).

use gotoes_memorystore::{MemoryStore, StartError};
use gotoes_testkit::{LifecycleFactory, ManualClock, NowStart, StoreFactory};

/// The memory store's factory.
struct Memory;

impl StoreFactory for Memory {
    type Store = MemoryStore<ManualClock>;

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

// The suite of Go's tests of every store needs no second thread: the one
// case with a writer beside its reader (TestStreaming) spawns the writer,
// which runs while the reader awaits.
#[tokio::test(flavor = "current_thread")]
async fn the_memory_store_keeps_the_tests_of_every_store_on_one_thread() {
    gotoes_testkit::assert_all_stores(&Memory).await;
}

// New (slice T21): the query start suite, which needs no second thread.
#[tokio::test(flavor = "current_thread")]
async fn the_memory_store_keeps_the_query_start_contract() {
    gotoes_testkit::assert_query_start(&Memory).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_memory_store_keeps_the_start_position_contract() {
    gotoes_testkit::assert_start_position(&Memory).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_memory_store_keeps_the_time_erasure_contract() {
    gotoes_testkit::assert_time_erasure(&Memory).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_memory_store_keeps_the_reserved_key_contract() {
    gotoes_testkit::assert_reserved_keys(&Memory).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_memory_store_keeps_the_seq_ref_encoding_contract() {
    gotoes_testkit::assert_seq_ref_encoding(&Memory).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_memory_store_keeps_the_snapshot_append_contract() {
    gotoes_testkit::assert_snapshot_append(&Memory).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_memory_store_keeps_the_store_lifecycle_contract() {
    gotoes_testkit::assert_store_lifecycle(&Memory).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_memory_store_keeps_the_behind_consumer_contract() {
    gotoes_testkit::assert_behind_consumer(&Memory).await;
    assert_eq!(gotoes_testkit::BEHIND_CONSUMER_BOUND_BYTES, 64 * 1024);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_memory_store_keeps_the_stream_ordering_contract() {
    gotoes_testkit::assert_stream_ordering(&Memory).await;
}

#[tokio::test(flavor = "current_thread")]
#[should_panic(expected = "the suites need a runtime of more than one thread")]
async fn given_a_runtime_of_one_thread_then_the_start_position_suite_fails_at_once() {
    gotoes_testkit::assert_start_position(&Memory).await;
}

/// A factory whose stores are never to be made.
struct Unmade;

impl StoreFactory for Unmade {
    type Store = MemoryStore<ManualClock>;

    async fn store(&self, _clock: ManualClock) -> Self::Store {
        unreachable!("a store was made before the runtime was checked")
    }
}

#[tokio::test(flavor = "current_thread")]
#[should_panic(expected = "the suites need a runtime of more than one thread")]
async fn given_a_runtime_of_one_thread_then_the_start_position_suite_makes_no_store() {
    gotoes_testkit::assert_start_position(&Unmade).await;
}
