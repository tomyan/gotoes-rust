//! Go's contract suites (`internal/testutil`), from `gotoes-testkit`, run
//! on the PostgreSQL store, each case on a table of its own, as Go's
//! `postgresstore` tests run them (`start_position_test.go`,
//! `from_latest_schema_type_test.go`, `stream_ordering_test.go`,
//! `store_lifecycle_test.go`, `behind_consumer_test.go`,
//! `seq_ref_encoding_test.go`, `reserved_key_test.go`,
//! `snapshot_append_test.go`).

use std::future::Future;
use std::num::NonZeroUsize;
use std::pin::Pin;
use std::time::{Duration, Instant};

use gotoes::{Clock, EventStore, QueryOptions, Start};
use gotoes_testkit::{
    BEHIND_CONSUMER_BOUND_BYTES, Buffer, LifecycleFactory, ManualClock, NowStart, StoreFactory,
};
use time::OffsetDateTime;
use tokio_postgres::NoTls;

use super::{applied_table, cluster_config, connect};
use crate::{PostgresStore, StartError};

/// How long a case may wait for the reader to pass every event appended:
/// the reader wakes on each append's notification, in milliseconds here.
/// The kit's own deadline is 5 s, Go's; a reader that never catches up
/// fails sooner here, within the mutation gate's time for the run.
const CAUGHT_UP: Duration = Duration::from_secs(2);

/// The store each case runs on.
pub(super) type KitStore = PostgresStore<RunningClock>;

/// The clock of each case's store: the suite's [`ManualClock`], moved on
/// by the real time that has passed since the store was made. The store
/// waits on its clock where Go waits on real time (`WaitForSequence`'s
/// 10 ms ticker, the reader's poll of `livePollInterval`), so on the
/// suite's clock alone, which moves only when a case moves it, those
/// waits would never end (`TIDY.md`, "2026-12-05, slice TK1" item 8). A
/// case that moves the suite's clock moves this one as far.
#[derive(Debug, Clone)]
pub(super) struct RunningClock {
    manual: ManualClock,
    made: Instant,
}

impl RunningClock {
    fn new(manual: ManualClock) -> Self {
        Self {
            manual,
            made: Instant::now(),
        }
    }

    /// Ends once this clock has reached `end`.
    async fn sleep_until(self, end: Instant) {
        loop {
            let left = end.saturating_duration_since(self.instant());
            if left.is_zero() {
                return;
            }
            tokio::select! {
                () = tokio::time::sleep(left) => {}
                () = self.manual.sleep(left) => {}
            }
        }
    }
}

impl Clock for RunningClock {
    type Sleep = Pin<Box<dyn Future<Output = ()> + Send>>;

    fn now(&self) -> OffsetDateTime {
        let elapsed = time::Duration::try_from(self.made.elapsed()).unwrap_or(time::Duration::MAX);
        self.manual.now().saturating_add(elapsed)
    }

    fn instant(&self) -> Instant {
        self.manual.instant() + self.made.elapsed()
    }

    /// Ends once this clock has passed `duration` from now, never before:
    /// when the real time alone has taken it there, or a move of the
    /// suite's clock alone has. When only the two together take it there,
    /// it ends when the real time alone would, up to `duration` late; the
    /// suite's clock wakes a sleep only at a move past its whole end.
    fn sleep(&self, duration: Duration) -> Self::Sleep {
        Box::pin(self.clone().sleep_until(self.instant() + duration))
    }
}

/// New stores for the suites: each on a new table, on the clock the suite
/// gives it, with the buffer bound of the behind-consumer contract.
pub(super) struct Postgres;

impl Postgres {
    /// A new store on a new table, not started.
    async fn unstarted_store(clock: ManualClock) -> KitStore {
        let mut client = connect().await;
        let table = applied_table(&mut client, "test_kit_").await;
        let bound = NonZeroUsize::new(BEHIND_CONSUMER_BOUND_BYTES).expect("the bound is not zero");
        PostgresStore::builder(cluster_config(), NoTls, table)
            .max_connections(NonZeroUsize::new(4).expect("four is not zero"))
            .build()
            .with_clock(RunningClock::new(clock))
            .with_buffer_bytes(bound)
    }
}

impl StoreFactory for Postgres {
    type Store = KitStore;

    // Go: postgresstore/start_position_test.go passes FromNowAfterReaderPosition.
    const NOW_START: NowStart = NowStart::AfterReaderPosition;

    async fn store(&self, clock: ManualClock) -> KitStore {
        let store = Self::unstarted_store(clock).await;
        // A start that never ends, which a broken reader gives, fails at
        // 1.5 s, so that the case fails well before nextest's 10 s.
        let started = tokio::time::timeout(Duration::from_millis(1500), store.start())
            .await
            .expect("the start ends within 1.5 s");
        assert!(started.is_ok(), "a new store starts: {started:?}");
        store
    }

    /// Waits until the reader's watermark has reached the newest event
    /// appended. Go: `testutil.AwaitReaderCaughtUp` with the store's
    /// `BufferStats`.
    async fn caught_up(&self, store: &KitStore) {
        let newest = QueryOptions::default().with_start(Start::LatestN(1.try_into().expect("1")));
        let mut read = store.query_events(Vec::new(), newest).await;
        let last = std::future::poll_fn(|context| {
            futures_core::Stream::poll_next(std::pin::Pin::new(&mut read), context)
        })
        .await;
        let Some(last) = last else {
            return;
        };
        let last = last.expect("read the newest event");
        let reached = tokio::time::timeout(CAUGHT_UP, async {
            while store.buffer_stats().and_then(|stats| stats.watermark)
                < Some(last.event.metadata.seq)
            {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await;
        assert!(
            reached.is_ok(),
            "the reader reaches sequence {}",
            last.event.metadata.seq
        );
    }

    /// What the buffer holds, from the store's stats.
    async fn buffer(&self, store: &KitStore) -> Buffer {
        match store.buffer_stats().and_then(|stats| stats.held) {
            Some(held) => Buffer::Holding(held),
            None => Buffer::Empty,
        }
    }
}

impl LifecycleFactory for Postgres {
    type StartError = StartError;

    async fn unstarted(&self, clock: ManualClock) -> KitStore {
        Self::unstarted_store(clock).await
    }

    async fn start(&self, store: &KitStore) -> Result<(), StartError> {
        tokio::time::timeout(Duration::from_millis(1500), store.start())
            .await
            .expect("the start ends within 1.5 s")
    }

    async fn close(&self, store: &KitStore) {
        store.close().await;
    }
}

// Go: TestAddEvent, TestIdempotency, TestQueryEvents, TestQueryWithFilters,
// TestWaitForSequence, TestStreaming (internal/testutil/eventstore_test.go)
// and TestExample_NewStyle (example_migration_test.go), on RunWithAllStores's
// postgres store (internal/testutil/harness.go, PostgresStoreFactory)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_tests_of_every_store_then_the_store_keeps_them() {
    gotoes_testkit::assert_all_stores(&Postgres).await;
}

// Go: TestStartPositionContract (postgresstore/start_position_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_start_position_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_start_position(&Postgres).await;
}

// Go: TestTimeErasureContract (postgresstore/start_position_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_time_erasure_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_time_erasure(&Postgres).await;
}

// Go: TestFromLatestSchemaTypeContract (postgresstore/from_latest_schema_type_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_latest_schema_type_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_latest_schema_type(&Postgres).await;
}

// Go: TestReservedKeyContract (postgresstore/reserved_key_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_reserved_key_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_reserved_keys(&Postgres).await;
}

// Go: TestSeqRefEncodingContract (postgresstore/seq_ref_encoding_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_seq_ref_encoding_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_seq_ref_encoding(&Postgres).await;
}

// Go: TestSnapshotAppendContract (postgresstore/snapshot_append_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_snapshot_append_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_snapshot_append(&Postgres).await;
}

// Go: TestStoreLifecycleContract (postgresstore/store_lifecycle_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_store_lifecycle_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_store_lifecycle(&Postgres).await;
}

// Go: TestStreamOrderingContract (postgresstore/stream_ordering_test.go), the
// cases that need no append held in flight
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_stream_ordering_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_stream_ordering(&Postgres).await;
}

// Go: TestBehindConsumerContract (postgresstore/behind_consumer_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_behind_consumer_contract_then_the_store_keeps_it() {
    gotoes_testkit::assert_behind_consumer(&Postgres).await;
}
