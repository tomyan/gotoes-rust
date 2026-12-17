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

/// How long a test waits for a step: the store is in memory, and the
/// signal test's child process starts, answers a signal and exits in
/// milliseconds, so this is far above the time taken and below the 5 s at
/// which nextest reports a test as slow.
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

/// Set in the environment of the test binary when [`Alone`] runs it
/// again as a child process.
const SIGNALS_ALONE: &str = "GOTOES_DEV_SERVER_SIGNALS_ALONE";

// Not a case of its own: the child process that [`Alone`] runs, with
// `SIGNALS_ALONE` set. Without it, it returns at once. It listens for
// signals, takes the first, and then polls no serve future, as the binary
// does while its runtime shuts down; a second signal must exit it.
#[test]
#[expect(
    clippy::print_stdout,
    reason = "the child process tells its parent on standard output how far it is"
)]
fn signals_listened_for_alone() {
    if std::env::var_os(SIGNALS_ALONE).is_none() {
        return;
    }
    let mut signals = super::os_signals().expect("the signals are listened for");
    println!("listening");
    assert_eq!(signals.blocking_recv(), Some(()));
    println!("a first signal");
    // The binary drops the receiver once serving has ended, before its
    // runtime shuts down; a second signal must still exit the process
    // (`reviews/T20/adversary.md` D7l).
    drop(signals);
    // Longer than the parent waits for the exit ([`STEP`]), so that a
    // child that ignores the second signal is still running when the
    // parent gives up, and does not exit by itself in time.
    std::thread::sleep(STEP + Duration::from_secs(1));
}

// Not a case of its own: the child process that [`Alone`] runs for the
// signal raised at once, with `SIGNALS_ALONE` set. Without it, it returns
// at once. It raises SIGTERM in its own process as soon as `os_signals`
// returns, which must already be listening: the signal must reach the
// receiver, not end the process.
#[test]
#[expect(
    clippy::print_stdout,
    reason = "the child process tells its parent on standard output how far it is"
)]
fn signal_raised_alone() {
    if std::env::var_os(SIGNALS_ALONE).is_none() {
        return;
    }
    let mut signals = super::os_signals().expect("the signals are listened for");
    nix::sys::signal::raise(nix::sys::signal::Signal::SIGTERM).expect("the signal is raised");
    assert_eq!(signals.blocking_recv(), Some(()));
    println!("a first signal");
}

// Not a case of its own: the child process that [`Alone`] runs for the
// receiver dropped before any signal, with `SIGNALS_ALONE` set. Without
// it, it returns at once. It drops the receiver as the binary does when
// serving stops before any signal (`Ended::Failed`), then polls nothing;
// a second signal must still exit it (`reviews/B8/adversary.md` D3).
#[test]
#[expect(
    clippy::print_stdout,
    reason = "the child process tells its parent on standard output how far it is"
)]
fn signals_dropped_alone() {
    if std::env::var_os(SIGNALS_ALONE).is_none() {
        return;
    }
    drop(super::os_signals().expect("the signals are listened for"));
    println!("listening");
    // As in `signals_listened_for_alone`: longer than the parent waits.
    std::thread::sleep(STEP + Duration::from_secs(1));
}

/// The test binary run again as one of the child processes above, killed
/// when dropped.
struct Alone {
    child: std::process::Child,
    lines: std::sync::mpsc::Receiver<String>,
}

impl Alone {
    /// The child process that runs the test function `child` of this
    /// module.
    fn start(child: &str) -> Self {
        use std::io::{BufRead, BufReader};
        use std::process::{Command, Stdio};
        let name = module_path!()
            .split_once("::")
            .map(|(_, path)| format!("{path}::{child}"))
            .expect("a module path below the crate");
        let mut child = Command::new(std::env::current_exe().expect("the test binary"))
            .args([name.as_str(), "--exact", "--nocapture"])
            .env(SIGNALS_ALONE, "1")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the test binary runs");
        let stdout = child.stdout.take().expect("standard output");
        let (said, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut read = BufReader::new(stdout).lines().map_while(Result::ok);
            while read.next().is_some_and(|line| said.send(line).is_ok()) {}
        });
        Self { child, lines }
    }

    /// Waits up to [`STEP`] in all for the child to write the line
    /// `text`.
    fn said(&self, text: &str) {
        let until = std::time::Instant::now() + STEP;
        loop {
            let left = until.saturating_duration_since(std::time::Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) if line == text => return,
                Ok(_) => {}
                Err(error) => panic!("the child did not say {text:?}: {error}"),
            }
        }
    }

    /// Sends `signal`, `INT` or `TERM`, to the child.
    fn signal(&self, signal: &str) {
        let killed = std::process::Command::new("kill")
            .args([&format!("-{signal}"), &self.child.id().to_string()])
            .status()
            .expect("kill runs");
        assert!(killed.success());
    }

    /// The child's exit status within [`STEP`], and what it wrote to
    /// standard error.
    fn exited(&mut self) -> (std::process::ExitStatus, String) {
        use std::io::Read;
        let until = std::time::Instant::now() + STEP;
        let status = loop {
            if let Some(status) = self.child.try_wait().expect("the child's state") {
                break status;
            }
            assert!(
                std::time::Instant::now() < until,
                "the child did not exit within {STEP:?}"
            );
            std::thread::sleep(Duration::from_millis(10));
        };
        let mut stderr = String::new();
        self.child
            .stderr
            .take()
            .expect("standard error")
            .read_to_string(&mut stderr)
            .expect("standard error is read");
        (status, stderr)
    }
}

impl Drop for Alone {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

// New (slice T20; `reviews/H4/adversary.md` D7, and `reviews/T20/
// adversary.md` D7b and D7c): a second signal, of either kind after
// either kind, exits the process with status 1 when no serve future is
// being polled.
#[test]
fn given_signals_with_no_serving_when_a_second_comes_then_the_process_exits_1() {
    let pairs = [
        ("TERM", "TERM"),
        ("INT", "INT"),
        ("TERM", "INT"),
        ("INT", "TERM"),
    ];
    for (first, second) in pairs {
        let mut alone = Alone::start("signals_listened_for_alone");
        alone.said("listening");
        alone.signal(first);
        alone.said("a first signal");

        alone.signal(second);

        let (status, stderr) = alone.exited();
        assert_eq!(
            status.code(),
            Some(1),
            "{first} then {second}: {status}; {stderr}"
        );
        assert!(
            stderr.contains("gotoes-dev-server: a second signal: exiting at once"),
            "{first} then {second}: {stderr}"
        );
    }
}

// New (slice B8; `reviews/T20/adversary.md` D7f): `os_signals` returns
// only once SIGINT and SIGTERM are listened for, so a signal raised the
// moment it returns reaches the receiver and does not end the process.
// The signal is raised in the child's own process: spawning `kill` would
// take longer than the signal thread takes to listen.
#[test]
fn given_a_signal_raised_as_soon_as_os_signals_returns_then_it_reaches_the_receiver() {
    let mut alone = Alone::start("signal_raised_alone");
    alone.said("a first signal");
    let (status, stderr) = alone.exited();
    assert!(status.success(), "{status}; {stderr}");
}

// New (slice B8; `reviews/B8/adversary.md` D3): with the receiver dropped
// before any signal, as after serving stopped by itself, the signal
// thread goes on: the second of two signals exits the process with
// status 1. The two are of different kinds, so the thread receives both
// however close together they arrive.
#[test]
fn given_the_receiver_dropped_before_any_signal_when_two_come_then_the_process_exits_1() {
    let mut alone = Alone::start("signals_dropped_alone");
    alone.said("listening");
    alone.signal("TERM");
    alone.signal("INT");
    let (status, stderr) = alone.exited();
    assert_eq!(status.code(), Some(1), "{status}; {stderr}");
    assert!(
        stderr.contains("gotoes-dev-server: a second signal: exiting at once"),
        "{stderr}"
    );
}
