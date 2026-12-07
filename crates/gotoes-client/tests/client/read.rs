//! `GET /v1/events/{seq}` and `GET /v1/events/wait/{seq}` (`PROTOCOL.md`
//! section 9), and the event object of section 8 read as section 2 says a
//! response is read.

use std::time::Duration;

use gotoes::EventStore;
use gotoes::{Origin, StoreError, StoreErrorKind};
use gotoes_client::{Error, Settings};
use gotoes_protocol::ErrorKind;
use http::StatusCode;
use time::macros::datetime;

use crate::seq;
use crate::support::{Server, Step};

/// Section 8's example, at sequence 12346, with its data written with
/// spaces.
const EVENT: &str = r#"{"metadata":{"seq":12346,"id":"01JDX3","owner":"team:demo","created":"2026-11-29T10:15:30.123456789Z","schema_type":"quote_received_v1","aggregate_type":"delivery","aggregate_id":"delivery-1","namespace":"quotes","erasure":{"expires_at":"2027-02-27T00:00:00Z"},"origin":{"actor":"user:42","agent":"cli/1.2"}},"data":{ "carrier" : "acme" }}"#;

async fn read(body: &'static str) -> (Result<gotoes::Event, Error>, Server) {
    let server = Server::start(vec![Step::Reply(StatusCode::OK, body)]).await;
    let result = server.client().event_by_seq(seq(12346)).await;
    (result, server)
}

#[tokio::test(start_paused = true)]
async fn given_an_event_then_it_is_read_with_its_data_as_the_bytes_sent() {
    let (event, server) = read(EVENT).await;
    let event = event.expect("an event");

    let request = server.only();
    assert_eq!(
        (request.method.as_str(), request.target.as_str()),
        ("GET", "/v1/events/12346")
    );
    assert!(request.body.is_empty());
    let metadata = &event.metadata;
    assert_eq!(metadata.seq, seq(12346));
    assert_eq!(
        (
            metadata.id.as_str(),
            metadata.owner.as_str(),
            metadata.namespace.as_str()
        ),
        ("01JDX3", "team:demo", "quotes")
    );
    assert_eq!(
        metadata.created,
        datetime!(2026-11-29 10:15:30.123456789 UTC)
    );
    assert_eq!(
        metadata.origin,
        Origin::new("user:42").with_agent("cli/1.2")
    );
    assert_eq!(event.data.get(), r#"{ "carrier" : "acme" }"#);
}

#[tokio::test(start_paused = true)]
async fn given_fields_written_twice_then_each_is_read_as_its_last_value() {
    let body = r#"{"data":{"carrier":"first"},"metadata":{"seq":1,"id":"first","owner":"o","created":"2026-11-29T10:15:30Z","schema_type":"quote_received_v1","aggregate_type":"delivery","aggregate_id":"delivery-1","namespace":"quotes","origin":{"actor":"first","actor":"user:42"}},"metadata":{"seq":12346,"seq":12346,"id":"01JDX3","id":"last","owner":"o","created":"2026-11-29T10:15:30Z","schema_type":"quote_received_v1","aggregate_type":"delivery","aggregate_id":"delivery-1","namespace":"quotes","origin":{"actor":"first","actor":"user:42"}},"data":{"carrier":"last"},"extra":1,"extra":2}"#;
    let (event, _) = read(body).await;
    let event = event.expect("an event");
    assert_eq!(event.metadata.id, "last");
    assert_eq!(event.metadata.origin.actor, "user:42");
    assert_eq!(event.data.get(), r#"{"carrier":"last"}"#);
}

#[tokio::test(start_paused = true)]
async fn given_fields_the_protocol_does_not_define_then_they_are_ignored() {
    let body = r#"{"metadata":{"seq":12346,"id":"01JDX3","owner":"o","created":"2026-11-29T10:15:30Z","schema_type":"s","aggregate_type":"a","aggregate_id":"b","namespace":"n","origin":{"actor":""},"shard":3},"data":7,"links":{}}"#;
    let (event, _) = read(body).await;
    assert_eq!(event.expect("an event").data.get(), "7");
}

/// Event objects section 2 refuses, each at sequence 12346 unless it is
/// the sequence that is wrong.
const REFUSED: &[&str] = &[
    r#"{"metadata":{"seq":9007199254740992,"id":"x","owner":"o","created":"2026-11-29T10:15:30Z","schema_type":"s","aggregate_type":"a","aggregate_id":"b","namespace":"n","origin":{"actor":""}},"data":1}"#,
    r#"{"metadata":{"seq":12346.0,"id":"x","owner":"o","created":"2026-11-29T10:15:30Z","schema_type":"s","aggregate_type":"a","aggregate_id":"b","namespace":"n","origin":{"actor":""}},"data":1}"#,
    r#"{"metadata":{"seq":1.2346e4,"id":"x","owner":"o","created":"2026-11-29T10:15:30Z","schema_type":"s","aggregate_type":"a","aggregate_id":"b","namespace":"n","origin":{"actor":""}},"data":1}"#,
    r#"{"metadata":{"seq":-0,"id":"x","owner":"o","created":"2026-11-29T10:15:30Z","schema_type":"s","aggregate_type":"a","aggregate_id":"b","namespace":"n","origin":{"actor":""}},"data":1}"#,
    r#"{"metadata":{"seq":0,"id":"x","owner":"o","created":"2026-11-29T10:15:30Z","schema_type":"s","aggregate_type":"a","aggregate_id":"b","namespace":"n","origin":{"actor":""}},"data":1}"#,
    r#"{"metadata":{"seq":12346,"id":"x","owner":"o","created":"2026-11-29T10:15:30Z","schema_type":"s","aggregate_type":"a","aggregate_id":"b","namespace":"n","origin":{"actor":""}}}"#,
    r#"{"data":1}"#,
    r#"{"metadata":null,"data":1}"#,
    "[]",
    "",
];

#[tokio::test(start_paused = true)]
async fn given_an_event_object_section_2_refuses_then_it_is_a_response_error() {
    for &body in REFUSED {
        let (result, _) = read(body).await;
        let error = result.expect_err(body);
        let Error::Response(response) = &error else {
            panic!("{body}: not a response error: {error:?}")
        };
        assert_eq!(response.status(), StatusCode::OK, "{body}");
        assert!(
            error
                .to_string()
                .starts_with("unexpected response to GET /v1/events/12346 with status 200 OK: "),
            "{error}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn given_the_largest_sequence_then_the_event_is_read() {
    let server = Server::start(vec![Step::Reply(
        StatusCode::OK,
        r#"{"metadata":{"seq":9007199254740991,"id":"x","owner":"o","created":"2026-11-29T10:15:30Z","schema_type":"s","aggregate_type":"a","aggregate_id":"b","namespace":"n","origin":{"actor":""}},"data":1}"#,
    )])
    .await;
    let largest = seq(9_007_199_254_740_991);
    let event = server
        .client()
        .event_by_seq(largest)
        .await
        .expect("an event");
    assert_eq!(event.metadata.seq, largest);
}

#[tokio::test(start_paused = true)]
async fn given_an_event_of_another_sequence_then_it_is_a_response_error() {
    let server = Server::start(vec![Step::Reply(StatusCode::OK, EVENT)]).await;
    let error = server
        .client()
        .event_by_seq(seq(12345))
        .await
        .expect_err("another sequence");
    assert!(matches!(error, Error::Response(_)), "{error:?}");
    assert_eq!(
        error.to_string(),
        "unexpected response to GET /v1/events/12345 with status 200 OK: the event's sequence is 12346"
    );
}

/// An event below the sequence asked for is not the event asked for
/// either (`TIDY.md`, "2026-12-05, slice K1", item 10, survivor C2).
#[tokio::test(start_paused = true)]
async fn given_an_event_below_the_sequence_asked_for_then_it_is_a_response_error() {
    let server = Server::start(vec![Step::Reply(StatusCode::OK, EVENT)]).await;
    let error = server
        .client()
        .event_by_seq(seq(12347))
        .await
        .expect_err("a lower sequence");
    assert!(matches!(error, Error::Response(_)), "{error:?}");
    assert_eq!(
        error.to_string(),
        "unexpected response to GET /v1/events/12347 with status 200 OK: the event's sequence is 12346"
    );
}

#[tokio::test(start_paused = true)]
async fn given_no_visible_event_then_it_is_event_not_found_with_the_sequence_asked_for() {
    let server = Server::start(vec![Step::Reply(
        StatusCode::NOT_FOUND,
        r#"{"error":{"kind":"event_not_found","message":"no event","sequence":12346}}"#,
    )])
    .await;
    let error = server
        .client()
        .event_by_seq(seq(12346))
        .await
        .expect_err("not found");
    assert_eq!(error.kind(), StoreErrorKind::EventNotFound);
    let Error::Refused(refusal) = error else {
        panic!("not a refusal")
    };
    assert_eq!(
        refusal.body().kind,
        ErrorKind::EventNotFound { sequence: 12346 }
    );
}

// Go: TestClient_WaitForSequence (internal/eventclient/client_test.go): a
// visible sequence is waited for, and a wait the server does not answer
// 204 is an error.
#[tokio::test(start_paused = true)]
async fn given_a_visible_sequence_then_the_wait_returns_and_otherwise_it_is_an_error() {
    let server = Server::start(vec![
        Step::Reply(StatusCode::NO_CONTENT, ""),
        Step::Reply(
            StatusCode::REQUEST_TIMEOUT,
            r#"{"error":{"kind":"wait_timeout","message":"sequence 13345 not visible within 5000ms"}}"#,
        ),
    ])
    .await;
    let client = server.client();

    client.wait_for_sequence(seq(12345)).await.expect("visible");
    let error = client
        .wait_for_sequence(seq(13345))
        .await
        .expect_err("not visible");

    assert_eq!(error.kind(), StoreErrorKind::WaitTimeout);
    let Error::Refused(refusal) = error else {
        panic!("not a refusal")
    };
    assert_eq!(refusal.body().kind, ErrorKind::WaitTimeout);
    let targets: Vec<_> = server
        .received()
        .into_iter()
        .map(|r| (r.method, r.target))
        .collect();
    assert_eq!(
        targets,
        [
            (
                "GET".to_owned(),
                "/v1/events/wait/12345?timeout_ms=5000".to_owned()
            ),
            (
                "GET".to_owned(),
                "/v1/events/wait/13345?timeout_ms=5000".to_owned()
            ),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn given_a_wait_timeout_then_it_is_sent_in_whole_milliseconds() {
    let server = Server::start(vec![Step::Reply(StatusCode::NO_CONTENT, "")]).await;
    for wait in [
        Duration::from_micros(1_500_900),
        Duration::ZERO,
        Duration::from_mins(1),
        Duration::from_millis(u64::MAX),
        Duration::MAX,
    ] {
        let settings = Settings::default().with_wait_timeout(wait);
        server
            .client()
            .with_settings(settings)
            .wait_for_sequence(seq(7))
            .await
            .expect("visible");
    }
    let targets: Vec<_> = server.received().into_iter().map(|r| r.target).collect();
    assert_eq!(
        targets,
        [
            "/v1/events/wait/7?timeout_ms=1500",
            "/v1/events/wait/7?timeout_ms=0",
            "/v1/events/wait/7?timeout_ms=60000",
            "/v1/events/wait/7?timeout_ms=9223372036854775807",
            "/v1/events/wait/7?timeout_ms=9223372036854775807",
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn given_a_wait_answered_200_then_it_is_a_response_error() {
    let server = Server::start(vec![Step::Reply(StatusCode::OK, "")]).await;
    let error = server
        .client()
        .wait_for_sequence(seq(7))
        .await
        .expect_err("200");
    assert_eq!(
        error.to_string(),
        "unexpected response to GET /v1/events/wait/7 with status 200 OK: the route answers with 204 No Content"
    );
}

#[tokio::test(start_paused = true)]
async fn given_a_wait_then_the_attempt_has_the_wait_beyond_the_request_timeout() {
    // After the wait of 400 ms and within the wait and the request timeout
    // together, 550 ms (the adversary's round-2 survivor n11,
    // reviews/T14/adversary.md: not the larger of the two).
    let late = Step::Late(Duration::from_millis(500), StatusCode::NO_CONTENT, "");
    let server = Server::start(vec![late]).await;
    let settings = Settings::default()
        .with_request_timeout(Duration::from_millis(150))
        .with_retry_deadline(Duration::ZERO);

    let waited = server
        .client()
        .with_settings(settings.with_wait_timeout(Duration::from_millis(400)));
    waited
        .wait_for_sequence(seq(7))
        .await
        .expect("answered within 550 ms");

    let checked = server
        .client()
        .with_settings(settings.with_wait_timeout(Duration::ZERO));
    let error = checked
        .wait_for_sequence(seq(7))
        .await
        .expect_err("not within 150 ms");
    let Error::Transport(transport) = &error else {
        panic!("not a transport error: {error:?}")
    };
    assert!(transport.is_timeout());
    assert_eq!(
        error.to_string(),
        "no answer to GET /v1/events/wait/7 within 150ms"
    );
}

// The adversary's round-2 survivor n12 (reviews/T14/adversary.md): the
// wait is added to the request timeout once.
#[tokio::test(start_paused = true)]
async fn given_a_wait_not_answered_within_it_and_the_request_timeout_then_it_is_a_timeout_at_their_sum()
 {
    let late = Step::Late(Duration::from_secs(2), StatusCode::NO_CONTENT, "");
    let server = Server::start(vec![late]).await;
    let settings = Settings::default()
        .with_request_timeout(Duration::from_millis(150))
        .with_retry_deadline(Duration::ZERO)
        .with_wait_timeout(Duration::from_millis(400));

    let error = server
        .client()
        .with_settings(settings)
        .wait_for_sequence(seq(7))
        .await
        .expect_err("not within 550 ms");
    let returned = tokio::time::Instant::now();

    let Error::Transport(transport) = &error else {
        panic!("not a transport error: {error:?}")
    };
    assert!(transport.is_timeout());
    assert_eq!(
        error.to_string(),
        "no answer to GET /v1/events/wait/7 within 550ms"
    );
    assert_eq!(returned - server.only().at, Duration::from_millis(550));
}
