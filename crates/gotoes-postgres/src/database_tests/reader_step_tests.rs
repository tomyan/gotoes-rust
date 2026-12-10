//! Tests of the shared reader's steps that query the table: the proof at
//! start, the prefill and the advance that reads rows into the buffer, on
//! a table of their own in the run's cluster. The comment above each names
//! the Go test whose assertions on the buffer it ports; Go makes them
//! through `Start`, whose other assertions are in
//! `live_tests/lifecycle_tests.rs`.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use gotoes::Seq;
use tokio_postgres::Client;

use super::{applied_table, cluster_config, connect};
use crate::database_tests::{core_store, pool};
use crate::fixture_tests::seq;
use crate::shared_reader::SharedReader;
use crate::{Store, TableName};

/// How long one step may take. Each takes milliseconds here; a step that
/// never ends, which a wrong loop gives, fails at 1.5 s, well within the
/// mutation gate's time for the whole run.
const STEP_DEADLINE: Duration = Duration::from_millis(1500);

/// `step`'s outcome, which must come within [`STEP_DEADLINE`].
async fn within<T>(step: impl Future<Output = T>) -> T {
    tokio::time::timeout(STEP_DEADLINE, step)
        .await
        .expect("the step ends within its deadline")
}

/// A table, a client on it, a store on it and a reader of the default
/// bound.
struct ReaderTable {
    client: Client,
    table: TableName,
    store: Store,
    reader: Arc<SharedReader>,
}

impl ReaderTable {
    async fn new() -> Self {
        let mut client = connect().await;
        let table = applied_table(&mut client, "test_reader_").await;
        let config = cluster_config();
        let pool = pool(config.clone(), 2);
        let store = core_store(pool, config, table.clone());
        Self {
            client,
            table,
            store,
            reader: Arc::new(SharedReader::new(64 << 20)),
        }
    }

    /// Appends `count` quotes, each with a payload of `bytes` bytes, in one
    /// statement.
    async fn append(&self, count: i64, bytes: usize) {
        let payload = format!("{{\"note\": \"{}\"}}", "x".repeat(bytes));
        self.client
            .execute(
                &format!(
                    "INSERT INTO {} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
                     SELECT 'quote-' || gen_random_uuid() || '-' || $2::text, 'default', now(), 'quote_received_v1', 'delivery', 'd1', 'quotes', $1::text::jsonb
                     FROM generate_series(1, $3::bigint) AS n",
                    self.table
                ),
                &[&payload, &bytes.to_string(), &count],
            )
            .await
            .expect("append the quotes");
    }

    async fn count(&self, condition: &str) -> i64 {
        self.client
            .query_one(
                &format!("SELECT COUNT(*) FROM {} WHERE {condition}", self.table),
                &[],
            )
            .await
            .expect("count")
            .get(0)
    }
}

// Go: TestBufferPrefill_GivenATableOfFifteenHundredRows_WhenStarted_ThenTheBufferHoldsTheLastThousandEndingAtTheTip
#[tokio::test]
async fn given_fifteen_hundred_rows_when_proven_and_prefilled_then_the_buffer_holds_the_last_thousand()
 {
    let table = ReaderTable::new().await;
    table.append(1500, 8).await;
    within(table.store.prove_to_tip(&table.reader))
        .await
        .expect("the proof");
    within(table.store.prefill(&table.reader))
        .await
        .expect("the prefill");
    let stats = table.reader.stats();
    assert_eq!(stats.entries, 1000);
    assert_eq!(stats.held, Some(seq(501)..=seq(1500)));
    assert_eq!(stats.watermark, Some(seq(1500)));
    let below = table.reader.read(None, |_| true);
    assert_eq!(
        below.floor,
        Some(seq(500)),
        "the rows below the floor are left to the table"
    );
}

// Go: TestBufferPrefill_GivenFiveRowsOfOneMegabyte_WhenStarted_ThenTheBufferHoldsFour
#[tokio::test]
async fn given_five_rows_of_one_megabyte_when_prefilled_then_the_buffer_holds_four() {
    let table = ReaderTable::new().await;
    table.append(5, 1 << 20).await;
    within(table.store.prove_to_tip(&table.reader))
        .await
        .expect("the proof");
    within(table.store.prefill(&table.reader))
        .await
        .expect("the prefill");
    let stats = table.reader.stats();
    assert_eq!(stats.entries, 4);
    assert_eq!(stats.held, Some(seq(2)..=seq(5)));
    assert!(stats.bytes >= 4 << 20, "{}", stats.bytes);
    assert_eq!(table.reader.read(None, |_| true).floor, Some(seq(1)));
}

// No Go test: a prefill that reads every row leaves no floor, so a stream
// from the beginning reads the buffer alone.
#[tokio::test]
async fn given_fewer_rows_than_the_limits_when_prefilled_then_the_buffer_holds_every_row_and_has_no_floor()
 {
    let table = ReaderTable::new().await;
    table.append(3, 8).await;
    within(table.store.prove_to_tip(&table.reader))
        .await
        .expect("the proof");
    within(table.store.prefill(&table.reader))
        .await
        .expect("the prefill");
    assert_eq!(table.reader.stats().held, Some(seq(1)..=seq(3)));
    assert_eq!(table.reader.read(None, |_| true).floor, None);
}

// Go: TestBufferPrefill_GivenARolledBackHoleAndNoCheckpoint_WhenStarted_ThenTheProofFillsTheHoleAndTheReaderRecordsACheckpoint
// (the proof's half; the reader's checkpoint is in
// `live_tests/lifecycle_tests.rs`).
#[tokio::test]
async fn given_a_rolled_back_hole_when_proven_then_the_hole_is_filled_and_the_watermark_passes_it()
{
    let table = ReaderTable::new().await;
    table.append(6, 8).await;
    table
        .client
        .batch_execute(&format!(
            "BEGIN; SELECT nextval(pg_get_serial_sequence('{0}', 'seq')); ROLLBACK",
            table.table
        ))
        .await
        .expect("take a sequence and roll it back");
    table.append(6, 8).await;
    within(table.store.prove_to_tip(&table.reader))
        .await
        .expect("the proof");
    assert_eq!(
        table
            .count("schema_type = 'gap_marker_v1' AND seq = 7")
            .await,
        1
    );
    assert_eq!(table.reader.current(), Some(seq(13)));
    assert_eq!(table.reader.stats().entries, 0, "the proof reads no rows");
}

// No Go test of its own: Go's `advanceToTip` and `takeRows`, which every
// live stream test drives. The rows of the proven range are taken, the gap
// marker is not, and the watermark is the tip.
#[tokio::test]
async fn given_appends_and_a_hole_when_advanced_then_the_buffer_takes_every_row_but_the_marker() {
    let table = ReaderTable::new().await;
    table.append(2, 8).await;
    table
        .client
        .batch_execute(&format!(
            "BEGIN; SELECT nextval(pg_get_serial_sequence('{0}', 'seq')); ROLLBACK",
            table.table
        ))
        .await
        .expect("take a sequence and roll it back");
    table.append(2, 8).await;
    let mut moved = table.reader.subscribe();
    moved.borrow_and_update();
    within(table.store.advance_to_tip(&table.reader))
        .await
        .expect("the advance");
    let stats = table.reader.stats();
    assert_eq!(stats.held, Some(seq(1)..=seq(5)));
    assert_eq!(stats.entries, 4, "the gap marker at 3 is not taken");
    assert_eq!(stats.watermark, Some(seq(5)));
    assert!(moved.has_changed().expect("held"), "the streams are woken");
    let found = table.reader.read(Some(seq(2)), |_| true);
    let crate::buffer::reader_buffer::ReadOutcome::Found(entry) = found.outcome else {
        panic!("an entry above 2: {found:?}");
    };
    assert_eq!(entry.metadata.seq, Seq::try_from(4).expect("4"));
}

// No Go test: the proof and the advance on an empty table end at once,
// move no watermark and wake no stream, as Go's loops end when an advance
// does not move.
#[tokio::test]
async fn given_an_empty_table_when_proven_and_advanced_then_nothing_moves_and_no_stream_is_woken() {
    let table = ReaderTable::new().await;
    let mut moved = table.reader.subscribe();
    moved.borrow_and_update();
    within(table.store.prove_to_tip(&table.reader))
        .await
        .expect("the proof");
    within(table.store.advance_to_tip(&table.reader))
        .await
        .expect("the advance");
    assert_eq!(table.reader.current(), None);
    assert!(!moved.has_changed().expect("held"), "no stream is woken");
}

// No Go test: a proof from a watermark already held reads on from it, and
// one with nothing above it publishes nothing.
#[tokio::test]
async fn given_a_proven_table_when_more_rows_come_then_the_next_proof_goes_on_from_the_watermark() {
    let table = ReaderTable::new().await;
    table.append(2, 8).await;
    within(table.store.prove_to_tip(&table.reader))
        .await
        .expect("the proof");
    table.append(3, 8).await;
    within(table.store.advance_to_tip(&table.reader))
        .await
        .expect("the advance");
    assert_eq!(
        table.reader.stats().held,
        Some(seq(3)..=seq(5)),
        "only the rows above 2 are read"
    );
    let mut moved = table.reader.subscribe();
    moved.borrow_and_update();
    within(table.store.prove_to_tip(&table.reader))
        .await
        .expect("the proof");
    within(table.store.advance_to_tip(&table.reader))
        .await
        .expect("the advance");
    assert!(
        !moved.has_changed().expect("held"),
        "nothing above the watermark: no wake"
    );
}

// Go: proveToTip's loop over advanceWatermark's pages (shared_reader.go):
// a proof of more than one page of 10,000 sequences reaches the tip.
#[tokio::test]
async fn given_more_than_a_page_of_rows_when_proven_then_the_watermark_reaches_the_tip() {
    let table = ReaderTable::new().await;
    table.append(10_001, 1).await;
    within(table.store.prove_to_tip(&table.reader))
        .await
        .expect("the proof");
    assert_eq!(table.reader.current(), Some(seq(10_001)));
}

// Go: takeRows raises the watermark to the end of the range it read
// (shared_reader_buffer.go): a checkpoint row at the tip, which is not
// taken, is passed all the same, so the next advance does not read it
// again.
#[tokio::test]
async fn given_a_checkpoint_row_at_the_tip_when_advanced_then_the_watermark_passes_it() {
    let table = ReaderTable::new().await;
    table.append(2, 8).await;
    table
        .client
        .batch_execute(&format!(
            "INSERT INTO {} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
             VALUES ('contiguous-2', 'system', now(), 'gap_filled_checkpoint_v1', 'watermark', 'contiguous', 'system', '{{\"checkpoint_seq\": 2}}')",
            table.table
        ))
        .await
        .expect("record a checkpoint");
    within(table.store.advance_to_tip(&table.reader))
        .await
        .expect("the advance");
    let stats = table.reader.stats();
    assert_eq!(stats.watermark, Some(seq(3)));
    assert_eq!(stats.entries, 2, "the checkpoint is not taken");
}

// Go: readNewest stops once the payload read reaches 4 MiB (`>=`,
// shared_reader_buffer.go): a newest row of exactly 4 MiB is the only one
// read, and the floor is set below it.
#[tokio::test]
async fn given_a_newest_row_of_exactly_four_mebibytes_when_prefilled_then_it_alone_is_read() {
    let table = ReaderTable::new().await;
    table.append(1, 8).await;
    // The stored payload is `{"note": "<x...>"}`: 12 bytes around the text.
    table.append(1, (4 << 20) - 12).await;
    within(table.store.prove_to_tip(&table.reader))
        .await
        .expect("the proof");
    within(table.store.prefill(&table.reader))
        .await
        .expect("the prefill");
    let stats = table.reader.stats();
    assert_eq!(stats.bytes, 4 << 20);
    assert_eq!(stats.held, Some(seq(2)..=seq(2)));
    let below = table.reader.read(None, |_| true);
    assert_eq!(below.floor, Some(seq(1)));
}

// Go: fillOrStop (contiguity.go) and
// TestFillOrStop_GivenAFillThatDoesNotWaitAndFails_ThenTheSequenceIsRecorded,
// with a fill that does not wait and finds its sequence held: the advance
// gives its hole recorder the first missing sequence before its fill
// waits, and a later one when its fill without waiting does not fill it.
#[tokio::test]
async fn given_a_hole_and_a_held_sequence_when_advanced_then_each_is_recorded_where_the_advance_meets_it()
 {
    let table = ReaderTable::new().await;
    table.append(1, 8).await;
    table
        .client
        .batch_execute(&format!(
            "BEGIN; SELECT nextval(pg_get_serial_sequence('{0}', 'seq')); ROLLBACK",
            table.table
        ))
        .await
        .expect("take a sequence and roll it back");
    let held = super::read_tests::hold(&table.table, "in-flight", "delivery-1").await;
    table.append(1, 8).await;
    let recorded = std::sync::Mutex::new(Vec::new());
    let hook = |seq: Seq| recorded.lock().expect("lock").push(seq.get());
    let advanced = within(table.store.advance_watermark(1, Some(&hook))).await;
    assert_eq!(
        advanced.advance.watermark, 2,
        "it stops below the held sequence"
    );
    let recorded = recorded.lock().expect("lock").clone();
    assert_eq!(
        recorded,
        [2, held.seq],
        "the hole before its fill, the held one once not filled"
    );
    held.rollback().await;
}

/// Returns once `reader`'s watermark is at `count` and it holds `count`
/// entries, looking every 10 ms.
async fn taken(reader: &SharedReader, count: i64) {
    let count_entries = usize::try_from(count).expect("a count");
    loop {
        let stats = reader.stats();
        if stats.watermark == Some(seq(count)) && stats.entries == count_entries {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

// Go: runPartialProgressCases, "Given committed events below a held
// sequence, when a live reader starts, then it delivers them before waiting
// for the held one", in the state Go's live run without notifications
// reaches and the store's tests with notifications do not: one advance
// meets two committed rows, a held sequence and a committed row above it.
// The rows below must reach the buffer, and the streams, while the advance
// waits on the held sequence (reviews/E9/adversary.md, P1b).
#[tokio::test]
async fn given_rows_below_a_held_sequence_when_the_reader_advances_then_it_takes_them_before_it_waits()
 {
    let table = ReaderTable::new().await;
    table.append(2, 8).await;
    let held = super::read_tests::hold(&table.table, "in-flight", "delivery-1").await;
    table.append(1, 8).await;
    let advance = table.store.advance_to_tip(&table.reader);
    let checked = async {
        let taken = tokio::time::timeout(Duration::from_secs(1), taken(&table.reader, 2)).await;
        let stats = table.reader.stats();
        held.rollback().await;
        (taken, stats)
    };
    let (advanced, (taken, stats)) = within(async { tokio::join!(advance, checked) }).await;
    assert!(
        taken.is_ok(),
        "the rows below the held sequence are taken while it is held: {stats:?}"
    );
    advanced.expect("the advance");
    assert_eq!(
        table.reader.stats().watermark,
        Some(seq(4)),
        "the advance ends past the rolled-back sequence"
    );
}
