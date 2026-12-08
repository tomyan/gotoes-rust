//! The erasure loop of a started store: a run every minute between
//! `start` and `close`, the first one minute after `start`, on the store's
//! clock. Go: `erasure_loop_sweep_test.go`, whose tests wait real minutes
//! in Go's full sweep; here the store's clock is a manual one.

use std::time::Duration;

use super::super::{DELIVERY, LiveTable, WINDOW, polled, select_only_role};
use super::{append_expired, is_stored, started_reporting};
use crate::{Next, ReaderStep};

const MINUTE: Duration = Duration::from_mins(1);
const ONE_NS: Duration = Duration::from_nanos(1);

/// Waits until `table` no longer holds `id`, within [`DELIVERY`].
async fn erased(table: &LiveTable, id: &str) -> bool {
    let gone = async {
        while is_stored(table, id).await {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(DELIVERY, gone).await.is_ok()
}

/// Fills `table` with an expired quote below a checkpoint and one above
/// it, both expired by a manual clock's reading. Go:
/// `startStoreOnExpiredEvents`, less the start.
async fn expired_below_and_above(table: &LiveTable) {
    super::expired_around_a_checkpoint(table, Duration::from_mins(10)).await;
}

// Go: TestErasureLoop_GivenAnExpiredEventBelowThePersistedWatermark_WhenAMinutePassesAfterStart_ThenItIsDeleted
#[tokio::test]
async fn given_an_expired_event_below_the_persisted_watermark_then_it_is_deleted_a_minute_after_start_and_not_before()
 {
    let table = LiveTable::new().await;
    expired_below_and_above(&table).await;
    let reporting = started_reporting(&table, None, None).await;

    reporting.clock.advance(MINUTE.saturating_sub(ONE_NS));
    tokio::time::sleep(WINDOW).await;
    assert!(is_stored(&table, "expired").await, "not before the minute");
    reporting.clock.advance(ONE_NS);

    assert!(erased(&table, "expired").await, "deleted at the minute");
    assert!(
        is_stored(&table, "expired-above").await,
        "above the watermark"
    );
}

// Go: TestErasureLoop_GivenAStoreClosedStraightAfterStart_WhenAMinutePasses_ThenNothingIsDeleted
#[tokio::test]
async fn given_a_store_closed_straight_after_start_when_a_minute_passes_then_nothing_is_deleted() {
    let table = LiveTable::new().await;
    expired_below_and_above(&table).await;
    let reporting = started_reporting(&table, None, None).await;
    reporting.store.close().await;

    reporting.clock.advance(2 * MINUTE);
    tokio::time::sleep(WINDOW).await;

    assert!(is_stored(&table, "expired").await);
}

// Go: TestErasureLoop_GivenARoleWithoutDelete_WhenAMinutePassesAfterStart_ThenTheFailedRunIsPassedToOnReaderError
#[tokio::test]
async fn given_a_role_without_delete_when_a_minute_passes_then_the_failed_run_is_given_to_the_handler()
 {
    let table = LiveTable::new().await;
    let role = select_only_role(&table).await;
    let reporting = started_reporting(&table, None, Some(&role)).await;
    let started = gotoes::Clock::now(&reporting.clock);

    reporting.clock.advance(MINUTE);

    let failure = reporting.failures.at_least(1).await[0].clone();
    assert!(matches!(failure.step, ReaderStep::Erase(_)), "{failure:?}");
    assert_eq!(failure.attempt.get(), 1);
    assert_eq!(failure.next, Next::RetryIn(MINUTE));
    assert!(failure.at - started >= MINUTE, "at {}", failure.at);
    assert_eq!(super::sqlstate(&failure), Some("42501"));
}

// Go: TestErasureLoop_GivenAQuietTableWithFewerThanACheckpointIntervalOfEvents_WhenTwoMinutesPassAfterStart_ThenAnExpiredEventIsDeleted.
// The reader records a checkpoint by time a minute after start, and a run
// after it deletes the expired event.
#[tokio::test]
async fn given_a_quiet_table_with_no_checkpoint_when_two_minutes_pass_then_an_expired_event_is_deleted()
 {
    let table = LiveTable::new().await;
    let reporting = super::super::reporting(&table, None, None);
    table.append("before").await;
    append_expired(&reporting.store, "expired").await;
    table.append("after").await;
    super::super::start(&reporting.store)
        .await
        .expect("the store starts");
    let reached = polled(|| {
        reporting
            .store
            .buffer_stats()
            .and_then(|stats| stats.watermark)
    });
    assert!(reached.await.is_some(), "the reader reaches the tip");
    // The reader's first check of the checkpoint, from which its minute
    // counts, is made by its task, at the clock's start.
    tokio::time::sleep(WINDOW).await;

    for _ in 0..2 {
        reporting.clock.advance(MINUTE);
        tokio::time::sleep(WINDOW).await;
    }

    assert!(
        erased(&table, "expired").await,
        "deleted after the checkpoint by time"
    );
    assert!(is_stored(&table, "after").await);
}

// Go: `store.RunExpiredErasure`'s ticker makes one run a minute: a store
// whose runs fail reports one failure a minute, not one per run made back
// to back; and each carries the reader's watermark, as Go's
// `problem.record` reads it from the reader.
#[tokio::test]
async fn given_a_role_without_delete_then_one_failed_run_is_reported_each_minute_with_the_readers_watermark()
 {
    let table = LiveTable::new().await;
    table.append("quote").await;
    let role = select_only_role(&table).await;
    let reporting = started_reporting(&table, None, Some(&role)).await;
    let reached = polled(|| {
        reporting
            .store
            .buffer_stats()
            .and_then(|stats| stats.watermark)
    });
    let watermark = reached.await;
    assert!(watermark.is_some(), "the reader reaches the quote");

    reporting.clock.advance(MINUTE);
    let first = reporting.failures.at_least(1).await;
    tokio::time::sleep(WINDOW).await;
    assert_eq!(
        reporting.failures.all().len(),
        1,
        "one run in the first minute"
    );
    reporting.clock.advance(MINUTE);
    let both = reporting.failures.at_least(2).await;

    assert_eq!(first[0].watermark, watermark);
    assert_eq!(both[1].watermark, watermark);
    assert_eq!(both[1].attempt.get(), 2);
    tokio::time::sleep(WINDOW).await;
    assert_eq!(
        reporting.failures.all().len(),
        2,
        "one run in the second minute"
    );
}
