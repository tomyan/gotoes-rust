//! Historical reads from the persisted watermark. Go:
//! `watermark_guard_test.go` and `watermark_persistence_test.go` at
//! d9c89c7. Go counts the rows a read transfers with a recording driver;
//! here the store reads through a TCP relay that counts the bytes the
//! server sends.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use gotoes::{EventStore, Filter, QueryOptions, Start};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::{ReadTable, WAIT, ids_of, read_all, seq};
use crate::database_tests::cluster_config;
use gotoes::StoreError as _;

use crate::PostgresStore;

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
async fn read_aggregate(store: &PostgresStore, id: &str) -> Vec<String> {
    ids_of(store, aggregate(id), QueryOptions::default()).await
}

/// Appends `count` events of aggregate `target`. Go: `appendTargets`.
async fn append_targets(store: &PostgresStore, count: usize) {
    for index in 0..count {
        let params = super::quote(&format!("target-{index}"), "target");
        store.add_event(params).await.expect("append a target");
    }
}

/// A loopback port relaying to the run's cluster, and the count of bytes
/// the server has sent through it.
async fn counting_relay() -> (u16, Arc<AtomicU64>) {
    let config = cluster_config();
    let socket = match (config.get_hosts(), config.get_ports()) {
        ([tokio_postgres::config::Host::Unix(directory), ..], [port, ..]) => {
            directory.join(format!(".s.PGSQL.{port}"))
        }
        other => panic!("the run's cluster is on a Unix socket, not {other:?}"),
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a loopback port");
    let port = listener.local_addr().expect("its address").port();
    let received = Arc::new(AtomicU64::new(0));
    let counted = Arc::clone(&received);
    tokio::spawn(async move {
        while let Ok((inbound, _)) = listener.accept().await {
            let Ok(outbound) = tokio::net::UnixStream::connect(&socket).await else {
                continue;
            };
            let (mut client_read, client_write) = inbound.into_split();
            let (server_read, mut server_write) = outbound.into_split();
            tokio::spawn(async move {
                let _ = tokio::io::copy(&mut client_read, &mut server_write).await;
            });
            tokio::spawn(count_into(server_read, client_write, Arc::clone(&counted)));
        }
    });
    (port, received)
}

/// Copies what the server sends to the client, adding its length to
/// `counted`.
async fn count_into(
    mut server_read: tokio::net::unix::OwnedReadHalf,
    mut client_write: tokio::net::tcp::OwnedWriteHalf,
    counted: Arc<AtomicU64>,
) {
    let mut buffer = vec![0_u8; 64 * 1024];
    while let Ok(read) = server_read.read(&mut buffer).await {
        if read == 0 || client_write.write_all(&buffer[..read]).await.is_err() {
            return;
        }
        counted.fetch_add(read as u64, Ordering::SeqCst);
    }
}

/// A new store on the table through a counting relay, as a process
/// starting would, and its byte count.
async fn counted_store(table: &ReadTable) -> (PostgresStore, Arc<AtomicU64>) {
    let (port, received) = counting_relay().await;
    // A new configuration: `host` adds a host to those a configuration
    // has, and the cluster's is its Unix socket.
    let cluster = cluster_config();
    let mut config = tokio_postgres::Config::new();
    config
        .host("127.0.0.1")
        .port(port)
        .user(cluster.get_user().expect("the cluster's user"))
        .dbname("postgres");
    (table.store_with(config), received)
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

// Go: TestWatermark_GivenAnEventErasedBelowTheWatermark_WhenHistoryIsRead_ThenTheHoleIsNotCheckedAgain,
// the erasure a DELETE (EraseAggregateEvents is slice E7's)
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
    table
        .execute(&format!(
            "DELETE FROM {{table}} WHERE seq = {}",
            erased.get()
        ))
        .await;
    let read = tokio::time::timeout(WAIT, read_aggregate(&table.store, "target"))
        .await
        .expect("in time");
    assert_eq!(read, ["target-0"]);
    assert_eq!(table.count(&format!("seq = {}", erased.get())).await, 0);
}
