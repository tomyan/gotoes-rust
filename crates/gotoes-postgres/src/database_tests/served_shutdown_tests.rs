//! The shutdown in order through the server on the PostgreSQL store, whose
//! close takes time: it ends the shared reader (`MAPPING.md` "Shutdown
//! (slice H4)"). Two stores on one table stand for two instances in a
//! rolling restart. No Go test: Go has no shutdown at `d9c89c7` (`TIDY.md`
//! "2026-12-14, slice H4").

use std::future::IntoFuture;
use std::net::SocketAddr;
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::Duration;

use futures_core::Stream;
use gotoes::{Delivery, EventParams, EventStore, Payload, QueryOptions, StreamEvent};
use gotoes_client::Client;
use gotoes_server::Server;
use serde::Serialize;
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio_postgres::NoTls;

use super::{applied_table, cluster_config, connect};
use crate::{PostgresStore, TableName};

/// How long a delivery, an answer, the serve future or a close may take:
/// the reader wakes on each append's notification, in milliseconds here,
/// or on its 100 ms poll, and the client reconnects 100 ms after a close;
/// a step that never comes fails well within nextest's 10 s.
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

/// A started store on `table`.
async fn started(table: &TableName) -> Arc<PostgresStore> {
    let store = PostgresStore::builder(cluster_config(), NoTls, table.clone())
        .max_connections(NonZeroUsize::new(4).expect("four is not zero"))
        .build();
    tokio::time::timeout(STEP, store.start())
        .await
        .expect("the start ends within its step")
        .expect("the store starts");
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
    let item = gotoes_testkit::next_within(stream, STEP)
        .await
        .expect("an item within its step");
    item.expect("an event, not an error")
        .event
        .metadata
        .seq
        .get()
}

/// Serves `server`'s routes on `listener` with a graceful shutdown, which
/// the returned sender starts, ending the streams and waits as an
/// application's signal does.
fn serve_until_stopped(
    server: &Server<PostgresStore>,
    listener: TcpListener,
) -> (oneshot::Sender<()>, JoinHandle<std::io::Result<()>>) {
    let (stop, stopped) = oneshot::channel::<()>();
    let ender = server.clone();
    let graceful = async move {
        let _ = stopped.await;
        ender.end_streams_and_waits();
    };
    let serving = axum::serve(listener, server.clone().into_router())
        .with_graceful_shutdown(graceful)
        .into_future();
    (stop, tokio::spawn(serving))
}

/// A connection holding a lock on `table` that holds every append, until
/// it commits.
async fn appends_held(table: &TableName) -> tokio_postgres::Client {
    let locking = connect().await;
    locking
        .batch_execute(&format!("BEGIN; LOCK TABLE {table} IN EXCLUSIVE MODE"))
        .await
        .expect("the lock");
    locking
}

/// The second instance: a started store on `table`, served on `address`.
async fn second_instance(table: &TableName, address: SocketAddr) -> Arc<PostgresStore> {
    let store = started(table).await;
    let listener = TcpListener::bind(address).await.expect("the same address");
    let router = Server::new(Arc::clone(&store)).into_router();
    tokio::spawn(async move { axum::serve(listener, router).await });
    store
}

/// The first instance: a started store on `table`, served on a loopback
/// port until stopped, and a client of it.
struct First {
    store: Arc<PostgresStore>,
    address: SocketAddr,
    server: Server<PostgresStore>,
    stop: oneshot::Sender<()>,
    serve_task: JoinHandle<std::io::Result<()>>,
    client: Client,
}

async fn first_instance(table: &TableName) -> First {
    let store = started(table).await;
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a loopback port");
    let address = listener.local_addr().expect("an address");
    let server = Server::new(Arc::clone(&store));
    let (stop, serve_task) = serve_until_stopped(&server, listener);
    let client = Client::new(format!("http://{address}").parse().expect("a URI")).expect("a URL");
    First {
        store,
        address,
        server,
        stop,
        serve_task,
        client,
    }
}

/// Shuts the first instance down in order, with an append held by
/// `locking` in progress: the signal, then the append completes once the
/// lock is released, then the serve future returns, then no route holds
/// the store, which is closed.
async fn shut_down_in_order(
    first: First,
    locking: &tokio_postgres::Client,
    append_task: JoinHandle<Result<gotoes::Seq, gotoes_client::Error>>,
) {
    first.stop.send(()).expect("the server serves");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!first.serve_task.is_finished(), "served before the append");
    locking
        .batch_execute("COMMIT")
        .await
        .expect("the lock is released");
    let answer = within(append_task).await.expect("the append's task");
    assert_eq!(answer.expect("appended").get(), 2);
    within(first.serve_task)
        .await
        .expect("the serve task")
        .expect("served");
    drop(first.client);
    close_once_let_go(first.store, first.server).await;
}

/// Closes `store` once `server` is dropped, checking that no route still
/// holds it.
async fn close_once_let_go(store: Arc<PostgresStore>, server: Server<PostgresStore>) {
    drop(server);
    assert_eq!(Arc::strong_count(&store), 1, "a route holds the store");
    within(store.close()).await;
}

// New (module comment): the first instance's stream closes with no
// `gotoes.error`, its append in progress completes before its serve future
// returns, its store is closed once no route holds it, and the client
// resumes on the second instance from its last `id`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_live_stream_and_an_append_in_progress_when_one_instance_shuts_down_in_order_then_the_append_completes_and_the_client_resumes_on_the_other()
 {
    let mut admin = connect().await;
    let table = applied_table(&mut admin, "test_served_shutdown_").await;
    let first = first_instance(&table).await;
    first
        .store
        .add_event(quote("north"))
        .await
        .expect("appended");
    let live = QueryOptions::default().with_delivery(Delivery::Live);
    let mut stream = first.client.query_events(Vec::new(), live).await;
    assert_eq!(next_seq(&mut stream).await, 1);
    let locking = appends_held(&table).await;
    let appender = first.client.clone();
    let append_task = tokio::spawn(async move { appender.add_event(quote("east")).await });
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!append_task.is_finished(), "the append was not held");
    let address = first.address;

    shut_down_in_order(first, &locking, append_task).await;

    let second_store = second_instance(&table, address).await;
    second_store
        .add_event(quote("south"))
        .await
        .expect("appended");
    assert_eq!(next_seq(&mut stream).await, 2);
    assert_eq!(next_seq(&mut stream).await, 3);
    within(second_store.close()).await;
}
