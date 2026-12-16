//! `Server::end_streams_and_waits` (`MAPPING.md` "Shutdown (slice H4)"),
//! through the router without a socket. No Go test: Go has no shutdown at
//! `d9c89c7` (`TIDY.md` "2026-12-14, slice H4").

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use gotoes::{
    Event, EventBatch, EventParams, EventStore, Filter, HealthReporter, Payload, QueryOptions, Seq,
};
use gotoes_memorystore::{Error, MemoryStore, QueryStream};
use http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use tokio::time::Instant;

use super::authorised_support_tests::{
    Bearer, Denied, FeedOrigin, NoCarrier, OwnEvents, OwnScope, Refusing,
};
use super::read_support_tests::{Reading, Wait};
use super::support_tests::{Answer, post, quote, send_within};
use crate::{CloseReason, Observation, ObservationKind, RequestLimits, Server};

/// How long a test waits for a frame or a response: every store here is
/// in memory, and far below the 5 s at which nextest reports a test as
/// slow.
const DEADLINE: Duration = Duration::from_secs(2);

/// A live stream from the first event.
const STREAM: &str = "/v1/events/stream?query=%7B%22options%22%3A%7B%7D%7D";

/// The next frame of `body`: its data, or the body's error as text, or
/// `None` at its end.
async fn next_frame(body: &mut Body) -> Option<Result<String, String>> {
    let frame = tokio::time::timeout(DEADLINE, body.frame())
        .await
        .expect("a frame within its deadline")?;
    Some(match frame {
        Ok(frame) => Ok(String::from_utf8_lossy(&frame.into_data().expect("data")).into_owned()),
        Err(error) => Err(error.to_string()),
    })
}

/// Opens a live stream on `router` and returns its status and body.
async fn open_stream(router: &Router) -> (StatusCode, Body) {
    open_as(router, STREAM, None).await
}

/// Sends a `GET` of `path` on `router`, as `carrier` when given, and
/// returns the response's status and body.
async fn open_as(router: &Router, path: &str, carrier: Option<&str>) -> (StatusCode, Body) {
    use tower::ServiceExt;
    let mut request = Request::get(path);
    if let Some(carrier) = carrier {
        request = request.header("authorization", format!("Bearer {carrier}"));
    }
    let request = request.body(Body::empty()).expect("a request");
    let response = tokio::time::timeout(DEADLINE, router.clone().oneshot(request))
        .await
        .expect("an answer within its deadline")
        .expect("an answer");
    (response.status(), response.into_body())
}

/// Asserts that the next frame of `body` is the body's failure, which
/// closes the connection with no final frame.
async fn assert_fails(body: &mut Body) {
    match next_frame(body).await {
        Some(Err(error)) => assert!(error.contains("shuts down"), "{error}"),
        other => panic!("the body did not fail: {other:?}"),
    }
}

/// A started memory store, which serves live queries.
fn started() -> Arc<MemoryStore> {
    let store = MemoryStore::new();
    store.start().expect("the store starts");
    Arc::new(store)
}

/// A server over a started memory store that records its observations.
fn observed() -> (Server<MemoryStore>, Arc<Mutex<Vec<Observation>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&seen);
    let server = Server::new(started())
        .with_observer(move |_, observation| record.lock().unwrap().push(observation));
    (server, seen)
}

fn kinds(seen: &Mutex<Vec<Observation>>) -> Vec<(ObservationKind, Option<CloseReason>)> {
    let seen = seen.lock().unwrap();
    seen.iter()
        .map(|observation| (observation.kind, observation.close_reason))
        .collect()
}

// New: a stream open at the shutdown is closed with no final frame.
#[tokio::test]
async fn given_an_open_stream_when_streams_are_ended_then_its_body_fails_after_the_start_frame() {
    let (server, seen) = observed();
    let router = server.clone().into_router();
    let (status, mut body) = open_stream(&router).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        next_frame(&mut body).await,
        Some(Ok("id: 0\n\n".to_owned()))
    );

    server.end_streams_and_waits();

    assert_fails(&mut body).await;
    assert_eq!(next_frame(&mut body).await, None);
    assert_eq!(
        kinds(&seen),
        [
            (ObservationKind::ConnectionOpened, None),
            (
                ObservationKind::ConnectionClosed,
                Some(CloseReason::RequestCancelled)
            ),
        ]
    );
}

// New: a stream that arrives after the shutdown is sent its 200 and closed
// before any frame.
#[tokio::test]
async fn given_streams_ended_when_a_stream_arrives_then_it_is_200_and_its_body_fails_at_once() {
    let (server, seen) = observed();
    let router = server.clone().into_router();
    server.end_streams_and_waits();

    let (status, mut body) = open_stream(&router).await;

    assert_eq!(status, StatusCode::OK);
    assert_fails(&mut body).await;
    assert_eq!(
        kinds(&seen),
        [
            (ObservationKind::ConnectionOpened, None),
            (
                ObservationKind::ConnectionClosed,
                Some(CloseReason::RequestCancelled)
            ),
        ]
    );
}

/// A memory store whose live and historical queries never open.
struct Unopened(MemoryStore);

impl EventStore for Unopened {
    type Error = Error;
    type EventStream = QueryStream;

    async fn add_event<P: Payload + Send + 'static>(
        &self,
        params: EventParams<P>,
    ) -> Result<Seq, Error> {
        self.0.add_event(params).await
    }

    async fn add_event_batch(&self, batch: EventBatch) -> Result<Vec<Seq>, Error> {
        self.0.add_event_batch(batch).await
    }

    async fn query_events(&self, _: Vec<Filter>, _: QueryOptions) -> QueryStream {
        std::future::pending().await
    }

    async fn event_by_seq(&self, seq: Seq) -> Result<Event, Error> {
        self.0.event_by_seq(seq).await
    }

    async fn wait_for_sequence(&self, seq: Seq) -> Result<(), Error> {
        self.0.wait_for_sequence(seq).await
    }
}

impl HealthReporter for Unopened {
    fn health(&self) -> gotoes::Health {
        self.0.health()
    }
}

// New: a stream whose store has not opened its live query at the shutdown
// is sent its 200 and closed before any frame.
#[tokio::test]
async fn given_a_stream_not_yet_open_when_streams_are_ended_then_it_is_200_and_its_body_fails() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&seen);
    let server = Server::new(Arc::new(Unopened(MemoryStore::new())))
        .with_observer(move |_, observation| record.lock().unwrap().push(observation));
    let router = server.clone().into_router();
    let opening = tokio::spawn(async move { open_stream(&router).await });
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert!(!opening.is_finished(), "the stream opened");

    server.end_streams_and_waits();

    let (status, mut body) = opening.await.expect("the request's task");
    assert_eq!(status, StatusCode::OK);
    assert_fails(&mut body).await;
    assert_eq!(
        kinds(&seen),
        [
            (ObservationKind::ConnectionOpened, None),
            (
                ObservationKind::ConnectionClosed,
                Some(CloseReason::RequestCancelled)
            ),
        ]
    );
}

/// The answer to a wait for sequence 1 with a time limit of 60 s, over a
/// store whose wait does as `wait` says, with the streams and waits ended
/// `after` the request is sent (or before, for `None`), and how long it
/// took on the paused clock.
async fn wait_ended(wait: Wait, after: Option<Duration>) -> (Answer, Duration) {
    let store = Arc::new(Reading::waiting(wait));
    let server = Server::new(store);
    let router = server.clone().into_router();
    if after.is_none() {
        server.end_streams_and_waits();
    }
    let started = Instant::now();
    let path = "/v1/events/wait/1?timeout_ms=60000";
    let waiting = tokio::spawn(async move {
        send_within(&router, Method::GET, path, "", Duration::from_hours(1)).await
    });
    if let Some(after) = after {
        tokio::time::sleep(after).await;
        server.end_streams_and_waits();
    }
    let answer = waiting.await.expect("the request's task");
    (answer, started.elapsed())
}

// New: a wait in progress at the shutdown is answered at once, as its own
// time limit would answer it.
#[tokio::test(start_paused = true)]
async fn given_a_wait_in_progress_when_waits_are_ended_then_it_is_408_wait_timeout_at_once() {
    let (answer, took) = wait_ended(Wait::Never, Some(Duration::from_secs(3))).await;

    let error = answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
    assert!(
        error["message"]
            .as_str()
            .expect("text")
            .contains("before the server shut down"),
        "{error}"
    );
    assert_eq!(took, Duration::from_secs(3));
}

// New: a wait that arrives after the shutdown is answered at once.
#[tokio::test(start_paused = true)]
async fn given_waits_ended_when_a_wait_arrives_then_it_is_408_wait_timeout_at_once() {
    let (answer, took) = wait_ended(Wait::Never, None).await;

    answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
    assert_eq!(took, Duration::ZERO);
}

// New: a store's wait that has already returned is answered as it
// returned, not as ended.
#[tokio::test(start_paused = true)]
async fn given_waits_ended_when_the_store_wait_returns_at_once_then_it_is_204() {
    let (answer, _) = wait_ended(Wait::Done, None).await;

    assert_eq!(answer.status, StatusCode::NO_CONTENT, "{}", answer.text());
}

// New: appends are not ended.
#[tokio::test]
async fn given_streams_and_waits_ended_when_a_quote_is_appended_then_it_is_200() {
    let store = Arc::new(MemoryStore::new());
    let server = Server::new(Arc::clone(&store));
    let router = server.clone().into_router();
    server.end_streams_and_waits();

    let answer = post(&router, "/v1/events", quote("q1", "12.50")).await;

    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    assert_eq!(answer.json()["seq"], 1);
}

// New: the server's clones share its shutdown; a server made by a `with_`
// method has its own.
#[tokio::test]
async fn given_a_clone_and_a_with_server_when_one_clone_ends_then_only_the_clones_streams_end() {
    let server = Server::new(started());
    let clone_router = server.clone().into_router();
    let other = server.clone().with_limits(RequestLimits::default());
    let other_router = other.into_router();
    let (_, mut cloned) = open_stream(&clone_router).await;
    let (_, mut own) = open_stream(&other_router).await;
    assert_eq!(
        next_frame(&mut cloned).await,
        Some(Ok("id: 0\n\n".to_owned()))
    );
    assert_eq!(next_frame(&mut own).await, Some(Ok("id: 0\n\n".to_owned())));

    server.clone().end_streams_and_waits();

    assert_fails(&mut cloned).await;
    let (status, mut later) = open_stream(&other_router).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        next_frame(&mut later).await,
        Some(Ok("id: 0\n\n".to_owned()))
    );
}

/// A caller resolver that refuses every caller once it is released.
struct HeldCaller(Arc<tokio::sync::Notify>);

impl crate::CallerResolver for HeldCaller {
    type Caller = String;
    type Error = NoCarrier;

    async fn resolve_caller(&self, _: &http::request::Parts) -> Result<String, NoCarrier> {
        self.0.notified().await;
        Err(NoCarrier)
    }
}

// New (cold review of 6de70d9, F1): a stream whose caller is still being
// resolved at the shutdown is refused 401 as before, not sent a 200.
#[tokio::test]
async fn given_a_stream_whose_caller_is_being_resolved_when_streams_are_ended_then_it_is_401() {
    let release = Arc::new(tokio::sync::Notify::new());
    let server = Server::new(started()).with_authorisation(
        HeldCaller(Arc::clone(&release)),
        OwnEvents::default(),
        OwnScope,
        FeedOrigin,
    );
    let router = server.clone().into_router();
    let opening = tokio::spawn(async move { open_stream(&router).await });
    tokio::time::sleep(Duration::from_millis(20)).await;

    server.end_streams_and_waits();
    // The request's task sees the shutdown before the resolver answers,
    // so a route that raced resolution against it would answer first
    // (slice T20; `reviews/H4/adversary.md` M2, M3 and M12).
    tokio::time::sleep(Duration::from_millis(20)).await;
    release.notify_one();

    let (status, _) = opening.await.expect("the request's task");
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

// New (adversary review of 269a6e3, M2): a wait whose caller is still
// being resolved at the shutdown is refused 401 as before, not 408.
#[tokio::test]
async fn given_a_wait_whose_caller_is_being_resolved_when_waits_are_ended_then_it_is_401() {
    let release = Arc::new(tokio::sync::Notify::new());
    let server = Server::new(started()).with_authorisation(
        HeldCaller(Arc::clone(&release)),
        OwnEvents::default(),
        OwnScope,
        FeedOrigin,
    );
    let router = server.clone().into_router();
    let path = "/v1/events/wait/1?timeout_ms=60000";
    let waiting = tokio::spawn(async move { open_as(&router, path, None).await });
    tokio::time::sleep(Duration::from_millis(20)).await;

    server.end_streams_and_waits();
    // The request's task sees the shutdown before the resolver answers,
    // so a route that raced resolution against it would answer first
    // (slice T20; `reviews/H4/adversary.md` M2, M3 and M12).
    tokio::time::sleep(Duration::from_millis(20)).await;
    release.notify_one();

    let (status, _) = waiting.await.expect("the request's task");
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

/// A read-scope resolver that refuses every carrier once it is released.
struct HeldScope(Arc<tokio::sync::Notify>);

impl gotoes_authorise::ReadScopeResolver<String> for HeldScope {
    type FilterMap = gotoes_authorise::NoFilterMap;
    type Error = Denied;

    async fn resolve_read_scope(&self, _: &String) -> Result<gotoes_authorise::ReadScope, Denied> {
        self.0.notified().await;
        Err(Denied("the carrier may not read quotes"))
    }
}

// New (adversary review of 269a6e3, M3): a stream whose read scope is
// still being resolved at the shutdown is refused 403 as before, not sent
// a 200.
#[tokio::test]
async fn given_a_stream_whose_read_scope_is_being_resolved_when_streams_are_ended_then_it_is_403() {
    let release = Arc::new(tokio::sync::Notify::new());
    let server = Server::new(started()).with_authorisation(
        Bearer,
        HeldScope(Arc::clone(&release)),
        OwnScope,
        FeedOrigin,
    );
    let router = server.clone().into_router();
    let opening = tokio::spawn(async move { open_as(&router, STREAM, Some("north")).await });
    tokio::time::sleep(Duration::from_millis(20)).await;

    server.end_streams_and_waits();
    // The request's task sees the shutdown before the resolver answers,
    // so a route that raced resolution against it would answer first
    // (slice T20; `reviews/H4/adversary.md` M2, M3 and M12).
    tokio::time::sleep(Duration::from_millis(20)).await;
    release.notify_one();

    let (status, _) = opening.await.expect("the request's task");
    assert_eq!(status, StatusCode::FORBIDDEN);
}

// New (slice T20; `reviews/T20/adversary.md` S6): a stream that arrives
// after the shutdown from a caller whose read scope is refused is answered
// 403 as before, not sent a 200.
#[tokio::test]
async fn given_streams_ended_when_a_stream_whose_read_scope_is_refused_arrives_then_it_is_403() {
    let server = Server::new(started()).with_authorisation(
        Bearer,
        Refusing("the carrier may not read quotes"),
        OwnScope,
        FeedOrigin,
    );
    let router = server.clone().into_router();
    server.end_streams_and_waits();

    let (status, _) = open_as(&router, STREAM, Some("north")).await;

    assert_eq!(status, StatusCode::FORBIDDEN);
}

// New (adversary review of 269a6e3, M10): a stream that arrives after the
// shutdown with a request the route refuses is answered 400 as before.
#[tokio::test]
async fn given_streams_ended_when_a_stream_with_a_refused_request_arrives_then_it_is_400() {
    let server = Server::new(started());
    let router = server.clone().into_router();
    server.end_streams_and_waits();

    let (not_json, _) = open_as(&router, "/v1/events/stream?query=not-json", None).await;
    let (no_query, _) = open_as(&router, "/v1/events/stream", None).await;

    assert_eq!(not_json, StatusCode::BAD_REQUEST);
    assert_eq!(no_query, StatusCode::BAD_REQUEST);
}

// New (adversary review of 269a6e3, M11): a second call leaves the
// streams and waits ended.
#[tokio::test(start_paused = true)]
async fn given_streams_and_waits_ended_twice_then_a_stream_and_a_wait_are_still_ended() {
    let server = Server::new(Arc::new(Reading::waiting(Wait::Never)));
    let router = server.clone().into_router();
    server.end_streams_and_waits();
    server.end_streams_and_waits();

    let (status, mut body) = open_stream(&router).await;
    assert_eq!(status, StatusCode::OK);
    assert_fails(&mut body).await;
    let path = "/v1/events/wait/1?timeout_ms=60000";
    let answer = send_within(&router, Method::GET, path, "", Duration::from_secs(1)).await;
    answer.error("wait_timeout", StatusCode::REQUEST_TIMEOUT);
}
