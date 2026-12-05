//! An in-process HTTP server that answers as `PROTOCOL.md` says, with
//! canned responses, and records each request it receives so that a test
//! can check it against the document.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bytes::Bytes;
use gotoes_client::{Client, Settings};
use http::{HeaderMap, Request, Response, StatusCode, Uri};
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use tokio::net::{TcpListener, TcpStream};

/// What the server does with one request.
#[derive(Debug, Clone)]
pub enum Step {
    /// Answers with this status and body.
    Reply(StatusCode, &'static str),
    /// Answers with this status and body after this delay.
    Late(Duration, StatusCode, &'static str),
    /// Closes the connection without answering.
    Hang,
}

/// A request as the server received it.
#[derive(Debug, Clone)]
pub struct Received {
    pub method: String,
    /// The path and the query.
    pub target: String,
    pub headers: HeaderMap,
    pub body: Bytes,
}

impl Received {
    /// The body as text.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// A server on a loopback port that answers the requests it receives
/// with its steps, in order, the last one repeated.
pub struct Server {
    pub address: SocketAddr,
    received: Arc<Mutex<Vec<Received>>>,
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
        let steps = Arc::new(steps);
        let record = Arc::clone(&received);
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(connection(stream, Arc::clone(&steps), Arc::clone(&record)));
            }
        });
        Self { address, received }
    }

    /// The base URL of the server.
    pub fn url(&self) -> Uri {
        format!("http://{}", self.address).parse().expect("a URL")
    }

    /// A client of the server, whose attempts have 2 s and which makes no
    /// attempt after 500 ms, enough for three attempts (at about 0, 100
    /// and 300 ms), so that a test that fails ends within the test
    /// deadline of 10 s (`.config/nextest.toml`), and a table of twenty
    /// requests that are each retried until the deadline ends within the
    /// mutation gate's 20 s.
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

/// The error a service returns to close a connection without answering.
#[derive(Debug)]
struct Hung;

impl std::fmt::Display for Hung {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("closed without answering")
    }
}

impl std::error::Error for Hung {}

/// Serves one connection until it closes.
async fn connection(stream: TcpStream, steps: Arc<Vec<Step>>, record: Arc<Mutex<Vec<Received>>>) {
    let service =
        service_fn(move |request| answer(request, Arc::clone(&steps), Arc::clone(&record)));
    let _closed = http1::Builder::new()
        .serve_connection(TokioIo::new(stream), service)
        .await;
}

async fn answer(
    request: Request<Incoming>,
    steps: Arc<Vec<Step>>,
    record: Arc<Mutex<Vec<Received>>>,
) -> Result<Response<Full<Bytes>>, Hung> {
    let (parts, body) = request.into_parts();
    let body = body
        .collect()
        .await
        .map(http_body_util::Collected::to_bytes)
        .unwrap_or_default();
    let step = {
        let mut received = record.lock().expect("not poisoned");
        received.push(Received {
            method: parts.method.to_string(),
            target: parts.uri.to_string(),
            headers: parts.headers,
            body,
        });
        let index = (received.len() - 1).min(steps.len() - 1);
        steps[index].clone()
    };
    let (status, body) = match step {
        Step::Reply(status, body) => (status, body),
        Step::Late(delay, status, body) => {
            tokio::time::sleep(delay).await;
            (status, body)
        }
        Step::Hang => return Err(Hung),
    };
    let mut response = Response::new(Full::new(Bytes::from_static(body.as_bytes())));
    *response.status_mut() = status;
    if !body.is_empty() {
        response
            .headers_mut()
            .insert("content-type", "application/json".parse().expect("a value"));
    }
    Ok(response)
}

/// A future with a deadline of 5 s, so that a client that retries without
/// end fails its test rather than holding it until the test runner's
/// deadline. 5 s is longer than any retry deadline a test sets.
pub trait Within: std::future::Future + Sized {
    async fn within(self) -> Self::Output {
        tokio::time::timeout(std::time::Duration::from_secs(5), self)
            .await
            .expect("the call ended within 5 s")
    }
}

impl<F: std::future::Future> Within for F {}
