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

use super::checkpoint_report_tests::{PAST_THE_INTERVAL, checkpoint_rows, read_all};
use super::{
    LiveTable, Reporting, await_conditions, conditions_of, live, next, reporting, select_only_role,
    start,
};
use crate::ReaderStep;
use crate::database_tests::read_tests::hold;
use crate::reader_failure_log::READER_ERROR_ESCALATION;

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
    super::one_answer(&reporting).await;
    let _held = hold(&table.table, "in-flight", "delivery-1").await;
    table.append("committed-first").await;
    let refused = reporting.failures.at_least(1).await[0].clone();
    assert_eq!(refused.step, ReaderStep::Fill);
    let both = super::polled(|| {
        let health = reporting.store.current_health();
        health.reasons[0].detail.contains("fill").then_some(health)
    });
    let reason = reason_for(&both.await.expect("the fill is named"), WritesRefused);
    super::one_answer(&reporting).await;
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
    super::advance_back_off(&reporting.clock, 1).await;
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
    super::one_answer(&reporting).await;
    let calls = reporting.changes.all().len();
    assert_eq!(
        calls,
        3,
        "the start, the fill, its clearing: {:?}",
        reporting.changes.all()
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
    super::one_answer(&reporting).await;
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
    super::one_answer(&reporting).await;
}

// Go: TestHealth_GivenCheckpointsRefusedForWantOfInsert_ThenWritesRefusedHoldsBetweenAttemptsAndOneChangeIsPublishedUntilACheckFindsNoneDue
#[tokio::test]
async fn given_checkpoints_refused_for_want_of_insert_then_writes_refused_holds_between_attempts_with_one_change_until_a_check_finds_none_due()
 {
    let table = LiveTable::new().await;
    // The clock passes five minutes, so the erasure loop runs; DELETE is
    // granted so that its runs succeed and only the checkpoint is refused,
    // as in Go's test, whose minute never passes.
    let role = select_only_role(&table).await;
    table
        .execute(&format!("GRANT DELETE ON {{table}} TO {role}"))
        .await;
    let reporting = reporting(&table, None, Some(role.as_str()));
    start(&reporting.store).await.expect("the store starts");
    super::one_answer(&reporting).await;
    table.append_rows(PAST_THE_INTERVAL, 8).await;
    let first = reporting.failures.at_least(1).await[0].clone();
    let health = await_conditions(&reporting.store, &[WritesRefused]).await;
    super::one_answer(&reporting).await;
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
    ends_degraded_then_ok(&reporting).await;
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
    super::one_answer(&reporting).await;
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
    reporting
        .clock
        .advance(Duration::from_mins(5).saturating_sub(ONE_NS));
    tokio::time::sleep(super::WINDOW).await;
    let before = reporting.store.current_health();
    assert!(
        !conditions_of(&before).contains(&CheckpointsNotAdvancing),
        "{before:?}"
    );
    reporting.clock.advance(ONE_NS);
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

// Go: writeAccepted(writeSourceFill) in `fillGap` (gap_fill.go) and
// `writeAccepted`'s rule (health_inputs.go): a fill the server accepted
// shows the connection accepts writes, and clears the start source. The
// store's role is read-only when it starts, then writable, its sessions
// ended so that the pool connects again. Go: the "a gap fill" case of
// TestHealth_GivenAStoreWhoseConnectionIsReadOnlyAtStart_WhenTheReaderWritesLater_ThenTheAcceptedWriteClearsStart
// (health_erasure_test.go): an append is held, one above it commits, and
// the held one rolls back, so the reader fills the hole it left.
#[tokio::test]
async fn given_a_store_refused_at_start_when_a_fill_is_accepted_later_then_the_start_source_clears()
{
    let table = LiveTable::new().await;
    let role = select_only_role(&table).await;
    super::checkpoint_report_tests::grant_insert(&table, &role).await;
    let read_only = format!("ALTER ROLE {role} SET default_transaction_read_only = on");
    table.execute(&read_only).await;
    let reporting = reporting(&table, None, Some(role.as_str()));
    start(&reporting.store).await.expect("the store starts");
    await_conditions(&reporting.store, &[WritesRefused]).await;
    table
        .execute(&format!(
            "ALTER ROLE {role} RESET default_transaction_read_only;
             SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE usename = '{role}'"
        ))
        .await;
    let held = crate::database_tests::read_tests::hold(&table.table, "rolled-back", "held").await;
    table.append("above-the-hole").await;
    held.rollback().await;
    let mut seen = 0;
    let cleared = super::polled(|| {
        let failures = reporting.failures.all();
        if let Some(last) = failures.get(seen..).and_then(<[_]>::last)
            && let crate::Next::RetryIn(delay) = last.next
        {
            reporting.clock.advance(delay);
        }
        seen = failures.len();
        is_ok(&reporting).then_some(())
    });
    assert!(
        cleared.await.is_some(),
        "{:?}",
        reporting.store.current_health()
    );
    assert_eq!(gap_markers(&table).await, 1, "the fill was accepted");
    degraded_then_ok(&reporting).await;
}

/// Checks that the health change handler's calls are `Degraded` and then
/// `Ok`, and that the last is the store's health. Go:
/// `require.Equal(t, []gotoes.HealthState{HealthDegraded, HealthOK}, changes.states())`.
async fn degraded_then_ok(reporting: &Reporting) {
    super::one_answer(reporting).await;
    let states: Vec<HealthState> = reporting.changes.all().iter().map(|h| h.state).collect();
    assert_eq!(states, [HealthState::Degraded, HealthState::Ok]);
}

/// The gap markers in `table`.
async fn gap_markers(table: &LiveTable) -> i64 {
    let sql = format!(
        "SELECT COUNT(*) FROM {} WHERE schema_type = 'gap_marker_v1'",
        table.table
    );
    table
        .client
        .query_one(&sql, &[])
        .await
        .expect("count")
        .get(0)
}

/// Checks that the handler's last call is the store's health, and that
/// its first was `Degraded` and its last `Ok`; between them,
/// `reader_failing` once the clock passed five minutes.
async fn ends_degraded_then_ok(reporting: &Reporting) {
    super::one_answer(reporting).await;
    let calls = reporting.changes.all();
    let ends = calls
        .first()
        .zip(calls.last())
        .map(|(a, b)| (a.state, b.state));
    assert_eq!(
        ends,
        Some((HealthState::Degraded, HealthState::Ok)),
        "{calls:?}"
    );
}

/// Whether `reporting`'s store holds no condition.
fn is_ok(reporting: &Reporting) -> bool {
    reporting.store.current_health().reasons.is_empty()
}
