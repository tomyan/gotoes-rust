//! A failed run carries how long the oldest row due for erasure has been
//! due, and the default log's level for it is Error only when two failed
//! runs in a row measured it past an hour. Go: `erasure_overdue_test.go`.
//! Go reads the level from its default log; a store with no handler logs
//! nothing here (founder decision 3), so the level is read from
//! `ReaderFailure::log_level` of the failures the handler is given.

use std::time::Duration;

use super::super::{LiveTable, select_only_role};
use super::{expired_around_a_checkpoint, grant_delete, is_stored, started_reporting};
use crate::store::erasure_loop::ErasureProblem;
use crate::{ErasureOverdue, LogLevel, ReaderFailure, ReaderStep};

const TWO_HOURS: Duration = Duration::from_hours(2);

/// A connection option that makes every session read-only.
const READ_ONLY: &str = "-c default_transaction_read_only=on";

/// What a failed run measured, or a panic if it was not an erasure run.
fn measured(failure: &ReaderFailure) -> (ErasureOverdue, Option<ErasureOverdue>) {
    match failure.step {
        ReaderStep::Erase(report) => (report.overdue, report.previous),
        step => panic!("not the erase step: {step:?}"),
    }
}

// Go: TestErasureRun_GivenAFailedRunThenASuccessfulOne_ThenNothingIsLoggedAtError
#[tokio::test]
async fn given_a_failed_run_then_a_successful_one_then_the_failure_is_at_warn_and_the_event_is_erased()
 {
    let table = LiveTable::new().await;
    expired_around_a_checkpoint(&table, Duration::from_mins(10)).await;
    let role = select_only_role(&table).await;
    let reporting = started_reporting(&table, None, Some(&role)).await;
    let mut problem = ErasureProblem::default();

    reporting.store.erase_expired_and_report(&mut problem).await;
    grant_delete(&table, &role).await;
    reporting.store.erase_expired_and_report(&mut problem).await;

    let failures = reporting.failures.at_least(1).await;
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0].log_level(), LogLevel::Warn);
    assert!(
        failures[0]
            .log_message()
            .contains("could not erase expired events")
    );
    assert!(
        !is_stored(&table, "expired").await,
        "the successful run erased it"
    );
}

// Go: TestErasureRun_GivenErasureFailsAndTheOldestDueRowExpiredTwoHoursAgo_ThenTheSecondFailedRunIsLoggedAtError
#[tokio::test]
async fn given_the_oldest_due_row_expired_two_hours_ago_then_the_second_failed_run_is_at_error() {
    let table = LiveTable::new().await;
    expired_around_a_checkpoint(&table, TWO_HOURS).await;
    let reporting = started_reporting(&table, Some(READ_ONLY), None).await;
    let mut problem = ErasureProblem::default();

    reporting.store.erase_expired_and_report(&mut problem).await;
    reporting.store.erase_expired_and_report(&mut problem).await;

    let failures = reporting.failures.at_least(2).await;
    let (first, previous) = measured(&failures[0]);
    assert_eq!(first, ErasureOverdue::By(Duration::from_mins(115)));
    assert_eq!(previous, None);
    assert_eq!(measured(&failures[1]), (first, Some(first)));
    let levels = [failures[0].log_level(), failures[1].log_level()];
    assert_eq!(levels, [LogLevel::Warn, LogLevel::Error]);
}

// Go: TestErasureRun_GivenABackfilledRowOverAnHourOverdueThatAWritableStoreErasesBetweenTwoFailedRuns_ThenNothingIsLoggedAtError
#[tokio::test]
async fn given_a_row_over_an_hour_overdue_that_another_store_erases_between_two_failed_runs_then_neither_is_at_error()
 {
    let table = LiveTable::new().await;
    expired_around_a_checkpoint(&table, TWO_HOURS).await;
    let standby = started_reporting(&table, Some(READ_ONLY), None).await;
    let mut problem = ErasureProblem::default();

    standby.store.erase_expired_and_report(&mut problem).await;
    let erased = table.store.erase_expired_run().await;
    assert_eq!(erased.expect("the writable store's run"), 1);
    standby.store.erase_expired_and_report(&mut problem).await;

    let failures = standby.failures.at_least(2).await;
    assert_eq!(
        measured(&failures[0]).0,
        ErasureOverdue::By(Duration::from_mins(115))
    );
    assert_eq!(measured(&failures[1]).0, ErasureOverdue::NotDue);
    let levels = [failures[0].log_level(), failures[1].log_level()];
    assert_eq!(levels, [LogLevel::Warn, LogLevel::Warn]);
}

// Go: TestErasureRun_GivenAReadOnlyStoreWhoseRowsAWritableStoreErases_ThenNoRowIsOverdueAndNothingIsLoggedAtError
#[tokio::test]
async fn given_a_read_only_store_whose_rows_another_store_erased_then_no_row_is_overdue_and_the_failure_is_at_warn()
 {
    let table = LiveTable::new().await;
    expired_around_a_checkpoint(&table, TWO_HOURS).await;
    let read_only = started_reporting(&table, Some(READ_ONLY), None).await;
    let erased = table.store.erase_expired_run().await;
    assert_eq!(erased.expect("the writable store's run"), 1);

    read_only
        .store
        .erase_expired_and_report(&mut ErasureProblem::default())
        .await;

    let failure = read_only.failures.at_least(1).await[0].clone();
    assert_eq!(measured(&failure), (ErasureOverdue::NotDue, None));
    assert_eq!(failure.log_level(), LogLevel::Warn);
    assert_eq!(super::sqlstate(&failure), Some("25006"));
}

/// Appends quote `id`, expired two hours before a manual clock's start,
/// records a checkpoint at it, and moves `reporting`'s clock past the
/// persisted watermark's cache, so that its next run is bounded there.
async fn expired_below_a_new_checkpoint(
    table: &LiveTable,
    reporting: &super::super::Reporting,
    id: &str,
) {
    let expires = gotoes::Clock::now(&gotoes_testkit::ManualClock::default()) - TWO_HOURS;
    let seq = super::append_expiring(&table.store, id, expires).await;
    super::checkpoint_at(&table.store, seq).await;
    reporting.clock.advance(Duration::from_secs(2));
}

// Go: `eraseExpiredAndReport` sets `lastOverdue` to every failed run's
// measurement, none included, and a successful run resets the whole
// `erasureProblem`: a run after one that found nothing due carries
// `NotDue` as its previous, and is logged at Warn though over an hour
// overdue; a run after a success starts a new problem with no previous.
#[tokio::test]
async fn given_runs_that_find_nothing_due_and_a_success_between_failures_then_each_carries_the_previous_its_problem_measured()
 {
    let table = LiveTable::new().await;
    expired_around_a_checkpoint(&table, TWO_HOURS).await;
    let role = select_only_role(&table).await;
    let reporting = started_reporting(&table, None, Some(&role)).await;
    let mut problem = ErasureProblem::default();
    let over = ErasureOverdue::By(Duration::from_mins(115));

    reporting.store.erase_expired_and_report(&mut problem).await;
    let erased = table.store.erase_expired_run().await;
    assert_eq!(erased.expect("another store erases"), 1);
    reporting.store.erase_expired_and_report(&mut problem).await;
    expired_below_a_new_checkpoint(&table, &reporting, "expired-2").await;
    reporting.store.erase_expired_and_report(&mut problem).await;
    grant_delete(&table, &role).await;
    reporting.store.erase_expired_and_report(&mut problem).await;
    super::revoke_delete(&table, &role).await;
    expired_below_a_new_checkpoint(&table, &reporting, "expired-3").await;
    reporting.store.erase_expired_and_report(&mut problem).await;

    let failures = reporting.failures.at_least(4).await;
    let previous: Vec<_> = failures.iter().map(|failure| measured(failure).1).collect();
    assert_eq!(
        previous,
        [None, Some(over), Some(ErasureOverdue::NotDue), None]
    );
    assert_eq!(measured(&failures[1]).0, ErasureOverdue::NotDue);
    let summary: Vec<(u32, LogLevel)> = failures
        .iter()
        .map(|failure| (failure.attempt.get(), failure.log_level()))
        .collect();
    let warn = LogLevel::Warn;
    assert_eq!(summary, [(1, warn), (2, warn), (3, warn), (1, warn)]);
    assert!(
        !is_stored(&table, "expired-2").await,
        "the successful run erased it"
    );
}
