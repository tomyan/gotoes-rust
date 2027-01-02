//! The start frame of a live stream through the server on this store is
//! where the store's live stream starts (founder decisions 77 and 78), as
//! `gotoes-postgres`'s `served_start_tests.rs` checks on the PostgreSQL
//! store. No Go test: Go's `sse` handler writes no start frame.

use std::sync::Arc;
use std::time::Duration;

use futures_core::Stream;
use gotoes::{
    Clock, Delivery, EventParams, EventStore, Payload, QueryOptions, QueryStart, Seq, Start,
    StreamEvent, SystemClock,
};
use gotoes_client::Client;
use gotoes_server::{NonZeroDuration, Server, StreamSettings};
use gotoes_sqlite::SqliteStore;
use serde::Serialize;

use crate::serve::serve_router;
use crate::temp_path::TempPath;

/// How long a delivery may take: the store wakes its live streams at each
/// append, in microseconds here, and the client reconnects 100 ms after
/// a close; 1 s fails well within nextest's 10 s.
const DELIVERY: Duration = Duration::from_secs(1);

/// A carrier's quote.
#[derive(Serialize)]
struct Quote {
    carrier: String,
}

impl Payload for Quote {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

/// A quote on delivery-1 with event id `id`.
fn quote(id: &str) -> EventParams<Quote> {
    let carrier = "parcel_co".to_owned();
    EventParams::new("delivery", "delivery-1", Quote { carrier })
        .with_namespace("quotes")
        .with_id(id)
}

/// A started store on a new file at `path`.
fn started(path: &TempPath) -> Arc<SqliteStore> {
    let store = SqliteStore::open(&path.0).expect("a new database file opens");
    store.start().expect("the store starts");
    Arc::new(store)
}

/// A client of a server over `store` on a loopback port, whose streams
/// have `settings`.
async fn served(store: Arc<SqliteStore>, settings: StreamSettings) -> Client {
    serve_router(
        Server::new(store)
            .with_stream_settings(settings)
            .into_router(),
    )
    .await
}

/// The event ids of the next `count` items of `stream`, each of which must
/// be an event within [`DELIVERY`].
async fn ids<T, E>(stream: &mut T, count: usize) -> Vec<String>
where
    T: Stream<Item = Result<StreamEvent, E>> + Unpin,
    E: std::fmt::Debug,
{
    let mut ids = Vec::new();
    for _ in 0..count {
        let item = gotoes_testkit::next_within(stream, DELIVERY)
            .await
            .expect("an item within the deadline");
        ids.push(item.expect("an event").event.metadata.id);
    }
    ids
}

/// The sequence `value`.
fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence")
}

// No Go test (module comment): the store's live stream from now starts
// after its newest event, and the start frame says so.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_two_events_when_a_stream_from_now_opens_through_the_server_then_it_starts_after_the_newest()
 {
    let path = TempPath::new("served-start-now");
    let store = started(&path);
    store.add_event(quote("first")).await.expect("append");
    store.add_event(quote("newest")).await.expect("append");
    let client = served(Arc::clone(&store), StreamSettings::default()).await;
    let live = QueryOptions::default()
        .with_delivery(Delivery::Live)
        .with_start(Start::Now);

    let mut stream = client.query_events(Vec::new(), live).await;
    let start = tokio::time::timeout(DELIVERY, stream.start_after()).await;

    assert_eq!(
        start.expect("within the deadline").expect("a start frame"),
        Some(seq(2))
    );
    store.add_event(quote("later")).await.expect("append");
    assert_eq!(ids(&mut stream, 1).await, ["later"]);
}

/// A duration of `millis` milliseconds, not zero.
fn millis(millis: u64) -> NonZeroDuration {
    NonZeroDuration::new(Duration::from_millis(millis)).expect("not zero")
}

// New (founder decision 78; `PROTOCOL.md` section 7), as on the PostgreSQL
// store: the start frame of a stream from a time has an empty id, so a
// client cut off before its first event repeats the request and the time
// is applied again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_stream_from_a_time_cut_before_its_first_event_through_the_server_then_the_reconnect_yields_only_the_events_from_the_time()
 {
    let path = TempPath::new("served-start-time");
    let store = started(&path);
    store.add_event(quote("old-1")).await.expect("append");
    store.add_event(quote("old-2")).await.expect("append");
    tokio::time::sleep(Duration::from_millis(5)).await;
    let from = SystemClock.now();
    tokio::time::sleep(Duration::from_millis(5)).await;
    // The server closes each connection after 200 ms; the client
    // reconnects 100 ms later.
    let settings = StreamSettings::default()
        .with_heartbeat(millis(50))
        .with_max_connection_duration(millis(200));
    let client = served(Arc::clone(&store), settings).await;
    let live = QueryOptions::default()
        .with_delivery(Delivery::Live)
        .with_start(Start::Time(from));

    let mut stream = client.query_events(Vec::new(), live).await;
    let start = tokio::time::timeout(DELIVERY, stream.start_after()).await;
    assert_eq!(start.expect("within the deadline").expect("a start"), None);
    tokio::time::sleep(Duration::from_millis(250)).await;
    store.add_event(quote("new-1")).await.expect("append");

    assert_eq!(ids(&mut stream, 1).await, ["new-1"]);
    tokio::time::sleep(Duration::from_millis(250)).await;
    store.add_event(quote("new-2")).await.expect("append");
    assert_eq!(ids(&mut stream, 1).await, ["new-2"]);
}
