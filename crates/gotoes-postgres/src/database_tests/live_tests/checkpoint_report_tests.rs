//! The shared reader's checkpoint refused as a write, and a start the
//! reader goes on from after a recoverable failure: each attempt is handed
//! to the reader failure handler, the checkpoint on a back-off of its own
//! while streams deliver; and a historical read's refused checkpoint on a
//! started store, which its health reports. Go:
//! `shared_reader_checkpoint_test.go`, `shared_reader_start_test.go` and
//! `checkpoint_refusal_test.go`.

use std::time::Duration;

use gotoes::{EventStore, HealthCondition, Start};
use tokio_postgres::error::SqlState;

use super::{
    LiveTable, PAST_THE_INTERVAL, Reporting, await_conditions, checkpoint_rows, grant_insert, live,
    next, read_all, reporting, select_only_role, start,
};
use crate::database_tests::read_tests::hold;
use crate::fixture_tests::seq;
use crate::{Next, ReaderFailure, ReaderStep, StartError, Warning};

const ONE_S: Duration = Duration::from_secs(1);

/// A started store on `table` logged in as a role that may only read it.
async fn select_only(table: &LiveTable) -> (Reporting, crate::TableName) {
    let role = select_only_role(table).await;
    let reporting = reporting(table, None, Some(role.as_str()));
    start(&reporting.store).await.expect("the store starts");
    (reporting, role)
}

/// Whether `failure` is a refused checkpoint with `code`, at `attempt`.
fn is_checkpoint_refusal(failure: &ReaderFailure, code: &SqlState, attempt: u32) -> bool {
    failure.step == ReaderStep::Checkpoint
        && failure.attempt.get() == attempt
        && failure.cause.sqlstate() == Some(code)
}

// Go: TestSharedReader_GivenARoleWithoutInsert_WhenACheckpointIsDue_ThenItsFailuresAccumulateOnTheirOwnBackOffWhileStreamsDeliverAtThePoll
#[tokio::test]
async fn given_a_role_without_insert_when_a_checkpoint_is_due_then_its_failures_accumulate_on_their_own_back_off_while_streams_deliver()
 {
    let table = LiveTable::new().await;
    let (reporting, _) = select_only(&table).await;
    let mut stream = reporting
        .store
        .query_events(Vec::new(), live(Start::Now))
        .await;
    table.append_rows(PAST_THE_INTERVAL, 8).await;
    let first = reporting.failures.at_least(1).await[0].clone();
    table.append("after-the-refusal").await;
    for _ in 0..PAST_THE_INTERVAL {
        next(&mut stream).await.expect("a row");
    }
    let last = next(&mut stream)
        .await
        .expect("delivered before the back-off ends");
    assert_eq!(last.event.metadata.id, "after-the-refusal");
    let insufficient = SqlState::INSUFFICIENT_PRIVILEGE;
    assert!(is_checkpoint_refusal(&first, &insufficient, 1), "{first:?}");
    assert_eq!(first.next, Next::RetryIn(ONE_S));
    reporting.clock.advance(ONE_S);
    let second = reporting.failures.at_least(2).await[1].clone();
    assert!(
        is_checkpoint_refusal(&second, &insufficient, 2),
        "{second:?}"
    );
    let fields = (second.since, second.next, second.at - first.at);
    assert_eq!(
        fields,
        (
            first.since,
            Next::RetryIn(2 * ONE_S),
            time::Duration::SECOND
        )
    );
}

// Go: TestSharedReader_GivenACheckpointWriteFailedThenSucceeded_WhenALaterOneFails_ThenItIsANewProblem
#[tokio::test]
async fn given_a_checkpoint_write_failed_then_succeeded_when_a_later_one_fails_then_it_is_a_new_problem()
 {
    let table = LiveTable::new().await;
    let (reporting, role) = select_only(&table).await;
    table.append_rows(PAST_THE_INTERVAL, 8).await;
    let first = reporting.failures.at_least(1).await[0].clone();
    grant_insert(&table, &role).await;
    reporting.clock.advance(ONE_S);
    let recorded = tokio::time::timeout(super::BACK_OFF_ASKED, async {
        while checkpoint_rows(&table).await != 1 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });
    recorded.await.expect("the retried checkpoint is written");
    table
        .execute(&format!("REVOKE INSERT ON {{table}} FROM {role}"))
        .await;
    table
        .execute(&format!(
            "INSERT INTO {{table}} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
             SELECT 'second-' || n, 'default', now(), 'quote_received_v1', 'delivery', 'd1', 'quotes', '{{}}'
             FROM generate_series(1, {PAST_THE_INTERVAL}) AS n"
        ))
        .await;
    let later = reporting.failures.at_least(2).await[1].clone();
    let fields = (later.step, later.attempt.get());
    assert_eq!(fields, (ReaderStep::Checkpoint, 1));
    assert!(
        later.since > first.at,
        "the new problem started at {}",
        later.since
    );
}

// Go: TestSharedReader_GivenAReadOnlyConnection_WhenACheckpointIsDue_ThenTheRefusalReachesOnReaderError
// and ..._ThenTheRefusalIsRetriedAfterTheBackOff
#[tokio::test]
async fn given_a_read_only_connection_when_a_checkpoint_is_due_then_the_refusal_is_reported_and_retried_after_the_back_off()
 {
    let table = LiveTable::new().await;
    let reporting = reporting(&table, Some("-c default_transaction_read_only=on"), None);
    start(&reporting.store).await.expect("the store starts");
    table.append_rows(PAST_THE_INTERVAL, 8).await;
    let first = reporting.failures.at_least(1).await[0].clone();
    let read_only = SqlState::READ_ONLY_SQL_TRANSACTION;
    assert!(is_checkpoint_refusal(&first, &read_only, 1), "{first:?}");
    assert_eq!(first.next, Next::RetryIn(ONE_S));
    reporting.clock.advance(ONE_S);
    let second = reporting.failures.at_least(2).await[1].clone();
    assert!(is_checkpoint_refusal(&second, &read_only, 2), "{second:?}");
}

// Go: TestStart_GivenARoleWithoutInsertAndACheckpointDue_ThenStartSucceedsAndTheReaderRetriesTheCheckpoint
#[tokio::test]
async fn given_a_role_without_insert_and_a_checkpoint_due_then_start_succeeds_and_the_reader_retries_the_checkpoint()
 {
    let table = LiveTable::new().await;
    table.append_rows(PAST_THE_INTERVAL, 8).await;
    let (reporting, _) = select_only(&table).await;
    let stats = reporting.store.buffer_stats().expect("started");
    assert_eq!(stats.watermark, Some(seq(PAST_THE_INTERVAL)));
    reporting.failures.at_least(1).await;
    reporting.clock.advance(ONE_S);
    let got = reporting.failures.at_least(2).await;
    let insufficient = SqlState::INSUFFICIENT_PRIVILEGE;
    assert!(
        is_checkpoint_refusal(&got[0], &insufficient, 1),
        "{:?}",
        got[0]
    );
    assert!(
        is_checkpoint_refusal(&got[1], &insufficient, 2),
        "{:?}",
        got[1]
    );
}

// Go: TestStart_GivenAReadOnlyConnectionAndAnAppendInFlightBelowACommittedOne_ThenStartSucceedsAndTheStreamDeliversOnceItCommits
#[tokio::test]
async fn given_a_read_only_connection_and_an_append_in_flight_below_a_committed_one_then_start_succeeds_and_the_stream_delivers_once_it_commits()
 {
    let table = LiveTable::new().await;
    let held = hold(&table.table, "in-flight", "delivery-1").await;
    table.append("committed").await;
    let reporting = reporting(&table, Some("-c default_transaction_read_only=on"), None);
    start(&reporting.store)
        .await
        .expect("a refused fill does not fail the start");
    let first = reporting.failures.at_least(1).await[0].clone();
    assert_eq!(
        (first.step, first.watermark, first.next),
        (ReaderStep::Fill, None, Next::RetryIn(ONE_S))
    );
    let mut stream = reporting
        .store
        .query_events(Vec::new(), live(Start::Beginning))
        .await;
    held.commit().await;
    reporting.clock.advance(ONE_S);
    for id in ["in-flight", "committed"] {
        assert_eq!(
            next(&mut stream)
                .await
                .expect("delivered")
                .event
                .metadata
                .id,
            id
        );
    }
}

// Go: TestStart_GivenARecoverableProofFailure_WhenCloseRacesStart_ThenAFailedStartReportsNothing
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_recoverable_proof_failure_when_close_races_start_then_a_failed_start_reports_nothing()
 {
    let table = LiveTable::new().await;
    let _held = hold(&table.table, "in-flight", "delivery-1").await;
    table.append("committed").await;
    let (mut failed_starts, mut reported) = (0, 0);
    for round in 0..40_u64 {
        let reporting = reporting(&table, Some("-c default_transaction_read_only=on"), None);
        let store = std::sync::Arc::new(reporting.store);
        let starting = std::sync::Arc::clone(&store);
        let started = tokio::spawn(async move { starting.start().await });
        tokio::time::sleep(Duration::from_millis(round % 20)).await;
        store.close().await;
        if !matches!(
            started.await.expect("the start ends"),
            Err(StartError::Closed)
        ) {
            continue;
        }
        failed_starts += 1;
        tokio::time::sleep(Duration::from_millis(50)).await;
        reported += usize::from(!reporting.failures.all().is_empty());
    }
    assert_ne!(failed_starts, 0, "no start failed, so this run cannot tell");
    assert_eq!(
        reported, 0,
        "{reported} of {failed_starts} failed starts reported"
    );
}

// Go: TestWatermark_GivenAStartedStoreOnARoleWithoutInsert_WhenAHistoricalReadsCheckpointIsRefused_ThenHealthReportsItUntilAHistoricalReadRecordsOne
#[tokio::test]
async fn given_a_started_store_on_a_role_without_insert_when_a_historical_reads_checkpoint_is_refused_then_health_reports_it_until_one_is_recorded()
 {
    let table = LiveTable::new().await;
    table.append_rows(PAST_THE_INTERVAL, 8).await;
    let role = select_only_role(&table).await;
    let reporting = reporting(&table, None, Some(role.as_str()));
    let warnings = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let kept = std::sync::Arc::clone(&warnings);
    let store = reporting
        .store
        .with_warning_handler(move |warning| kept.lock().expect("lock").push(warning));
    start(&store).await.expect("the store starts");
    let read = read_all(&store).await;
    assert_eq!(read, usize::try_from(PAST_THE_INTERVAL).expect("small"));
    let refused = await_conditions(&store, &[HealthCondition::WritesRefused]).await;
    assert_eq!(
        refused.reasons[0].detail,
        "refused at: checkpoint (SQLSTATE 42501)"
    );
    let warned: Vec<Warning> = warnings.lock().expect("lock").clone();
    assert!(
        !warned
            .iter()
            .any(|w| matches!(w, Warning::CheckpointRefused(_))),
        "{warned:?}"
    );
    grant_insert(&table, &role).await;
    read_all(&store).await;
    assert!(checkpoint_rows(&table).await > 0);
    // The reader's next attempt waits for the clock, which has not moved:
    // the historical read's checkpoint cleared the refusal.
    await_conditions(&store, &[]).await;
}
