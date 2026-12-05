//! The checkpoint's insert.

use std::error::Error as _;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use time::OffsetDateTime;
use time::macros::datetime;

use super::{WatermarkTable, real_now};
use crate::database_tests::cluster_config;
use crate::fixture_tests::seq;
use crate::persisted_watermark::CheckpointError;
use crate::reader_problem::Timestamp;

// Go: recordWatermark's insert: the checkpoint row Go writes, with its id,
// its fixed values, its payload, and `created` from the clock.
#[tokio::test]
async fn given_a_watermark_when_recorded_then_the_row_holds_gos_values() {
    let table = WatermarkTable::new().await;
    let at = || Timestamp {
        wall: datetime!(2026-12-05 10:15:30.123456 +01:00),
        monotonic: Instant::now(),
    };

    table
        .store()
        .record_watermark(seq(1234), &at)
        .await
        .expect("records");

    let row = checkpoint_row(
        &table,
        "id, owner, namespace, aggregate_type, aggregate_id, schema_type, data::text, created",
    )
    .await;
    let values: [String; 7] = std::array::from_fn(|column| row.get(column));
    assert_eq!(
        values,
        [
            "contiguous-00000000000000001234",
            "system",
            "system",
            "watermark",
            "contiguous",
            "gap_filled_checkpoint_v1",
            r#"{"node_id": "", "checkpoint_seq": 1234, "checkpoint_time": "2026-12-05T09:15:30.123456Z"}"#,
        ]
        .map(str::to_owned)
    );
    let created: std::time::SystemTime = row.get(7);
    assert_eq!(
        OffsetDateTime::from(created),
        datetime!(2026-12-05 09:15:30.123456 UTC)
    );
}

// Go: recordWatermark: "a checkpoint with the same id is the same claim, so
// a conflict on the event key does nothing".
#[tokio::test]
async fn given_a_watermark_recorded_by_another_store_when_recorded_again_then_it_succeeds_and_one_row_stays()
 {
    let table = WatermarkTable::new().await;
    table
        .store()
        .record_watermark(seq(1000), &real_now)
        .await
        .expect("records");

    let again = table.store().record_watermark(seq(1000), &real_now).await;

    again.expect("the same claim succeeds");
    assert_eq!(table.checkpoint_watermarks().await, [1000]);
}

// Go: TestWatermark_GivenAGapFillerTookTheCheckpointsSequence_WhenACheckpointIsRecorded_ThenItRetriesWithANewSequence
// (watermark_robustness_test.go), at the insert. The payload is encoded
// once, from the first time read, and each attempt reads the time again
// for `created`, as Go calls time.Now() for each.
#[tokio::test]
async fn given_a_gap_filler_took_the_checkpoints_sequence_when_recorded_then_it_retries_with_a_new_sequence()
 {
    let table = WatermarkTable::new().await;
    let taken = table.next_identity_value().await;
    table.insert_gap_marker(taken).await;
    let readings = Mutex::new(0_i64);
    let at = || {
        let mut count = readings.lock().expect("the readings' lock");
        *count += 1;
        Timestamp {
            wall: datetime!(2026-12-05 09:00:00 UTC)
                + Duration::from_secs(u64::try_from(*count).expect("a count")),
            monotonic: Instant::now(),
        }
    };

    table
        .store()
        .record_watermark(seq(2000), &at)
        .await
        .expect("records on the second attempt");

    let row = checkpoint_row(&table, "seq, data->>'checkpoint_time', created").await;
    assert_eq!(row.get::<_, i64>(0), taken + 1);
    assert_eq!(
        row.get::<_, String>(1),
        "2026-12-05T09:00:01Z",
        "the first reading"
    );
    let created: std::time::SystemTime = row.get(2);
    assert_eq!(
        OffsetDateTime::from(created),
        datetime!(2026-12-05 09:00:03 UTC),
        "the third reading: the payload's, then one for each attempt"
    );
}

// Go: recordWatermark gives up after maxSequenceAttempts and names each
// sequence lost. No Go test reaches it.
#[tokio::test]
async fn given_gap_markers_at_the_next_five_sequences_when_recorded_then_it_fails_naming_each() {
    let table = WatermarkTable::new().await;
    let next = table.next_identity_value().await;
    for seq_taken in next..next + 5 {
        table.insert_gap_marker(seq_taken).await;
    }

    let error = table
        .store()
        .record_watermark(seq(2000), &real_now)
        .await
        .expect_err("five losses");

    let lost: Vec<String> = (next..next + 5)
        .map(|taken| format!("sequence {taken}"))
        .collect();
    assert_eq!(
        error.to_string(),
        format!(
            "record watermark checkpoint 2000: a gap marker took its sequence on all 5 attempts ({})",
            lost.join("; ")
        )
    );
    assert!(table.checkpoint_watermarks().await.is_empty());
    let after = table.next_identity_value().await;
    assert_eq!(after, next + 5, "five attempts, no more");
}

// Go: recordWatermark: four losses and then a free sequence succeeds.
#[tokio::test]
async fn given_gap_markers_at_the_next_four_sequences_when_recorded_then_the_fifth_attempt_stores_it()
 {
    let table = WatermarkTable::new().await;
    let next = table.next_identity_value().await;
    for seq_taken in next..next + 4 {
        table.insert_gap_marker(seq_taken).await;
    }

    table
        .store()
        .record_watermark(seq(2000), &real_now)
        .await
        .expect("the fifth attempt");

    assert_eq!(table.checkpoint_watermarks().await, [2000]);
}

// No Go test: a source that gives no connection fails the insert with
// Go's text, since in Go the connection is taken inside ExecContext.
#[tokio::test]
async fn given_a_source_that_gives_no_connection_when_recorded_then_it_fails_with_gos_text() {
    let table = WatermarkTable::new().await;
    let mut config = cluster_config();
    config.port(1);

    let error = table
        .store_with(config)
        .record_watermark(seq(1000), &real_now)
        .await
        .expect_err("no connection");

    assert!(
        matches!(error, CheckpointError::Connection { .. }),
        "{error:?}"
    );
    assert!(
        error
            .to_string()
            .starts_with("record watermark checkpoint 1000: "),
        "{error}"
    );
    let source = error.source().expect("the pool's error");
    assert!(
        source
            .downcast_ref::<deadpool_postgres::PoolError>()
            .is_some(),
        "{source:?}"
    );
}

// Go: recordWatermark: a failure other than a taken sequence ends the call
// with `record watermark checkpoint %d: %w`, and the driver's error is
// what the caller reads its SQLSTATE from.
#[tokio::test]
async fn given_a_table_that_is_gone_when_recorded_then_it_fails_with_the_drivers_error() {
    let table = WatermarkTable::new().await;
    let store = table.store();
    table
        .client
        .batch_execute(&format!("DROP TABLE {}", table.table))
        .await
        .expect("drop the table");

    let error = store
        .record_watermark(seq(1000), &real_now)
        .await
        .expect_err("no table");

    assert_eq!(
        error.to_string(),
        format!(
            "record watermark checkpoint 1000: relation \"{}\" does not exist",
            table.table
        )
    );
    let source = error.source().expect("the driver's error");
    let driver = source
        .downcast_ref::<tokio_postgres::Error>()
        .expect("a driver error");
    assert_eq!(
        driver.code(),
        Some(&tokio_postgres::error::SqlState::UNDEFINED_TABLE)
    );
}

/// `columns` of the table's one checkpoint row.
async fn checkpoint_row(table: &WatermarkTable, columns: &str) -> tokio_postgres::Row {
    table
        .client
        .query_one(
            &format!(
                "SELECT {columns} FROM {} WHERE owner = 'system' AND schema_type = 'gap_filled_checkpoint_v1'",
                table.table
            ),
            &[],
        )
        .await
        .expect("one checkpoint")
}

// Go: recordWatermark joins the insert's error and the failure to read the
// primary key's name (`errors.Join`), one on each line. Here the table's
// primary key is replaced by a unique index on `seq`, so a taken sequence
// is a unique violation and the primary key cannot be read.
#[tokio::test]
async fn given_a_table_with_no_primary_key_when_a_sequence_is_taken_then_both_errors_are_written() {
    let table = WatermarkTable::new().await;
    let name = &table.table;
    table
        .client
        .batch_execute(&format!(
            "ALTER TABLE {name} DROP CONSTRAINT {name}_pkey; CREATE UNIQUE INDEX {name}_seq_unique ON {name} (seq)"
        ))
        .await
        .expect("replace the primary key");
    let next = table.next_identity_value().await;
    table.insert_gap_marker(next).await;

    let error = table
        .store()
        .record_watermark(seq(2000), &real_now)
        .await
        .expect_err("fails");

    assert_eq!(
        error.to_string(),
        format!(
            "record watermark checkpoint 2000: duplicate key value violates unique constraint \"{name}_seq_unique\"\nread primary key name of {name}: sql: no rows in result set"
        )
    );
}
