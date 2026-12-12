//! What the stream route's tests share: a store that records its queries
//! and the drop of their streams, a response read frame by frame under a
//! deadline, and the request's encoding.

use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use futures_core::Stream;
use gotoes::{
    Event, EventBatch, EventParams, EventStore, Filter, Payload, QueryOptions, Seq, StreamEvent,
};
use gotoes_memorystore::{Error, MemoryStore, QueryStream};
use http::{HeaderMap, HeaderValue, Request, StatusCode};
use http_body_util::BodyExt;
use serde::Serialize;
use tower::ServiceExt;

use crate::{Server, StreamSettings};

/// How long a test waits for one frame, or for a response's head, before
/// it fails. Each comes from a store in memory and a timer of at most
/// 50 ms here, so this is far above the time taken and below the 5 s at
/// which nextest reports a test as slow.
pub(in crate::routes) const FRAME_DEADLINE: Duration = Duration::from_secs(2);

/// The most chunks of a body read for one frame.
const MOST_CHUNKS: usize = 1_000;

/// A carrier's quote, the events the tests append.
#[derive(Serialize)]
pub(in crate::routes) struct Quote {
    pub(in crate::routes) carrier: &'static str,
}

impl Payload for Quote {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

/// A memory store that records the options of each query and counts the
/// streams dropped.
#[derive(Default)]
pub(in crate::routes) struct Spy {
    pub(in crate::routes) store: MemoryStore,
    queries: Mutex<Vec<(Vec<Filter>, QueryOptions)>>,
    dropped: Arc<AtomicUsize>,
}

impl Spy {
    /// A spy over a started store.
    pub(in crate::routes) fn started() -> Arc<Self> {
        let spy = Self::default();
        spy.store.start().expect("a new store starts");
        Arc::new(spy)
    }

    /// The options of each query made, in order.
    pub(in crate::routes) fn queries(&self) -> Vec<QueryOptions> {
        let queries = self.queries.lock().expect("not poisoned");
        queries.iter().map(|(_, options)| options.clone()).collect()
    }

    /// The filters of each query made, in order.
    pub(in crate::routes) fn filters(&self) -> Vec<Vec<Filter>> {
        let queries = self.queries.lock().expect("not poisoned");
        queries.iter().map(|(filters, _)| filters.clone()).collect()
    }

    /// How many of the streams the store gave have been dropped.
    pub(in crate::routes) fn dropped(&self) -> usize {
        self.dropped.load(Ordering::SeqCst)
    }

    /// Appends a quote of `carrier` for `owner`, and returns its sequence.
    pub(in crate::routes) async fn quote(&self, owner: &str, carrier: &'static str) -> Seq {
        let params =
            EventParams::new("delivery", "delivery-1", Quote { carrier }).with_owner(owner);
        self.store.add_event(params).await.expect("appended")
    }
}

/// A stream of the store that counts its drop.
pub(in crate::routes) struct Spied {
    inner: Pin<Box<QueryStream>>,
    dropped: Arc<AtomicUsize>,
}

impl gotoes::LiveStart for Spied {
    type Error = Error;

    async fn start_after(&mut self) -> Result<Option<Seq>, Error> {
        gotoes::LiveStart::start_after(self.inner.as_mut().get_mut()).await
    }
}

impl Stream for Spied {
    type Item = Result<StreamEvent, Error>;

    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.get_mut().inner.as_mut().poll_next(context)
    }
}

impl Drop for Spied {
    fn drop(&mut self) {
        self.dropped.fetch_add(1, Ordering::SeqCst);
    }
}

impl EventStore for Spy {
    type Error = Error;
    type EventStream = Spied;

    async fn add_event<P: Payload + Send + 'static>(
        &self,
        params: EventParams<P>,
    ) -> Result<Seq, Error> {
        self.store.add_event(params).await
    }

    async fn add_event_batch(&self, batch: EventBatch) -> Result<Vec<Seq>, Error> {
        self.store.add_event_batch(batch).await
    }

    async fn query_events(&self, filters: Vec<Filter>, options: QueryOptions) -> Spied {
        self.queries
            .lock()
            .expect("not poisoned")
            .push((filters.clone(), options.clone()));
        Spied {
            inner: Box::pin(self.store.query_events(filters, options).await),
            dropped: Arc::clone(&self.dropped),
        }
    }

    async fn event_by_seq(&self, seq: Seq) -> Result<Event, Error> {
        self.store.event_by_seq(seq).await
    }

    async fn wait_for_sequence(&self, seq: Seq) -> Result<(), Error> {
        self.store.wait_for_sequence(seq).await
    }
}

impl gotoes::HealthReporter for Spy {
    /// The memory store's health.
    fn health(&self) -> gotoes::Health {
        gotoes::HealthReporter::health(&self.store)
    }
}

/// The router over `store` with `settings`.
pub(in crate::routes) fn router<S: EventStore + gotoes::HealthReporter + 'static>(
    store: &Arc<S>,
    settings: StreamSettings,
) -> Router {
    Server::new(Arc::clone(store))
        .with_stream_settings(settings)
        .into_router()
}

/// `json` percent-encoded, as a client writes the `query` parameter.
pub(in crate::routes) fn encoded(json: &str) -> String {
    json.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

/// A stream response, read frame by frame.
pub(in crate::routes) struct Opened {
    pub(in crate::routes) status: StatusCode,
    pub(in crate::routes) headers: HeaderMap,
    body: Body,
    buffer: Vec<u8>,
}

/// Sends `GET path` with the `Last-Event-ID` header when given.
pub(in crate::routes) async fn open(
    router: &Router,
    path: &str,
    last_event_id: Option<HeaderValue>,
) -> Opened {
    open_as(router, path, last_event_id, None).await
}

/// [`open`], as `carrier` (a bearer token) when given.
pub(in crate::routes) async fn open_as(
    router: &Router,
    path: &str,
    last_event_id: Option<HeaderValue>,
    carrier: Option<&str>,
) -> Opened {
    let mut request = Request::get(path);
    if let Some(id) = last_event_id {
        request = request.header("last-event-id", id);
    }
    if let Some(carrier) = carrier {
        request = request.header("authorization", format!("Bearer {carrier}"));
    }
    let request = request.body(Body::empty()).expect("a request");
    let response = tokio::time::timeout(FRAME_DEADLINE, router.clone().oneshot(request))
        .await
        .expect("the head within its deadline")
        .expect("an answer");
    let (head, body) = response.into_parts();
    Opened {
        status: head.status,
        headers: head.headers,
        body,
        buffer: Vec::new(),
    }
}

/// Sends a stream request for `query` (its JSON).
pub(in crate::routes) async fn stream(
    router: &Router,
    query: &str,
    last_event_id: Option<&str>,
) -> Opened {
    stream_as(router, query, last_event_id, None).await
}

/// [`stream`], as `carrier` (a bearer token) when given.
pub(in crate::routes) async fn stream_as(
    router: &Router,
    query: &str,
    last_event_id: Option<&str>,
    carrier: Option<&str>,
) -> Opened {
    let path = format!("/v1/events/stream?query={}", encoded(query));
    let header = last_event_id.map(|id| HeaderValue::from_str(id).expect("a header value"));
    open_as(router, &path, header, carrier).await
}

impl Opened {
    /// The next frame with its blank line, or `None` when the body ends
    /// at a frame's boundary.
    pub(in crate::routes) async fn frame(&mut self) -> Option<String> {
        tokio::time::timeout(FRAME_DEADLINE, self.read_frame())
            .await
            .expect("a frame within its deadline")
    }

    async fn read_frame(&mut self) -> Option<String> {
        // A body that is always ready never yields to the runtime, so the
        // frame deadline cannot end it; this bound does. A frame here
        // takes a few chunks at most.
        for _ in 0..MOST_CHUNKS {
            if let Some(end) = self.buffer.windows(2).position(|pair| pair == b"\n\n") {
                let frame: Vec<u8> = self.buffer.drain(..end + 2).collect();
                return Some(String::from_utf8(frame).expect("UTF-8"));
            }
            let Some(frame) = self.body.frame().await else {
                assert!(self.buffer.is_empty(), "a partial frame: {:?}", self.buffer);
                return None;
            };
            if let Ok(data) = frame.expect("a body frame").into_data() {
                self.buffer.extend_from_slice(&data);
            }
        }
        panic!("no frame within {MOST_CHUNKS} chunks of the body");
    }

    /// The next frame that is not a heartbeat.
    pub(in crate::routes) async fn frame_past_heartbeats(&mut self) -> Option<String> {
        loop {
            let frame = self.frame().await;
            if frame.as_deref() != Some(": heartbeat\n\n") {
                return frame;
            }
        }
    }

    /// The whole body of an error response, as JSON.
    pub(in crate::routes) async fn error_body(self) -> serde_json::Value {
        let read = self.body.collect();
        let bytes = tokio::time::timeout(FRAME_DEADLINE, read)
            .await
            .expect("the body within its deadline")
            .expect("a body")
            .to_bytes();
        serde_json::from_slice(&bytes).expect("a JSON body")
    }
}

/// A store whose queries never answer.
pub(in crate::routes) struct Stalled;

impl EventStore for Stalled {
    type Error = Error;
    type EventStream = QueryStream;

    async fn add_event<P: Payload + Send + 'static>(
        &self,
        _: EventParams<P>,
    ) -> Result<Seq, Error> {
        std::future::pending().await
    }

    async fn add_event_batch(&self, _: EventBatch) -> Result<Vec<Seq>, Error> {
        std::future::pending().await
    }

    async fn query_events(&self, _: Vec<Filter>, _: QueryOptions) -> QueryStream {
        std::future::pending().await
    }

    async fn event_by_seq(&self, _: Seq) -> Result<Event, Error> {
        std::future::pending().await
    }

    async fn wait_for_sequence(&self, _: Seq) -> Result<(), Error> {
        std::future::pending().await
    }
}

/// A store whose live query answers after `delay`, with a stream that
/// always has an event ready when `ready` and never has one otherwise.
pub(in crate::routes) struct Paced {
    pub(in crate::routes) delay: Duration,
    pub(in crate::routes) ready: bool,
}

/// The stream of a [`Paced`] store.
pub(in crate::routes) struct PacedStream {
    ready: bool,
    next: i64,
}

/// A live stream from the first event.
impl gotoes::LiveStart for PacedStream {
    type Error = Error;

    async fn start_after(&mut self) -> Result<Option<Seq>, Error> {
        Ok(None)
    }
}

impl Stream for PacedStream {
    type Item = Result<StreamEvent, Error>;

    fn poll_next(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        if !this.ready {
            return Poll::Pending;
        }
        this.next += 1;
        let mut event = super::super::scripted_tests::stream_event(this.next);
        event.state = gotoes::StreamState::default();
        Poll::Ready(Some(Ok(event)))
    }
}

impl EventStore for Paced {
    type Error = Error;
    type EventStream = PacedStream;

    async fn add_event<P: Payload + Send + 'static>(
        &self,
        _: EventParams<P>,
    ) -> Result<Seq, Error> {
        std::future::pending().await
    }

    async fn add_event_batch(&self, _: EventBatch) -> Result<Vec<Seq>, Error> {
        std::future::pending().await
    }

    async fn query_events(&self, _: Vec<Filter>, _: QueryOptions) -> PacedStream {
        tokio::time::sleep(self.delay).await;
        PacedStream {
            ready: self.ready,
            next: 0,
        }
    }

    async fn event_by_seq(&self, _: Seq) -> Result<Event, Error> {
        std::future::pending().await
    }

    async fn wait_for_sequence(&self, _: Seq) -> Result<(), Error> {
        std::future::pending().await
    }
}

impl gotoes::HealthReporter for Stalled {
    /// `ok` with no reasons: this store has no health of its own.
    fn health(&self) -> gotoes::Health {
        gotoes::Health::new(
            gotoes::HealthState::Ok,
            Vec::new(),
            time::OffsetDateTime::UNIX_EPOCH,
        )
    }
}

impl gotoes::HealthReporter for Paced {
    /// `ok` with no reasons: this store has no health of its own.
    fn health(&self) -> gotoes::Health {
        gotoes::Health::new(
            gotoes::HealthState::Ok,
            Vec::new(),
            time::OffsetDateTime::UNIX_EPOCH,
        )
    }
}
