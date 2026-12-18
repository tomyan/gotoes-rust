//! Historical reads from the persisted watermark. Go:
//! `watermark_guard_test.go` and `watermark_persistence_test.go` at
//! d9c89c7. Go counts the rows a read transfers with a recording driver;
//! here the store reads through a TCP relay that counts the bytes the
//! server sends.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use gotoes::{EventStore, Filter, QueryOptions, Start};

use super::{ReadTable, WAIT, ids_of, read_all, seq};
use gotoes::StoreError as _;

use crate::Store;
use crate::database_tests::{relay, relayed_config};

/// The most a read that starts at a watermark near the tip may receive.
/// Go's bound is 3,000 rows (`rowsAboveWatermarkBound`); a row of one
/// sequence is a 19-byte `DataRow`, so this is that many rows of
/// sequences, while 20,000 rows, a read from the start, is about 380 KB.
const BYTES_ABOVE_WATERMARK_BOUND: u64 = 3_000 * 19;

/// Inserts `count` rows of aggregate `bulk` with SQL. Go: `bulkInsert`.
async fn bulk_insert(table: &ReadTable, count: i64) {
    table
        .execute(&format!(
            "INSERT INTO {{table}} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
             SELECT 'bulk-' || g || '-' || md5(random()::text), 'default', NOW(), 'quote_received_v1', 'bulk', 'bulk', 'bulk', '{{}}'
             FROM generate_series(1, {count}) AS g"
        ))
        .await;
}

fn aggregate(id: &str) -> Vec<Filter> {
    vec![Filter::default().with_aggregate_ids(vec![id.to_owned()])]
}

/// Reads the events of aggregate `id` to the end. Go: `readAll`.
async fn read_aggregate(store: &Store, id: &str) -> Vec<String> {
    ids_of(store, aggregate(id), QueryOptions::default()).await
}

/// Appends `count` events of aggregate `target`. Go: `appendTargets`.
async fn append_targets(store: &Store, count: usize) {
    for index in 0..count {
        let params = super::quote(&format!("target-{index}"), "target");
        store.add_event(params).await.expect("append a target");
    }
}

/// A new store on the table through a counting relay, as a process
/// starting would, and its byte count.
async fn counted_store(table: &ReadTable) -> (Store, Arc<AtomicU64>) {
    let (port, received) = relay(Duration::ZERO).await;
    (table.store_with(relayed_config(port)), received)
}

/// The bytes one filtered read of the five targets receives, from a new
/// store. Go: `measureFilteredRead` with a new store.
async fn measure_filtered_read(table: &ReadTable) -> u64 {
    let (store, received) = counted_store(table).await;
    // The connections' start-up is not the read's.
    store.event_by_seq(seq(1)).await.expect("connect");
    let before = received.load(Ordering::SeqCst);
    assert_eq!(read_aggregate(&store, "target").await.len(), 5);
    received.load(Ordering::SeqCst) - before
}

async fn checkpoint_watermarks(table: &ReadTable) -> Vec<i64> {
    let sql = format!(
        "SELECT (data->>'checkpoint_seq')::bigint FROM {} WHERE owner = 'system' AND schema_type = 'gap_filled_checkpoint_v1' ORDER BY seq",
        table.table
    );
    table
        .client
        .query(&sql, &[])
        .await
        .expect("checkpoints")
        .iter()
        .map(|row| row.get(0))
        .collect()
}

// Go: TestWatermark_GivenAReaderStartingAboveAnUnprovenSequence_WhenItReadsFar_ThenItRecordsNoCheckpoint
#[tokio::test]
async fn given_a_read_starting_above_a_held_sequence_when_it_reads_far_then_it_records_no_checkpoint()
 {
    let table = ReadTable::new().await;
    let held = table.hold("held").await;
    bulk_insert(&table, 5000).await;
    let since = QueryOptions::default().with_start(Start::AfterSeq(seq(held.seq)));
    assert!(
        ids_of(&table.store, aggregate("none"), since)
            .await
            .is_empty()
    );
    for watermark in checkpoint_watermarks(&table).await {
        assert!(
            watermark < held.seq,
            "a checkpoint claims {watermark}, at or above the held {}",
            held.seq
        );
    }
    drop(held);
}

// Go: TestWatermark_GivenPersistedCheckpoints_WhenReadHistoricallyOrBySequence_ThenNoCheckpointIsReturned
#[tokio::test]
async fn given_persisted_checkpoints_when_read_historically_or_by_sequence_then_none_is_returned() {
    let table = ReadTable::new().await;
    bulk_insert(&table, 3000).await;
    read_aggregate(&table.store, "none").await;
    let sql = format!(
        "SELECT seq FROM {} WHERE owner = 'system' AND schema_type = 'gap_filled_checkpoint_v1' ORDER BY seq LIMIT 1",
        table.table
    );
    let checkpoint: i64 = table
        .client
        .query_one(&sql, &[])
        .await
        .expect("a checkpoint")
        .get(0);
    let after = QueryOptions::default().with_start(Start::AfterSeq(seq(checkpoint - 1)));
    let read = read_all(&table.store, Vec::new(), after)
        .await
        .expect("read");
    assert!(
        read.iter()
            .all(|read| read.event.metadata.schema_type != "gap_filled_checkpoint_v1")
    );
    let by_seq = table
        .store
        .event_by_seq(seq(checkpoint))
        .await
        .expect_err("not found");
    assert_eq!(by_seq.kind(), gotoes::StoreErrorKind::EventNotFound);
}

// Go: TestWatermark_GivenAPersistedWatermark_WhenANewStoreReads_ThenItStartsFromTheWatermark
#[tokio::test]
async fn given_a_persisted_watermark_when_a_new_store_reads_then_it_starts_from_it() {
    let table = ReadTable::new().await;
    bulk_insert(&table, 20_000).await;
    read_aggregate(&table.other_store(), "none").await;
    append_targets(&table.other_store(), 5).await;
    let received = measure_filtered_read(&table).await;
    assert!(
        received < BYTES_ABOVE_WATERMARK_BOUND,
        "a new store read {received} bytes, below the watermark"
    );
}

// Go: TestWatermark_GivenCheckpointsWithDifferentDigitCounts_WhenANewStoreReads_ThenItStartsFromTheHighest
#[tokio::test]
async fn given_four_and_five_digit_checkpoints_when_a_new_store_reads_then_it_starts_from_the_highest()
 {
    let table = ReadTable::new().await;
    bulk_insert(&table, 5000).await;
    read_aggregate(&table.other_store(), "none").await;
    bulk_insert(&table, 15_000).await;
    read_aggregate(&table.other_store(), "none").await;
    append_targets(&table.other_store(), 5).await;
    let received = measure_filtered_read(&table).await;
    assert!(
        received < BYTES_ABOVE_WATERMARK_BOUND,
        "a new store read {received} bytes, below the highest checkpoint"
    );
}

// Go: TestWatermark_GivenAnEventErasedBelowTheWatermark_WhenHistoryIsRead_ThenTheHoleIsNotCheckedAgain
#[tokio::test]
async fn given_an_event_erased_below_the_watermark_when_read_then_the_hole_is_not_filled() {
    let table = ReadTable::new().await;
    append_targets(&table.store, 1).await;
    let erased = table
        .store
        .add_event(super::quote("erased", "erase-me"))
        .await
        .expect("append");
    bulk_insert(&table, 3000).await;
    read_aggregate(&table.store, "none").await;
    let scope =
        gotoes::EraseScope::new("ordering", "quotes", "delivery", "erase-me").expect("a scope");
    let count = table.store.erase_aggregate_events(&scope).await;
    assert_eq!(count.expect("the erasure"), 1);
    let read = tokio::time::timeout(WAIT, read_aggregate(&table.store, "target"))
        .await
        .expect("in time");
    assert_eq!(read, ["target-0"]);
    assert_eq!(table.count(&format!("seq = {}", erased.get())).await, 0);
}

// New (slice Q2; adversary, N4): a historical LatestN read advances the
// watermark from the persisted one before it selects its latest N, and
// records the checkpoint that advance proves, as a read from the start
// does.
#[tokio::test]
async fn given_a_table_without_a_checkpoint_when_a_latest_n_read_starts_then_it_records_one() {
    let table = ReadTable::new().await;
    bulk_insert(&table, 3000).await;
    assert!(checkpoint_watermarks(&table).await.is_empty());
    let options =
        QueryOptions::default().with_start(Start::LatestN(2.try_into().expect("not zero")));
    let read = read_all(&table.store, Vec::new(), options)
        .await
        .expect("a read");
    assert_eq!(read.len(), 2);
    assert!(
        !checkpoint_watermarks(&table).await.is_empty(),
        "no checkpoint recorded"
    );
}
