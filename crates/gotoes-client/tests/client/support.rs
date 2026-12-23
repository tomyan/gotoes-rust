//! An in-process HTTP server that answers as `PROTOCOL.md` says, with
//! canned responses, and records each request it receives so that a test
//! can check it against the document.

use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::Bytes;
use gotoes_client::{Client, Settings};
use http::{HeaderMap, Request, Response, StatusCode, Uri};
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt, Full};
use hyper::body::{Frame, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio::sync::mpsc;

/// What the server does with one request.
#[derive(Debug, Clone)]
pub enum Step {
    /// Answers with this status and body.
    Reply(StatusCode, &'static str),
    /// Answers with this status and body after this delay.
    Late(Duration, StatusCode, &'static str),
    /// Closes the connection without answering.
    Hang,
    /// Answers 200 with these headers and a body sent piece by piece.
    Stream(Vec<(&'static str, &'static str)>, Vec<Piece>),
    /// Answers with this status and a `Content-Length` of this body,
    /// sends the body's first half, and then sends nothing more until the
    /// client closes the connection.
    Stalled(StatusCode, &'static str),
}

/// A part of a streamed body.
#[derive(Debug, Clone)]
pub enum Piece {
    /// Sends these bytes.
    Send(String),
    /// Waits this long.
    Pause(Duration),
    /// Breaks the connection.
    Break,
    /// Keeps the connection open, sending nothing, until the client closes
    /// it.
    Hold,
}

/// A response body whose pieces arrive on a channel.
struct Piecewise(mpsc::Receiver<Result<Bytes, Hung>>);

impl hyper::body::Body for Piecewise {
    type Data = Bytes;
    type Error = Hung;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Hung>>> {
        self.0
            .poll_recv(context)
            .map(|piece| piece.map(|piece| piece.map(Frame::data)))
    }
}

/// The body of a response: whole, or piece by piece.
type ResponseBody = BoxBody<Bytes, Hung>;

/// A request as the server received it.
#[derive(Debug, Clone)]
pub struct Received {
    pub method: String,
    /// The path and the query.
    pub target: String,
    pub headers: HeaderMap,
    pub body: Bytes,
    /// When the server received it.
    pub at: tokio::time::Instant,
}

impl Received {
    /// The body as text.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// A server on a loopback port that answers the requests it receives
/// with its steps, in order, the last one repeated. Its connections set
/// `TCP_NODELAY` (`main.rs`).
pub struct Server {
    pub address: SocketAddr,
    /// The task that accepts connections and holds them.
    accepting: tokio::task::JoinHandle<()>,
    received: Arc<Mutex<Vec<Received>>>,
    /// How many streamed bodies the client closed before their end.
    closed: Arc<AtomicUsize>,
}

impl Server {
    /// Starts a server on a new loopback port.
    pub async fn start(steps: Vec<Step>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        Self::serve(listener, steps)
    }

    /// Starts a server on `listener`.
    pub fn serve(listener: TcpListener, steps: Vec<Step>) -> Self {
        let address = listener.local_addr().expect("an address");
        let received = Arc::new(Mutex::new(Vec::new()));
        let closed = Arc::new(AtomicUsize::new(0));
        let shared = Shared {
            steps: Arc::new(steps),
            record: Arc::clone(&received),
            closed: Arc::clone(&closed),
        };
        let accepting = tokio::spawn(async move {
            let mut connections = tokio::task::JoinSet::new();
            while let Ok((stream, _)) = listener.accept().await {
                connections.spawn(connection(stream, shared.clone()));
            }
        });
        Self {
            address,
            accepting,
            received,
            closed,
        }
    }

    /// Stops the server, as a restart does: closes its listener and every
    /// connection, and holds its port again with no server listening, so
    /// that a connection is refused until [`Reserved::serve`] starts a new
    /// one. The port is held again before this returns, with
    /// `SO_REUSEADDR`, which the connections just closed need; a server
    /// started by [`Server::start`] or on a [`Reserved::reusable`] port
    /// has it too.
    pub async fn stop(self) -> Reserved {
        self.accepting.abort();
        let _aborted = self.accepting.await;
        Reserved::bound(self.address, true)
    }

    /// How many streamed bodies the client closed before their end.
    pub fn closed(&self) -> usize {
        self.closed.load(Ordering::SeqCst)
    }

    /// The base URL of the server.
    pub fn url(&self) -> Uri {
        format!("http://{}", self.address).parse().expect("a URL")
    }

    /// A client of the server, whose attempts have 2 s and which makes no
    /// attempt after 500 ms, enough for three attempts (at 0, 100 and
    /// 300 ms on the paused clock). On the paused clock a test that waits
    /// out these deadlines takes no real time for it.
    pub fn client(&self) -> Client {
        Client::new(self.url()).expect("a client").with_settings(
            Settings::default()
                .with_request_timeout(Duration::from_secs(2))
                .with_retry_deadline(Duration::from_millis(500)),
        )
    }

    /// The requests received so far, in order.
    pub fn received(&self) -> Vec<Received> {
        self.received.lock().expect("not poisoned").clone()
    }

    /// The one request received.
    pub fn only(&self) -> Received {
        let received = self.received();
        assert_eq!(received.len(), 1, "requests: {received:?}");
        received[0].clone()
    }
}

/// A loopback port held with no server listening on it: a connection to
/// it is refused until [`serve`](Self::serve) starts a server on it.
///
/// The port stays held from [`new`](Self::new) to the end of the test.
/// A port freed and bound again later can be given to another test's
/// server in between, and that test's client then reaches this test's
/// server, as happened on 2026-12-07: `retry.rs`'s count of attempts saw
/// two requests of another test's client, and the other test could not
/// bind its port again (`TIDY.md`, "2026-12-07, slice T14"). The socket of
/// [`new`](Self::new) is bound without `SO_REUSEADDR`, so no other socket
/// can bind the port. The sockets of [`reusable`](Self::reusable) and of
/// [`Server::stop`] are bound with it, so that a server can be restarted
/// on the port; while no server listens on such a port, another socket
/// that sets `SO_REUSEADDR` and names the port could bind it too. A bind
/// to port 0 is never given a port that a socket holds. A connection the
/// server accepted and still has open when `Server::stop` closes it holds
/// the port until after the new bind, as the closing side does; so the
/// port is not freed between the stop and the new server, provided such
/// a connection is open when the server stops. A connection the client
/// closed first holds nothing once the server closes it too.
pub struct Reserved(TcpSocket);

impl Reserved {
    /// Holds a new loopback port.
    pub fn new() -> Self {
        Self::bound(SocketAddr::from(([127, 0, 0, 1], 0)), false)
    }

    /// Holds a new loopback port with `SO_REUSEADDR`, so that a server on
    /// it can be stopped and the port held again ([`Server::stop`]). While
    /// no server listens on it, another socket with `SO_REUSEADDR` could
    /// bind the port too; a test holds it so only while it stops a server.
    pub fn reusable() -> Self {
        Self::bound(SocketAddr::from(([127, 0, 0, 1], 0)), true)
    }

    /// Holds `address`, with `SO_REUSEADDR` when `reuse` is set.
    fn bound(address: SocketAddr, reuse: bool) -> Self {
        let socket = TcpSocket::new_v4().expect("a socket");
        socket.set_reuseaddr(reuse).expect("SO_REUSEADDR set");
        socket.bind(address).expect("a port");
        Self(socket)
    }

    /// The address of the port.
    pub fn address(&self) -> SocketAddr {
        self.0.local_addr().expect("an address")
    }

    /// Starts a server on the port, answering with `steps` as
    /// [`Server::start`]'s does.
    pub fn serve(self, steps: Vec<Step>) -> Server {
        Server::serve(self.0.listen(1024).expect("listening"), steps)
    }
}

/// The error a service returns to close a connection without answering.
#[derive(Debug)]
struct Hung;

impl std::fmt::Display for Hung {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("closed without answering")
    }
}

impl std::error::Error for Hung {}

/// What every connection of a server shares.
#[derive(Clone)]
struct Shared {
    steps: Arc<Vec<Step>>,
    record: Arc<Mutex<Vec<Received>>>,
    closed: Arc<AtomicUsize>,
}

/// Serves one connection until it closes.
async fn connection(stream: TcpStream, shared: Shared) {
    // Each piece of a streamed body is sent at once, not held by the
    // kernel until the client acknowledges the one before (`main.rs`).
    stream.set_nodelay(true).expect("TCP_NODELAY set");
    let service = service_fn(move |request| answer(request, shared.clone()));
    let _closed = http1::Builder::new()
        .serve_connection(TokioIo::new(stream), service)
        .await;
}

async fn answer(
    request: Request<Incoming>,
    shared: Shared,
) -> Result<Response<ResponseBody>, Hung> {
    let (parts, body) = request.into_parts();
    let body = body
        .collect()
        .await
        .map(http_body_util::Collected::to_bytes)
        .unwrap_or_default();
    let step = {
        let mut received = shared.record.lock().expect("not poisoned");
        received.push(Received {
            method: parts.method.to_string(),
            target: parts.uri.to_string(),
            headers: parts.headers,
            body,
            at: tokio::time::Instant::now(),
        });
        let index = (received.len() - 1).min(shared.steps.len() - 1);
        shared.steps[index].clone()
    };
    let (status, body) = match step {
        Step::Reply(status, body) => (status, body),
        Step::Late(delay, status, body) => {
            tokio::time::sleep(delay).await;
            (status, body)
        }
        Step::Hang => return Err(Hung),
        Step::Stream(headers, pieces) => return Ok(streamed(&headers, pieces, shared.closed)),
        Step::Stalled(status, body) => return Ok(stalled(status, body, shared.closed)),
    };
    let whole = Full::new(Bytes::from_static(body.as_bytes())).map_err(|never| match never {});
    let mut response = Response::new(whole.boxed());
    *response.status_mut() = status;
    if !body.is_empty() {
        response
            .headers_mut()
            .insert("content-type", "application/json".parse().expect("a value"));
    }
    Ok(response)
}

/// A 200 with `headers` whose body is `pieces`, sent by a task of its own;
/// a body the client closes before its end adds one to `closed`.
fn streamed(
    headers: &[(&'static str, &'static str)],
    pieces: Vec<Piece>,
    closed: Arc<AtomicUsize>,
) -> Response<ResponseBody> {
    let (sender, receiver) = mpsc::channel(1);
    tokio::spawn(async move {
        for piece in pieces {
            let sent = match piece {
                Piece::Send(text) => sender.send(Ok(Bytes::from(text))).await,
                Piece::Pause(delay) => {
                    tokio::time::sleep(delay).await;
                    Ok(())
                }
                Piece::Break => {
                    let _broken = sender.send(Err(Hung)).await;
                    return;
                }
                Piece::Hold => {
                    sender.closed().await;
                    Err(mpsc::error::SendError(Ok(Bytes::new())))
                }
            };
            if sent.is_err() {
                closed.fetch_add(1, Ordering::SeqCst);
                return;
            }
        }
    });
    let mut response = Response::new(Piecewise(receiver).boxed());
    for (name, value) in headers {
        response
            .headers_mut()
            .insert(*name, value.parse().expect("a header value"));
    }
    response
}

/// A response with `status` and a `Content-Length` of `body` whose body
/// is the first half of `body`, then nothing until the client closes it.
fn stalled(
    status: StatusCode,
    body: &'static str,
    closed: Arc<AtomicUsize>,
) -> Response<ResponseBody> {
    let half = body[..body.len() / 2].to_owned();
    let length = body.len().to_string();
    let mut response = streamed(&[], vec![Piece::Send(half), Piece::Hold], closed);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert("content-type", "application/json".parse().expect("a value"));
    headers.insert("content-length", length.parse().expect("a value"));
    response
}

/// The deadline of [`Within::within`] and of [`next_item`].
const WITHIN: Duration = Duration::from_secs(5);

/// A future with a deadline of 5 s, so that a client that retries without
/// end, or waits for something that never comes, fails its test rather
/// than holding it until the test runner's deadline. 5 s is longer than
/// the waits of every call given it; a call whose waits add up to more
/// is given a deadline of its own with [`within_for`](Self::within_for).
/// On the paused clock the deadline passes as soon as every task is
/// waiting, and takes no real time.
pub trait Within: std::future::Future + Sized {
    async fn within(self) -> Self::Output {
        self.within_for(WITHIN).await
    }

    /// The output, within `deadline`.
    async fn within_for(self, deadline: Duration) -> Self::Output {
        tokio::time::timeout(deadline, self)
            .await
            .unwrap_or_else(|_| panic!("the call did not end within {deadline:?}"))
    }
}

impl<F: std::future::Future> Within for F {}

/// The next item of `stream`, within 5 s.
pub async fn next_item(
    stream: &mut gotoes_client::QueryStream,
) -> Option<Result<gotoes::StreamEvent, gotoes_client::Error>> {
    gotoes_testkit::next_within(stream, WITHIN).await
}

/// The event object of section 8 for the quote at `seq`, on one line.
pub fn event_object(seq: i64) -> String {
    event_object_of(seq, "delivery-1")
}

/// The event object of section 8 for the quote at `seq` for the delivery
/// `aggregate_id`, on one line.
pub fn event_object_of(seq: i64, aggregate_id: &str) -> String {
    format!(
        r#"{{"metadata":{{"seq":{seq},"id":"quote-{seq}","owner":"carrier:acme","created":"2026-11-29T10:15:30Z","schema_type":"quote_received_v1","aggregate_type":"delivery","aggregate_id":"{aggregate_id}","namespace":"quotes","origin":{{"actor":"carrier:acme"}}}},"data":{{"price":"{seq}.00"}}}}"#
    )
}

/// The value of the `query` parameter of `target`, percent-decoded and
/// read as JSON.
pub fn query_parameter(target: &str) -> serde_json::Value {
    let encoded = target
        .split_once("?query=")
        .map(|(_, query)| query)
        .expect("a query parameter");
    let mut bytes = Vec::new();
    let mut rest = encoded.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        if byte == b'%' {
            let hex = std::str::from_utf8(&tail[..2]).expect("hex");
            bytes.push(u8::from_str_radix(hex, 16).expect("a hex byte"));
            rest = &tail[2..];
        } else {
            assert!(
                byte.is_ascii_alphanumeric() || b"-._~".contains(&byte),
                "{} is not encoded",
                char::from(byte)
            );
            bytes.push(byte);
            rest = tail;
        }
    }
    serde_json::from_slice(&bytes).expect("JSON")
}

/// The JSON of a window (slice Q2) of the events `first` to `last`, every
/// one of them, created when [`event_object`]'s events are.
pub fn window_of(first: i64, last: i64) -> String {
    let count = last - first + 1;
    let created = "2026-11-29T10:15:30Z";
    format!(
        r#"{{"count":{count},"first":{{"seq":{first},"created":"{created}"}},"last":{{"seq":{last},"created":"{created}"}}}}"#
    )
}
