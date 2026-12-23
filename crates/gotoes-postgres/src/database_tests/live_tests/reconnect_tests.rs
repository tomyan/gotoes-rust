//! The recovery of an endpoint that could not be reached at `start`: the
//! store tries it again 1 s after `start`, doubling, on its clock, runs its
//! checks once it connects, and clears the condition. Go:
//! `unreachable_recovery_test.go` and the stalled listener of
//! `stream_listener_test.go` at commit d9c89c7.

use std::time::Duration;

use gotoes::{EventStore, HealthCondition, HealthState, Seq, Start, StoreError, StoreErrorKind};

use super::super::proxy_tests::{FreezingProxy, Mode, parse_of};
use super::unreachable_tests::Proxied;
use super::{
    DELIVERY, LiveTable, REPORTED, await_conditions, conditions_of, listening_backends, live, next,
    polled, quote, start,
};
use crate::database_tests::{core_store, pool};

/// Records a checkpoint of `watermark` through `table`'s own store, as
/// another process's reader would.
pub(super) async fn checkpoint_at(table: &LiveTable, watermark: i64) {
    let watermark = Seq::try_from(watermark).expect("a sequence");
    table
        .store
        .record_watermark(watermark, &|| table.store.timestamp())
        .await
        .expect("record the checkpoint");
}

/// The id of `stream`'s next event.
pub(super) async fn next_id(
    stream: &mut crate::StoreStream<deadpool_postgres::Pool, gotoes_testkit::ManualClock>,
) -> String {
    next(stream).await.expect("an event").event.metadata.id
}

/// Waits, within [`DELIVERY`], until `count` backends listen on the table's
/// channel.
async fn listening(table: &LiveTable, count: i64) {
    let reached = tokio::time::timeout(DELIVERY, async {
        while listening_backends(table).await != count {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(reached.is_ok(), "{count} LISTEN connections expected");
}

// Go: TestUnreachablePrimary_WhenItBecomesReachable_ThenHealthIsOKWritesSucceedAndWaitingLiveStreamsDeliver.
#[tokio::test]
async fn given_an_unreachable_primary_when_it_becomes_reachable_then_health_is_ok_writes_succeed_and_waiting_streams_deliver()
 {
    let table = LiveTable::new().await;
    for id in ["before-1", "before-2", "before-3"] {
        table.append(id).await;
    }
    checkpoint_at(&table, 3).await;
    let proxied = Proxied::started_on(table, Mode::Refuse).await;
    let store = &proxied.store;
    let mut from_start = store.query_events(Vec::new(), live(Start::Beginning)).await;
    let mut from_now = store.query_events(Vec::new(), live(Start::Now)).await;
    proxied.proxy.forward_again();
    proxied.next_attempt(1).await;
    await_conditions(store, &[]).await;
    assert_eq!(next_id(&mut from_start).await, "before-1");
    store
        .add_event(quote("after-recovery"))
        .await
        .expect("an append after recovery");
    // Opened while the primary was down since `start`, from the bound
    // its cache held, none: from the beginning.
    for id in ["before-1", "before-2", "before-3", "after-recovery"] {
        assert_eq!(next_id(&mut from_now).await, id);
    }
    listening(&proxied.table, 1).await;
    // The deferred start's LISTEN connection is the store's: `close` ends it.
    proxied.store.close().await;
    super::no_listening_backend(&proxied.table).await;
}

/// Creates the store's table where its sessions look, through a
/// connection with `options`. Go: `createTheTable`.
async fn create_the_table(proxied: &Proxied, options: &str) {
    let mut elsewhere = proxied.proxy.config();
    elsewhere.options(options);
    let (mut client, connection) = elsewhere
        .connect(tokio_postgres::NoTls)
        .await
        .expect("connect in the schema");
    tokio::spawn(connection);
    crate::apply_schema(&mut client, &proxied.table.table)
        .await
        .expect("create the table where the store looks");
}

// Go: TestUnreachablePrimary_WhenItIsReachedAndFailsItsCheck_ThenTheStoreStaysDegradedAndRecoversOnceTheCheckPasses.
#[tokio::test]
async fn given_an_unreachable_primary_when_it_is_reached_and_fails_its_check_then_the_store_stays_degraded_and_recovers_once_the_check_passes()
 {
    let table = LiveTable::new().await;
    let schema = format!("{}_elsewhere", table.table);
    table.execute(&format!("CREATE SCHEMA {schema}")).await;
    let options = format!("-c search_path={schema}");
    let proxied = Proxied::on(table, Mode::Refuse, |config| {
        config.options(&options);
    })
    .await;
    start(&proxied.store).await.expect("the store starts");
    let store = &proxied.store;
    let mut stream = store.query_events(Vec::new(), live(Start::Beginning)).await;
    proxied.proxy.forward_again();
    proxied.next_attempt(1).await;
    let health = await_conditions(store, &[HealthCondition::EndpointCheckFailed]).await;
    assert_eq!(health.state, HealthState::Degraded);
    let expected = format!(
        "primary: postgresstore: on endpoint primary: table {} does not exist; run ApplySchema",
        proxied.table.table
    );
    assert_eq!(health.reasons[0].detail, expected);
    let refused = store
        .add_event(quote("refused"))
        .await
        .expect_err("refused");
    assert_eq!(refused.kind(), StoreErrorKind::PrimaryUnavailable);
    assert!(
        refused
            .to_string()
            .contains("endpoint primary answered and failed a check (down since 2026-12-03T09:30:00Z: postgresstore: on endpoint primary: table"),
        "{refused}"
    );
    create_the_table(&proxied, &options).await;
    proxied.next_attempt(2).await;
    await_conditions(store, &[]).await;
    store
        .add_event(quote("after-the-fix"))
        .await
        .expect("an append after the fix");
    assert_eq!(next_id(&mut stream).await, "after-the-fix");
}

// Go: TestUnreachablePrimary_GivenItsListenerAlsoRefused_WhenThePrimaryRecoversFirst_ThenTheStoreOpensItsListenConnectionWhenItCan.
#[tokio::test]
async fn given_a_primary_and_its_listener_refused_when_the_primary_recovers_first_then_the_listen_connection_opens_when_it_can()
 {
    let table = LiveTable::new().await;
    let (pool_proxy, listen_proxy) = (FreezingProxy::start().await, FreezingProxy::start().await);
    pool_proxy.set_mode(Mode::Refuse);
    listen_proxy.set_mode(Mode::Refuse);
    let clock = gotoes_testkit::ManualClock::default();
    let store = core_store(
        pool(pool_proxy.config(), 4),
        listen_proxy.config(),
        table.table.clone(),
    )
    .with_clock(clock.clone());
    start(&store).await.expect("the store starts");
    pool_proxy.forward_again();
    super::advance_back_off(&clock, 1).await;
    await_conditions(&store, &[]).await;
    // The reconnect's wait was the first; the listener's first retry the
    // second, asked once the deferred start found it refused.
    super::back_offs(&clock, 2).await;
    assert_eq!(listening_backends(&table).await, 0);
    listen_proxy.forward_again();
    super::advance_back_off(&clock, 2).await;
    listening(&table, 1).await;
}

/// A store whose endpoint was refused at `start`, then let through with
/// the replies to its reconnect's server-role query frozen, past the
/// check's deadline. Go: `roleCheckFrozen`, and the wait past
/// `StartCheckDeadlineForTests`.
async fn role_check_frozen() -> Proxied {
    let proxied = Proxied::started(Mode::Refuse).await;
    let frozen = proxied.proxy.freeze_after(parse_of("pg_is_in_recovery()"));
    proxied.proxy.forward_again();
    proxied.next_attempt(1).await;
    tokio::time::timeout(REPORTED, frozen)
        .await
        .expect("the reconnect's role check reaches the proxy")
        .expect("the freeze");
    let asked = || {
        let deadlines = proxied.clock.requested_sleeps();
        (deadlines
            .iter()
            .filter(|sleep| sleep.as_secs() == 10)
            .count()
            >= 2)
            .then_some(())
    };
    polled(asked)
        .await
        .expect("the reconnect's check waits for its deadline");
    proxied.clock.advance(Duration::from_secs(10));
    proxied
}

// Go: TestUnreachablePrimary_GivenTheReconnectsRoleCheckGetsNoReply_ThenCloseReturnsPromptly.
#[tokio::test]
async fn given_the_reconnects_role_check_gets_no_reply_then_close_returns_promptly() {
    let proxied = role_check_frozen().await;
    let closed = tokio::time::timeout(Duration::from_secs(1), proxied.store.close()).await;
    assert!(closed.is_ok(), "close waited for the silent check");
}

// Go: TestUnreachablePrimary_GivenTheReconnectsRoleCheckGotNoReply_WhenThatConnectionEnds_ThenTheStoreRecovers.
#[tokio::test]
async fn given_the_reconnects_role_check_got_no_reply_when_that_connection_ends_then_the_store_recovers()
 {
    let proxied = role_check_frozen().await;
    let no_reply = || {
        let health = proxied.store.current_health();
        let detail = health.reasons.first()?.detail.clone();
        detail.ends_with("no reply within 10s").then_some(health)
    };
    let health = polled(no_reply)
        .await
        .expect("the check's deadline recorded");
    assert_eq!(
        conditions_of(&health),
        [HealthCondition::PrimaryUnreachable]
    );
    proxied.proxy.forward_again();
    proxied.proxy.drop_connections();
    // The abandoned check ends once its connection does; an attempt made
    // before that sends nothing, and the next one passes.
    for attempt in 2..=4 {
        proxied.next_attempt(attempt).await;
        if attempt_recovers(&proxied, attempt).await {
            return;
        }
    }
    panic!("still {:?}", proxied.store.current_health());
}

/// Whether the reconnect's `attempt`th try brings the store's health to
/// `Ok`. It is looked at every 5 ms until the health is `Ok`, or until the
/// store has asked its clock for the next back-off, which it does only
/// once the attempt has failed; then once more, for a health that changed
/// as the back-off was asked. Looking for at most [`REPORTED`], as
/// `polled` does.
async fn attempt_recovers(proxied: &Proxied, attempt: usize) -> bool {
    let recovered = || proxied.store.current_health().state == HealthState::Ok;
    let ended = || {
        let failed = super::asked_back_offs(&proxied.clock).len() > attempt;
        (recovered() || failed).then_some(())
    };
    polled(ended).await;
    recovered()
}

// Go: TestStart_GivenTheListenerAttemptStalls_WhenTheContextIsCancelled_ThenStartReturnsAtOnceAndTheStoreIsNotStarted,
// the context's end a dropped future.
#[tokio::test]
async fn given_the_listener_attempt_stalls_when_the_start_is_dropped_then_the_store_is_not_started()
{
    let table = LiveTable::new().await;
    let proxy = FreezingProxy::start().await;
    proxy.freeze_replies();
    let store = core_store(
        pool(crate::database_tests::cluster_config(), 4),
        proxy.config(),
        table.table.clone(),
    );
    let started = tokio::time::timeout(super::WINDOW, store.start()).await;
    assert!(
        started.is_err(),
        "the start returned while its LISTEN stalls: {started:?}"
    );
    assert!(
        proxy.accepted() > 0,
        "the LISTEN connection reached the proxy"
    );
    let mut stream = store.query_events(Vec::new(), live(Start::Beginning)).await;
    let refused = crate::database_tests::poll_next(&mut stream)
        .await
        .expect("an item");
    assert!(
        matches!(refused, Err(crate::Error::StoreNotStarted)),
        "{refused:?}"
    );
}

// Go: TestStart_GivenAListenerThatCannotConnect_WhenItCanAgain_ThenTheStoreOpensItsListenConnection.
#[tokio::test]
async fn given_a_listener_that_cannot_connect_at_start_when_it_can_again_then_the_store_opens_its_listen_connection()
 {
    let table = LiveTable::new().await;
    let listen_proxy = FreezingProxy::start().await;
    listen_proxy.set_mode(Mode::Refuse);
    let clock = gotoes_testkit::ManualClock::default();
    let store = core_store(
        pool(crate::database_tests::cluster_config(), 4),
        listen_proxy.config(),
        table.table.clone(),
    )
    .with_clock(clock.clone());
    start(&store).await.expect("the store starts");
    assert_eq!(listening_backends(&table).await, 0);
    let refused = listen_proxy.accepted();
    super::advance_back_off(&clock, 1).await;
    let retried = polled(|| (listen_proxy.accepted() > refused).then_some(())).await;
    assert!(
        retried.is_some(),
        "the retry 1 s after start reached the proxy"
    );
    listen_proxy.forward_again();
    super::advance_back_off(&clock, 2).await;
    listening(&table, 1).await;
}

// Go has none: a recoverable failure of the proof in a start deferred
// until the endpoint is up is reported as Go's `startup` keeps it
// (`startFailure`), unwrapped, at its step.
#[tokio::test]
async fn given_a_deferred_start_whose_proof_fill_is_refused_then_the_reader_failure_is_the_fills_at_its_step()
 {
    let table = LiveTable::new().await;
    super::super::read_tests::hold(&table.table, "rolled-back", "delivery-1")
        .await
        .rollback()
        .await;
    table.append("above-the-hole").await;
    let role = super::select_only_role(&table).await;
    let proxy = FreezingProxy::start().await;
    proxy.set_mode(Mode::Refuse);
    let mut config = proxy.config();
    config.user(role.as_str());
    let clock = gotoes_testkit::ManualClock::default();
    let failures = super::Kept::new();
    let store = core_store(pool(config.clone(), 4), config, table.table.clone())
        .with_clock(clock.clone())
        .with_reader_failure_handler(failures.handler());
    start(&store).await.expect("the store starts");
    proxy.forward_again();
    super::advance_back_off(&clock, 1).await;
    let failure: crate::ReaderFailure = failures.at_least(1).await.remove(0);
    let expected = "fill gap at sequence 1: permission denied for table";
    assert!(
        failure.cause.to_string().starts_with(expected),
        "{}",
        failure.cause
    );
    assert_eq!(failure.step, crate::ReaderStep::Fill);
    assert_eq!(
        failure
            .cause
            .sqlstate()
            .map(tokio_postgres::error::SqlState::code),
        Some("42501")
    );
}
