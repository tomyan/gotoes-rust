//! The start frame of a live stream through the server on the PostgreSQL
//! store is where the store's live stream starts (founder decision 77;
//! `TIDY.md` "2026-12-10, slice E9" item 1 and "2026-12-10, slice H3"
//! item 1). No Go test: Go's `sse` handler writes no start frame, and Go
//! runs no start-position suite through its server.
//!
//! The reader is held behind the newest row by an append held open at the
//! sequence below it, so a stream from now starts at the reader's
//! watermark, below the newest row, in every run.

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::Duration;

use futures_core::Stream;
use gotoes::{
    Delivery, EventParams, EventStore, LiveStart, Payload, QueryOptions, Seq, Start, StreamEvent,
};
use gotoes_client::Client;
use gotoes_server::Server;
use serde::Serialize;
use tokio_postgres::NoTls;

use super::read_tests::hold;
use super::{applied_table, cluster_config, connect};
use crate::PostgresStore;
use crate::fixture_tests::seq;

/// How long a delivery or a wait for the reader may take: the reader
/// wakes on each append's notification, in milliseconds here, or on its
/// 100 ms poll, so 1 s is ten polls; a store that never delivers fails
/// well within nextest's 10 s.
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

/// A started store on a new table, and the table's name.
async fn started() -> (Arc<PostgresStore>, crate::TableName) {
    let mut client = connect().await;
    let table = applied_table(&mut client, "test_served_start_").await;
    let store = PostgresStore::builder(cluster_config(), NoTls, table.clone())
        .max_connections(NonZeroUsize::new(4).expect("four is not zero"))
        .build();
    tokio::time::timeout(Duration::from_millis(1500), store.start())
        .await
        .expect("the start ends within its deadline")
        .expect("the store starts");
    (Arc::new(store), table)
}

/// Waits until the store's reader has passed `at`.
async fn reader_at(store: &PostgresStore, at: Seq) {
    let reached = tokio::time::timeout(DELIVERY, async {
        while store.buffer_stats().and_then(|stats| stats.watermark) < Some(at) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await;
    assert!(reached.is_ok(), "the reader did not reach {at}");
}

/// A client of a server over `store` on a loopback port.
async fn served(store: Arc<PostgresStore>) -> Client {
    let router = Server::new(store).into_router();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a loopback port");
    let address = listener.local_addr().expect("an address");
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    Client::new(format!("http://{address}").parse().expect("a URI")).expect("a base URL")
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

// No Go test (module comment).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_reader_held_below_the_newest_row_when_a_stream_from_now_opens_through_the_server_then_it_delivers_the_held_and_newest_events()
 {
    let (store, table) = started().await;
    store.add_event(quote("before")).await.expect("append");
    reader_at(&store, seq(1)).await;
    let held = hold(&table, "held", "delivery-1").await;
    store.add_event(quote("newest")).await.expect("append");
    let client = served(Arc::clone(&store)).await;
    let live = QueryOptions::default()
        .with_delivery(Delivery::Live)
        .with_start(Start::Now);
    let mut stream = client.query_events(Vec::new(), live).await;
    let start = stream.start_after().await.expect("a start frame");
    assert_eq!(
        start,
        Some(seq(1)),
        "the start frame is the reader's watermark"
    );
    held.commit().await;
    assert_eq!(ids(&mut stream, 2).await, ["held", "newest"]);
}
