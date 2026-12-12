//! The store's `Health` before `start` and after `close`, and the health
//! change handler: when it is called, that nothing in the store waits for
//! it, that a call carries the latest `Health`, and that it may close the
//! store. Go: `health_lifecycle_test.go` and `health_callback_test.go`,
//! whose degraded store is a store on read-only connections here, where Go
//! uses a declared replica (phase G).

use std::sync::{Arc, OnceLock, Weak};
use std::time::Duration;

use gotoes::{HealthCondition, HealthReporter, HealthState};
use time::OffsetDateTime;

use super::{
    Kept, LiveTable, Reporting, WINDOW, await_conditions, conditions_of, reporting, start,
};
use crate::Store;
use crate::database_tests::read_tests::hold;

const READ_ONLY: &str = "-c default_transaction_read_only=on";

// Go: TestHealth_GivenAStoreNotStarted_ThenItIsFailedWithConditionNotStartedSinceTheStoreWasBuilt,
// and `var _ gotoes.HealthReporter = (*postgresstore.Store)(nil)`.
#[tokio::test]
async fn given_a_store_not_started_then_it_is_failed_with_not_started_since_it_was_built() {
    let table = LiveTable::new().await;
    let before = OffsetDateTime::now_utc();
    let store = crate::PostgresStore::new(
        crate::database_tests::cluster_config(),
        tokio_postgres::NoTls,
        table.table.clone(),
    );
    let health = HealthReporter::health(&store);
    assert_eq!(health.state, HealthState::Failed);
    assert_eq!(conditions_of(&health), [HealthCondition::NotStarted]);
    assert!(
        health.since >= before,
        "since {} is before {before}",
        health.since
    );
    assert_eq!(health.reasons[0].since, health.since);
}

// Go: TestHealth_GivenAStartedStore_WhenItIsClosed_ThenItIsFailedWithConditionClosedAndOnHealthChangeIsNotCalled
#[tokio::test]
async fn given_a_started_store_when_it_is_closed_then_it_is_failed_with_closed_and_the_handler_is_not_called()
 {
    let table = LiveTable::new().await;
    let reporting = reporting(&table, None, None);
    start(&reporting.store).await.expect("the store starts");
    assert_eq!(reporting.store.current_health().state, HealthState::Ok);
    reporting.clock.advance(Duration::from_secs(3));
    let before = reporting.clock_now();
    reporting.store.close().await;
    let health = reporting.store.current_health();
    assert_eq!(
        (health.state, conditions_of(&health)),
        (HealthState::Failed, vec![HealthCondition::Closed])
    );
    assert_eq!(health.since, before, "since close, on the store's clock");
    tokio::time::sleep(WINDOW).await;
    assert!(
        reporting.changes.all().is_empty(),
        "{:?}",
        reporting.changes.all()
    );
}

// Go: TestHealth_GivenAStoreClosedBeforeStart_ThenItIsFailedWithConditionClosed
#[tokio::test]
async fn given_a_store_closed_before_start_then_it_is_failed_with_closed() {
    let table = LiveTable::new().await;
    table.store.close().await;
    assert_eq!(
        conditions_of(&table.store.current_health()),
        [HealthCondition::Closed]
    );
}

// Go: TestHealth_WhenACallerChangesTheReasonsItWasGiven_ThenTheStoresHealthIsUnchanged
#[tokio::test]
async fn when_a_caller_changes_the_reasons_it_was_given_then_the_stores_health_is_unchanged() {
    let table = LiveTable::new().await;
    let mut given = table.store.current_health();
    given.reasons[0].detail = "changed by the caller".to_owned();
    assert_ne!(
        table.store.current_health().reasons[0].detail,
        "changed by the caller"
    );
}

impl Reporting {
    /// The store's clock's wall time.
    fn clock_now(&self) -> OffsetDateTime {
        gotoes::Clock::now(&self.clock)
    }
}

/// A store on read-only connections, which `start` reports degraded, whose
/// health change handler runs `handle` with the store; not started.
fn degraded_with_handler(
    table: &LiveTable,
    mut handle: impl FnMut(&Store<deadpool_postgres::Pool, gotoes_testkit::ManualClock>, gotoes::Health)
    + Send
    + 'static,
) -> Arc<Store<deadpool_postgres::Pool, gotoes_testkit::ManualClock>> {
    let reached: Arc<OnceLock<Weak<Store<_, _>>>> = Arc::default();
    let reaching = Arc::clone(&reached);
    let store = reporting(table, Some(READ_ONLY), None)
        .store
        .with_health_change_handler(move |health| {
            if let Some(store) = reaching.get().and_then(Weak::upgrade) {
                handle(&store, health);
            }
        });
    let store = Arc::new(store);
    let _ = reached.set(Arc::downgrade(&store));
    store
}

// Go: TestOnHealthChange_WhenTheCallbackClosesTheStore_ThenCloseReturnsAndNoFurtherCallIsMade
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn when_the_handler_closes_the_store_then_close_returns_and_no_further_call_is_made() {
    let table = LiveTable::new().await;
    let calls = Kept::new();
    let mut record = calls.handler();
    let store = degraded_with_handler(&table, move |store, health| {
        // Recorded once `close` has returned, inside the handler.
        tokio::runtime::Handle::current().block_on(store.close());
        record(health.state);
    });
    start(&store).await.expect("the store starts");
    assert_eq!(calls.at_least(1).await, [HealthState::Degraded]);
    let closed = await_conditions(&store, &[HealthCondition::Closed]).await;
    assert_eq!(closed.state, HealthState::Failed);
    tokio::time::sleep(WINDOW).await;
    assert_eq!(calls.all().len(), 1, "{:?}", calls.all());
}

// Go: TestOnHealthChange_GivenACallbackThatBlocks_ThenHealthAndCloseDoNotWaitForIt
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_handler_that_blocks_then_health_and_close_do_not_wait_for_it() {
    let table = LiveTable::new().await;
    let (release, released) = std::sync::mpsc::channel::<()>();
    let calls = Kept::new();
    let mut record = calls.handler();
    let store = degraded_with_handler(&table, move |_, _| {
        record(());
        let _ = released.recv_timeout(Duration::from_secs(5));
    });
    start(&store).await.expect("the store starts");
    calls.at_least(1).await;
    assert_eq!(store.current_health().state, HealthState::Degraded);
    let closed = tokio::time::timeout(Duration::from_secs(1), store.close()).await;
    assert!(closed.is_ok(), "close waited for the blocked handler");
    let _ = release.send(());
}

// Go: TestOnHealthChange_GivenSeveralChangesDuringACall_ThenTheNextCallCarriesTheLatestHealth:
// while the first call (the start's Degraded) blocks, a refused fill adds
// a source to `writes_refused`, and the hole it stops at is reported
// 30 s later on the store's clock; the next call carries that latest
// Health and none of those between.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_several_changes_during_a_call_then_the_next_call_carries_the_latest_health() {
    let table = LiveTable::new().await;
    let (release, released) = std::sync::mpsc::channel::<()>();
    let calls = Kept::new();
    let mut record = calls.handler();
    let reporting = reporting(&table, Some(READ_ONLY), None);
    let clock = reporting.clock.clone();
    let mut first = true;
    let store = reporting.store.with_health_change_handler(move |health| {
        record(health);
        if std::mem::take(&mut first) {
            let _ = released.recv_timeout(Duration::from_secs(5));
        }
    });
    start(&store).await.expect("the store starts");
    calls.at_least(1).await;
    // The hole's threshold is waited for once the hole is recorded, which
    // for a fill that does not wait comes after the refusal is recorded
    // (`pass_or_fill`); a move of the clock between the two would be before
    // the hole's time (TIDY.md "2026-12-10, slice T19" item 8).
    let before = hole_thresholds(&clock);
    let _held = hold(&table.table, "in-flight", "delivery-1").await;
    table.append("committed").await;
    let refused = super::polled(|| {
        let health = store.current_health();
        health.reasons[0].detail.contains("fill").then_some(health)
    });
    assert!(refused.await.is_some(), "the refused fill is recorded");
    let waiting = super::polled(|| (hole_thresholds(&clock) > before).then_some(()));
    assert!(
        waiting.await.is_some(),
        "the hole's threshold is waited for"
    );
    clock.advance(Duration::from_secs(30));
    let latest = await_conditions(
        &store,
        &[HealthCondition::HoleOpen, HealthCondition::WritesRefused],
    )
    .await;
    release.send(()).expect("the first call waits");
    let all = calls.at_least(2).await;
    assert_eq!(all[1], latest);
    assert_ne!(all[0], all[1]);
    tokio::time::sleep(WINDOW).await;
    assert_eq!(calls.all().len(), 2, "{:?}", calls.all());
}

/// How many times the store has waited on `clock` for the 30 s after which
/// a hole is open: once each time a hole is recorded.
fn hole_thresholds(clock: &gotoes_testkit::ManualClock) -> usize {
    let requested = clock.requested_sleeps();
    requested
        .iter()
        .filter(|sleep| **sleep == Duration::from_secs(30))
        .count()
}

// Go: deliverChanges keeps what it handed on (health_callback.go): when the
// Health changes during a call and changes back to what that call was
// given, no further call is made. The second call (a refused fill) blocks
// while the fill is cleared by the reader's retry and refused again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_change_undone_during_a_call_then_no_further_call_is_made() {
    let table = LiveTable::new().await;
    let (release, released) = std::sync::mpsc::channel::<()>();
    let calls = Kept::new();
    let mut record = calls.handler();
    let reporting = reporting(&table, Some(READ_ONLY), None);
    let clock = reporting.clock.clone();
    let store = reporting
        .store
        .with_health_change_handler(move |health: gotoes::Health| {
            let fill = health.reasons[0].detail.contains("fill");
            record(health);
            if fill {
                let _ = released.recv_timeout(Duration::from_secs(5));
            }
        });
    start(&store).await.expect("the store starts");
    let held = hold(&table.table, "first-held", "delivery-1").await;
    table.append("after-the-first").await;
    let second = calls.at_least(2).await[1].clone();
    held.commit().await;
    super::advance_back_off(&clock, 1).await;
    let cleared = super::polled(|| {
        let health = store.current_health();
        (!health.reasons[0].detail.contains("fill")).then_some(())
    });
    assert!(cleared.await.is_some(), "the retry clears the fill");
    let _again = hold(&table.table, "second-held", "delivery-1").await;
    table.append("after-the-second").await;
    let refused = super::polled(|| (store.current_health() == second).then_some(()));
    assert!(refused.await.is_some(), "{:?}", store.current_health());
    release.send(()).expect("the second call waits");
    tokio::time::sleep(WINDOW).await;
    assert_eq!(calls.all().len(), 2, "{:?}", calls.all());
}

// Go: `Close`'s `health.close(time.Now())` and `publishLocked`
// (lifecycle.go, health.go): the reason `closed` is dated by the store's
// clock, here a store on a manual clock closed before it starts; the
// state stays `Failed`, so `Health.since` keeps the store's building.
#[tokio::test]
async fn given_a_store_on_its_own_clock_closed_before_start_then_closed_is_dated_by_that_clock() {
    let table = LiveTable::new().await;
    let (store, clock) = super::clocked_store(&table, None, None);
    let built = gotoes::Clock::now(&clock);
    clock.advance(Duration::from_secs(7));
    store.close().await;
    let health = store.current_health();
    let closed_at = gotoes::Clock::now(&clock);
    let fields = (
        conditions_of(&health),
        health.since,
        health.reasons[0].since,
    );
    assert_eq!(fields, (vec![HealthCondition::Closed], built, closed_at));
}
