//! A historical read on a writable store whose writes the server refuses:
//! a read-only connection (SQLSTATE 25006) or a role without INSERT
//! (42501). Go: `historical_refused_fill_test.go` and
//! `checkpoint_refusal_test.go` at d9c89c7.

use std::time::Duration;

use gotoes::{EventStore, Filter, QueryOptions};

use super::{ReadTable, WAIT, read_all};
use crate::database_tests::poll_next;
use crate::{Store, Warning};

/// Inserts `count` rows with SQL, as Go's `bulkInsert`.
async fn bulk_insert(table: &ReadTable, count: i64) {
    table
        .execute(&format!(
            "INSERT INTO {{table}} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
             SELECT 'bulk-' || n, 'ordering', NOW(), 'quote_received_v1', 'delivery', 'delivery-1', 'quotes', '{{}}'
             FROM generate_series(1, {count}) AS n"
        ))
        .await;
}

fn fill_refusals(table: &ReadTable) -> Vec<(String, i64)> {
    let warnings = table.warnings();
    warnings
        .iter()
        .filter_map(|warning| match warning {
            Warning::FillRefused(refused) => Some((refused.table.to_string(), refused.seq.get())),
            _ => None,
        })
        .collect()
}

fn checkpoint_refusals(table: &ReadTable) -> Vec<String> {
    let warnings = table.warnings();
    warnings
        .iter()
        .filter_map(|warning| match warning {
            Warning::CheckpointRefused(refused) => Some(refused.to_string()),
            _ => None,
        })
        .collect()
}

/// Reads past `below-hole` and returns the task that reads the next item.
async fn read_after_the_first(store: Store) -> tokio::task::JoinHandle<Option<String>> {
    let mut stream = store
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    let first = tokio::time::timeout(WAIT, poll_next(&mut stream))
        .await
        .expect("in time");
    assert_eq!(
        first.expect("an item").expect("an event").event.metadata.id,
        "below-hole"
    );
    tokio::spawn(async move {
        poll_next(&mut stream)
            .await
            .map(|item| item.expect("an event").event.metadata.id)
    })
}

// Go: TestHistoricalRead_GivenAWritableStoreOnAReadOnlyConnection_WhenItsFillAtAHoleIsRefused_ThenItWaitsWarnsOnceAndGoesOnOnceTheAppendCommits
#[tokio::test]
async fn given_a_read_only_connection_when_its_fill_is_refused_then_it_waits_warns_once_and_goes_on()
 {
    let table = ReadTable::new().await;
    table.append("below-hole").await;
    let held = table.hold("held").await;
    table.append("above-hole").await;
    let at = held.seq;
    let reading = read_after_the_first(table.read_only_store()).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        !reading.is_finished(),
        "the read returned at the refused fill"
    );
    assert_eq!(fill_refusals(&table), [(table.table.to_string(), at)]);
    let warning = table.warnings()[0].to_string();
    assert!(
        warning.starts_with("postgresstore: a historical read's gap fill was refused"),
        "{warning}"
    );
    assert!(
        warning.contains(&format!("table {}, sequence {at}: ", table.table)),
        "{warning}"
    );
    held.commit().await;
    let got = tokio::time::timeout(WAIT, reading)
        .await
        .expect("in time")
        .expect("the read");
    assert_eq!(got.as_deref(), Some("held"));
}

// Go: TestHistoricalRead_GivenARoleWithoutInsert_WhenItsFillAtARolledBackHoleIsRefused_ThenItRetriesTheFillAndGoesOnOnceInsertIsGranted
#[tokio::test]
async fn given_a_role_without_insert_when_its_fill_is_refused_then_it_retries_until_insert_is_granted()
 {
    let table = ReadTable::new().await;
    table.append("below-hole").await;
    let held = table.hold("rolled-back").await;
    table.append("above-hole").await;
    held.rollback().await;
    let (store, grant) = table.select_only_store().await;
    let reading = read_after_the_first(store).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        !reading.is_finished(),
        "the read returned at the refused fill"
    );
    assert_eq!(fill_refusals(&table).len(), 1);
    table.execute(&grant).await;
    let got = tokio::time::timeout(WAIT, reading)
        .await
        .expect("in time")
        .expect("the read");
    assert_eq!(got.as_deref(), Some("above-hole"));
    assert_eq!(fill_refusals(&table).len(), 1);
}

fn matching_none() -> Vec<Filter> {
    vec![Filter::default().with_aggregate_ids(vec!["none".to_owned()])]
}

// Go: TestWatermark_GivenAReadOnlyConnection_WhenAReadWouldRecordACheckpoint_ThenTheReadSucceedsAndAWarningNamesTheTable
#[tokio::test]
async fn given_a_read_only_connection_when_a_read_would_record_a_checkpoint_then_it_succeeds_and_warns()
 {
    let table = ReadTable::new().await;
    bulk_insert(&table, 5000).await;
    let store = table.read_only_store();
    assert!(
        read_all(&store, matching_none(), QueryOptions::default())
            .await
            .expect("read")
            .is_empty()
    );
    let refusals = checkpoint_refusals(&table);
    assert_eq!(refusals.len(), 1, "{refusals:?}");
    assert!(
        refusals[0].starts_with("postgresstore: a watermark checkpoint was refused"),
        "{}",
        refusals[0]
    );
    assert!(
        refusals[0].contains(&format!("table {}, watermark 5000: ", table.table)),
        "{}",
        refusals[0]
    );
    assert_eq!(
        table
            .count("schema_type = 'gap_filled_checkpoint_v1'")
            .await,
        0
    );
}

// Go: TestWatermark_GivenAReadOnlyConnection_WhenReadsPassSeveralCheckpointIntervals_ThenTheStoreWarnsOnceAndEachReadTriesAgain,
// but for its count of the INSERTs each read sends, which Go counts with a
// recording driver: that a refused checkpoint is tried again at the next
// due call is slice E4's test of `record_watermark_if_due`.
#[tokio::test]
async fn given_a_read_only_connection_when_reads_pass_several_intervals_then_the_store_warns_once()
{
    let table = ReadTable::new().await;
    bulk_insert(&table, 25_000).await;
    let store = table.read_only_store();
    for _ in 0..2 {
        assert!(
            read_all(&store, matching_none(), QueryOptions::default())
                .await
                .expect("read")
                .is_empty()
        );
    }
    assert_eq!(checkpoint_refusals(&table).len(), 1);
    assert_eq!(table.warnings().len(), 1, "{:?}", table.warnings());
}

// Go: TestWatermark_GivenARoleWithoutInsert_WhenAHistoricalReadPassesACheckpointInterval_ThenItReturnsEveryEventAndAWarningNamesTheTable
#[tokio::test]
async fn given_a_role_without_insert_when_a_read_passes_an_interval_then_every_event_is_read_and_it_warns()
 {
    let table = ReadTable::new().await;
    let batch = table.append_batch("bulk", 1000).await;
    let (store, _) = table.select_only_store().await;
    let read = read_all(&store, Vec::new(), QueryOptions::default())
        .await
        .expect("read");
    assert_eq!(read.len(), batch.len());
    let refusals = checkpoint_refusals(&table);
    assert_eq!(refusals.len(), 1, "{refusals:?}");
    assert!(refusals[0].contains(&format!("table {}", table.table)));
    assert_eq!(
        table
            .count("schema_type = 'gap_filled_checkpoint_v1'")
            .await,
        0
    );
}

// Go: recordIfAnchored (ordered_reader.go): a checkpoint that fails other
// than by a refused write ends the read; no Go test.
#[tokio::test]
async fn given_a_checkpoint_that_fails_otherwise_then_the_read_fails_naming_it() {
    let table = ReadTable::new().await;
    table.append_batch("bulk", 1000).await;
    table
        .execute(
            "CREATE FUNCTION {table}_refuse() RETURNS trigger LANGUAGE plpgsql AS $$
             BEGIN IF NEW.schema_type = 'gap_filled_checkpoint_v1' THEN RAISE EXCEPTION 'no checkpoints here'; END IF; RETURN NEW; END $$;
             CREATE TRIGGER {table}_refuse BEFORE INSERT ON {table} FOR EACH ROW EXECUTE FUNCTION {table}_refuse()",
        )
        .await;
    let failed = read_all(&table.store, Vec::new(), QueryOptions::default())
        .await
        .expect_err("fails");
    assert!(
        failed
            .to_string()
            .starts_with("record watermark checkpoint 1000: "),
        "{failed}"
    );
    assert!(
        failed.to_string().contains("no checkpoints here"),
        "{failed}"
    );
    assert!(checkpoint_refusals(&table).is_empty());
}

// Go: warnFillRefusedOnce, once for each read (its fillRefusalWarned is
// the reader's): two reads on one store warn twice.
#[tokio::test]
async fn given_two_reads_on_one_store_when_each_fill_is_refused_then_each_read_warns_once() {
    let table = ReadTable::new().await;
    table.append("below-hole").await;
    let held = table.hold("held").await;
    table.append("above-hole").await;
    let store = table.read_only_store();
    let first = read_after_the_first(store.handle()).await;
    let second = read_after_the_first(store).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(fill_refusals(&table).len(), 2);
    held.commit().await;
    for reading in [first, second] {
        let got = tokio::time::timeout(WAIT, reading)
            .await
            .expect("in time")
            .expect("the read");
        assert_eq!(got.as_deref(), Some("held"));
    }
    assert_eq!(fill_refusals(&table).len(), 2);
}
