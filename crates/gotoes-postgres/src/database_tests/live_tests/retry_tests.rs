//! A recoverable failure of the shared reader: each attempt is handed to
//! the reader failure handler and tried again after its back-off, which
//! the tests end by moving the store's manual clock; live streams wait and
//! deliver once the reader advances. Several cases hold a lock on the
//! table against a store whose connections give up on a lock after 50 ms,
//! so every attempt's first query fails with SQLSTATE 55P03. Go:
//! `shared_reader_retry_test.go` and `from_now_retry_test.go`.

use std::time::Duration;

use gotoes::{EventStore, Start};
use tokio_postgres::error::SqlState;

use super::{
    LiveTable, Reporting, WINDOW, back_offs, clocked_store, live, lock_table, next, quiet, quote,
    reporting, select_only_role, start,
};
use crate::database_tests::read_tests::hold;
use crate::fixture_tests::seq;
use crate::{LogLevel, Next, ReaderFailure, ReaderStep};

const ONE_S: Duration = Duration::from_secs(1);
const LOCK_TIMEOUT: &str = "-c lock_timeout=50ms";
const READ_ONLY: &str = "-c default_transaction_read_only=on";

/// A started store on `table` with both handlers kept, whose connections
/// set `options`.
async fn started_reporting(table: &LiveTable, options: &str) -> Reporting {
    let reporting = reporting(table, Some(options), None);
    start(&reporting.store).await.expect("the store starts");
    reporting
}

// Go: TestSharedReader_GivenAReadOnlyConnection_WhenALowerSequenceIsAnAppendInFlight_ThenTheStreamWaitsAndDeliversOnceItCommits
#[tokio::test]
async fn given_a_read_only_connection_when_a_lower_sequence_is_an_append_in_flight_then_the_stream_waits_and_delivers_once_it_commits()
 {
    let table = LiveTable::new().await;
    let reporting = started_reporting(&table, READ_ONLY).await;
    let mut stream = reporting
        .store
        .query_events(Vec::new(), live(Start::Beginning))
        .await;
    let held = hold(&table.table, "in-flight", "delivery-1").await;
    table.append("committed-first").await;
    let [refused] = reporting
        .failures
        .at_least(1)
        .await
        .try_into()
        .expect("one report");
    assert!(quiet(&mut stream).await, "the stream waits");
    assert_eq!(
        refused.cause.sqlstate(),
        Some(&SqlState::READ_ONLY_SQL_TRANSACTION)
    );
    assert!(names_fill(&refused, held.seq), "{}", refused.cause);
    let fields = (refused.next, refused.step, held_seq(&refused));
    assert_eq!(fields, (Next::RetryIn(ONE_S), ReaderStep::Fill, held.seq));
    held.commit().await;
    super::advance_back_off(&reporting.clock, 1).await;
    for id in ["in-flight", "committed-first"] {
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

/// Two failed attempts of a started store whose table is locked for them,
/// the clock moved past the first's back-off.
async fn two_locked_attempts(table: &LiveTable, reporting: &Reporting) -> Vec<ReaderFailure> {
    let lock = lock_table(table).await;
    reporting.failures.at_least(1).await;
    super::advance_back_off(&reporting.clock, 1).await;
    let got = reporting.failures.at_least(2).await;
    lock.batch_execute("ROLLBACK").await.expect("unlock");
    got
}

// Go: TestSharedReader_GivenItsQueriesFail_ThenOnReaderErrorSeesEachAttemptWithOneStartTimeAndTheBackOffBetweenThem,
// the attempts.
#[tokio::test]
async fn given_its_queries_fail_then_the_handler_sees_each_attempt_with_one_start_time_and_the_back_off_between_them()
 {
    let table = LiveTable::new().await;
    let reporting = started_reporting(&table, LOCK_TIMEOUT).await;
    let got = two_locked_attempts(&table, &reporting).await;
    for (index, failure) in got[..2].iter().enumerate() {
        let fields = (
            failure.attempt.get(),
            failure.since,
            failure.step,
            &failure.table,
        );
        let attempt = u32::try_from(index + 1).expect("small");
        assert_eq!(fields, (attempt, got[0].at, ReaderStep::Read, &table.table));
        assert_eq!(
            failure.cause.sqlstate(),
            Some(&SqlState::LOCK_NOT_AVAILABLE)
        );
    }
    let delays = (got[0].next, got[1].next, got[1].at - got[0].at);
    assert_eq!(
        delays,
        (
            Next::RetryIn(ONE_S),
            Next::RetryIn(2 * ONE_S),
            time::Duration::SECOND
        )
    );
    // Go's default log of the first: Warn, naming the lock timeout.
    assert_eq!(got[0].log_level(), LogLevel::Warn);
    assert!(
        got[0].cause.to_string().contains("lock timeout"),
        "{}",
        got[0].cause
    );
}

// The same Go test, its end: once the lock is gone the stream delivers,
// and a later failure is a new problem, counted from 1 again.
#[tokio::test]
async fn given_its_queries_failed_when_they_work_again_then_the_stream_delivers_and_a_later_failure_is_a_new_problem()
 {
    let table = LiveTable::new().await;
    let reporting = started_reporting(&table, LOCK_TIMEOUT).await;
    let mut stream = reporting
        .store
        .query_events(Vec::new(), live(Start::Now))
        .await;
    let got = two_locked_attempts(&table, &reporting).await;
    table.append("after-the-lock").await;
    super::advance_back_off(&reporting.clock, 2).await;
    assert_eq!(
        next(&mut stream)
            .await
            .expect("delivered")
            .event
            .metadata
            .id,
        "after-the-lock"
    );
    tokio::time::sleep(WINDOW).await;
    let before = reporting.failures.all().len();
    let lock = lock_table(&table).await;
    let again = reporting.failures.at_least(before + 1).await[before].clone();
    lock.batch_execute("ROLLBACK").await.expect("unlock");
    assert_eq!(again.attempt.get(), 1);
    assert!(
        again.since > got[1].at,
        "the new problem started at {}",
        again.since
    );
}

// Go: TestSharedReader_GivenNoOnReaderError_WhenItsQueriesFail_ThenTheAttemptIsLoggedAtWarnAndTheStreamDeliversOnceTheyWork:
// with no handler the failure is dropped (founder decision 72), and the
// stream delivers once the reader's retry works. The Warn of Go's default
// log is the previous test's `log_level`.
#[tokio::test]
async fn given_no_handler_when_its_queries_fail_then_the_stream_delivers_once_they_work() {
    let table = LiveTable::new().await;
    let (store, clock) = clocked_store(&table, Some(LOCK_TIMEOUT), None);
    start(&store).await.expect("the store starts");
    let mut stream = store.query_events(Vec::new(), live(Start::Now)).await;
    let lock = lock_table(&table).await;
    assert_eq!(back_offs(&clock, 1).await, [ONE_S]);
    lock.batch_execute("ROLLBACK").await.expect("unlock");
    store
        .add_event(quote("after-the-lock"))
        .await
        .expect("append");
    assert!(
        quiet(&mut stream).await,
        "the reader waits out its back-off"
    );
    clock.advance(ONE_S);
    assert_eq!(
        next(&mut stream)
            .await
            .expect("delivered")
            .event
            .metadata
            .id,
        "after-the-lock"
    );
}

// Go: TestSharedReader_GivenAFailedRead_WhenTheRetryTakesRowsThenFailsAtAFill_ThenTheDeliveryProblemGoesOn
#[tokio::test]
async fn given_a_failed_read_when_the_retry_takes_rows_then_fails_at_a_fill_then_the_delivery_problem_goes_on()
 {
    let table = LiveTable::new().await;
    let reporting = started_reporting(&table, &format!("{LOCK_TIMEOUT} {READ_ONLY}")).await;
    let lock = lock_table(&table).await;
    let first = reporting.failures.at_least(1).await[0].clone();
    lock.batch_execute("ROLLBACK").await.expect("unlock");
    let committed = table.append("committed").await;
    let held = hold(&table.table, "in-flight", "delivery-1").await;
    table.append("committed-later").await;
    super::advance_back_off(&reporting.clock, 1).await;
    let retried = reporting.failures.at_least(2).await[1].clone();
    // The refused fill of a problem already in progress is recorded at
    // once: the health is updated before the handler is called.
    let health = reporting.store.current_health();
    let detail = &health.reasons[0].detail;
    assert!(detail.contains("fill (SQLSTATE 25006)"), "{health:?}");
    held.rollback().await;
    let steps = (
        first.step,
        retried.step,
        retried.attempt.get(),
        retried.since,
    );
    assert_eq!(steps, (ReaderStep::Read, ReaderStep::Fill, 2, first.since));
    assert_eq!(retried.watermark, Some(committed));
    let named = format!("fill gap at sequence {}", held_seq(&retried));
    assert!(
        retried.cause.to_string().contains(&named),
        "{}",
        retried.cause
    );
}

/// Whether `failure`'s cause names the fill of `seq`.
fn names_fill(failure: &ReaderFailure, seq: i64) -> bool {
    let named = format!("fill gap at sequence {seq}");
    failure.cause.to_string().contains(&named)
}

/// The sequence a failed fill names: one above its watermark.
fn held_seq(failure: &ReaderFailure) -> i64 {
    failure.watermark.map_or(0, gotoes::Seq::get) + 1
}

// Go: TestSharedReader_GivenAFailedFill_WhenTheRetryTakesRowsThenFailsAtAnotherFill_ThenTheProblemGoesOnAndTheBackOffStartsAgain
#[tokio::test]
async fn given_a_failed_fill_when_the_retry_takes_rows_then_fails_at_another_fill_then_the_problem_goes_on_and_the_back_off_starts_again()
 {
    let table = LiveTable::new().await;
    let reporting = started_reporting(&table, READ_ONLY).await;
    table.append("first").await;
    let first_hold = hold(&table.table, "first-held", "delivery-1").await;
    table.append("after-the-first-hold").await;
    let first = reporting.failures.at_least(1).await[0].clone();
    first_hold.commit().await;
    let second_hold = hold(&table.table, "second-held", "delivery-1").await;
    let second_seq = second_hold.seq;
    table.append("after-the-second-hold").await;
    super::advance_back_off(&reporting.clock, 1).await;
    let retried = reporting.failures.at_least(2).await[1].clone();
    second_hold.rollback().await;
    let fields = (
        retried.step,
        retried.attempt.get(),
        retried.since,
        retried.next,
    );
    assert_eq!(
        fields,
        (ReaderStep::Fill, 2, first.since, Next::RetryIn(ONE_S))
    );
    let named = format!("fill gap at sequence {second_seq}");
    assert!(
        retried.cause.to_string().contains(&named),
        "{}",
        retried.cause
    );
}

// Go: TestSharedReader_GivenAFailedRead_WhenTheNextReadFailsWithAnotherCause_ThenTheProblemGoesOnWithThatCause
#[tokio::test]
async fn given_a_failed_read_when_the_next_read_fails_with_another_cause_then_the_problem_goes_on_with_that_cause()
 {
    let table = LiveTable::new().await;
    let role = select_only_role(&table).await;
    let reporting = reporting(&table, Some(LOCK_TIMEOUT), Some(role.as_str()));
    start(&reporting.store).await.expect("the store starts");
    let lock = lock_table(&table).await;
    let first = reporting.failures.at_least(1).await[0].clone();
    let revoke = format!("REVOKE SELECT ON {} FROM {role}; COMMIT", table.table);
    lock.batch_execute(&revoke)
        .await
        .expect("revoke and unlock");
    super::advance_back_off(&reporting.clock, 1).await;
    let then = reporting.failures.at_least(2).await[1].clone();
    let fields = (first.step, then.step, then.attempt.get(), then.since);
    assert_eq!(fields, (ReaderStep::Read, ReaderStep::Read, 2, first.since));
    assert_eq!(
        then.cause.sqlstate(),
        Some(&SqlState::INSUFFICIENT_PRIVILEGE)
    );
    // A read the server refused is not a write: `refusedSource` sets no
    // source of `writes_refused` for the read step.
    let health = reporting.store.current_health();
    assert!(health.reasons.is_empty(), "{health:?}");
}

// Go: TestFromNow_GivenARecoverableFillFailure_ThenOpeningDuringRetryPreservesContiguousDelivery
#[tokio::test]
async fn given_a_recoverable_fill_failure_then_opening_during_the_retry_preserves_contiguous_delivery()
 {
    let table = LiveTable::new().await;
    assert_eq!(table.append("before").await, seq(1));
    let reporting = started_reporting(&table, READ_ONLY).await;
    let held = hold(&table.table, "held", "delivery-1").await;
    assert_eq!(held.seq, 2);
    assert_eq!(table.append("later").await, seq(3));
    let failure = reporting.failures.at_least(1).await[0].clone();
    let fields = (failure.step, failure.next, failure.watermark);
    assert_eq!(
        fields,
        (ReaderStep::Fill, Next::RetryIn(ONE_S), Some(seq(1)))
    );
    let mut stream = reporting
        .store
        .query_events(Vec::new(), live(Start::Now))
        .await;
    held.commit().await;
    table.append("after-open").await;
    super::advance_back_off(&reporting.clock, 1).await;
    for (id, expected) in [("held", 2), ("later", 3), ("after-open", 4)] {
        let event = next(&mut stream).await.expect("delivered").event;
        assert_eq!(
            (event.metadata.id.as_str(), event.metadata.seq),
            (id, seq(expected))
        );
    }
}
