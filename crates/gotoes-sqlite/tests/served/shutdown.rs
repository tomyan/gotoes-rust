//! The shutdown in order through the server on this store, and a restart
//! on the same database file: one server process per file at a time
//! (founder decision 105), as a development server restarted on its file
//! is. `gotoes-postgres`'s `served_shutdown_tests.rs` checks the shutdown
//! on the PostgreSQL store with two instances on one table at once, which
//! decision 105 does not support for a file. No Go test: Go has no
//! shutdown at `d9c89c7` (`TIDY.md` "2026-12-14, slice H4").

use std::sync::Arc;
use std::time::Duration;

use futures_core::Stream;
use gotoes::{Delivery, EventParams, EventStore, Payload, QueryOptions, StreamEvent};
use gotoes_server::Server;
use gotoes_sqlite::SqliteStore;
use serde::Serialize;
use tokio::net::TcpListener;

use crate::graceful::serve_until_stopped;
use crate::serve::client_of;
use crate::serve::loopback::{bind_loopback, serve_on};
use crate::temp_path::TempPath;

/// How long a delivery, the serve future or a reconnect may take: the
/// store wakes its live streams at each append, and the client reconnects
/// 100 ms after a close; a step that never comes fails well within
/// nextest's 10 s.
const STEP: Duration = Duration::from_secs(2);

#[derive(Serialize)]
struct Quote {
    carrier: &'static str,
}

impl Payload for Quote {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

fn quote(carrier: &'static str) -> EventParams<Quote> {
    EventParams::new("delivery", "delivery-1", Quote { carrier }).with_namespace("quotes")
}

/// A started store on the file at `path`.
fn started(path: &TempPath) -> Arc<SqliteStore> {
    let store = SqliteStore::open(&path.0).expect("the database file opens");
    store.start().expect("the store starts");
    Arc::new(store)
}

async fn within<T>(future: impl Future<Output = T>) -> T {
    tokio::time::timeout(STEP, future)
        .await
        .expect("within its step")
}

async fn next_seq<St>(stream: &mut St) -> i64
where
    St: Stream<Item = Result<StreamEvent, gotoes_client::Error>> + Unpin,
{
    crate::next_seq::next_seq(stream, STEP).await
}

// New (module comment): the stream closes with no `gotoes.error`, the serve
// future returns, no route holds the store, which is closed and dropped;
// the restarted server on the same file and address has the events and
// gives the next sequence, and the client resumes from its last `id`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_live_stream_when_the_server_shuts_down_in_order_and_restarts_on_its_file_then_the_client_resumes_with_the_sequences_continued()
 {
    let path = TempPath::new("served-restart");
    let store = started(&path);
    let (listener, address) = bind_loopback().await;
    let server = Server::new(Arc::clone(&store));
    let (stop, serving) = serve_until_stopped(&server, listener);
    let client = client_of(address);
    client.add_event(quote("north")).await.expect("appended");
    client.add_event(quote("east")).await.expect("appended");
    let live = QueryOptions::default().with_delivery(Delivery::Live);
    let mut stream = client.query_events(Vec::new(), live).await;
    assert_eq!(next_seq(&mut stream).await, 1);
    assert_eq!(next_seq(&mut stream).await, 2);

    stop.send(()).expect("the server serves");
    within(serving)
        .await
        .expect("the serve task")
        .expect("served");
    drop(server);
    assert_eq!(Arc::strong_count(&store), 1, "a route holds the store");
    store.close();
    drop(store);

    let restarted = started(&path);
    let listener = TcpListener::bind(address).await.expect("the same address");
    serve_on(Server::new(Arc::clone(&restarted)).into_router(), listener);
    let seq = restarted.add_event(quote("south")).await.expect("appended");
    assert_eq!(seq.get(), 3, "the file's counter carries over");
    assert_eq!(within(next_seq(&mut stream)).await, 3);
    restarted.close();
}
