//! The load of the persisted watermark, through the cache and without it.

use std::error::Error as _;
use std::time::{Duration, Instant};

use super::{TestClock, WAIT, WatermarkTable, await_lock_wait, pool_of, real_now};
use crate::PostgresStore;
use crate::database_tests::{cluster_config, connect};
use crate::fixture_tests::seq;
use crate::persisted_watermark::WatermarkLoadError;

// No Go test of its own: Go's `loadPersistedWatermark` returns 0 for a
// table with no checkpoint, which every Go watermark test starts from.
#[tokio::test]
async fn given_no_checkpoint_when_loaded_then_there_is_no_watermark() {
    let table = WatermarkTable::new().await;
    let store = table.store();

    let loaded = store.load_persisted_watermark().await;
    let through_cache = store.persisted_watermark_value(&real_now).await;

    assert_eq!(loaded.expect("loads"), None);
    assert_eq!(through_cache.expect("loads"), None);
    assert_eq!(store.cached_persisted_watermark(), None);
}

// Go: TestWatermark_GivenCheckpointsWithDifferentDigitCounts_WhenANewStoreReads_ThenItStartsFromTheHighest
// (watermark_guard_test.go): a four-digit checkpoint, then a five-digit
// one, and a new store loads the five-digit one. Its read from there is
// slice E3's.
#[tokio::test]
async fn given_checkpoints_with_different_digit_counts_when_a_new_store_loads_then_it_has_the_highest()
 {
    let table = WatermarkTable::new().await;
    table
        .store()
        .record_watermark(seq(5000), &real_now)
        .await
        .expect("records");
    table
        .store()
        .record_watermark(seq(20000), &real_now)
        .await
        .expect("records");
    table
        .store()
        .record_watermark(seq(999), &real_now)
        .await
        .expect("records");
    let store = table.store();

    let loaded = store.persisted_watermark_value(&real_now).await;

    assert_eq!(loaded.expect("loads"), Some(seq(20000)));
    assert_eq!(store.cached_persisted_watermark(), Some(seq(20000)));
}

// Go: loadPersistedWatermark's query names the checkpoint's schema type:
// rows of another schema type under the key are not checkpoints, however
// high their id.
#[tokio::test]
async fn given_a_row_of_another_schema_type_under_the_key_when_loaded_then_it_is_passed_over() {
    let table = WatermarkTable::new().await;
    table
        .store()
        .record_watermark(seq(7), &real_now)
        .await
        .expect("records");
    table
        .insert_under_checkpoint_key(
            "contiguous-00000000000000099999",
            "quote_requested_v1",
            r#"{"checkpoint_seq":99999}"#,
        )
        .await;

    let loaded = table.store().load_persisted_watermark().await;

    assert_eq!(loaded.expect("loads"), Some(seq(7)));
}

// Founder decision 36: a stored checkpoint of 0 with its own id is no
// watermark; Go reads it as 0.
#[tokio::test]
async fn given_a_stored_checkpoint_of_zero_when_loaded_then_there_is_no_watermark() {
    let table = WatermarkTable::new().await;
    table
        .insert_under_checkpoint_key(
            "contiguous-00000000000000000000",
            "gap_filled_checkpoint_v1",
            r#"{"checkpoint_seq":0,"checkpoint_time":"2026-12-05T09:00:00Z","node_id":""}"#,
        )
        .await;

    let loaded = table.store().load_persisted_watermark().await;

    assert_eq!(loaded.expect("loads"), None);
}

// Founder decision 36: a stored checkpoint below 0 with its own id fails
// the load naming the row; Go reads it as its value. Go:
// TestWatermark_GivenAnUndecodableCheckpointUnderTheReservedKey_WhenRead_ThenTheReadFailsNamingTheRow
// shows the same refusal of a row only direct SQL wrote.
#[tokio::test]
async fn given_a_stored_checkpoint_below_zero_when_loaded_then_the_load_fails_naming_the_row() {
    let table = WatermarkTable::new().await;
    table
        .insert_under_checkpoint_key(
            "contiguous--0000000000000000005",
            "gap_filled_checkpoint_v1",
            r#"{"checkpoint_seq":-5}"#,
        )
        .await;
    let store = table.store();

    let error = store
        .persisted_watermark_value(&real_now)
        .await
        .expect_err("below 0");

    assert!(
        matches!(error, WatermarkLoadError::Malformed(_)),
        "{error:?}"
    );
    let text = error.to_string();
    assert!(
        text.starts_with("watermark checkpoint \"contiguous--0000000000000000005\" at sequence "),
        "{text}"
    );
    assert!(
        text.ends_with(&format!(
            " in {} claims sequence -5, which is below 0",
            table.table
        )),
        "{text}"
    );
    assert_eq!(store.cached_persisted_watermark(), None);
}

// Go: TestWatermark_GivenAnUndecodableCheckpointUnderTheReservedKey_WhenRead_ThenTheReadFailsNamingTheRow
// (reserved_key_test.go), through the load: the decoder's error is the
// cause.
#[tokio::test]
async fn given_an_undecodable_checkpoint_when_loaded_then_the_load_fails_naming_the_row() {
    let table = WatermarkTable::new().await;
    table
        .insert_under_checkpoint_key(
            "contiguous-bad",
            "gap_filled_checkpoint_v1",
            r#"{"checkpoint_seq":"not a number"}"#,
        )
        .await;

    let error = table
        .store()
        .load_persisted_watermark()
        .await
        .expect_err("does not decode");

    let start = format!(
        "watermark checkpoint \"contiguous-bad\" at sequence 1 in {} does not decode: ",
        table.table
    );
    assert!(error.to_string().starts_with(&start), "{error}");
    assert!(error.source().is_some(), "the decoder's error");
}

// No Go test: a source that gives no connection fails the load with Go's
// text, since in Go the connection is taken inside the query.
#[tokio::test]
async fn given_a_source_that_gives_no_connection_when_loaded_then_the_load_fails_with_gos_text() {
    let table = WatermarkTable::new().await;
    let mut config = cluster_config();
    config.port(1);
    let store = table.store_with(config);

    let error = store
        .persisted_watermark_value(&real_now)
        .await
        .expect_err("no connection");

    assert!(
        matches!(error, WatermarkLoadError::Connection { .. }),
        "{error:?}"
    );
    assert!(
        error
            .to_string()
            .starts_with("load the persisted watermark: "),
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

// Go: persistedWatermarkValue loads at most once a watermarkRefresh: a
// checkpoint another store records is not seen through the cache within
// the second, and is seen after it; the reload sees it at once.
#[tokio::test]
async fn given_another_stores_checkpoint_then_the_cache_sees_it_after_a_second_and_the_reload_at_once()
 {
    let table = WatermarkTable::new().await;
    let (store, clock) = (table.store(), TestClock::new());
    let now = || clock.now();
    store.persisted_watermark_value(&now).await.expect("loads");
    table
        .store()
        .record_watermark(seq(1000), &real_now)
        .await
        .expect("records");

    clock.advance(Duration::from_millis(999));
    let within = store.persisted_watermark_value(&now).await.expect("loads");
    clock.advance(Duration::from_millis(1));
    let after = store.persisted_watermark_value(&now).await.expect("loads");
    table
        .store()
        .record_watermark(seq(2000), &real_now)
        .await
        .expect("records");
    let reloaded = store.reload_persisted_watermark(&now).await.expect("loads");

    assert_eq!(within, None);
    assert_eq!(after, Some(seq(1000)));
    assert_eq!(reloaded, Some(seq(2000)));
    assert_eq!(store.cached_persisted_watermark(), Some(seq(2000)));
}

// Go: reloadPersistedWatermark returns the higher of the load and the
// cache: a store that recorded a checkpoint keeps it when the table's
// highest is lower.
#[tokio::test]
async fn given_a_cached_value_above_the_tables_when_reloaded_then_the_higher_is_returned() {
    let table = WatermarkTable::new().await;
    let store = table.store();
    store
        .record_watermark_if_due(seq(3000), &real_now)
        .await
        .expect("records");
    table
        .client
        .execute(
            &format!("DELETE FROM {} WHERE owner = 'system'", table.table),
            &[],
        )
        .await
        .expect("delete the checkpoint");

    let reloaded = store.reload_persisted_watermark(&real_now).await;

    assert_eq!(reloaded.expect("loads"), Some(seq(3000)));
}

// Go: TestWatermark_GivenTheFirstLoadIsBlocked_WhenAnotherReaderStartsWithAShortDeadline_ThenItReturnsAtItsDeadline
// (watermark_robustness_test.go), at the load: with the table locked, the
// first caller is inside its load, and a second caller with a 200 ms
// deadline returns at it, not when the first load ends. Go sleeps 200 ms
// for the first to reach its load; here the test waits until
// pg_stat_activity shows its lock wait.
#[tokio::test]
async fn given_the_first_load_is_blocked_when_another_caller_has_a_short_deadline_then_it_returns_at_its_deadline()
 {
    let table = WatermarkTable::new().await;
    let lock = connect().await;
    lock.batch_execute(&format!(
        "BEGIN; LOCK TABLE {} IN ACCESS EXCLUSIVE MODE",
        table.table
    ))
    .await
    .expect("lock the table");
    let store = PostgresStore::from_source(
        pool_of(cluster_config()),
        cluster_config(),
        tokio_postgres::NoTls,
        table.table.clone(),
    );
    let first = store.persisted_watermark_value(&real_now);
    let short = Duration::from_millis(200);
    let second = async {
        await_lock_wait(&table.client, &table.table).await;
        let started = Instant::now();
        let waited = tokio::time::timeout(short, store.persisted_watermark_value(&real_now)).await;
        let elapsed = started.elapsed();
        lock.batch_execute("ROLLBACK")
            .await
            .expect("release the lock");
        (waited.is_err(), elapsed)
    };

    let (first, (timed_out, elapsed)) =
        tokio::time::timeout(WAIT, async { tokio::join!(first, second) })
            .await
            .expect("both callers return");

    assert!(timed_out, "the second caller returned before its deadline");
    assert!(
        elapsed < Duration::from_secs(1),
        "the second caller waited {elapsed:?}"
    );
    assert_eq!(first.expect("the first load ends once the lock goes"), None);
}

// Go: loadPersistedWatermark returns a malformed checkpoint unwrapped, and
// its cause is the decoder's error, which Rust gives as the source.
#[tokio::test]
async fn given_an_undecodable_checkpoint_when_loaded_then_the_source_is_the_decoders_error() {
    let table = WatermarkTable::new().await;
    table
        .insert_under_checkpoint_key(
            "contiguous-bad",
            "gap_filled_checkpoint_v1",
            r#"{"checkpoint_seq":"x"}"#,
        )
        .await;

    let error = table
        .store()
        .load_persisted_watermark()
        .await
        .expect_err("bad");

    let source = error.source().expect("the decoder's error");
    assert!(
        source.downcast_ref::<serde_json::Error>().is_some(),
        "{source:?}"
    );
}

// Go: `load the persisted watermark: %w`, with the driver's error as
// lib/pq writes it (`cause_text`).
#[tokio::test]
async fn given_a_table_that_is_gone_when_loaded_then_the_text_is_gos() {
    let table = WatermarkTable::new().await;
    let store = table.store();
    table
        .client
        .batch_execute(&format!("DROP TABLE {}", table.table))
        .await
        .expect("drop the table");

    let error = store
        .load_persisted_watermark()
        .await
        .expect_err("no table");

    assert_eq!(
        error.to_string(),
        format!(
            "load the persisted watermark: relation \"{}\" does not exist",
            table.table
        )
    );
    assert!(matches!(error, WatermarkLoadError::Query(_)), "{error:?}");
}
