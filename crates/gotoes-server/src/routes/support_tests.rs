//! Requests sent to the router over a real `MemoryStore`, without a
//! socket: each test makes a store, the router over it, and reads the
//! whole response under a deadline.

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use bytes::Bytes;
use gotoes_memorystore::MemoryStore;
use http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

use crate::{RequestLimits, Server};

/// How long a test waits for one response before it fails: every response
/// here comes from a store in memory, which answers at once, so this is
/// far above the time taken and far below the 5 s at which nextest reports
/// a test as slow (`.config/nextest.toml`).
const RESPONSE_DEADLINE: Duration = Duration::from_secs(2);

pub(super) use gotoes_testkit::seq;

/// A response read whole.
pub(super) struct Answer {
    pub(super) status: StatusCode,
    pub(super) content_type: Option<String>,
    pub(super) body: Bytes,
}

impl Answer {
    /// The body as JSON.
    pub(super) fn json(&self) -> Value {
        serde_json::from_slice(&self.body).expect("a JSON body")
    }

    /// The error body's `error` object, after checking the status is the
    /// kind's.
    pub(super) fn error(&self, kind: &str, status: StatusCode) -> Value {
        assert_eq!(self.status, status, "{}", self.text());
        assert_eq!(self.content_type.as_deref(), Some("application/json"));
        let body = self.json();
        assert_eq!(body["error"]["kind"], kind, "{body}");
        assert!(body["error"]["message"].is_string(), "{body}");
        body["error"].clone()
    }

    pub(super) fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// A store and the router over it.
pub(super) fn serve() -> (Arc<MemoryStore>, Router) {
    serve_with(RequestLimits::default())
}

pub(super) fn serve_with(limits: RequestLimits) -> (Arc<MemoryStore>, Router) {
    let store = Arc::new(MemoryStore::new());
    let router = Server::new(Arc::clone(&store))
        .with_limits(limits)
        .into_router();
    (store, router)
}

/// Sends `body` to `path` with `method` and reads the whole response.
pub(super) async fn send(
    router: &Router,
    method: Method,
    path: &str,
    body: impl Into<Body>,
) -> Answer {
    send_within(router, method, path, body, RESPONSE_DEADLINE).await
}

/// [`send`], failing the test when the response takes longer than
/// `deadline`: for a test on Tokio's paused clock whose response waits
/// longer than [`RESPONSE_DEADLINE`] of that clock.
pub(super) async fn send_within(
    router: &Router,
    method: Method,
    path: &str,
    body: impl Into<Body>,
    deadline: Duration,
) -> Answer {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json")
        .body(body.into())
        .expect("a request");
    send_request_within(router, request, deadline).await
}

/// Sends `request` and reads the whole response.
pub(super) async fn send_request(router: &Router, request: Request<Body>) -> Answer {
    send_request_within(router, request, RESPONSE_DEADLINE).await
}

async fn send_request_within(
    router: &Router,
    request: Request<Body>,
    deadline: Duration,
) -> Answer {
    let read = async {
        let response = router.clone().oneshot(request).await.expect("an answer");
        let status = response.status();
        let content_type = response
            .headers()
            .get("content-type")
            .map(|value| value.to_str().expect("text").to_owned());
        let body = read_body(response.into_body()).await;
        Answer {
            status,
            content_type,
            body,
        }
    };
    tokio::time::timeout(deadline, read)
        .await
        .expect("the response within its deadline")
}

/// The most frames a test reads from one response. A body that is always
/// ready never yields to the runtime, so the response deadline cannot end
/// it; this bound does. Every response here has a few frames.
const MOST_FRAMES: usize = 1_000;

/// The whole body, read frame by frame, refused past [`MOST_FRAMES`].
async fn read_body(mut body: Body) -> Bytes {
    let mut whole = Vec::new();
    for _ in 0..MOST_FRAMES {
        match body.frame().await {
            Some(frame) => {
                if let Ok(data) = frame.expect("a frame").into_data() {
                    whole.extend_from_slice(&data);
                }
            }
            None => return Bytes::from(whole),
        }
    }
    panic!("the body did not end within {MOST_FRAMES} frames");
}

pub(super) async fn post(router: &Router, path: &str, body: impl Into<Body>) -> Answer {
    send(router, Method::POST, path, body).await
}

/// The JSON of an append of a carrier's quote for `delivery`, with `id`.
pub(super) fn quote(id: &str, price: &str) -> String {
    format!(
        r#"{{"id": "{id}", "aggregate_type": "delivery", "aggregate_id": "delivery-1",
            "schema_type": "quote_received_v1", "data": {{"carrier": "acme", "price": "{price}"}}}}"#
    )
}
