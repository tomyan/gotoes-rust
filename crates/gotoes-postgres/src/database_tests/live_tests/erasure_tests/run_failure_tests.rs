//! A failed erasure run is given to the reader failure handler at the
//! erase step, as one problem until a run succeeds, and a run cut short is
//! not. Go: `erasure_run_failure_test.go`. The runs are made through the
//! store's `erase_expired_and_report`, which reports as the loop does.

use std::time::Duration;

use gotoes::{EventStore, Start};

use super::super::{DELIVERY, LiveTable, WINDOW, next, select_only_role};
use super::{grant_delete, revoke_delete, sqlstate, started_reporting};
use crate::store::erasure_loop::ErasureProblem;
use crate::{ErasureOverdue, Next, ReaderStep};

const MINUTE: Duration = Duration::from_mins(1);

// Go: TestErasureRun_GivenARoleWithoutDelete_ThenEachFailedRunIsPassedToOnReaderErrorAsOneProblemUntilARunSucceeds
#[tokio::test]
async fn given_a_role_without_delete_then_each_failed_run_is_one_attempt_of_one_problem_until_a_run_succeeds()
 {
    let table = LiveTable::new().await;
    let role = select_only_role(&table).await;
    let reporting = started_reporting(&table, None, Some(&role)).await;
    let mut problem = ErasureProblem::default();

    reporting.store.erase_expired_and_report(&mut problem).await;
    reporting.clock.advance(Duration::from_secs(1));
    reporting.store.erase_expired_and_report(&mut problem).await;
    let refused = reporting.failures.at_least(2).await;
    grant_delete(&table, &role).await;
    reporting.store.erase_expired_and_report(&mut problem).await;
    revoke_delete(&table, &role).await;
    reporting.clock.advance(Duration::from_secs(1));
    reporting.store.erase_expired_and_report(&mut problem).await;
    let all = reporting.failures.at_least(3).await;

    for failure in &all {
        assert!(matches!(failure.step, ReaderStep::Erase(_)), "{failure:?}");
        assert_eq!(failure.next, Next::RetryIn(MINUTE));
        assert_eq!(failure.table, table.table);
        assert_eq!(sqlstate(failure), Some("42501"), "{}", failure.cause);
    }
    assert_eq!((refused[0].attempt.get(), refused[1].attempt.get()), (1, 2));
    assert_eq!(refused[0].since, refused[1].since);
    let later = &all[2];
    assert_eq!(later.attempt.get(), 1);
    assert!(later.since > refused[1].at, "{later:?}");
    tokio::time::sleep(WINDOW).await;
    assert_eq!(
        reporting.failures.all().len(),
        3,
        "the successful run was reported"
    );
}

// Go: TestErasureRun_GivenTheReaderStoppedUnrecoverably_WhenARunFails_ThenItIsStillReported
#[tokio::test]
async fn given_the_reader_stopped_on_a_dropped_table_when_a_run_fails_then_it_is_still_reported() {
    let table = LiveTable::new().await;
    let reporting = started_reporting(&table, None, None).await;
    let mut waiting = reporting
        .store
        .query_events(Vec::new(), super::super::live(Start::Now))
        .await;
    table.execute("DROP TABLE {table}").await;
    next(&mut waiting).await.expect_err("the reader stops");
    let stopped = reporting.failures.at_least(1).await;
    assert_eq!(stopped[0].next, Next::Stopped);

    reporting
        .store
        .erase_expired_and_report(&mut ErasureProblem::default())
        .await;

    let reported = reporting.failures.at_least(2).await[1].clone();
    let ReaderStep::Erase(report) = reported.step else {
        panic!("not the erase step: {reported:?}");
    };
    assert_eq!(reported.next, Next::RetryIn(MINUTE));
    assert_eq!(sqlstate(&reported), Some("42P01"), "{}", reported.cause);
    assert_eq!(
        report.overdue,
        ErasureOverdue::Unknown,
        "the measurement fails too"
    );
    let text = reported.cause.to_string();
    assert!(
        text.contains("\nmeasure the oldest row due for erasure: "),
        "{text}"
    );
}

// Go: TestErasureRun_GivenARunCutShortByItsContext_ThenNothingIsReported.
// Close drops the loop's run; a dropped run reports nothing, and its
// `DELETE`, which waited on a locked row, is cancelled.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_runs_waiting_on_a_locked_row_when_they_are_dropped_then_nothing_is_reported() {
    let table = LiveTable::new().await;
    super::expired_around_a_checkpoint(&table, Duration::from_mins(10)).await;
    let reporting = started_reporting(&table, None, None).await;
    let holder = crate::database_tests::connect().await;
    let lock = format!(
        "BEGIN; SELECT 1 FROM {} WHERE id = 'expired' FOR UPDATE",
        table.table
    );
    holder.batch_execute(&lock).await.expect("hold the row");
    for _ in 0..3 {
        let mut problem = ErasureProblem::default();
        let mut run = Box::pin(reporting.store.erase_expired_and_report(&mut problem));
        let waited = tokio::select! {
            () = &mut run => false,
            () = super::aggregate_tests::deletes_waiting(&table, |waiting| waiting > 0) => true,
        };
        assert!(waited, "the run waits on the row");
        drop(run);
        let cancelled = super::aggregate_tests::deletes_waiting(&table, |waiting| waiting == 0);
        assert!(
            tokio::time::timeout(DELIVERY, cancelled).await.is_ok(),
            "cancelled"
        );
    }

    tokio::time::sleep(WINDOW).await;
    assert!(
        reporting.failures.all().is_empty(),
        "{:?}",
        reporting.failures.all()
    );
    holder
        .batch_execute("ROLLBACK")
        .await
        .expect("release the row");
}
