//! The cases of the shutdown suite (`main.rs`).

use std::future::IntoFuture;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use futures_core::Stream;
use gotoes::{
    Delivery, Event, EventBatch, EventParams, EventStore, Filter, HealthReporter, Payload,
    QueryOptions, Seq, StoreError, StoreErrorKind, StreamEvent,
};
use gotoes_client::Client;
use gotoes_memorystore::{Error, MemoryStore, QueryStream};
use gotoes_server::Server;
use serde::Serialize;
use tokio::net::TcpListener;
use tokio::sync::{Notify, Semaphore, oneshot};
use tokio::task::JoinHandle;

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

/// A started memory store whose appends wait at a gate until it is
/// opened, whose waits do not end, and which tells when an append reaches
/// the gate and when a wait begins.
struct Gated {
    store: MemoryStore,
    gate: Semaphore,
    reached: Notify,
    waiting: Notify,
}

impl Gated {
    fn new() -> Self {
        let store = MemoryStore::new();
        store.start().expect("the store starts");
        Self {
            store,
            gate: Semaphore::new(0),
            reached: Notify::new(),
            waiting: Notify::new(),
        }
    }
}

impl EventStore for Gated {
    type Error = Error;
    type EventStream = QueryStream;

    async fn add_event<P: Payload + Send + 'static>(
        &self,
        params: EventParams<P>,
    ) -> Result<Seq, Error> {
        self.store.add_event(params).await
    }

    /// The server's append route appends a batch of one.
    async fn add_event_batch(&self, batch: EventBatch) -> Result<Vec<Seq>, Error> {
        self.reached.notify_one();
        let _permit = self.gate.acquire().await.expect("the gate is not closed");
        self.store.add_event_batch(batch).await
    }

    async fn query_events(&self, filters: Vec<Filter>, options: QueryOptions) -> QueryStream {
        self.store.query_events(filters, options).await
    }

    async fn event_by_seq(&self, seq: Seq) -> Result<Event, Error> {
        self.store.event_by_seq(seq).await
    }

    /// A wait that does not end, as a wait for a sequence not yet
    /// appended does on a store that waits for it (the memory store
    /// refuses one at once).
    async fn wait_for_sequence(&self, _: Seq) -> Result<(), Error> {
        self.waiting.notify_one();
        std::future::pending().await
    }
}

impl HealthReporter for Gated {
    fn health(&self) -> gotoes::Health {
        self.store.health()
    }
}

/// A server being served with a graceful shutdown.
struct Serving {
    stop: oneshot::Sender<()>,
    served: JoinHandle<std::io::Result<()>>,
}

/// Serves `server`'s routes on `listener`; [`Serving::stop`] stops
/// accepting and ends the streams and waits, as an application's signal
/// does.
fn serve<S: EventStore + HealthReporter + 'static>(
    server: &Server<S>,
    listener: TcpListener,
) -> Serving {
    let (stop, stopped) = oneshot::channel::<()>();
    let ender = server.clone();
    let graceful = async move {
        let _ = stopped.await;
        ender.end_streams_and_waits();
    };
    let serving = axum::serve(listener, server.clone().into_router())
        .with_graceful_shutdown(graceful)
        .into_future();
    Serving {
        stop,
        served: tokio::spawn(serving),
    }
}

async fn loopback() -> (TcpListener, SocketAddr) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a loopback port");
    let address = listener.local_addr().expect("an address");
    (listener, address)
}

fn client(address: SocketAddr) -> Client {
    Client::new(format!("http://{address}").parse().expect("a URI")).expect("a base URL")
}

async fn next_seq<St>(stream: &mut St) -> i64
where
    St: Stream<Item = Result<StreamEvent, gotoes_client::Error>> + Unpin,
{
    let item = gotoes_testkit::next_within(stream, DEADLINE)
        .await
        .expect("an item within its deadline");
    item.expect("an event, not an error")
        .event
        .metadata
        .seq
        .get()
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
    let store = Arc::new(Gated::new());
    let (listener, address) = loopback().await;
    let first = serve(&Server::new(Arc::clone(&store)), listener);
    store
        .store
        .add_event(quote("north"))
        .await
        .expect("appended");
    let live = QueryOptions::default().with_delivery(Delivery::Live);
    let mut stream = client(address).query_events(Vec::new(), live).await;
    assert_eq!(next_seq(&mut stream).await, 1);

    first.stop.send(()).expect("the server serves");
    within(first.served)
        .await
        .expect("the serve task")
        .expect("served");
    let listener = TcpListener::bind(address).await.expect("the same address");
    let _second = serve(&Server::new(Arc::clone(&store)), listener);
    store
        .store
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
    let store = Arc::new(Gated::new());
    let (listener, address) = loopback().await;
    let server = Server::new(Arc::clone(&store));
    let serving = serve(&server, listener);
    let appending = tokio::spawn(async move { client(address).add_event(quote("north")).await });
    within(store.reached.notified()).await;
    let waiting = tokio::spawn(async move {
        let seq = Seq::try_from(99).expect("a sequence");
        client(address).wait_for_sequence(seq).await
    });
    within(store.waiting.notified()).await;

    serving.stop.send(()).expect("the server serves");

    let waited = within(waiting).await.expect("the wait's task");
    let refusal = waited.expect_err("the wait is answered as timed out");
    assert_eq!(refusal.kind(), StoreErrorKind::WaitTimeout, "{refusal}");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!serving.served.is_finished(), "served before the append");
    assert!(!appending.is_finished(), "the append was ended");
    store.gate.add_permits(1);
    let appended = within(appending).await.expect("the append's task");
    assert_eq!(appended.expect("appended").get(), 1);
    within(serving.served)
        .await
        .expect("the serve task")
        .expect("served");
    drop(server);
    assert_eq!(Arc::strong_count(&store), 1, "a route holds the store");
    store.store.close();
}
