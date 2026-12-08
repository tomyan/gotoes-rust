//! The store's `Health` as its shared reader meets failures and holes: a
//! refused write of its own is `writes_refused` at once, a problem that
//! has lasted five minutes is `reader_failing`, a hole held 30 s is
//! `hole_open`, rows past a checkpoint that does not rise for five minutes
//! are `checkpoints_not_advancing`, and an unrecoverable failure is
//! `reader_stopped`. The thresholds are crossed by moving the store's
//! manual clock. Go: `health_reader_test.go` and the writable cases of
//! `health_reader_conditions_test.go`.

use std::time::Duration;

use gotoes::{EventStore, Health, HealthCondition, HealthReason, HealthState, Start};
use time::OffsetDateTime;

use super::{
    LiveTable, PAST_THE_INTERVAL, Reporting, await_conditions, checkpoint_rows, conditions_of,
    live, next, read_all, reporting, select_only_role, start,
};
use crate::ReaderStep;
use crate::database_tests::read_tests::hold;
use crate::reader_error_log::READER_ERROR_ESCALATION;

use HealthCondition::{
    CheckpointsNotAdvancing, HoleOpen, ReaderFailing, ReaderStopped, WritesRefused,
};

const ONE_NS: Duration = Duration::from_nanos(1);
/// The longest back-off: moving the clock this far ends any wait of the
/// reader's.
const LONGEST_BACK_OFF: Duration = Duration::from_mins(1);

/// `health`'s reason for `condition`, failing the test when there is none.
/// Go: `reasonFor`.
fn reason_for(health: &Health, condition: HealthCondition) -> HealthReason {
    health
        .reasons
        .iter()
        .find(|reason| reason.condition == condition)
        .cloned()
        .unwrap_or_else(|| panic!("no {condition} reason in {health:?}"))
}

/// A started store on read-only connections, degraded from its start.
async fn started_read_only(table: &LiveTable) -> Reporting {
    let reporting = reporting(table, Some("-c default_transaction_read_only=on"), None);
    start(&reporting.store).await.expect("the store starts");
    reporting
}

/// A started store logged in as a role that may only read `table`.
async fn started_select_only(table: &LiveTable) -> Reporting {
    let role = select_only_role(table).await;
    let reporting = reporting(table, None, Some(role.as_str()));
    start(&reporting.store).await.expect("the store starts");
    reporting
}

/// Moves `reporting`'s clock to five minutes after `since` less a
/// nanosecond, checks `reader_failing` does not hold, moves it on the
/// nanosecond, and returns the reason then. Go: `requireReaderFailingFrom`.
async fn reader_failing_from(reporting: &Reporting, since: OffsetDateTime) -> HealthReason {
    let now = gotoes::Clock::now(&reporting.clock);
    let to = Duration::try_from(since + READER_ERROR_ESCALATION - now).expect("ahead");
    reporting.clock.advance(to.saturating_sub(ONE_NS));
    tokio::time::sleep(super::WINDOW).await;
    let before = reporting.store.current_health();
    assert!(
        !conditions_of(&before).contains(&ReaderFailing),
        "{before:?}"
    );
    reporting.clock.advance(ONE_NS);
    let held = super::polled(|| {
        let health = reporting.store.current_health();
        conditions_of(&health)
            .contains(&ReaderFailing)
            .then(|| reason_for(&health, ReaderFailing))
    });
    let reason = held.await.expect("reader_failing at five minutes");
    assert_eq!(reason.since, since);
    reason
}

// Go: TestHealth_GivenAFillRefusedOnAReadOnlyConnection_ThenWritesRefusedNamesTheFillAtOnceAndClearsAtTheAdvanceAfterTheHoleCloses,
// the refusal and its reasons.
#[tokio::test]
async fn given_a_fill_refused_on_a_read_only_connection_then_writes_refused_names_the_fill_at_once_beside_start()
 {
    let table = LiveTable::new().await;
    let reporting = started_read_only(&table).await;
    let at_start = await_conditions(&reporting.store, &[WritesRefused]).await;
    let _held = hold(&table.table, "in-flight", "delivery-1").await;
    table.append("committed-first").await;
    let refused = reporting.failures.at_least(1).await[0].clone();
    assert_eq!(refused.step, ReaderStep::Fill);
    let both = super::polled(|| {
        let health = reporting.store.current_health();
        health.reasons[0].detail.contains("fill").then_some(health)
    });
    let reason = reason_for(&both.await.expect("the fill is named"), WritesRefused);
    let named =
        "refused at: start (primary: connection is read-only at Start), fill (SQLSTATE 25006)";
    assert_eq!(
        (reason.detail.as_str(), reason.since),
        (named, at_start.reasons[0].since)
    );
    let failing = reader_failing_from(&reporting, refused.since).await;
    assert_eq!(
        failing.detail,
        "delivery: first failure at step fill, SQLSTATE 25006"
    );
}

// The same Go test, its end: once the hole closes without a fill and the
// reader's retry advances past it, the fill is no longer named and the
// delivery problem has ended.
#[tokio::test]
async fn given_a_refused_fill_when_the_hole_closes_and_the_reader_advances_then_the_fill_and_the_problem_clear()
 {
    let table = LiveTable::new().await;
    let reporting = started_read_only(&table).await;
    let held = hold(&table.table, "in-flight", "delivery-1").await;
    let held_seq = held.seq;
    table.append("committed-first").await;
    reporting.failures.at_least(1).await;
    held.commit().await;
    reporting.clock.advance(LONGEST_BACK_OFF);
    let past = super::polled(|| {
        let watermark = reporting
            .store
            .buffer_stats()
            .and_then(|stats| stats.watermark);
        watermark.filter(|watermark| watermark.get() > held_seq)
    });
    assert!(past.await.is_some(), "the reader advances past the hole");
    let start_only = "refused at: start (primary: connection is read-only at Start)";
    let cleared = super::polled(|| {
        let health = reporting.store.current_health();
        (conditions_of(&health) == [WritesRefused] && health.reasons[0].detail == start_only)
            .then_some(health)
    });
    assert!(
        cleared.await.is_some(),
        "{:?}",
        reporting.store.current_health()
    );
    // The delivery problem has ended: five minutes on, it is not failing
    // (the rows past the checkpoint, which a read-only store cannot record,
    // are `checkpoints_not_advancing` by then).
    reporting.clock.advance(READER_ERROR_ESCALATION);
    tokio::time::sleep(super::WINDOW).await;
    let later = reporting.store.current_health();
    assert!(!conditions_of(&later).contains(&ReaderFailing), "{later:?}");
}

// Go: TestHealth_GivenTheReadersCheckpointRefusedForWantOfInsert_WhenAnotherStoreRecordsOne_ThenTheReadersNextCheckClearsIt
#[tokio::test]
async fn given_the_readers_checkpoint_refused_for_want_of_insert_when_another_store_records_one_then_its_next_check_clears_it()
 {
    let table = LiveTable::new().await;
    let reporting = started_select_only(&table).await;
    table.append_rows(PAST_THE_INTERVAL, 8).await;
    let first = reporting.failures.at_least(1).await[0].clone();
    assert_eq!(first.step, ReaderStep::Checkpoint);
    let health = await_conditions(&reporting.store, &[WritesRefused]).await;
    assert_eq!(
        health.reasons[0].detail,
        "refused at: checkpoint (SQLSTATE 42501)"
    );
    read_all(&table.store).await;
    assert!(checkpoint_rows(&table).await > 0);
    tokio::time::sleep(super::WINDOW).await;
    assert_eq!(
        conditions_of(&reporting.store.current_health()),
        [WritesRefused],
        "not before the back-off"
    );
    reporting.clock.advance(Duration::from_secs(1));
    let ok = await_conditions(&reporting.store, &[]).await;
    assert!(
        ok.since >= first.at + Duration::from_secs(1),
        "Ok since {}",
        ok.since
    );
    let states: Vec<HealthState> = reporting
        .changes
        .at_least(2)
        .await
        .iter()
        .map(|h| h.state)
        .collect();
    assert_eq!(states, [HealthState::Degraded, HealthState::Ok]);
}

// Go: TestHealth_GivenCheckpointsRefusedForWantOfInsert_ThenWritesRefusedHoldsBetweenAttemptsAndOneChangeIsPublishedUntilACheckFindsNoneDue
#[tokio::test]
async fn given_checkpoints_refused_for_want_of_insert_then_writes_refused_holds_between_attempts_with_one_change_until_a_check_finds_none_due()
 {
    let table = LiveTable::new().await;
    let reporting = started_select_only(&table).await;
    table.append_rows(PAST_THE_INTERVAL, 8).await;
    let first = reporting.failures.at_least(1).await[0].clone();
    let health = await_conditions(&reporting.store, &[WritesRefused]).await;
    let reason = reason_for(&health, WritesRefused);
    assert_eq!(
        (reason.detail.as_str(), reason.since),
        ("refused at: checkpoint (SQLSTATE 42501)", first.at)
    );
    table.append("more").await;
    reporting.clock.advance(Duration::from_secs(1));
    let second = reporting.failures.at_least(2).await[1].clone();
    assert!(second.watermark > first.watermark, "{second:?}");
    assert_ne!(first.cause.to_string(), second.cause.to_string());
    assert_eq!(
        reporting.changes.all().len(),
        1,
        "{:?}",
        reporting.changes.all()
    );
    assert_eq!(reporting.store.current_health().reasons, health.reasons);
    let failing = reader_failing_from(&reporting, first.since).await;
    assert_eq!(
        failing.detail,
        "checkpoint: first failure at step checkpoint, SQLSTATE 42501"
    );
    read_all(&table.store).await;
    reporting.clock.advance(LONGEST_BACK_OFF);
    let ok = await_conditions(&reporting.store, &[]).await;
    assert_eq!(ok.state, HealthState::Ok);
}

// Go: TestHealth_GivenTheReaderStopsOnADroppedTable_ThenItIsFailedWithReaderStoppedNamingTheFailure
#[tokio::test]
async fn given_the_reader_stops_on_a_dropped_table_then_it_is_failed_with_reader_stopped_naming_the_failure()
 {
    let table = LiveTable::new().await;
    let reporting = reporting(&table, None, None);
    start(&reporting.store).await.expect("the store starts");
    let before = gotoes::Clock::now(&reporting.clock);
    let mut waiting = reporting
        .store
        .query_events(Vec::new(), live(Start::Now))
        .await;
    table.execute("DROP TABLE {table}").await;
    let failure = next(&mut waiting).await.expect_err("the reader's failure");
    assert_eq!(
        reporting.store.current_health().state,
        HealthState::Failed,
        "already Failed"
    );
    let health = await_conditions(&reporting.store, &[ReaderStopped]).await;
    assert_eq!(health.reasons[0].detail, failure.to_string());
    assert!(health.since >= before);
    let states: Vec<HealthState> = reporting
        .changes
        .at_least(1)
        .await
        .iter()
        .map(|h| h.state)
        .collect();
    assert_eq!(states, [HealthState::Failed]);
}

// Go: TestHoleOpen_GivenAWritableStoresReaderWaitingInFillGap_ThenTheHoleIsTrackedWhileItWaitsAndReportedAfterThirtySeconds
#[tokio::test]
async fn given_a_writable_stores_reader_waiting_in_its_fill_then_the_hole_is_tracked_while_it_waits_and_reported_after_thirty_seconds()
 {
    let table = LiveTable::new().await;
    let reporting = reporting(&table, None, None);
    start(&reporting.store).await.expect("the store starts");
    let found = gotoes::Clock::now(&reporting.clock);
    let held = hold(&table.table, "in-flight", "delivery-1").await;
    table.append("committed").await;
    tokio::time::sleep(super::WINDOW).await;
    reporting
        .clock
        .advance(Duration::from_secs(30).saturating_sub(ONE_NS));
    tokio::time::sleep(super::WINDOW).await;
    assert_eq!(reporting.store.current_health().state, HealthState::Ok);
    reporting.clock.advance(ONE_NS);
    let health = await_conditions(&reporting.store, &[HoleOpen]).await;
    let detail = format!("sequence {} missing with rows above it", held.seq);
    assert_eq!(
        (health.reasons[0].since, &health.reasons[0].detail),
        (found, &detail)
    );
    held.commit().await;
    await_conditions(&reporting.store, &[]).await;
}

// Go: TestCheckpointsNotAdvancing_GivenAWritableStoreWhoseCheckpointsAreRefused_ThenItIsReportedFiveMinutesAfterRowsPassTheCheckpoint
#[tokio::test]
async fn given_a_writable_store_whose_checkpoints_are_refused_then_checkpoints_not_advancing_is_reported_five_minutes_after_rows_pass_the_checkpoint()
 {
    let table = LiveTable::new().await;
    let reporting = started_select_only(&table).await;
    let passed = gotoes::Clock::now(&reporting.clock);
    table.append("first").await;
    table.append("second").await;
    let reached = super::polled(|| {
        reporting
            .store
            .buffer_stats()
            .and_then(|stats| stats.watermark)
    });
    assert!(reached.await.is_some());
    tokio::time::sleep(super::WINDOW).await;
    reporting.clock.advance(Duration::from_mins(5));
    let held = super::polled(|| {
        let health = reporting.store.current_health();
        conditions_of(&health)
            .contains(&CheckpointsNotAdvancing)
            .then_some(health)
    });
    let reason = reason_for(&held.await.expect("reported"), CheckpointsNotAdvancing);
    let detail = "rows above sequence 1 have arrived, and the persisted watermark has stayed at 0";
    assert_eq!((reason.since, reason.detail.as_str()), (passed, detail));
}
