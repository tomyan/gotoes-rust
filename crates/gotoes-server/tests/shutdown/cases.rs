//! The cases of the shutdown suite (`main.rs`).

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use futures_core::Stream;
use gotoes::{
    Delivery, EventParams, EventStore, Payload, QueryOptions, Seq, StoreError, StoreErrorKind,
    StreamEvent,
};
use gotoes_client::Client;
use gotoes_memorystore::MemoryStore;
use gotoes_server::Server;
use gotoes_testkit::{ForwardingStore, Method};
use serde::Serialize;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;

#[path = "../support/graceful.rs"]
mod graceful;
#[path = "../support/next_seq.rs"]
mod next_seq;

use graceful::serve_until_stopped;

/// How long a test waits for an item, an answer or the serve future: the
/// store is in memory and the client reconnects 100 ms after a close, so
/// this is far above the time taken and below the 5 s at which nextest
/// reports a test as slow.
const DEADLINE: Duration = Duration::from_secs(3);

#[derive(Serialize)]
struct Quote {
    carrier: &'static str,
}

impl Payload for Quote {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

fn quote(carrier: &'static str) -> EventParams<Quote> {
    EventParams::new("delivery", "delivery-1", Quote { carrier })
}

/// A started memory store (the kit's forwarding store) whose appends
/// wait at the gate returned beside it until the test adds a permit, and
/// whose waits do not end, as a wait for a sequence not yet appended does
/// on a store that waits for it (the memory store refuses one at once).
/// The server's append route appends a batch of one.
fn gated() -> (Arc<ForwardingStore<MemoryStore>>, Arc<Semaphore>) {
    let store = MemoryStore::new();
    store.start().expect("the store starts");
    let gate = Arc::new(Semaphore::new(0));
    let held = Arc::clone(&gate);
    let store = ForwardingStore::new(store)
        .with_hold(Method::AddEventBatch, move || {
            let gate = Arc::clone(&held);
            async move {
                gate.acquire()
                    .await
                    .expect("the gate is not closed")
                    .forget();
            }
        })
        .with_hold(Method::WaitForSequence, std::future::pending);
    (Arc::new(store), gate)
}

/// A listener on a loopback port, and its address. (`../support/serve.rs`
/// has the same, but this suite would leave its other functions unused.)
async fn loopback() -> (TcpListener, SocketAddr) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a loopback port");
    let address = listener.local_addr().expect("an address");
    (listener, address)
}

/// A client of the routes served at `address`.
fn client(address: SocketAddr) -> Client {
    Client::new(format!("http://{address}").parse().expect("a URI")).expect("a base URL")
}

/// The sequence of the next item of `stream`, which must be an event.
async fn next_seq<St>(stream: &mut St) -> i64
where
    St: Stream<Item = Result<StreamEvent, gotoes_client::Error>> + Unpin,
{
    next_seq::next_seq(stream, DEADLINE).await
}

async fn within<T>(future: impl Future<Output = T>) -> T {
    tokio::time::timeout(DEADLINE, future)
        .await
        .expect("within its deadline")
}

// New: a stream open at the shutdown sees its connection close with no
// `gotoes.error`, and its client reconnects, to a second server on the
// same store and address, from its last `id`.
#[tokio::test]
async fn given_a_live_stream_when_its_server_shuts_down_then_the_client_resumes_on_a_second_server()
{
    let (store, _gate) = gated();
    let (listener, address) = loopback().await;
    let (stop_first, first_served) =
        serve_until_stopped(&Server::new(Arc::clone(&store)), listener);
    store
        .store()
        .add_event(quote("north"))
        .await
        .expect("appended");
    let live = QueryOptions::default().with_delivery(Delivery::Live);
    let mut stream = client(address).query_events(Vec::new(), live).await;
    assert_eq!(next_seq(&mut stream).await, 1);

    stop_first.send(()).expect("the server serves");
    within(first_served)
        .await
        .expect("the serve task")
        .expect("served");
    let listener = TcpListener::bind(address).await.expect("the same address");
    let _second = serve_until_stopped(&Server::new(Arc::clone(&store)), listener);
    store
        .store()
        .add_event(quote("south"))
        .await
        .expect("appended");

    assert_eq!(next_seq(&mut stream).await, 2);
}

// New: at the shutdown a wait is answered at once, an append in progress
// completes, the serve future returns only after it, and then no route
// holds the store, which is closed.
#[tokio::test]
async fn given_an_append_and_a_wait_in_progress_when_the_server_shuts_down_then_the_wait_is_answered_and_the_append_completes_before_the_store_is_closed()
 {
    let (store, gate) = gated();
    let (listener, address) = loopback().await;
    let server = Server::new(Arc::clone(&store));
    let (stop, serving) = serve_until_stopped(&server, listener);
    let appending = tokio::spawn(async move { client(address).add_event(quote("north")).await });
    store
        .called_within(Method::AddEventBatch, 1, DEADLINE)
        .await;
    let waiting = tokio::spawn(async move {
        let seq = Seq::try_from(99).expect("a sequence");
        client(address).wait_for_sequence(seq).await
    });
    store
        .called_within(Method::WaitForSequence, 1, DEADLINE)
        .await;

    stop.send(()).expect("the server serves");

    let waited = within(waiting).await.expect("the wait's task");
    let refusal = waited.expect_err("the wait is answered as timed out");
    assert_eq!(refusal.kind(), StoreErrorKind::WaitTimeout, "{refusal}");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!serving.is_finished(), "served before the append");
    assert!(!appending.is_finished(), "the append was ended");
    gate.add_permits(1);
    let appended = within(appending).await.expect("the append's task");
    assert_eq!(appended.expect("appended").get(), 1);
    within(serving)
        .await
        .expect("the serve task")
        .expect("served");
    drop(server);
    assert_eq!(Arc::strong_count(&store), 1, "a route holds the store");
    store.store().close();
}
