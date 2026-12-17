//! A live stream opened while the shared reader is not ready, because the
//! endpoint was down at `start`, resolves its start at or below the
//! persisted watermark as known at the open: taken from the store's cache
//! while the endpoint is down, read through it while it is up. And a
//! stream opened on a ready reader whose database stops replying opens
//! with no query. Go: `live_start_not_ready_test.go` and the first test of
//! `from_now_reader_test.go` at commit d9c89c7.

use std::time::Duration;

use gotoes::{EventStore, Start};

use super::super::proxy_tests::{FreezingProxy, Mode};
use super::super::read_tests::hold;
use super::reconnect_tests::{checkpoint_at, next_id};
use super::unreachable_tests::Proxied;
use super::{LiveTable, WINDOW, await_conditions, live, quiet, quote, start};
use crate::database_tests::{core_store, pool};

/// The starts that depend on what the table holds, and what a stream with
/// each delivers first when its bound is the checkpoint at 2 of
/// [`checkpoint_below_e3`]. Go: `boundedSelectors`.
fn bounded_starts() -> [(Start, &'static [&'static str]); 3] {
    let latest = std::num::NonZeroU32::MIN;
    [
        (Start::Now, &["e3"]),
        (Start::LatestN(latest), &["e2", "e3"]),
        (
            Start::LatestOfSchemaType("quote_received_v1".to_owned()),
            &["e2", "e3"],
        ),
    ]
}

/// A table holding e1 and e2, a checkpoint at 2, and e3. Go:
/// `checkpointBelowE3`.
async fn checkpoint_below_e3() -> LiveTable {
    let table = LiveTable::new().await;
    table.append("e1").await;
    table.append("e2").await;
    checkpoint_at(&table, 2).await;
    table.append("e3").await;
    table
}

/// Reads `ids` from `stream`, in order.
async fn delivers(
    stream: &mut crate::StoreStream<deadpool_postgres::Pool, gotoes_testkit::ManualClock>,
    ids: &[&str],
) {
    for id in ids {
        assert_eq!(next_id(stream).await, *id);
    }
}

// Go: TestLiveStartNotReady_GivenTheOnlyEndpointDownWhenTheStreamOpens_WhenAnotherProcessAppendsAndCheckpointsMeanwhile_ThenTheStreamStartsAtTheBeginningAndMissesNothing.
#[tokio::test]
async fn given_the_endpoint_down_when_the_stream_opens_and_another_process_appends_and_checkpoints_then_the_stream_starts_at_the_beginning()
 {
    for (start, _) in bounded_starts() {
        let proxied = Proxied::started_on(checkpoint_below_e3().await, Mode::Refuse).await;
        let table = &proxied.table;
        let mut stream = proxied.store.query_events(Vec::new(), live(start)).await;
        let during = table.append("during-outage").await;
        checkpoint_at(table, during.get()).await;
        let held = hold(&table.table, "held", "delivery-1").await;
        hold(&table.table, "above-held", "delivery-1")
            .await
            .commit()
            .await;
        proxied.proxy.forward_again();
        proxied.next_attempt(1).await;
        await_conditions(&proxied.store, &[]).await;
        proxied
            .store
            .add_event(quote("after-recovery"))
            .await
            .expect("append after recovery");
        held.commit().await;
        let all = [
            "e1",
            "e2",
            "e3",
            "during-outage",
            "held",
            "above-held",
            "after-recovery",
        ];
        delivers(&mut stream, &all).await;
    }
}

// Go: TestLiveStartNotReady_GivenTheEndpointUpAndTheReaderStillStarting_ThenTheStreamStartsAtThePersistedWatermarkReadAtTheOpen.
#[tokio::test]
async fn given_the_endpoint_up_and_the_reader_still_starting_then_the_stream_starts_at_the_persisted_watermark_read_at_the_open()
 {
    for (start, first) in bounded_starts() {
        let proxied = Proxied::started_on(checkpoint_below_e3().await, Mode::Refuse).await;
        let table = &proxied.table;
        let held = hold(&table.table, "held", "delivery-1").await;
        hold(&table.table, "above-held", "delivery-1")
            .await
            .commit()
            .await;
        proxied.proxy.forward_again();
        proxied.next_attempt(1).await;
        await_conditions(&proxied.store, &[]).await;
        let store = &proxied.store;
        store
            .add_event(quote("before-stream"))
            .await
            .expect("append");
        let mut stream = store.query_events(Vec::new(), live(start)).await;
        held.commit().await;
        store
            .add_event(quote("after-stream"))
            .await
            .expect("append");
        delivers(&mut stream, first).await;
        delivers(
            &mut stream,
            &["held", "above-held", "before-stream", "after-stream"],
        )
        .await;
    }
}

// Go: TestLiveOpen_GivenAStartedStoreWhoseDatabaseStopsReplying_WhenAStreamIsOpened_ThenItOpensAtOnceAndDeliversFromItsBound.
#[tokio::test]
async fn given_a_started_store_whose_database_stops_replying_when_a_stream_is_opened_then_it_opens_at_once_and_delivers_from_its_bound()
 {
    // The three cases run at once, each on a proxy, table and store of
    // its own.
    tokio::join!(
        opens_while_not_replying(Start::Now, &["after"]),
        opens_while_not_replying(
            Start::LatestN(std::num::NonZeroU32::MIN),
            &["before", "after"],
        ),
        opens_while_not_replying(
            Start::LatestOfSchemaType("quote_received_v1".to_owned()),
            &["before", "after"],
        ),
    );
}

/// A case of the test above: a stream from `start` opened while the
/// database does not reply delivers `want`.
async fn opens_while_not_replying(start: Start, want: &[&str]) {
    let proxied = passed_before().await;
    proxied.proxy.freeze_replies();
    let opened = tokio::time::timeout(
        Duration::from_secs(2),
        proxied.store.query_events(Vec::new(), live(start)),
    )
    .await;
    let mut stream = opened.expect("the stream opens without waiting for the database");
    // Three polls: the reader is now waiting on a reply.
    tokio::time::sleep(WINDOW).await;
    proxied.proxy.drop_connections();
    proxied.proxy.forward_again();
    super::advance_back_off(&proxied.clock, 1).await;
    proxied.table.append("after").await;
    delivers(&mut stream, want).await;
}

// Go: awaitReader (`live_stream.go`), which Go's tests reach only through
// the cases above: the reader's start has filled its buffer and still
// waits for its `LISTEN` connection, which stalls; a stream reads nothing
// until the reader is ready.
#[tokio::test]
async fn given_the_readers_deferred_start_waiting_for_its_listen_connection_then_a_stream_reads_nothing_until_it_is_ready()
 {
    let table = checkpoint_below_e3().await;
    let (pool_proxy, listen_proxy) = (FreezingProxy::start().await, FreezingProxy::start().await);
    pool_proxy.set_mode(Mode::Refuse);
    listen_proxy.freeze_replies();
    let clock = gotoes_testkit::ManualClock::default();
    let store = core_store(
        pool(pool_proxy.config(), 4),
        listen_proxy.config(),
        table.table.clone(),
    )
    .with_clock(clock.clone());
    start(&store).await.expect("the store starts");
    let mut stream = store.query_events(Vec::new(), live(Start::Beginning)).await;
    let accepted = listen_proxy.accepted();
    pool_proxy.forward_again();
    super::advance_back_off(&clock, 1).await;
    await_conditions(&store, &[]).await;
    let stalled = super::polled(|| (listen_proxy.accepted() > accepted).then_some(())).await;
    assert!(
        stalled.is_some(),
        "the deferred start opens its LISTEN connection"
    );
    assert!(quiet(&mut stream).await, "a stream read a reader not ready");
}

/// A started store whose reader has passed the event `before`.
async fn passed_before() -> Proxied {
    let proxied = Proxied::started(Mode::Forward).await;
    let before = proxied.table.append("before").await;
    let passed = super::polled(|| {
        let watermark = proxied.store.buffer_stats()?.watermark;
        (watermark >= Some(before)).then_some(())
    })
    .await;
    assert!(passed.is_some(), "the reader passed the event");
    proxied
}
