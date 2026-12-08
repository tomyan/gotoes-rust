//! Erasure in the store's health: a refused run is `writes_refused` at
//! once, and `erasure_overdue` holds while the default log would log a
//! failed run at Error. Go: `health_erasure_test.go`; runs are made through
//! `erase_expired_and_report`, which reports as the loop does.

use std::time::Duration;

use gotoes::HealthCondition::{ErasureOverdue, WritesRefused};
use gotoes::{Health, HealthCondition, HealthReason, HealthState};

use super::super::{LiveTable, Reporting, await_conditions, select_only_role};
use super::{expired_around_a_checkpoint, grant_delete, started_reporting};
use crate::TableName;
use crate::store::erasure_loop::ErasureProblem;

/// The reason for `condition` in `health`.
fn reason(health: &Health, condition: HealthCondition) -> HealthReason {
    health
        .reasons
        .iter()
        .find(|reason| reason.condition == condition)
        .cloned()
        .unwrap_or_else(|| panic!("no {condition:?} in {health:?}"))
}

/// The states of the health change handler's calls.
fn states(reporting: &Reporting) -> Vec<HealthState> {
    reporting
        .changes
        .all()
        .iter()
        .map(|health| health.state)
        .collect()
}

/// A store started as a role with SELECT only on a table with a row
/// expired two hours ago below the persisted watermark, after two refused
/// runs: the first made it `writes_refused`, the second `erasure_overdue`
/// since the first failed run. Go: `overdueAfterTwoRefusedRuns`.
async fn overdue_after_two_refused_runs(
    table: &LiveTable,
) -> (Reporting, ErasureProblem, TableName) {
    expired_around_a_checkpoint(table, Duration::from_hours(2)).await;
    let role = select_only_role(table).await;
    let reporting = started_reporting(table, None, Some(&role)).await;
    let mut problem = ErasureProblem::default();
    let since = first_refused_run(&reporting, &mut problem).await;

    reporting.store.erase_expired_and_report(&mut problem).await;

    overdue_since(&reporting, since).await;
    (reporting, problem, role)
}

/// Makes the first run, which is refused, checks that the store is
/// `writes_refused` with the erase source alone, and returns the failure's
/// `since`.
async fn first_refused_run(
    reporting: &Reporting,
    problem: &mut ErasureProblem,
) -> time::OffsetDateTime {
    reporting.store.erase_expired_and_report(problem).await;
    let first = reporting.failures.at_least(1).await[0].clone();
    refused_at_erase(reporting).await;
    first.since
}

/// Checks that the store is `erasure_overdue` since `since`, measured
/// twice at 1h55m, and `writes_refused`.
async fn overdue_since(reporting: &Reporting, since: time::OffsetDateTime) {
    let health = await_conditions(&reporting.store, &[ErasureOverdue, WritesRefused]).await;
    let overdue = reason(&health, ErasureOverdue);
    let detail = "the oldest row due for erasure was overdue by 1h55m0s at a failed run, and by 1h55m0s at the failed run before it";
    assert_eq!((overdue.since, overdue.detail.as_str()), (since, detail));
}

/// Checks that the store is `writes_refused` with the erase source alone.
async fn refused_at_erase(reporting: &Reporting) {
    let health = await_conditions(&reporting.store, &[WritesRefused]).await;
    let detail = reason(&health, WritesRefused).detail;
    assert_eq!(detail, "refused at: erase (SQLSTATE 42501)");
}

// Go: TestHealth_GivenErasureRefusedForWantOfDelete_ThenWritesRefusedAtTheFirstRunAndErasureOverdueAtTheSecond_UntilARunSucceeds
#[tokio::test]
async fn given_erasure_refused_for_want_of_delete_then_writes_refused_at_the_first_run_and_erasure_overdue_at_the_second_until_a_run_succeeds()
 {
    let table = LiveTable::new().await;
    let (reporting, mut problem, role) = overdue_after_two_refused_runs(&table).await;

    grant_delete(&table, &role).await;
    reporting.store.erase_expired_and_report(&mut problem).await;

    await_conditions(&reporting.store, &[]).await;
    super::super::one_answer(&reporting).await;
    let expected = [
        HealthState::Degraded,
        HealthState::Degraded,
        HealthState::Ok,
    ];
    assert_eq!(states(&reporting), expected);
}

// Go: TestHealth_GivenErasureOverdue_WhenAnotherStoreErasesAndTheNextRunIsRefused_ThenErasureIsNoLongerOverdueAndTheRefusalHolds
#[tokio::test]
async fn given_erasure_overdue_when_another_store_erases_and_the_next_run_is_refused_then_only_the_refusal_holds()
 {
    let table = LiveTable::new().await;
    let (reporting, mut problem, _) = overdue_after_two_refused_runs(&table).await;

    let erased = table.store.erase_expired_run().await;
    assert_eq!(erased.expect("the writable store's run"), 1);
    reporting.store.erase_expired_and_report(&mut problem).await;

    await_conditions(&reporting.store, &[WritesRefused]).await;
    super::super::one_answer(&reporting).await;
    assert_eq!(states(&reporting), [HealthState::Degraded; 3]);
}

/// A role with SELECT, INSERT and DELETE on `table`, whose sessions are
/// read-only by default. Go: `readOnlyByDefaultRole`.
async fn read_only_by_default_role(table: &LiveTable) -> TableName {
    let role = select_only_role(table).await;
    super::super::checkpoint_report_tests::grant_insert(table, &role).await;
    grant_delete(table, &role).await;
    table
        .execute(&format!(
            "ALTER ROLE {role} SET default_transaction_read_only = on"
        ))
        .await;
    role
}

/// Lifts the read-only default of `role` and ends its sessions, so that the
/// store's pool connects again, as a promotion lifts read-only for every
/// session. Go: the function `readOnlyByDefaultRole` returns.
async fn lift(table: &LiveTable, role: &TableName) {
    table
        .execute(&format!(
            "ALTER ROLE {role} RESET default_transaction_read_only;
             SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE usename = '{role}'"
        ))
        .await;
    // The pool drops a connection once the driver has seen it end.
    tokio::time::sleep(super::super::WINDOW).await;
}

/// Waits until `reporting`'s store holds no condition, moving its clock
/// past each back-off the reader reports meanwhile: the sessions `lift`
/// ended can fail one of its reads.
async fn ok_after_back_offs(reporting: &Reporting) {
    let mut seen = 0;
    let cleared = super::super::polled(|| {
        let failures = reporting.failures.all();
        if let Some(last) = failures.get(seen..).and_then(<[_]>::last)
            && let crate::Next::RetryIn(delay) = last.next
        {
            reporting.clock.advance(delay);
        }
        seen = failures.len();
        reporting
            .store
            .current_health()
            .reasons
            .is_empty()
            .then_some(())
    });
    assert!(
        cleared.await.is_some(),
        "{:?}",
        reporting.store.current_health()
    );
}

// Go: TestHealth_GivenAStoreWhoseConnectionIsReadOnlyAtStart_WhenAnErasureRunSucceedsLater_ThenWritesRefusedNoLongerNamesStart
#[tokio::test]
async fn given_a_store_read_only_at_start_when_an_erasure_run_succeeds_later_then_writes_refused_clears()
 {
    let table = LiveTable::new().await;
    let role = read_only_by_default_role(&table).await;
    let reporting = started_reporting(&table, None, Some(&role)).await;
    let health = await_conditions(&reporting.store, &[WritesRefused]).await;
    let at_start = reason(&health, WritesRefused);
    assert_eq!(
        at_start.detail,
        "refused at: start (primary: connection is read-only at Start)"
    );
    let mut problem = ErasureProblem::default();

    reporting.store.erase_expired_and_report(&mut problem).await;

    let refused = super::super::polled(|| {
        let health = reporting.store.current_health();
        let detail = reason(&health, WritesRefused).detail;
        detail
            .contains("erase")
            .then_some(reason(&health, WritesRefused))
    });
    let refused = refused.await.expect("the erase source is set");
    assert_eq!(
        refused.detail,
        "refused at: start (primary: connection is read-only at Start), erase (SQLSTATE 25006)"
    );
    assert_eq!(refused.since, at_start.since);
    lift(&table, &role).await;
    reporting.store.erase_expired_and_report(&mut problem).await;
    await_conditions(&reporting.store, &[]).await;
    super::super::one_answer(&reporting).await;
    let expected = [
        HealthState::Degraded,
        HealthState::Degraded,
        HealthState::Ok,
    ];
    assert_eq!(states(&reporting), expected);
}

// Go: TestHealth_GivenAStoreWhoseConnectionIsReadOnlyAtStart_WhenTheReaderWritesLater_ThenTheAcceptedWriteClearsStart,
// "a watermark checkpoint". Its gap-fill case is
// `health_tests::given_a_store_refused_at_start_when_a_fill_is_accepted_later_then_the_start_source_clears`.
#[tokio::test]
async fn given_a_store_read_only_at_start_when_its_reader_records_a_checkpoint_later_then_the_store_is_ok()
 {
    let table = LiveTable::new().await;
    let role = read_only_by_default_role(&table).await;
    let reporting = started_reporting(&table, None, Some(&role)).await;
    await_conditions(&reporting.store, &[WritesRefused]).await;
    lift(&table, &role).await;

    let rows = crate::persisted_watermark::CHECKPOINT_INTERVAL + 1;
    table.append_rows(rows, 8).await;

    ok_after_back_offs(&reporting).await;
    super::super::one_answer(&reporting).await;
    assert_eq!(states(&reporting), [HealthState::Degraded, HealthState::Ok]);
}
