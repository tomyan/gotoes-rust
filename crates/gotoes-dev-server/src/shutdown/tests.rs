//! Serving until a signal, then the shutdown's steps (`MAPPING.md`
//! "Shutdown (slice H4)"), with signals sent on a channel and deadlines
//! shorter than the binary's. No Go test: Go has no server binary at
//! `d9c89c7`.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use gotoes::{
    Event, EventBatch, EventParams, EventStore, Filter, HealthReporter, Payload, QueryOptions, Seq,
};
use gotoes_memorystore::{Error, MemoryStore, QueryStream};
use gotoes_server::Server;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::Runtime;
use tokio::sync::{Notify, mpsc};
use tokio::task::JoinHandle;

use super::{Ended, serve_until_signal};

/// How long a test waits for a step: the store is in memory, so this is
/// far above the time taken and below the 5 s at which nextest reports a
/// test as slow.
const STEP: Duration = Duration::from_secs(2);

/// A started memory store whose appends never finish, and which tells
/// when one begins.
struct Stuck {
    store: MemoryStore,
    appending: Notify,
}

impl Stuck {
    fn new() -> Arc<Self> {
        let store = MemoryStore::new();
        store.start().expect("the store starts");
        Arc::new(Self {
            store,
            appending: Notify::new(),
        })
    }
}

impl EventStore for Stuck {
    type Error = Error;
    type EventStream = QueryStream;

    async fn add_event<P: Payload + Send + 'static>(
        &self,
        params: EventParams<P>,
    ) -> Result<Seq, Error> {
        self.store.add_event(params).await
    }

    /// The server's append route appends a batch of one.
    async fn add_event_batch(&self, _: EventBatch) -> Result<Vec<Seq>, Error> {
        self.appending.notify_one();
        std::future::pending().await
    }

    async fn query_events(&self, filters: Vec<Filter>, options: QueryOptions) -> QueryStream {
        self.store.query_events(filters, options).await
    }

    async fn event_by_seq(&self, seq: Seq) -> Result<Event, Error> {
        self.store.event_by_seq(seq).await
    }

    async fn wait_for_sequence(&self, seq: Seq) -> Result<(), Error> {
        self.store.wait_for_sequence(seq).await
    }
}

impl HealthReporter for Stuck {
    fn health(&self) -> gotoes::Health {
        self.store.health()
    }
}

/// Serving the routes over `store` until a signal, with `deadline`.
struct Running {
    address: SocketAddr,
    signals: mpsc::UnboundedSender<()>,
    ended: JoinHandle<Ended>,
}

impl Running {
    fn signal(&self) {
        self.signals.send(()).expect("serving listens for signals");
    }

    async fn ended(self) -> Ended {
        tokio::time::timeout(STEP, self.ended)
            .await
            .expect("serving ends within its step")
            .expect("the serving task")
    }
}

async fn run(store: &Arc<Stuck>, deadline: Duration) -> Running {
    let server = Server::new(Arc::clone(store));
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a loopback port");
    let address = listener.local_addr().expect("an address");
    let listener = server.write_timeout_listener(listener);
    let (signals, received) = mpsc::unbounded_channel();
    let ended = tokio::spawn(serve_until_signal(listener, server, received, deadline));
    Running {
        address,
        signals,
        ended,
    }
}

/// Sends an append of a carrier's quote, which the store holds, and waits
/// until the store has it.
async fn append_held(store: &Stuck, address: SocketAddr) -> TcpStream {
    let body = r#"{"aggregate_type": "delivery", "aggregate_id": "delivery-1", "schema_type": "quote_received_v1", "data": {"carrier": "acme"}}"#;
    let mut socket = TcpStream::connect(address).await.expect("a connection");
    let request = format!(
        "POST /v1/events HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    socket
        .write_all(request.as_bytes())
        .await
        .expect("the request is sent");
    tokio::time::timeout(STEP, store.appending.notified())
        .await
        .expect("the append reaches the store");
    socket
}

// New: with nothing in progress, a signal ends serving in time.
#[tokio::test]
async fn given_no_request_when_a_signal_comes_then_serving_ends_in_time() {
    let store = Stuck::new();
    let running = run(&store, STEP).await;

    running.signal();

    assert_eq!(running.ended().await, Ended::InTime);
}

// New: a live stream open at the signal is closed with no final frame,
// and serving ends in time.
#[tokio::test]
async fn given_a_live_stream_when_a_signal_comes_then_its_connection_closes_with_no_error_and_serving_ends_in_time()
 {
    let store = Stuck::new();
    let running = run(&store, STEP).await;
    let mut socket = TcpStream::connect(running.address)
        .await
        .expect("a connection");
    let request = format!(
        "GET /v1/events/stream?query=%7B%7D HTTP/1.1\r\nHost: {}\r\n\r\n",
        running.address
    );
    socket
        .write_all(request.as_bytes())
        .await
        .expect("the request is sent");
    let mut head = vec![0; 4096];
    let read = tokio::time::timeout(STEP, socket.read(&mut head))
        .await
        .expect("the head within its step")
        .expect("a read");
    assert!(String::from_utf8_lossy(&head[..read]).starts_with("HTTP/1.1 200 OK"));

    running.signal();

    assert_eq!(running.ended().await, Ended::InTime);
    let mut rest = Vec::new();
    tokio::time::timeout(STEP, socket.read_to_end(&mut rest))
        .await
        .expect("the connection closes within its step")
        .expect("the rest is read");
    let rest = String::from_utf8_lossy(&rest);
    assert!(!rest.contains("gotoes.error"), "{rest}");
}

// New: a second signal ends the wait for the requests in progress at once.
#[tokio::test]
async fn given_an_append_in_progress_when_a_second_signal_comes_then_serving_is_interrupted() {
    let store = Stuck::new();
    let running = run(&store, Duration::from_mins(1)).await;
    let _socket = append_held(&store, running.address).await;

    running.signal();
    tokio::time::sleep(Duration::from_millis(50)).await;
    running.signal();

    assert_eq!(running.ended().await, Ended::Interrupted);
}

// New: an append still in progress at the deadline ends serving at the
// deadline, and the runtime's shutdown then drops every route, so that
// none holds the store.
#[test]
fn given_an_append_in_progress_at_the_deadline_then_the_runtime_shutdown_lets_go_of_the_store() {
    let runtime = Runtime::new().expect("a runtime");
    let store = runtime.block_on(async { Stuck::new() });
    // The client's socket stays open until after the runtime's shutdown,
    // so that the route is not dropped because the client went away.
    let (ended, socket) = runtime.block_on(async {
        let running = run(&store, Duration::from_millis(200)).await;
        let socket = append_held(&store, running.address).await;
        running.signal();
        (running.ended().await, socket)
    });
    assert_eq!(ended, Ended::AtDeadline);
    assert!(Arc::strong_count(&store) > 1, "the route let go before");

    runtime.shutdown_timeout(STEP);

    assert_eq!(Arc::strong_count(&store), 1, "a route holds the store");
    drop(socket);
}
