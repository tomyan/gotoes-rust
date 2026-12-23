//! `POST /v1/events/query` (`PROTOCOL.md` section 6): the request the
//! client writes for filters and options, and the response read line by
//! line as it arrives.

use std::time::Duration;

use futures_core::FusedStream;
use gotoes::{
    EventStore, Filter, QueryOptions, StoreError, StoreErrorKind, StreamPosition, StreamState,
};
use gotoes_client::{Error, QueryStream, Settings};
use gotoes_protocol::ErrorKind;
use http::StatusCode;
use serde_json::{Value, json};
use time::macros::datetime;

use crate::seq;
use crate::support::{
    Piece, Received, Server, Step, Within, event_object, event_object_of, next_item,
};

const NDJSON: (&str, &str) = ("content-type", "application/x-ndjson");

pub(crate) fn line(text: &str) -> Piece {
    Piece::Send(format!("{text}\n"))
}

fn event_line(seq: i64) -> Piece {
    line(&format!(r#"{{"event":{}}}"#, event_object(seq)))
}

/// The start line `{"start":{"after":0}}` (slice Q2), of a query without
/// `latest_n` from the first sequence.
pub(crate) fn start_line() -> Piece {
    line(r#"{"start":{"after":0}}"#)
}

/// A server that answers every query with the start line, then `pieces`,
/// as an NDJSON body.
pub(crate) async fn answering(pieces: Vec<Piece>) -> Server {
    let pieces = std::iter::once(start_line()).chain(pieces).collect();
    answering_lines(pieces).await
}

/// A server that answers every query with `pieces` alone as an NDJSON
/// body, its start line among them if it has one.
pub(crate) async fn answering_lines(pieces: Vec<Piece>) -> Server {
    Server::start(vec![Step::Stream(vec![NDJSON], pieces)]).await
}

pub(crate) async fn query(
    server: &Server,
    filters: Vec<Filter>,
    options: QueryOptions,
) -> QueryStream {
    server
        .client()
        .query_events(filters, options)
        .within()
        .await
}

/// Reads `stream` to its end or its first error.
async fn read_all(stream: &mut QueryStream) -> (Vec<i64>, Option<Error>) {
    let mut seqs = Vec::new();
    while let Some(item) = next_item(stream).await {
        match item {
            Ok(item) => seqs.push(item.event.metadata.seq.get()),
            Err(error) => return (seqs, Some(error)),
        }
    }
    (seqs, None)
}

/// Checks that `request` is section 6's query of the namespace `quotes`.
fn assert_query_of_namespace(request: &Received) {
    assert_eq!(
        (request.method.as_str(), request.target.as_str()),
        ("POST", "/v1/events/query")
    );
    assert_eq!(request.headers["content-type"], "application/json");
    let body: Value = serde_json::from_slice(&request.body).expect("JSON");
    assert_eq!(
        body,
        json!({"filters": [{"namespace": "quotes"}], "options": {}})
    );
}

// Go: TestClient_QueryEvents (internal/eventclient/client_test.go), with
// the response of section 6 from a test server.
#[tokio::test(start_paused = true)]
async fn given_three_events_of_a_namespace_then_they_are_read_in_order_with_their_fields() {
    // As Go's test, each event is of its own aggregate.
    let lines = (1..=3).map(|seq| {
        let object = event_object_of(seq, &format!("delivery-{seq}"));
        line(&format!(r#"{{"event":{object}}}"#))
    });
    let server = answering(lines.chain([line(r#"{"done":true}"#)]).collect()).await;
    let filters = vec![Filter::default().with_namespace("quotes")];
    let mut stream = query(&server, filters, QueryOptions::default()).await;
    assert_eq!(
        format!("{stream:?}"),
        "QueryStream { reads: \"a historical response\", reading: false, failed: false, ended: false }"
    );

    for expected in 1..=3 {
        let item = next_item(&mut stream)
            .await
            .expect("an item")
            .expect("an event");
        let metadata = &item.event.metadata;
        assert_eq!(metadata.seq, seq(expected));
        assert_eq!(metadata.namespace, "quotes");
        assert_eq!(metadata.aggregate_type, "delivery");
        assert_eq!(metadata.aggregate_id, format!("delivery-{expected}"));
        assert_eq!(metadata.schema_type, "quote_received_v1");
        assert_eq!(metadata.created, datetime!(2026-11-29 10:15:30 UTC));
        assert_eq!(
            item.event.data.get(),
            format!(r#"{{"price":"{expected}.00"}}"#)
        );
        let position = StreamPosition::default().with_seq(seq(expected));
        assert_eq!(item.state, StreamState::default().with_position(position));
    }
    assert!(!stream.is_terminated());
    assert!(next_item(&mut stream).await.is_none());
    assert!(stream.is_terminated());
    assert!(format!("{stream:?}").ends_with("failed: false, ended: true }"));
    assert!(next_item(&mut stream).await.is_none());

    assert_query_of_namespace(&server.only());
}

/// Reads `stream` to its end, which comes after the events `seqs`.
async fn assert_read(stream: &mut QueryStream, seqs: &[i64]) {
    let (read, error) = read_all(stream).await;
    assert!(error.is_none(), "{error:?}");
    assert_eq!(read, seqs);
}

#[tokio::test(start_paused = true)]
async fn given_lines_with_fields_twice_or_undefined_and_blank_lines_then_they_are_read_leniently() {
    let twice = format!(
        r#"{{"event":{},"event":{},"shard":3}}"#,
        event_object(5),
        event_object(6)
    );
    let server = answering(vec![
        line(""),
        line(&twice),
        line("   "),
        line(r#"{"done":false,"done":true,"links":{}}"#),
    ])
    .await;
    let mut stream = query(&server, Vec::new(), QueryOptions::default()).await;
    assert_read(&mut stream, &[6]).await;
}

#[tokio::test(start_paused = true)]
async fn given_a_last_line_without_a_line_feed_then_it_is_read_as_a_line() {
    let server = answering(vec![event_line(1), send_text(r#"{"done":true}"#)]).await;
    let mut stream = query(&server, Vec::new(), QueryOptions::default()).await;
    assert_read(&mut stream, &[1]).await;

    let event = format!(r#"{{"event":{}}}"#, event_object(2));
    let (seqs, error) = ends_with(vec![send_text(&event)]).await;
    assert_eq!(seqs, [2]);
    assert!(error.to_string().ends_with("it was cut off"), "{error}");
}

fn send_text(text: &str) -> Piece {
    Piece::Send(text.to_owned())
}

#[tokio::test(start_paused = true)]
async fn given_a_line_with_an_event_and_the_end_then_it_is_read_as_the_event() {
    let both = format!(r#"{{"done":true,"event":{}}}"#, event_object(4));
    let server = answering(vec![line(&both), line(r#"{"done":true}"#)]).await;
    let mut stream = query(&server, Vec::new(), QueryOptions::default()).await;
    assert_read(&mut stream, &[4]).await;
}

/// The error a response of `pieces` gives after the events it reads, and
/// that the stream yields it again rather than end. The client makes no
/// attempt after the first (a retry deadline of zero), so a response cut
/// off is not resumed (founder decision 87; `resume.rs` tests the resume).
async fn ends_with(pieces: Vec<Piece>) -> (Vec<i64>, Error) {
    let server = answering(pieces).await;
    let settings = Settings::default().with_retry_deadline(Duration::ZERO);
    let mut stream = server
        .client()
        .with_settings(settings)
        .query_events(Vec::new(), QueryOptions::default())
        .within()
        .await;
    let (seqs, error) = read_all(&mut stream).await;
    let error = error.expect("an error");
    let again = next_item(&mut stream)
        .await
        .expect("the error again")
        .expect_err("an error");
    assert_eq!(again.to_string(), error.to_string());
    assert!(!stream.is_terminated());
    assert_eq!(server.received().len(), 1);
    (seqs, error)
}

#[tokio::test(start_paused = true)]
async fn given_an_error_line_then_it_is_a_refusal_with_the_status_received() {
    let (seqs, error) = ends_with(vec![
        event_line(1),
        line(r#"{"error":{"kind":"store_closed","message":"store closed"}}"#),
        event_line(2),
    ])
    .await;
    assert_eq!(seqs, [1]);
    assert_eq!(error.kind(), StoreErrorKind::StoreClosed);
    let Error::Refused(refusal) = &error else {
        panic!("not a refusal: {error:?}")
    };
    assert_eq!(refusal.status(), StatusCode::OK);
    assert_eq!(refusal.body().kind, ErrorKind::StoreClosed);
}

#[tokio::test(start_paused = true)]
async fn given_an_error_line_of_a_kind_the_client_does_not_know_then_it_keeps_its_text() {
    let (_, error) = ends_with(vec![line(
        r#"{"error":{"kind":"quota_exhausted","message":"no more quotes today"}}"#,
    )])
    .await;
    let Error::Refused(refusal) = &error else {
        panic!("not a refusal: {error:?}")
    };
    assert_eq!(refusal.status(), StatusCode::OK);
    assert_eq!(refusal.body().kind.name(), "quota_exhausted");
    assert_eq!(error.kind(), StoreErrorKind::Other);
}

#[tokio::test(start_paused = true)]
async fn given_a_response_that_ends_without_a_last_line_then_it_is_cut_off() {
    let (seqs, error) = ends_with(vec![event_line(1), event_line(2)]).await;
    assert_eq!(seqs, [1, 2]);
    assert!(matches!(error, Error::Response(_)), "{error:?}");
    assert_eq!(
        error.to_string(),
        "unexpected response to POST /v1/events/query with status 200 OK: the response ended without a last line: it was cut off"
    );
}

#[tokio::test(start_paused = true)]
async fn given_a_response_that_breaks_then_it_is_a_transport_error() {
    let (seqs, error) = ends_with(vec![event_line(1), Piece::Break]).await;
    assert_eq!(seqs, [1]);
    assert!(
        matches!(&error, Error::Transport(transport) if !transport.is_timeout()),
        "{error:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn given_lines_that_are_not_of_section_6_then_each_is_a_response_error() {
    let table = [
        r#"{"done":false}"#,
        r#"{"stats":{}}"#,
        "[1]",
        r#"{"done":null}"#,
        r#"{"done":"true"}"#,
        r#"{"done":1}"#,
        r#"{"event":{"metadata":{"seq":0}}}"#,
        r#"{"error":{"kind":"store_closed"}}"#,
        r#"{"event":7"#,
    ];
    for text in table {
        let (seqs, error) = ends_with(vec![event_line(1), line(text)]).await;
        assert_eq!(seqs, [1], "{text}");
        let Error::Response(response) = &error else {
            panic!("{text}: not a response error: {error:?}")
        };
        assert_eq!(response.body(), text.as_bytes(), "{text}");
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_line_longer_than_the_client_reads_then_it_is_a_response_error() {
    let long = format!(r#"{{"event":{}}}"#, event_object(1));
    let limit = long.len();
    for (bound, read) in [(limit, true), (limit - 1, false)] {
        let server = answering(vec![line(&long), line(r#"{"done":true}"#)]).await;
        let client = server.client().with_settings(
            Settings::default()
                .with_retry_deadline(Duration::from_millis(500))
                .with_max_response_bytes(bound),
        );
        let mut stream = client
            .query_events(Vec::new(), QueryOptions::default())
            .within()
            .await;
        let (seqs, error) = read_all(&mut stream).await;
        assert_eq!(seqs.len(), usize::from(read), "{bound}");
        assert_eq!(error.is_some(), !read, "{bound}: {error:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_body_quiet_for_the_request_timeout_then_it_is_a_timeout() {
    let server = answering(vec![event_line(1), Piece::Hold]).await;
    // No attempt after the first, so the quiet body is not resumed
    // (founder decision 87; `resume.rs` tests the resume).
    let settings = Settings::default()
        .with_retry_deadline(Duration::ZERO)
        .with_request_timeout(Duration::from_millis(200));
    let client = server.client().with_settings(settings);
    let mut stream = client
        .query_events(Vec::new(), QueryOptions::default())
        .within()
        .await;
    let (seqs, error) = read_all(&mut stream).await;
    assert_eq!(seqs, [1]);
    assert!(
        matches!(&error, Some(Error::Transport(transport)) if transport.is_timeout()),
        "{error:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn given_events_sent_one_at_a_time_then_each_is_yielded_before_the_next_arrives() {
    let server = answering(vec![
        event_line(1),
        Piece::Pause(Duration::from_secs(3)),
        line(r#"{"done":true}"#),
    ])
    .await;
    let mut stream = query(&server, Vec::new(), QueryOptions::default()).await;
    let first = gotoes_testkit::next_within(&mut stream, Duration::from_secs(1)).await;
    assert_eq!(
        first
            .expect("an item")
            .expect("an event")
            .event
            .metadata
            .seq,
        seq(1)
    );
}

#[tokio::test(start_paused = true)]
async fn given_a_refused_query_then_the_refusal_is_the_streams_item() {
    let server = Server::start(vec![Step::Reply(
        StatusCode::BAD_REQUEST,
        r#"{"error":{"kind":"invalid_query_options","message":"only one start selector may be set"}}"#,
    )])
    .await;
    let mut stream = query(&server, Vec::new(), QueryOptions::default()).await;
    let error = next_item(&mut stream)
        .await
        .expect("an item")
        .expect_err("refused");
    assert_eq!(
        format!("{stream:?}"),
        "QueryStream { reads: \"no response: the query was refused or not sent\", reading: false, failed: true, ended: false }"
    );
    assert!(format!("{stream:?}").ends_with("failed: true, ended: false }"));
    let Error::Refused(refusal) = &error else {
        panic!("not a refusal: {error:?}")
    };
    assert_eq!(refusal.status(), StatusCode::BAD_REQUEST);
    assert_eq!(refusal.body().kind, ErrorKind::InvalidQueryOptions);
    assert!(next_item(&mut stream).await.expect("again").is_err());
}

#[tokio::test(start_paused = true)]
async fn given_a_200_that_is_not_ndjson_then_it_is_a_response_error() {
    for headers in [
        vec![("content-type", "application/json")],
        vec![("content-type", "application/x-ndjson2")],
        vec![("content-type", "text/application/x-ndjson")],
        Vec::new(),
    ] {
        let server = Server::start(vec![Step::Stream(
            headers,
            vec![start_line(), line(r#"{"done":true}"#)],
        )])
        .await;
        let mut stream = query(&server, Vec::new(), QueryOptions::default()).await;
        let error = next_item(&mut stream)
            .await
            .expect("an item")
            .expect_err("not NDJSON");
        assert_eq!(
            error.to_string(),
            "unexpected response to POST /v1/events/query with status 200 OK: the Content-Type is not application/x-ndjson"
        );
    }
    let server = Server::start(vec![Step::Stream(
        vec![("content-type", "Application/X-NDJSON; charset=utf-8")],
        vec![start_line(), line(r#"{"done":true}"#)],
    )])
    .await;
    let mut stream = query(&server, Vec::new(), QueryOptions::default()).await;
    assert!(next_item(&mut stream).await.is_none());
}

#[tokio::test(start_paused = true)]
async fn given_a_query_unanswered_once_then_it_is_sent_again() {
    let server = Server::start(vec![
        Step::Hang,
        Step::Stream(
            vec![NDJSON],
            vec![start_line(), event_line(9), line(r#"{"done":true}"#)],
        ),
    ])
    .await;
    let mut stream = query(&server, Vec::new(), QueryOptions::default()).await;
    assert_read(&mut stream, &[9]).await;
    assert_eq!(server.received().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn given_a_body_whose_pieces_together_take_longer_than_the_request_timeout_then_it_is_read() {
    let mut pieces = Vec::new();
    for seq in 1..=5 {
        pieces.push(Piece::Pause(Duration::from_millis(100)));
        pieces.push(event_line(seq));
    }
    pieces.push(line(r#"{"done":true}"#));
    let server = answering(pieces).await;
    let settings = server
        .client()
        .settings()
        .with_request_timeout(Duration::from_millis(250));
    let client = server.client().with_settings(settings);
    let mut stream = client
        .query_events(Vec::new(), QueryOptions::default())
        .within()
        .await;
    assert_read(&mut stream, &[1, 2, 3, 4, 5]).await;
}

// The adversary's round-2 survivor n07 (reviews/T14/adversary.md): the
// body of a refusal is read within the request timeout, as a body of
// events is.
#[tokio::test(start_paused = true)]
async fn given_a_refusal_whose_body_stops_partway_then_it_is_a_timeout_one_request_timeout_after_the_request()
 {
    let server = Server::start(vec![Step::Stalled(
        StatusCode::SERVICE_UNAVAILABLE,
        r#"{"error":{"kind":"store_not_started","message":"starting"}}"#,
    )])
    .await;
    let settings = Settings::default()
        .with_request_timeout(Duration::from_millis(150))
        .with_retry_deadline(Duration::ZERO);
    let client = server.client().with_settings(settings);
    let mut stream = client
        .query_events(Vec::new(), QueryOptions::default())
        .within()
        .await;
    let error = next_item(&mut stream)
        .await
        .expect("an item")
        .expect_err("stalled");
    let returned = tokio::time::Instant::now();
    assert!(
        matches!(&error, Error::Transport(transport) if transport.is_timeout()),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "no answer to POST /v1/events/query within 150ms"
    );
    assert_eq!(returned - server.only().at, Duration::from_millis(150));
}
