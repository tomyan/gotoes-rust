//! A live stream read by the client: events, `gotoes.stream_end`,
//! `gotoes.error`, heartbeats and resume after a closed connection.

use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use gotoes::{EventStore, Seq, Start, StoreError, StoreErrorKind};
use gotoes_server::StreamSettings;

use crate::support::{Recorded, Recorder, live, millis, next, next_seq, serve};

#[tokio::test]
async fn given_a_live_stream_then_the_client_reads_each_event_and_ends_at_to_sequence() {
    let store = Arc::new(Recorder::default());
    store.store().start().expect("started");
    let client = serve(&store, StreamSettings::default()).await;
    store.quote("acme").await;

    let mut events = pin!(client.query_events(Vec::new(), live(Some(3))).await);
    assert_eq!(next_seq(&mut events).await, 1);
    store.quote("north").await;
    store.quote("south").await;
    store.quote("east").await;

    assert_eq!(next_seq(&mut events).await, 2);
    assert_eq!(next_seq(&mut events).await, 3);
    assert!(next(&mut events).await.is_none());
    assert_eq!(store.live_queries().len(), 1);
}

#[tokio::test]
async fn given_the_server_closes_a_connection_then_the_client_resumes_after_the_last_event() {
    let store = Arc::new(Recorder::default());
    store.store().start().expect("started");
    let settings = StreamSettings::default()
        .with_heartbeat(millis(50))
        .with_max_connection_duration(millis(200));
    let client = serve(&store, settings).await;
    store.quote("acme").await;

    let mut events = pin!(client.query_events(Vec::new(), live(None)).await);
    assert_eq!(next_seq(&mut events).await, 1);
    tokio::time::sleep(Duration::from_millis(300)).await;
    store.quote("north").await;
    assert_eq!(next_seq(&mut events).await, 2);
    tokio::time::sleep(Duration::from_millis(300)).await;
    store.quote("south").await;
    assert_eq!(next_seq(&mut events).await, 3);

    let starts: Vec<Start> = store
        .live_queries()
        .into_iter()
        .map(|options| options.start)
        .collect();
    assert!(starts.len() >= 3, "{starts:?}");
    assert_eq!(starts[0], Start::Beginning);
    let after = |seq| Start::AfterSeq(Seq::try_from(seq).expect("a sequence"));
    assert_eq!(starts[1], after(1), "{starts:?}");
    assert_eq!(starts.last(), Some(&after(2)), "{starts:?}");
}

#[tokio::test]
async fn given_a_resume_at_to_sequence_then_the_client_reads_stream_end() {
    let store = Arc::new(Recorder::default());
    store.store().start().expect("started");
    let settings = StreamSettings::default()
        .with_heartbeat(millis(50))
        .with_max_connection_duration(millis(150));
    let client = serve(&store, settings).await;
    store.quote("acme").await;
    store.quote("north").await;

    let mut events = pin!(client.query_events(Vec::new(), live(Some(2))).await);
    assert_eq!(next_seq(&mut events).await, 1);
    assert_eq!(next_seq(&mut events).await, 2);
    assert!(next(&mut events).await.is_none());
}

// Go: TestHandler_GivenAnUnstartedStore_WhenAClientConnects_ThenTheConnectionClosesWithStreamError
// (sse/handler_unstarted_store_test.go), through the client.
#[tokio::test]
async fn given_an_unstarted_store_then_the_client_returns_gotoes_error_and_does_not_reconnect() {
    let store = Arc::new(Recorder::default());
    let client = serve(&store, StreamSettings::default()).await;

    let mut events = pin!(client.query_events(Vec::new(), live(None)).await);
    let error = next(&mut events)
        .await
        .expect("an item")
        .expect_err("an error");
    assert_eq!(error.kind(), StoreErrorKind::StoreNotStarted, "{error}");
    tokio::time::sleep(Duration::from_millis(300)).await;

    assert_eq!(store.live_queries().len(), 1);
}

#[tokio::test]
async fn given_heartbeats_then_an_idle_stream_is_not_reconnected() {
    let store = Arc::new(Recorder::default());
    store.store().start().expect("started");
    let client = serve(&store, StreamSettings::default().with_heartbeat(millis(30))).await;
    let from_now = live(None).with_start(Start::Now);

    let mut events = pin!(client.query_events(Vec::new(), from_now).await);
    tokio::time::sleep(Duration::from_millis(300)).await;
    store.quote("acme").await;

    assert_eq!(next_seq(&mut events).await, 1);
    assert_eq!(store.live_queries().len(), 1);
}
