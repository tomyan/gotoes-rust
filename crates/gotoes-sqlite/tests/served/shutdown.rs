//! The shutdown in order through the server on this store, with an append
//! in progress, and a restart on the same database file: one server process per file at a time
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
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::graceful::serve_until_stopped;
use crate::serve::client_of;
use crate::serve::loopback::{bind_loopback, serve_on};
use crate::temp_path::TempPath;

/// How long a delivery, the serve future, a reconnect or the routes'
/// release of the store may take: the store wakes its live streams at each
/// append, and the client reconnects 100 ms after a close; a step that
/// never comes fails well within nextest's 10 s.
const STEP: Duration = Duration::from_secs(2);

/// How long the test waits to see that the serve future, waiting for an
/// append in progress, has not returned: 100 ms, as `gotoes-postgres`'s
/// served shutdown test waits.
const HELD: Duration = Duration::from_millis(100);

/// An append's body, of which [`held_append`] sends all but the last byte.
const BODY: &str = r#"{"aggregate_type": "delivery", "aggregate_id": "delivery-1", "schema_type": "quote_received_v1", "data": {"carrier": "west"}}"#;

/// An append in progress on the server at `address`: its head and all of
/// its body but the last byte are sent, so the route waits for the rest.
/// `gotoes-postgres`'s test holds its append with a lock on the table; a
/// second connection's write lock on this store's file often makes an
/// append fail before its busy timeout ends (`TIDY.md` "2027-01-02, slice
/// SQ4"), so the append is held in its request instead.
async fn held_append(address: std::net::SocketAddr) -> TcpStream {
    let mut socket = TcpStream::connect(address).await.expect("a connection");
    let head = format!(
        "POST /v1/events HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        BODY.len()
    );
    let (most, _) = BODY.split_at(BODY.len() - 1);
    socket
        .write_all(format!("{head}{most}").as_bytes())
        .await
        .expect("the request is sent but for its last byte");
    tokio::time::sleep(HELD).await;
    socket
}

/// Sends the held append's last byte, and gives its answer's body.
async fn finish(socket: &mut TcpStream) -> String {
    socket
        .write_all(&BODY.as_bytes()[BODY.len() - 1..])
        .await
        .expect("the last byte is sent");
    let mut answer = String::new();
    socket
        .read_to_string(&mut answer)
        .await
        .expect("the answer");
    assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
    answer.rsplit("\r\n").next().unwrap_or_default().to_owned()
}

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

/// Whether, within [`STEP`], nothing holds `store` but the test. The serve
/// future can return while a connection's task still holds its route, and
/// so the store, for some microseconds: axum 0.8.9's `serve` drops the
/// connection task's `close_rx`, which the serve future waits for, before
/// the connection (`src/serve/mod.rs`, lines 396 and 414). Slice SQ5
/// measured 12 µs to 48 µs between the two, under the crate's whole run.
async fn released(store: &Arc<SqliteStore>) -> bool {
    let only_the_test = async {
        while Arc::strong_count(store) > 1 {
            tokio::task::yield_now().await;
        }
    };
    tokio::time::timeout(STEP, only_the_test).await.is_ok()
}

async fn next_seq<St>(stream: &mut St) -> i64
where
    St: Stream<Item = Result<StreamEvent, gotoes_client::Error>> + Unpin,
{
    crate::next_seq::next_seq(stream, STEP).await
}

// New (module comment): the stream closes with no `gotoes.error`; an
// append in progress at the signal, whose body has not all arrived,
// completes once the rest arrives, and only then does the serve future
// return; no route holds the store, which is closed and dropped;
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
    let mut held = held_append(address).await;

    stop.send(()).expect("the server serves");
    tokio::time::sleep(HELD).await;
    assert!(!serving.is_finished(), "served before the append");
    assert_eq!(within(finish(&mut held)).await, r#"{"seq":3}"#);
    within(serving)
        .await
        .expect("the serve task")
        .expect("served");
    drop(server);
    assert!(released(&store).await, "a route holds the store");
    store.close();
    drop(store);

    let restarted = started(&path);
    let listener = TcpListener::bind(address).await.expect("the same address");
    serve_on(Server::new(Arc::clone(&restarted)).into_router(), listener);
    let seq = restarted.add_event(quote("south")).await.expect("appended");
    assert_eq!(seq.get(), 4, "the file's counter carries over");
    assert_eq!(within(next_seq(&mut stream)).await, 3);
    assert_eq!(within(next_seq(&mut stream)).await, 4);
    restarted.close();
}

// New (slice SQ5): as `gotoes-postgres`'s served shutdown test holds its
// append with a lock, an append held by another connection's write lock
// on the file, waiting within the store's busy timeout of 1 s (founder
// decision 115), holds the serve future at the signal, and completes once
// the lock is released. Before slice SQ5 the append's wait held a worker
// of the runtime, and the test's sleeps ended only once the append had
// been refused at the end of its timeout (`TIDY.md`, "2027-01-02, slice
// SQ5").
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_another_connections_write_lock_when_the_server_shuts_down_in_order_then_the_held_append_completes_once_released()
 {
    let path = TempPath::new("served-locked");
    let store = started(&path);
    let (listener, address) = bind_loopback().await;
    let server = Server::new(Arc::clone(&store));
    let (stop, serving) = serve_until_stopped(&server, listener);
    let client = client_of(address);
    client.add_event(quote("north")).await.expect("appended");
    let locking = rusqlite::Connection::open(&path.0).expect("a second connection");
    locking
        .execute_batch("BEGIN IMMEDIATE")
        .expect("the write lock");
    let appender = client.clone();
    let append = tokio::spawn(async move { appender.add_event(quote("west")).await });
    tokio::time::sleep(HELD).await;
    assert!(!append.is_finished(), "the append was not held");

    stop.send(()).expect("the server serves");
    tokio::time::sleep(HELD).await;
    assert!(!serving.is_finished(), "served before the append");
    assert!(!append.is_finished(), "the append was not held");
    locking
        .execute_batch("COMMIT")
        .expect("the lock is released");
    let answer = within(append).await.expect("the append's task");
    assert_eq!(answer.expect("appended").get(), 2);
    within(serving)
        .await
        .expect("the serve task")
        .expect("served");
    drop(server);
    store.close();
}
