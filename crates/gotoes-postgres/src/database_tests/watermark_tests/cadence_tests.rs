//! When the store records a checkpoint: `record_watermark_if_due` and
//! `observe_persisted_watermark`.

use std::error::Error as _;
use std::time::Duration;

use gotoes::Seq;
use tokio::task::JoinSet;

use super::{TestClock, WAIT, WatermarkTable, real_now};
use crate::PostgresStore;
use crate::database_tests::cluster_config;
use crate::fixture_tests::seq;
use crate::persisted_watermark::{
    CHECKPOINT_MAX_AGE, CheckpointError, WATERMARK_REFRESH, WatermarkLoadError,
};

// Go: recordWatermarkIfDue with checkpointDue's two rules, as a reader
// calls it after each advance: an interval past is recorded at once; less
// than that is recorded a minute after the first check; a watermark only
// one past the checkpoint is not.
#[tokio::test]
async fn given_a_reader_advancing_when_a_checkpoint_is_due_then_it_is_recorded_and_otherwise_not() {
    let table = WatermarkTable::new().await;
    let (store, clock) = (table.store(), TestClock::new());
    let now = || clock.now();

    store
        .record_watermark_if_due(seq(999), &now)
        .await
        .expect("not due");
    let before_interval = table.checkpoint_watermarks().await;
    store
        .record_watermark_if_due(seq(1000), &now)
        .await
        .expect("due by the interval");
    let at_interval = table.checkpoint_watermarks().await;
    store
        .record_watermark_if_due(seq(1500), &now)
        .await
        .expect("not due yet");
    clock.advance(Duration::from_millis(59_999));
    store
        .record_watermark_if_due(seq(1500), &now)
        .await
        .expect("not due yet");
    let under_a_minute = table.checkpoint_watermarks().await;
    clock.advance(Duration::from_millis(1));
    store
        .record_watermark_if_due(seq(1500), &now)
        .await
        .expect("due by time");

    assert!(before_interval.is_empty());
    assert_eq!(at_interval, [1000]);
    assert_eq!(under_a_minute, [1000]);
    assert_eq!(table.checkpoint_watermarks().await, [1000, 1500]);
    assert_eq!(store.cached_persisted_watermark(), Some(seq(1500)));

    clock.advance(CHECKPOINT_MAX_AGE);
    store
        .record_watermark_if_due(seq(1501), &now)
        .await
        .expect("moved by its own row alone");
    assert_eq!(table.checkpoint_watermarks().await, [1000, 1500]);
}

// Go: recordWatermarkIfDue's reload, "so stores on one table do not each
// record one a minute" (confirm review N2): a store whose minute has passed
// and whose cached value is still fresh sees another store's checkpoint
// recorded within the cache's second, records none though its watermark
// is more than one past that checkpoint, and its minute starts again from
// that rise.
#[tokio::test]
async fn given_another_store_recorded_within_the_caches_second_when_due_by_time_then_none_is_recorded()
 {
    let table = WatermarkTable::new().await;
    let (store, clock) = (table.store(), TestClock::new());
    let now = || clock.now();
    store
        .record_watermark_if_due(seq(5), &now)
        .await
        .expect("first check");
    clock.advance(Duration::from_millis(59_500));
    store
        .persisted_watermark_value(&now)
        .await
        .expect("loads none");
    table
        .store()
        .record_watermark(seq(5), &real_now)
        .await
        .expect("the other store records");
    clock.advance(Duration::from_millis(500));

    store
        .record_watermark_if_due(seq(7), &now)
        .await
        .expect("sees the rise");
    store
        .record_watermark_if_due(seq(8), &now)
        .await
        .expect("its minute starts again");

    assert_eq!(table.checkpoint_watermarks().await, [5]);
    assert_eq!(store.cached_persisted_watermark(), Some(seq(5)));
}

// Go: recordWatermarkIfDue reloads only for a checkpoint due by time: one
// exactly an interval past the cached value is recorded without a reload,
// even when another store has recorded one within the cache's second.
#[tokio::test]
async fn given_another_store_recorded_within_the_caches_second_when_due_by_the_interval_then_it_is_recorded()
 {
    let table = WatermarkTable::new().await;
    let (store, clock) = (table.store(), TestClock::new());
    let now = || clock.now();
    store
        .persisted_watermark_value(&now)
        .await
        .expect("loads none");
    table
        .store()
        .record_watermark(seq(5), &real_now)
        .await
        .expect("the other store records");

    store
        .record_watermark_if_due(seq(1000), &now)
        .await
        .expect("due by the interval");

    assert_eq!(table.checkpoint_watermarks().await, [5, 1000]);
    assert_eq!(store.cached_persisted_watermark(), Some(seq(1000)));
}

// Go: recordWatermarkIfDue's reload, the other way out: with no rise, a
// watermark more than one past the reloaded value is recorded.
#[tokio::test]
async fn given_no_other_checkpoint_when_due_by_time_then_the_reload_lets_it_be_recorded() {
    let table = WatermarkTable::new().await;
    let (store, clock) = (table.store(), TestClock::new());
    let now = || clock.now();
    store
        .record_watermark_if_due(seq(3), &now)
        .await
        .expect("first check");
    clock.advance(CHECKPOINT_MAX_AGE);

    store
        .record_watermark_if_due(seq(3), &now)
        .await
        .expect("due by time");

    assert_eq!(table.checkpoint_watermarks().await, [3]);
}

// Go: TestWatermark_GivenConcurrentReaders_WhenTheyPersistTheWatermark_ThenItNeverMovesDownAndEveryCheckpointIsContiguous
// (watermark_persistence_test.go), at the insert: eight stores record the
// watermarks eight readers would prove, at once. The highest stored
// checkpoint, read after each call, and each store's cache never move
// down. That each checkpoint is contiguous is the reader's proof, slice
// E3's.
#[tokio::test]
async fn given_concurrent_stores_when_they_record_then_the_watermark_never_moves_down() {
    let table = WatermarkTable::new().await;
    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..8 {
        tasks.spawn(record_each_thousand(table.store()));
    }

    let (caches, history) = tokio::time::timeout(WAIT, watch(&table, tasks))
        .await
        .expect("the stores record");

    assert_eq!(caches.len(), 8);
    for seen in caches {
        assert!(seen.windows(2).all(|pair| pair[0] <= pair[1]), "{seen:?}");
        assert_eq!(seen.last(), Some(&Some(seq(8000))));
    }
    assert!(
        history.windows(2).all(|pair| pair[0] <= pair[1]),
        "{history:?}"
    );
    let recorded = table.checkpoint_watermarks().await;
    assert!(
        recorded
            .iter()
            .all(|watermark| watermark % 1000 == 0 && (1000..=8000).contains(watermark)),
        "{recorded:?}"
    );
    assert_eq!(
        table
            .store()
            .load_persisted_watermark()
            .await
            .expect("loads"),
        Some(seq(8000))
    );
}

/// What a reader proving a thousand sequences at a time would record, and
/// the store's cached value after each call.
async fn record_each_thousand(store: PostgresStore) -> Vec<Option<Seq>> {
    let mut seen = Vec::new();
    for proven in (1..=8).map(|step| seq(step * 1000)) {
        let recorded = store.record_watermark_if_due(proven, &real_now).await;
        recorded.expect("records");
        seen.push(store.cached_persisted_watermark());
    }
    seen
}

/// Reads the highest stored checkpoint until every task has ended, and
/// returns what each task returned and each highest read.
async fn watch(
    table: &WatermarkTable,
    mut tasks: JoinSet<Vec<Option<Seq>>>,
) -> (Vec<Vec<Option<Seq>>>, Vec<i64>) {
    let (mut caches, mut history) = (Vec::new(), Vec::new());
    while !tasks.is_empty() {
        let highest = table.checkpoint_watermarks().await.into_iter().max();
        history.push(highest.unwrap_or(0));
        while let Some(done) = tasks.try_join_next() {
            caches.push(done.expect("a store's task"));
        }
        tokio::task::yield_now().await;
    }
    (caches, history)
}

// Go: observePersistedWatermark: no query while the proven watermark is at
// most one past the cached value, since the checkpoint row takes the
// sequence above the value it records; a query otherwise. A source that
// gives no connection shows whether it queried.
#[tokio::test]
async fn given_a_watermark_at_most_one_past_the_cache_when_observed_then_nothing_is_queried() {
    let table = WatermarkTable::new().await;
    let mut config = cluster_config();
    config.port(1);
    let unreachable = table.store_with(config);
    let (store, clock) = (table.store(), TestClock::new());
    let now = || clock.now();
    store
        .record_watermark_if_due(seq(1000), &now)
        .await
        .expect("records");
    table
        .store()
        .record_watermark(seq(2000), &real_now)
        .await
        .expect("records");

    let none_cached = unreachable.observe_persisted_watermark(seq(1), &now).await;
    let two_past_none = unreachable.observe_persisted_watermark(seq(2), &now).await;
    clock.advance(WATERMARK_REFRESH);
    let one_past = store.observe_persisted_watermark(seq(1001), &now).await;
    let cached_after_one_past = store.cached_persisted_watermark();
    let two_past = store.observe_persisted_watermark(seq(1002), &now).await;

    none_cached.expect("one past none: no query");
    two_past_none.expect_err("two past none: a query, which has no connection");
    one_past.expect("no query");
    assert_eq!(cached_after_one_past, Some(seq(1000)));
    two_past.expect("loads");
    assert_eq!(store.cached_persisted_watermark(), Some(seq(2000)));
}

/// A checkpoint row of `watermark` written by direct SQL, which can write
/// one that no store would reach.
async fn insert_checkpoint(table: &WatermarkTable, watermark: i64) {
    table
        .insert_under_checkpoint_key(
            &format!("contiguous-{watermark:020}"),
            "gap_filled_checkpoint_v1",
            &format!(
                r#"{{"checkpoint_seq":{watermark},"checkpoint_time":"2026-12-05T09:00:00Z","node_id":""}}"#
            ),
        )
        .await;
}

// Go's sums are int64 and wrap. Near the largest sequence a store records
// at once, since the interval's sum is negative, and does not reload.
#[tokio::test]
async fn given_a_checkpoint_near_the_largest_sequence_when_due_then_the_sums_wrap_as_gos_do() {
    let table = WatermarkTable::new().await;
    insert_checkpoint(&table, i64::MAX - 10).await;
    let store = table.store();

    store
        .record_watermark_if_due(seq(i64::MAX - 5), &real_now)
        .await
        .expect("records");

    assert_eq!(
        table.checkpoint_watermarks().await,
        [i64::MAX - 10, i64::MAX - 5]
    );
}

// Go's observePersistedWatermark: at the largest sequence, the cached value
// plus one wraps, so the store reads through the cache.
#[tokio::test]
async fn given_a_checkpoint_at_the_largest_sequence_when_observed_then_the_sum_wraps_as_gos_does() {
    let table = WatermarkTable::new().await;
    insert_checkpoint(&table, i64::MAX).await;
    let store = table.store();
    store
        .persisted_watermark_value(&real_now)
        .await
        .expect("loads");

    let observed = store
        .observe_persisted_watermark(seq(i64::MAX), &real_now)
        .await;

    observed.expect("reads through the cache");
    assert_eq!(store.cached_persisted_watermark(), Some(seq(i64::MAX)));
}

// Go's observePersistedWatermark reads through the cache: within the
// second of the last load it sends no query, so a checkpoint another store
// recorded is not seen yet.
#[tokio::test]
async fn given_a_fresh_cache_when_observed_then_it_reads_through_the_cache() {
    let table = WatermarkTable::new().await;
    let (store, clock) = (table.store(), TestClock::new());
    let now = || clock.now();
    store
        .persisted_watermark_value(&now)
        .await
        .expect("loads none");
    table
        .store()
        .record_watermark(seq(2000), &real_now)
        .await
        .expect("records");

    store
        .observe_persisted_watermark(seq(5), &now)
        .await
        .expect("observes");

    assert_eq!(store.cached_persisted_watermark(), None);
}

// Go: recordWatermarkIfDue returns the load's error, and records nothing.
#[tokio::test]
async fn given_a_source_that_gives_no_connection_when_due_then_the_loads_error_is_returned() {
    let table = WatermarkTable::new().await;
    let mut config = cluster_config();
    config.port(1);

    let error = table
        .store_with(config)
        .record_watermark_if_due(seq(5), &real_now)
        .await
        .expect_err("no connection");

    assert!(
        matches!(
            error,
            CheckpointError::Load(WatermarkLoadError::Connection { .. })
        ),
        "{error:?}"
    );
    assert!(
        error
            .to_string()
            .starts_with("load the persisted watermark: "),
        "{error}"
    );
    let source = error
        .source()
        .expect("the pool's error, not the load's own");
    assert!(
        source
            .downcast_ref::<deadpool_postgres::PoolError>()
            .is_some(),
        "{source:?}"
    );
}

// Go: recordWatermarkIfDue returns the reload's error, and records nothing.
#[tokio::test]
async fn given_a_reload_that_fails_when_due_by_time_then_its_error_is_returned_and_nothing_recorded()
 {
    let table = WatermarkTable::new().await;
    let (store, clock) = (table.store(), TestClock::new());
    let now = || clock.now();
    store
        .record_watermark_if_due(seq(5), &now)
        .await
        .expect("first check");
    clock.advance(Duration::from_millis(59_500));
    store
        .persisted_watermark_value(&now)
        .await
        .expect("loads none");
    table
        .insert_under_checkpoint_key(
            "contiguous-zzz",
            "gap_filled_checkpoint_v1",
            r#"{"checkpoint_seq":"x"}"#,
        )
        .await;
    clock.advance(Duration::from_millis(500));

    let error = store
        .record_watermark_if_due(seq(7), &now)
        .await
        .expect_err("the reload fails");

    assert!(
        matches!(
            error,
            CheckpointError::Load(WatermarkLoadError::Malformed(_))
        ),
        "{error:?}"
    );
    assert!(recorded_ids(&table).await.is_empty(), "nothing recorded");
}

/// The ids of the checkpoints a store recorded, which begin with a digit;
/// a row written by direct SQL may not.
async fn recorded_ids(table: &WatermarkTable) -> Vec<String> {
    table
        .client
        .query(
            &format!(
                "SELECT id FROM {} WHERE id LIKE 'contiguous-0%'",
                table.table
            ),
            &[],
        )
        .await
        .expect("read the checkpoint ids")
        .iter()
        .map(|row| row.get(0))
        .collect()
}
