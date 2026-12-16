//! A store whose one endpoint cannot be reached at `start`: `start`
//! succeeds, the health names the endpoint, the calls that need it are
//! refused naming it, and live streams wait. The endpoint is made
//! unreachable by Go's freezing proxy. Go: `unreachable_start_test.go`,
//! `unreachable_starting_test.go` and the never-replying case of
//! `unreachable_recovery_test.go` at commit d9c89c7.

use std::time::Duration;

use deadpool_postgres::Pool;
use gotoes::{
    ConsistentSnapshotStore, EventBatch, EventStore, HealthCondition, HealthState, Seq, Start,
    StoreError, StoreErrorKind,
};
use gotoes_testkit::ManualClock;

use super::super::proxy_tests::{FreezingProxy, Mode};
use super::{LiveTable, WINDOW, await_conditions, conditions_of, live, quiet, quote, start};
use crate::database_tests::{core_store, poll_next, pool};
use crate::{Error, Store};

/// A table, a proxy to the run's cluster, and a store on the table through
/// the proxy, on a manual clock.
pub(super) struct Proxied {
    pub(super) table: LiveTable,
    pub(super) proxy: FreezingProxy,
    pub(super) store: Store<Pool, ManualClock>,
    pub(super) clock: ManualClock,
}

impl Proxied {
    /// The proxy in `mode`, with the store's connections made from
    /// `config` of the proxy's settings; not started. Go:
    /// `refusedEndpoint` and `NewWithConfig`.
    pub(super) async fn with(mode: Mode, config: impl FnOnce(&mut tokio_postgres::Config)) -> Self {
        Self::on(LiveTable::new().await, mode, config).await
    }

    /// [`with`](Self::with) on `table`.
    pub(super) async fn on(
        table: LiveTable,
        mode: Mode,
        config: impl FnOnce(&mut tokio_postgres::Config),
    ) -> Self {
        let proxy = FreezingProxy::start().await;
        proxy.set_mode(mode);
        let mut settings = proxy.config();
        config(&mut settings);
        let clock = ManualClock::default();
        let store = core_store(pool(settings.clone(), 4), settings, table.table.clone())
            .with_clock(clock.clone());
        Self {
            table,
            proxy,
            store,
            clock,
        }
    }

    /// [`with`](Self::with) the proxy's own settings, started.
    pub(super) async fn started(mode: Mode) -> Self {
        Self::started_on(LiveTable::new().await, mode).await
    }

    /// [`started`](Self::started) on `table`.
    pub(super) async fn started_on(table: LiveTable, mode: Mode) -> Self {
        let proxied = Self::on(table, mode, |_| {}).await;
        start(&proxied.store).await.expect("the store starts");
        proxied
    }

    /// Moves the clock past the reconnect's `attempt`th wait, once the
    /// store has asked for it.
    pub(super) async fn next_attempt(&self, attempt: usize) {
        super::advance_back_off(&self.clock, attempt).await;
    }
}

/// The detail of the store's one reason, which must be `condition`.
fn only_reason(store: &Store<Pool, ManualClock>, condition: HealthCondition) -> String {
    let health = store.current_health();
    assert_eq!(conditions_of(&health), [condition], "{health:?}");
    health.reasons[0].detail.clone()
}

// Go: TestStart_GivenAStoreOnOneDatabaseThatCannotBeReached_ThenStartReturnsNilAndHealthIsDegradedByPrimaryUnreachable.
#[tokio::test]
async fn given_a_database_that_cannot_be_reached_then_start_succeeds_and_health_is_degraded_by_primary_unreachable()
 {
    let proxied = Proxied::started(Mode::Refuse).await;
    let health = proxied.store.current_health();
    assert_eq!(health.state, HealthState::Degraded);
    let detail = only_reason(&proxied.store, HealthCondition::PrimaryUnreachable);
    let expected = format!(
        "primary: postgresstore: on endpoint primary: checking whether table {} exists: ",
        proxied.table.table
    );
    assert!(detail.starts_with(&expected), "{detail}");
    assert_eq!(health.reasons[0].since, ManualClock::DEFAULT_START);
}

/// Go's text of the endpoint's part of a refusal, down since the manual
/// clock's start.
fn down_part(table: &crate::TableName) -> String {
    format!(
        "postgresstore: on the store on {table}, endpoint primary cannot be reached (down since 2026-12-03T09:30:00Z: postgresstore: on endpoint primary: checking whether table {table} exists: "
    )
}

/// Checks that `error` is the refusal of a call while the primary is down,
/// beginning with `before` and the endpoint's part.
fn assert_refused(error: &Error, before: &str, table: &crate::TableName) {
    assert!(matches!(error, Error::PrimaryUnavailable(_)), "{error:?}");
    assert_eq!(error.kind(), StoreErrorKind::PrimaryUnavailable);
    let text = error.to_string();
    let expected = format!("{before}{}", down_part(table));
    assert!(text.starts_with(&expected), "{text}");
    assert!(
        text.ends_with(
            "): the read must be served by the primary, and the store has none it can use"
        ),
        "{text}"
    );
    let source = std::error::Error::source(error).expect("the endpoint's cause");
    assert!(
        source
            .to_string()
            .starts_with("postgresstore: on endpoint primary"),
        "{source}"
    );
}

// Go: TestUnreachablePrimary_WhenAWriteOrAReadFromThePrimaryIsMade_ThenEachReturnsAnErrorNamingTheEndpoint,
// with the batch and snapshot appends and the wait of
// TestWaitForSequence_GivenNoEndpointUp_ThenItReturnsAnErrorNamingTheEndpoint.
#[tokio::test]
async fn given_an_unreachable_primary_when_a_write_or_a_read_is_made_then_each_is_refused_naming_the_endpoint()
 {
    let proxied = Proxied::started(Mode::Refuse).await;
    let (store, table) = (&proxied.store, &proxied.table.table);
    let seq = Seq::try_from(1).expect("a sequence");
    let append = store
        .add_event(quote("refused"))
        .await
        .expect_err("refused");
    assert_refused(&append, "postgresstore: AddEvent: ", table);
    let batch = store
        .add_event_batch(EventBatch::from(quote("refused")))
        .await
        .expect_err("refused");
    assert_refused(&batch, "postgresstore: AddEventBatch: ", table);
    let by_seq = store.event_by_seq(seq).await.expect_err("refused");
    assert_refused(&by_seq, "", table);
    let wait = store.wait_for_sequence(seq).await.expect_err("refused");
    let wait_before = "postgresstore: no endpoint is up to wait for sequence 1 on: ";
    assert_refused(&wait, wait_before, table);
    let mut historical = store
        .query_events(Vec::new(), gotoes::QueryOptions::default())
        .await;
    let query = poll_next(&mut historical).await.expect("an item");
    let query_before = "postgresstore: no endpoint is up to serve the query: ";
    assert_refused(&query.expect_err("refused"), query_before, table);
    let primary = gotoes::HistoricalRead::default().with_from_primary(true);
    let options =
        gotoes::QueryOptions::default().with_delivery(gotoes::Delivery::Historical(primary));
    let mut from_primary = store.query_events(Vec::new(), options).await;
    let refused = poll_next(&mut from_primary).await.expect("an item");
    assert_refused(&refused.expect_err("refused"), "", table);
    let snapshot = store
        .append_event_from_snapshot(Vec::new(), |_| async {
            Ok::<_, std::convert::Infallible>(quote("refused"))
        })
        .await
        .expect_err("refused");
    let gotoes::SnapshotError::Store(snapshot) = snapshot;
    assert_refused(&snapshot, "postgresstore: AppendEventFromSnapshot: ", table);
}

// Go: TestUnreachablePrimary_WhenAWriteOrAReadFromThePrimaryIsMade_ThenEachReturnsAnErrorNamingTheEndpoint,
// for EraseAggregateEvents, on the public store.
#[tokio::test]
async fn given_an_unreachable_primary_when_an_aggregate_is_erased_then_it_is_refused_naming_the_endpoint()
 {
    let table = LiveTable::new().await;
    let proxy = FreezingProxy::start().await;
    proxy.set_mode(Mode::Refuse);
    let store =
        crate::PostgresStore::builder(proxy.config(), tokio_postgres::NoTls, table.table.clone())
            .build()
            .with_clock(ManualClock::default());
    super::start_public(&store).await;
    let scope =
        gotoes::EraseScope::new("default", "quotes", "delivery", "delivery-1").expect("a scope");
    let erased = gotoes::EraserStore::erase_aggregate_events(&store, &scope)
        .await
        .expect_err("refused");
    assert_refused(
        &erased,
        "postgresstore: EraseAggregateEvents: ",
        &table.table,
    );
}

// Go: TestUnreachablePrimary_WhenALiveStreamAsksForItsNextEvent_ThenItWaits.
#[tokio::test]
async fn given_an_unreachable_primary_when_a_live_stream_asks_for_its_next_event_then_it_waits() {
    let proxied = Proxied::started(Mode::Refuse).await;
    // LatestN, which Go's test has not, resolves its start with a query,
    // which must wait for the reader too.
    let latest = Start::LatestN(std::num::NonZeroU32::MIN);
    // The three streams are watched at once, each for the whole window.
    let waited = |start| async {
        let mut stream = proxied.store.query_events(Vec::new(), live(start)).await;
        quiet(&mut stream).await
    };
    let quiet_streams = tokio::join!(waited(Start::Beginning), waited(Start::Now), waited(latest));
    assert_eq!(quiet_streams, (true, true, true), "a stream did not wait");
}

// Go: TestStart_GivenADatabaseThatIsStartingUp_ThenStartReturnsNilAndHealthIsDegradedByPrimaryUnreachable.
#[tokio::test]
async fn given_a_database_that_is_starting_up_then_start_succeeds_and_health_names_it() {
    let proxied = Proxied::started(Mode::StartingUp).await;
    let detail = only_reason(&proxied.store, HealthCondition::PrimaryUnreachable);
    assert!(
        detail.contains("the database system is starting up"),
        "a server starting up was taken as failing its check: {detail}"
    );
}

// Go: TestUnreachablePrimary_WhenALaterAttemptFailsDifferently_ThenHealthNamesTheLatestCause
// and TestUnreachablePrimary_WhenItPassesThroughStartingUp_ThenTheStoreRecovers.
#[tokio::test]
async fn given_an_unreachable_primary_when_it_passes_through_starting_up_then_health_names_the_latest_cause_and_the_store_recovers()
 {
    let proxied = Proxied::started(Mode::Refuse).await;
    let first = only_reason(&proxied.store, HealthCondition::PrimaryUnreachable);
    assert!(!first.contains("starting up"), "{first}");
    proxied.proxy.set_mode(Mode::StartingUp);
    proxied.next_attempt(1).await;
    let later = super::polled(|| {
        let health = proxied.store.current_health();
        let detail = health.reasons.first().map(|reason| reason.detail.clone())?;
        detail
            .contains("the database system is starting up")
            .then_some(health)
    })
    .await
    .expect("the health names the later attempt's cause");
    assert_eq!(conditions_of(&later), [HealthCondition::PrimaryUnreachable]);
    assert_eq!(later.reasons[0].since, ManualClock::DEFAULT_START);
    proxied.proxy.set_mode(Mode::Forward);
    proxied.next_attempt(2).await;
    await_conditions(&proxied.store, &[]).await;
    proxied
        .store
        .add_event(quote("after"))
        .await
        .expect("an append after recovery");
}

// Go: TestStart_GivenAPrimaryThatAcceptsConnectionsButNeverReplies_ThenStartReturnsNilAfterTheCheckDeadline,
// the deadline on the store's clock; and the text of
// TestAwaitCheck_GivenNoResultWhenTheDeadlinePasses_ThenItReturnsNoReplyNamingTheEndpoint.
#[tokio::test]
async fn given_a_primary_that_never_replies_then_start_succeeds_after_the_checks_deadline_and_no_attempt_connects_while_the_check_is_in_flight()
 {
    let proxied = Proxied::with(Mode::Forward, |_| {}).await;
    proxied.proxy.freeze_replies();
    let starting = tokio::spawn({
        let store = proxied.store.handle();
        async move { store.start().await }
    });
    deadline_asked(&proxied.clock).await;
    proxied.clock.advance(Duration::from_secs(10));
    let started = tokio::time::timeout(super::START, starting)
        .await
        .expect("the start ends at the check's deadline")
        .expect("the start's task");
    started.expect("the store starts");
    let detail = only_reason(&proxied.store, HealthCondition::PrimaryUnreachable);
    assert_eq!(
        detail,
        "primary: postgresstore: on endpoint primary: no reply within 10s"
    );
    let accepted = proxied.proxy.accepted();
    proxied.next_attempt(1).await;
    proxied.next_attempt(2).await;
    let waits = super::back_offs(&proxied.clock, 3).await;
    let doubling: Vec<_> = [1, 2, 4].map(Duration::from_secs).into();
    assert_eq!(waits, doubling, "the reconnect's waits double");
    assert_eq!(
        proxied.proxy.accepted(),
        accepted,
        "an attempt connected while a check was in flight"
    );
    let detail = only_reason(&proxied.store, HealthCondition::PrimaryUnreachable);
    assert!(detail.ends_with("no reply within 10s"), "{detail}");
}

/// Waits, within [`WINDOW`] ten times over, until the store has asked its
/// clock for the check's 10 s deadline.
pub(super) async fn deadline_asked(clock: &ManualClock) {
    let asked = tokio::time::timeout(WINDOW * 10, async {
        while !clock.requested_sleeps().contains(&Duration::from_secs(10)) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await;
    assert!(asked.is_ok(), "the check's deadline was not asked for");
}
