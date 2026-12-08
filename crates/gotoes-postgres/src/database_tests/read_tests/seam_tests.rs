//! What a read asks of its connection source and its clock, through a
//! source that counts the connections it gives (one for each statement
//! of a read) and a clock that records its waits. No Go test counts
//! statements this way: Go's `countingDriver` counts rows and checkpoint
//! inserts (`counting_driver_test.go`).

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use deadpool_postgres::Pool;
use gotoes::{Clock, EventBatch, EventStore, Filter, QueryOptions, Seq, Start};
use time::OffsetDateTime;
use tokio_postgres::types::Type;
use tokio_postgres::{Client, Statement};

use tokio_postgres::NoTls;

use super::{ReadTable, WAIT, next, pool_of, quote, seq};
use crate::database_tests::cluster_config;
use crate::{ConnectionSource, Store};

/// A pool that counts the connections it is asked for, and refuses every
/// one from the `refuse_from`-th on (counting from 0).
#[derive(Clone)]
pub(crate) struct CountingSource {
    pub(crate) pool: Pool,
    pub(crate) taken: Arc<AtomicUsize>,
    pub(crate) refuse_from: usize,
}

impl ConnectionSource for CountingSource {
    type Connection = <Pool as ConnectionSource>::Connection;
    type Error = <Pool as ConnectionSource>::Error;

    fn connection(&self) -> impl Future<Output = Result<Self::Connection, Self::Error>> + Send {
        let refused = self.taken.fetch_add(1, Ordering::SeqCst) >= self.refuse_from;
        let pool = self.pool.clone();
        async move {
            if refused {
                return Err(deadpool_postgres::PoolError::Closed);
            }
            pool.get().await
        }
    }

    fn client(connection: &Self::Connection) -> &Client {
        <Pool as ConnectionSource>::client(connection)
    }

    fn prepare_cached(
        &self,
        connection: &Self::Connection,
        text: &str,
        types: &[Type],
    ) -> impl Future<Output = Result<Statement, tokio_postgres::Error>> + Send {
        self.pool.prepare_cached(connection, text, types)
    }

    fn remove_cached(&self, text: &str, types: &[Type]) {
        self.pool.remove_cached(text, types);
    }

    fn discard(connection: Self::Connection) {
        <Pool as ConnectionSource>::discard(connection);
    }
}

/// The system's wall time, a monotonic time that moves `step` at each
/// reading, and real waits, each recorded.
#[derive(Clone)]
struct StepClock {
    start: Instant,
    step: Duration,
    readings: Arc<AtomicU32>,
    sleeps: Arc<Mutex<Vec<Duration>>>,
}

impl StepClock {
    fn new(step: Duration) -> Self {
        Self {
            start: Instant::now(),
            step,
            readings: Arc::default(),
            sleeps: Arc::default(),
        }
    }

    fn sleeps(&self) -> Vec<Duration> {
        self.sleeps.lock().expect("lock").clone()
    }

    fn readings(&self) -> u32 {
        self.readings.load(Ordering::SeqCst)
    }
}

impl Clock for StepClock {
    type Sleep = tokio::time::Sleep;

    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc()
    }

    fn instant(&self) -> Instant {
        self.start + self.step * self.readings.fetch_add(1, Ordering::SeqCst)
    }

    fn sleep(&self, duration: Duration) -> Self::Sleep {
        self.sleeps.lock().expect("lock").push(duration);
        tokio::time::sleep(duration)
    }
}

fn counted(table: &ReadTable) -> (Store<CountingSource>, Arc<AtomicUsize>) {
    refusing_from(table, usize::MAX)
}

/// A store on `table` whose source refuses its `refuse_from`-th connection
/// and every later one.
fn refusing_from(
    table: &ReadTable,
    refuse_from: usize,
) -> (Store<CountingSource>, Arc<AtomicUsize>) {
    let taken = Arc::new(AtomicUsize::new(0));
    let source = CountingSource {
        pool: pool_of(cluster_config(), 4),
        taken: Arc::clone(&taken),
        refuse_from,
    };
    (
        Store::from_source(
            source,
            cluster_config(),
            tokio_postgres::NoTls,
            table.table.clone(),
        ),
        taken,
    )
}

async fn count_of<S>(store: &S, filters: Vec<Filter>, options: QueryOptions) -> usize
where
    S: EventStore,
    S::EventStream: Unpin,
{
    let mut stream = store.query_events(filters, options).await;
    let mut read = 0;
    while let Some(item) = tokio::time::timeout(WAIT, next(&mut stream))
        .await
        .expect("in time")
    {
        item.expect("an event");
        read += 1;
    }
    read
}

// Go: readMatching's position after a batch shorter than readBatchSize,
// and nextBatchBelow's return at its upper bound (ordered_reader.go): a
// filtered read of 150 of 250 events sends Go's five statements.
#[tokio::test]
async fn given_a_filtered_read_then_it_sends_the_statements_go_sends() {
    let table = ReadTable::new().await;
    let first: EventBatch = (0..150)
        .map(|index| quote(&format!("a-{index}"), "delivery-a"))
        .collect();
    let second: EventBatch = (0..100)
        .map(|index| quote(&format!("b-{index}"), "delivery-b"))
        .collect();
    table.store.add_event_batch(first).await.expect("append");
    table.store.add_event_batch(second).await.expect("append");
    let (store, taken) = counted(&table);
    let filter = Filter::default().with_aggregate_ids(["delivery-a"]);
    assert_eq!(
        count_of(&store, vec![filter], QueryOptions::default()).await,
        150
    );
    // The persisted watermark's load, the sequences above 0, two batches,
    // and the sequences above 250.
    assert_eq!(taken.load(Ordering::SeqCst), 5);
}

// Go: nextBatch's return when the watermark has reached ToSequence
// (ordered_reader.go): a read that starts above its upper bound sends
// only the persisted watermark's load.
#[tokio::test]
async fn given_a_start_above_the_upper_bound_then_the_read_ends_without_reading() {
    let table = ReadTable::new().await;
    table.append_batch("quote", 3).await;
    let (store, taken) = counted(&table);
    let options = QueryOptions::default()
        .with_start(Start::AfterSeq(seq(3)))
        .with_to_seq(seq(2));
    assert_eq!(count_of(&store, Vec::new(), options).await, 0);
    assert_eq!(taken.load(Ordering::SeqCst), 1);
}

// Go: WaitForSequence's deadline (wait_for_sequence.go), checked after
// each look: on a clock whose monotonic time moves 5 s at each reading,
// every mark has passed when it is read, so the first look starts at once,
// and the deadline has passed after it.
#[tokio::test]
async fn given_a_sequence_never_appended_then_the_wait_ends_past_its_deadline_on_the_stores_clock()
{
    let table = ReadTable::new().await;
    let clock = StepClock::new(Duration::from_secs(5));
    let store = Store::from_source(
        pool_of(cluster_config(), 2),
        cluster_config(),
        tokio_postgres::NoTls,
        table.table.clone(),
    )
    .with_clock(clock.clone());
    let waited = tokio::time::timeout(
        WAIT,
        store.wait_for_sequence(Seq::try_from(99).expect("99")),
    )
    .await
    .expect("in time")
    .expect_err("timed out");
    assert_eq!(
        waited.to_string(),
        "timeout waiting for sequence 99 to become visible on primary"
    );
    // Decision 66: the store's own wait deadline is of kind `WaitTimeout`,
    // which a server answers 408 (decision 55).
    assert_eq!(
        gotoes::StoreError::kind(&waited),
        gotoes::StoreErrorKind::WaitTimeout
    );
    assert_eq!(clock.sleeps(), Vec::<Duration>::new());
}

// Go: WaitForSequence's `time.Now().After(deadline)`: a look that ends at
// the deadline itself is not past it. On a clock that moves 2.5 s at each
// reading, the first look ends at the deadline and a second is made; the
// clock is read once when the store is given it, to date the store's
// building (slice E6), then at the start, then before and after each look.
#[tokio::test]
async fn given_a_look_that_ends_at_the_deadline_then_the_wait_looks_once_more() {
    let table = ReadTable::new().await;
    let clock = StepClock::new(Duration::from_millis(2500));
    let store = Store::from_source(
        pool_of(cluster_config(), 2),
        cluster_config(),
        tokio_postgres::NoTls,
        table.table.clone(),
    )
    .with_clock(clock.clone());
    let waited = tokio::time::timeout(
        WAIT,
        store.wait_for_sequence(Seq::try_from(99).expect("99")),
    )
    .await
    .expect("in time");
    assert!(waited.is_err());
    assert_eq!(clock.readings(), 6, "two looks");
}

// Go: waitAtUnfilled's wait of livePollInterval (ordered_reader_unfilled.go)
// at a fill the server refused, on the store's clock.
#[tokio::test]
async fn given_a_refused_fill_then_the_read_waits_100_ms_on_the_stores_clock_between_tries() {
    let table = ReadTable::new().await;
    table.append("below-hole").await;
    let held = table.hold("held").await;
    table.append("above-hole").await;
    let clock = StepClock::new(Duration::ZERO);
    let mut config = cluster_config();
    config.options("-c default_transaction_read_only=on");
    let store = Store::from_source(
        pool_of(config.clone(), 2),
        config,
        tokio_postgres::NoTls,
        table.table.clone(),
    )
    .with_clock(clock.clone());
    let mut stream = store
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    let first = tokio::time::timeout(WAIT, next(&mut stream))
        .await
        .expect("in time");
    assert_eq!(
        first.expect("an item").expect("an event").event.metadata.id,
        "below-hole"
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(350), next(&mut stream))
            .await
            .is_err()
    );
    let sleeps = clock.sleeps();
    assert!(!sleeps.is_empty() && sleeps.len() <= 4, "{sleeps:?}");
    assert!(
        sleeps
            .iter()
            .all(|sleep| *sleep == Duration::from_millis(100)),
        "{sleeps:?}"
    );
    held.commit().await;
}

// Go: advanceWatermark's fill directly above the watermark, which waits
// for the transaction holding it (fillMissing with wait): no poll while
// it waits.
#[tokio::test]
async fn given_a_held_sequence_directly_above_the_watermark_then_the_read_waits_in_its_fill_not_by_polling()
 {
    let table = ReadTable::new().await;
    table.append("first").await;
    let held = table.hold("held").await;
    table.append("later").await;
    let clock = StepClock::new(Duration::ZERO);
    let pool = pool_of(cluster_config(), 2);
    let store = Store::from_source(pool, cluster_config(), NoTls, table.table.clone())
        .with_clock(clock.clone());
    let mut stream = store
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    let first = tokio::time::timeout(WAIT, next(&mut stream))
        .await
        .expect("in time");
    assert_eq!(
        first.expect("an item").expect("an event").event.metadata.id,
        "first"
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(300), next(&mut stream))
            .await
            .is_err()
    );
    assert!(clock.sleeps().is_empty(), "{:?}", clock.sleeps());
    held.commit().await;
    let held_read = tokio::time::timeout(WAIT, next(&mut stream))
        .await
        .expect("in time");
    assert_eq!(
        held_read
            .expect("an item")
            .expect("an event")
            .event
            .metadata
            .id,
        "held"
    );
}

/// The first item of a read on `store`.
async fn first_error(store: &Store<CountingSource>, options: QueryOptions) -> String {
    let mut stream = store.query_events(Vec::new(), options).await;
    let item = tokio::time::timeout(WAIT, next(&mut stream))
        .await
        .expect("in time");
    item.expect("an item").expect_err("refused").to_string()
}

// Go: database/sql takes a connection inside each statement, so a pool
// that gives none fails with the text of the call that needed it: the
// fill's (`fill gap at sequence %d`, gap_fill.go) and the identity
// sequence's lookup (`look up the sequence of %s.seq on %s`,
// sequence_name.go).
#[tokio::test]
async fn given_a_source_that_refuses_then_each_read_names_the_call_that_needed_the_connection() {
    let table = ReadTable::new().await;
    table.append("first").await;
    table.hold("rolled-back").await.rollback().await;
    table.append("later").await;
    // The persisted watermark's load, the sequences above 0, its reload at
    // the first missing sequence, then the fill.
    let (store, _) = refusing_from(&table, 3);
    assert_eq!(
        first_error(&store, QueryOptions::default()).await,
        "fill gap at sequence 2: Pool has been closed"
    );
    let (store, _) = refusing_from(&table, 0);
    let read = gotoes::HistoricalRead::default().with_at_least(seq(1));
    let at_least = QueryOptions::default().with_delivery(gotoes::Delivery::Historical(read));
    assert_eq!(
        first_error(&store, at_least).await,
        format!(
            "look up the sequence of {}.seq on primary: Pool has been closed",
            table.table
        )
    );
    let failed = store.event_by_seq(seq(1)).await.expect_err("refused");
    assert_eq!(
        failed.to_string(),
        "get event by sequence: Pool has been closed"
    );
}

// Go: persistedWatermarkValue (persisted_watermark.go): a read takes the
// persisted watermark through the store's one cache, loaded at most once a
// second, so a second read on the same store within that second sends no
// load. Each stream shares the store's cache (adversary c03,
// reviews/E3/adversary.md).
#[tokio::test]
async fn given_two_reads_on_one_store_within_a_second_then_the_second_does_not_load_the_watermark_again()
 {
    let table = ReadTable::new().await;
    table.append_batch("quote", 3).await;
    let (store, taken) = counted(&table);
    // The store's monotonic time does not move, so the second read is
    // within the cache's second however long the first took.
    let store = store.with_clock(StepClock::new(Duration::ZERO));
    assert_eq!(
        count_of(&store, Vec::new(), QueryOptions::default()).await,
        3
    );
    let first = taken.swap(0, Ordering::SeqCst);
    assert_eq!(
        count_of(&store, Vec::new(), QueryOptions::default()).await,
        3
    );
    let second = taken.load(Ordering::SeqCst);
    assert_eq!(second + 1, first, "first {first}, second {second}");
}
