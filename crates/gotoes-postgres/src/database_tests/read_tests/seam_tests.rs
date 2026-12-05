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

use super::{ReadTable, WAIT, next, pool_of, quote, seq};
use crate::database_tests::cluster_config;
use crate::{ConnectionSource, PostgresStore};

/// A pool that counts the connections it gives.
#[derive(Clone)]
struct CountingSource {
    pool: Pool,
    taken: Arc<AtomicUsize>,
}

impl ConnectionSource for CountingSource {
    type Connection = <Pool as ConnectionSource>::Connection;
    type Error = <Pool as ConnectionSource>::Error;

    fn connection(&self) -> impl Future<Output = Result<Self::Connection, Self::Error>> + Send {
        self.taken.fetch_add(1, Ordering::SeqCst);
        ConnectionSource::connection(&self.pool)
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

fn counted(table: &ReadTable) -> (PostgresStore<CountingSource>, Arc<AtomicUsize>) {
    let taken = Arc::new(AtomicUsize::new(0));
    let source = CountingSource {
        pool: pool_of(cluster_config(), 4),
        taken: Arc::clone(&taken),
    };
    (
        PostgresStore::new(source, cluster_config(), table.table.clone()),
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
// the second look is at the deadline and the third past it.
#[tokio::test]
async fn given_a_sequence_never_appended_then_the_wait_ends_past_its_deadline_on_the_stores_clock()
{
    let table = ReadTable::new().await;
    let clock = StepClock::new(Duration::from_secs(5));
    let store = PostgresStore::new(
        pool_of(cluster_config(), 2),
        cluster_config(),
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
    assert_eq!(clock.sleeps(), [Duration::from_millis(10); 2]);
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
    let store = PostgresStore::new(pool_of(config.clone(), 2), config, table.table.clone())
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
    let store = PostgresStore::new(
        pool_of(cluster_config(), 2),
        cluster_config(),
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
