//! The gap fill on its own, and the advance's pass over a sequence erased
//! below the persisted watermark.

use std::time::{Duration, Instant};

use gotoes::{Clock, EventStore, QueryOptions};
use time::OffsetDateTime;

use super::{ReadTable, WINDOW, ids_of, pool_of, seq};
use crate::PostgresStore;
use crate::database_tests::{cluster_config, connect};
use crate::gap_fill::{fill_gap, fill_gap_without_waiting};

/// A table with `first`, a sequence held open, and `later`; the held
/// append's sequence.
async fn with_a_hole(table: &ReadTable) -> super::Held {
    table.append("first").await;
    let held = table.hold("held").await;
    table.append("later").await;
    held
}

/// The system's wall time and a monotonic time that does not move, so
/// that a store's cached persisted watermark stays fresh however long a
/// test takes between its reads.
#[derive(Clone)]
struct HeldInstant(Instant);

impl Clock for HeldInstant {
    type Sleep = tokio::time::Sleep;

    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc()
    }

    fn instant(&self) -> Instant {
        self.0
    }

    fn sleep(&self, duration: Duration) -> Self::Sleep {
        tokio::time::sleep(duration)
    }
}

/// A store on the table whose monotonic time does not move: the
/// persisted watermark it loads at its first read is the one every later
/// read uses.
fn cached_reader(table: &ReadTable) -> PostgresStore<deadpool_postgres::Pool, HeldInstant> {
    PostgresStore::from_source(
        pool_of(cluster_config(), 4),
        cluster_config(),
        tokio_postgres::NoTls,
        table.table.clone(),
    )
    .with_clock(HeldInstant(Instant::now()))
}

async fn schema_type_at(table: &ReadTable, at: i64) -> Option<String> {
    let sql = format!("SELECT schema_type FROM {} WHERE seq = $1", table.table);
    table
        .client
        .query_opt(&sql, &[&at])
        .await
        .expect("read the row")
        .map(|row| row.get(0))
}

// Go: TestGapFill_GivenANoWaitFill_ThenItIsOneMessageHoldingSetLocalAndTheInsertWithNoBindParameters,
// at the fill: the message holds two statements, which PostgreSQL refuses
// in the extended protocol, so its success shows it went as one simple
// query; the store's Start, which Go's test drives it through, is slice
// E5's.
#[tokio::test]
async fn given_a_rolled_back_sequence_when_filled_without_waiting_then_one_message_commits_a_marker()
 {
    let table = ReadTable::new().await;
    let held = with_a_hole(&table).await;
    let at = held.seq;
    held.rollback().await;
    let client = connect().await;
    let filled =
        fill_gap_without_waiting(&client, &table.table, seq(at), OffsetDateTime::now_utc()).await;
    assert!(filled.expect("the fill"));
    assert_eq!(
        schema_type_at(&table, at).await.as_deref(),
        Some("gap_marker_v1")
    );
    let id: String = table
        .client
        .query_one(
            &format!("SELECT id FROM {} WHERE seq = $1", table.table),
            &[&at],
        )
        .await
        .expect("the marker")
        .get(0);
    assert!(
        id.starts_with(&format!("gap-{at}-")) && id.len() == format!("gap-{at}-").len() + 26,
        "{id}"
    );
}

// Go: TestGapFill_GivenAReaderFrozenAfterItsNoWaitFillReachedTheServer_ThenAnotherReadersFillAtThatSequenceDoesNotWait,
// without its freezing proxy (slice E8): a no-wait fill commits at the end
// of its message, so a waiting fill at the same sequence after it does not
// wait.
#[tokio::test]
async fn given_a_no_wait_fill_then_a_waiting_fill_at_its_sequence_does_not_wait() {
    let table = ReadTable::new().await;
    let held = with_a_hole(&table).await;
    let at = held.seq;
    held.rollback().await;
    let (first, second) = (connect().await, connect().await);
    let now = OffsetDateTime::now_utc();
    assert!(
        fill_gap_without_waiting(&first, &table.table, seq(at), now)
            .await
            .expect("filled")
    );
    let started = Instant::now();
    fill_gap(&second, &table.table, seq(at), now)
        .await
        .expect("filled");
    assert!(
        started.elapsed() < Duration::from_millis(200),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(table.count(&format!("seq = {at}")).await, 1);
}

// Go: fillGapWithoutWaiting's lock_not_available (gap_fill.go); no Go test
// of the fill alone.
#[tokio::test]
async fn given_a_held_sequence_when_filled_without_waiting_then_it_is_not_filled_at_once() {
    let table = ReadTable::new().await;
    let held = with_a_hole(&table).await;
    let client = connect().await;
    let started = Instant::now();
    let filled = fill_gap_without_waiting(
        &client,
        &table.table,
        seq(held.seq),
        OffsetDateTime::now_utc(),
    )
    .await;
    assert!(!filled.expect("no failure"));
    assert!(
        started.elapsed() < Duration::from_millis(200),
        "{:?}",
        started.elapsed()
    );
    let at = held.seq;
    held.commit().await;
    assert_eq!(
        schema_type_at(&table, at).await.as_deref(),
        Some("quote_received_v1")
    );
}

// Go: fillGap's wait for the transaction holding the sequence (gap_fill.go,
// docs/design/event-storage.md detail 2); no Go test of the fill alone.
#[tokio::test]
async fn given_a_held_sequence_when_filled_waiting_then_it_waits_and_a_rollback_leaves_the_marker()
{
    for commit in [true, false] {
        let table = ReadTable::new().await;
        let held = with_a_hole(&table).await;
        let at = held.seq;
        let name = table.table.clone();
        let fill = tokio::spawn(async move {
            let client = connect().await;
            fill_gap(&client, &name, seq(at), OffsetDateTime::now_utc()).await
        });
        tokio::time::sleep(WINDOW).await;
        assert!(!fill.is_finished(), "the fill did not wait");
        if commit {
            held.commit().await;
        } else {
            held.rollback().await;
        }
        fill.await.expect("the fill").expect("filled");
        let want = if commit {
            "quote_received_v1"
        } else {
            "gap_marker_v1"
        };
        assert_eq!(schema_type_at(&table, at).await.as_deref(), Some(want));
    }
}

// Go: TestAdvanceWatermark_GivenAReaderWhoseCachedPersistedWatermarkIsBelowAnErasedSequence_ThenItPassesOverItWithoutAGapMarker,
// with the erasure a DELETE (slice E7) and the checkpoint recorded by a
// second store's read in place of a started store's reader (slice E5).
#[tokio::test]
async fn given_a_cached_watermark_below_an_erased_sequence_then_the_read_passes_it_without_a_marker()
 {
    let table = ReadTable::new().await;
    let erased = table.append("to-erase").await;
    let reader = cached_reader(&table);
    assert_eq!(
        ids_of(&reader, Vec::new(), QueryOptions::default()).await,
        ["to-erase"]
    );
    let bulk = table.append_batch("bulk", 1000).await;
    let second = table.other_store();
    assert_eq!(
        ids_of(&second, Vec::new(), QueryOptions::default())
            .await
            .len(),
        1001
    );
    assert_eq!(
        table
            .count("schema_type = 'gap_filled_checkpoint_v1'")
            .await,
        1
    );
    table
        .execute(&format!(
            "DELETE FROM {{table}} WHERE seq = {}",
            erased.get()
        ))
        .await;
    assert_eq!(
        ids_of(&reader, Vec::new(), QueryOptions::default()).await,
        bulk
    );
    assert_eq!(table.count(&format!("seq = {}", erased.get())).await, 0);
    let read = reader.event_by_seq(erased).await;
    assert!(read.is_err());
}

/// A client whose transactions are read only.
async fn read_only_client() -> tokio_postgres::Client {
    let client = connect().await;
    client
        .batch_execute("SET default_transaction_read_only = on")
        .await
        .expect("read only");
    client
}

// Go: gapFillError (gap_fill.go) for a fill the server refuses: its text,
// its cause and refusedFill's reading of it; no Go test of the fill alone.
#[tokio::test]
async fn given_a_read_only_connection_then_each_fill_fails_naming_the_sequence_and_the_refusal() {
    let table = ReadTable::new().await;
    let held = with_a_hole(&table).await;
    let at = held.seq;
    held.rollback().await;
    let client = read_only_client().await;
    let now = OffsetDateTime::now_utc();
    let without_waiting = fill_gap_without_waiting(&client, &table.table, seq(at), now).await;
    let waiting = fill_gap(&client, &table.table, seq(at), now).await;
    for failure in [
        without_waiting.expect_err("refused"),
        waiting.expect_err("refused"),
    ] {
        assert_eq!(
            failure.to_string(),
            format!("fill gap at sequence {at}: cannot execute INSERT in a read-only transaction")
        );
        let source = std::error::Error::source(&failure)
            .and_then(|source| source.downcast_ref::<tokio_postgres::Error>())
            .and_then(tokio_postgres::Error::code);
        assert_eq!(
            source,
            Some(&tokio_postgres::error::SqlState::READ_ONLY_SQL_TRANSACTION)
        );
        assert_eq!(failure.refused_seq(), Some(seq(at)));
    }
    assert_eq!(table.count(&format!("seq = {at}")).await, 0);
}

// Go: persistedBound.covers (contiguity.go): a missing sequence at the
// persisted watermark itself is passed over, as one below it is.
#[tokio::test]
async fn given_a_cached_watermark_below_a_sequence_erased_at_the_persisted_watermark_then_it_is_passed()
 {
    let table = ReadTable::new().await;
    table.append("first").await;
    let reader = cached_reader(&table);
    assert_eq!(
        ids_of(&reader, Vec::new(), QueryOptions::default()).await,
        ["first"]
    );
    let mut want = vec!["first".to_owned()];
    want.extend(table.append_batch("bulk", 999).await);
    let erased = table.append("to-erase").await;
    let second = table.other_store();
    assert_eq!(
        ids_of(&second, Vec::new(), QueryOptions::default())
            .await
            .len(),
        1001
    );
    let sql = format!(
        "SELECT (data->>'checkpoint_seq')::bigint FROM {} WHERE schema_type = 'gap_filled_checkpoint_v1'",
        table.table
    );
    let checkpoint: i64 = table
        .client
        .query_one(&sql, &[])
        .await
        .expect("one checkpoint")
        .get(0);
    assert_eq!(checkpoint, erased.get());
    table
        .execute(&format!(
            "DELETE FROM {{table}} WHERE seq = {}",
            erased.get()
        ))
        .await;
    assert_eq!(
        ids_of(&reader, Vec::new(), QueryOptions::default()).await,
        want
    );
    assert_eq!(table.count(&format!("seq = {}", erased.get())).await, 0);
}

// Go: gapFillError for a fill that fails other than as a refused write:
// the read ends with it (unfilledOrFailure, ordered_reader_refusals.go).
#[tokio::test]
async fn given_a_fill_that_fails_otherwise_then_the_read_fails_naming_the_sequence() {
    let table = ReadTable::new().await;
    let held = with_a_hole(&table).await;
    let at = held.seq;
    held.rollback().await;
    table
        .execute(
            "CREATE FUNCTION {table}_no_markers() RETURNS trigger LANGUAGE plpgsql AS $$
             BEGIN IF NEW.schema_type = 'gap_marker_v1' THEN RAISE EXCEPTION 'no markers here'; END IF; RETURN NEW; END $$;
             CREATE TRIGGER {table}_no_markers BEFORE INSERT ON {table} FOR EACH ROW EXECUTE FUNCTION {table}_no_markers()",
        )
        .await;
    let failed = super::read_all(&table.store, Vec::new(), QueryOptions::default())
        .await
        .expect_err("the fill fails");
    assert_eq!(
        failed.to_string(),
        format!("fill gap at sequence {at}: no markers here")
    );
    assert!(table.warnings().is_empty());
}
