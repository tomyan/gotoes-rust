//! `GET /v1/events/stream` (`PROTOCOL.md` section 7): error responses to
//! opening a live stream and to its reconnects. Every test's server has a
//! fixed list of answers, so a client that reconnects without end gets
//! the last one again and is stopped by the test's deadline.

use gotoes::StoreErrorKind;
use gotoes::{EventStore, StoreError};
use gotoes_client::Error;
use http::StatusCode;

use crate::live::{connection, event, open, read_to_end, read_to_error, send, start, stream_end};
use crate::support::{Server, Step, Within};

const INTERNAL: &str = r#"{"error":{"kind":"internal","message":"restarting"}}"#;
const FORBIDDEN: &str = r#"{"error":{"kind":"forbidden","message":"no read grant"}}"#;

#[tokio::test(start_paused = true)]
async fn given_a_reconnect_answered_5xx_then_the_client_reconnects_again() {
    let server = Server::start(vec![
        connection(vec![start(0), event(1)]),
        Step::Reply(StatusCode::INTERNAL_SERVER_ERROR, INTERNAL),
        Step::Hang,
        connection(vec![start(1), event(2), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [1, 2]);
    assert_eq!(server.received().len(), 4);
}

#[tokio::test(start_paused = true)]
async fn given_a_reconnect_answered_with_an_error_that_is_not_5xx_then_the_stream_stops_at_it() {
    let server = Server::start(vec![
        connection(vec![start(0), event(1)]),
        Step::Reply(StatusCode::FORBIDDEN, FORBIDDEN),
        connection(vec![start(1), event(2)]),
    ])
    .await;
    let mut stream = open(&server).await;
    let error = read_to_error(&mut stream, &[1]).await;
    assert_eq!(error.kind(), StoreErrorKind::Other);
    let Error::Refused(refusal) = &error else {
        panic!("not a refusal: {error:?}")
    };
    assert_eq!(refusal.status(), StatusCode::FORBIDDEN);
    assert_eq!(server.received().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn given_a_reconnect_answered_400_then_it_is_the_refusal_it_holds() {
    let server = Server::start(vec![
        connection(vec![start(0), event(1)]),
        Step::Reply(
            StatusCode::BAD_REQUEST,
            r#"{"error":{"kind":"invalid_request","message":"Last-Event-ID is not a sequence"}}"#,
        ),
    ])
    .await;
    let mut stream = open(&server).await;
    let error = read_to_error(&mut stream, &[1]).await;
    let Error::Refused(refusal) = &error else {
        panic!("not a refusal: {error:?}")
    };
    assert_eq!(refusal.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        refusal.body().kind,
        gotoes_protocol::ErrorKind::InvalidRequest
    );
}

#[tokio::test(start_paused = true)]
async fn given_a_reconnect_answered_with_another_response_then_the_stream_stops_at_it() {
    for step in [
        Step::Reply(StatusCode::NO_CONTENT, ""),
        Step::Stream(vec![("content-type", "application/json")], vec![start(1)]),
        Step::Stream(vec![("content-type", "text/event-streams")], vec![start(1)]),
        Step::Stream(
            vec![("content-type", "x/text/event-stream")],
            vec![start(1)],
        ),
    ] {
        let server = Server::start(vec![connection(vec![start(0), event(1)]), step]).await;
        let mut stream = open(&server).await;
        let error = read_to_error(&mut stream, &[1]).await;
        assert!(matches!(error, Error::Response(_)), "{error:?}");
        assert!(error.to_string().contains("text/event-stream"), "{error}");
        assert_eq!(server.received().len(), 2);
    }
}

#[tokio::test(start_paused = true)]
async fn given_an_open_answered_with_an_error_that_is_not_5xx_then_it_is_the_streams_item() {
    let server = Server::start(vec![Step::Reply(StatusCode::FORBIDDEN, FORBIDDEN)]).await;
    let mut stream = open(&server).await;
    let error = read_to_error(&mut stream, &[]).await;
    assert!(matches!(error, Error::Refused(_)), "{error:?}");
    assert_eq!(server.received().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn given_an_open_interrupted_then_it_is_made_again_until_the_retry_deadline() {
    let server = Server::start(vec![
        Step::Reply(StatusCode::SERVICE_UNAVAILABLE, INTERNAL),
        connection(vec![send(": heartbeat\n\n")]),
        connection(vec![start(0), event(1), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [1]);
    assert_eq!(server.received().len(), 3);

    let server = Server::start(vec![Step::Reply(StatusCode::SERVICE_UNAVAILABLE, INTERNAL)]).await;
    let mut stream = open(&server).await;
    let error = read_to_error(&mut stream, &[]).await;
    assert!(matches!(error, Error::Refused(_)), "{error:?}");
    // The test client's retry deadline of 500 ms allows attempts at about
    // 0, 100 and 300 ms (support::Server::client).
    assert_eq!(server.received().len(), 3);
}

/// A 403 whose body is longer than the 500 bytes the next tests read.
const LONG_FORBIDDEN: &str = r#"{"error":{"kind":"forbidden","message":"no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; no read grant; "}}"#;

/// The test client, reading at most 500 bytes of a body.
fn short_reading(server: &Server) -> gotoes_client::Client {
    let settings = *server.client().settings();
    server
        .client()
        .with_settings(settings.with_max_response_bytes(500))
}

#[tokio::test(start_paused = true)]
async fn given_an_error_response_not_5xx_whose_body_is_not_read_then_it_is_not_made_again() {
    let server = Server::start(vec![
        connection(vec![start(0), event(1)]),
        Step::Reply(StatusCode::FORBIDDEN, LONG_FORBIDDEN),
        connection(vec![start(1), event(2), stream_end()]),
    ])
    .await;
    let client = short_reading(&server);
    let mut stream = client
        .query_events(Vec::new(), crate::live::live())
        .within()
        .await;
    let error = read_to_error(&mut stream, &[1]).await;
    assert!(matches!(error, Error::Response(_)), "{error:?}");
    assert_eq!(server.received().len(), 2);

    let server = Server::start(vec![Step::Reply(StatusCode::FORBIDDEN, LONG_FORBIDDEN)]).await;
    let client = short_reading(&server);
    let mut stream = client
        .query_events(Vec::new(), crate::live::live())
        .within()
        .await;
    let error = read_to_error(&mut stream, &[]).await;
    assert!(matches!(error, Error::Response(_)), "{error:?}");
    assert_eq!(server.received().len(), 1);
}

/// A 503 whose body is longer than the 500 bytes the next test reads.
const LONG_UNAVAILABLE: &str = concat!(
    r#"{"error":{"kind":"store_not_started","message":""#,
    "starting; starting; starting; starting; starting; starting; starting; starting; ",
    "starting; starting; starting; starting; starting; starting; starting; starting; ",
    "starting; starting; starting; starting; starting; starting; starting; starting; ",
    "starting; starting; starting; starting; starting; starting; starting; starting; ",
    "starting; starting; starting; starting; starting; starting; starting; starting; ",
    "starting; starting; starting; starting; starting; starting; starting; starting; ",
    "starting; starting; starting; starting; starting; starting; starting; starting; ",
    r#""}}"#
);

// The adversary's round-2 survivor n03 (reviews/K2/adversary.md): a 5xx is
// made again whether or not its body can be read.
#[tokio::test(start_paused = true)]
async fn given_a_5xx_whose_body_is_not_read_then_it_is_made_again() {
    let server = Server::start(vec![
        connection(vec![start(0), event(1)]),
        Step::Reply(StatusCode::SERVICE_UNAVAILABLE, LONG_UNAVAILABLE),
        connection(vec![start(1), event(2), stream_end()]),
    ])
    .await;
    let client = short_reading(&server);
    let mut stream = client
        .query_events(Vec::new(), crate::live::live())
        .within()
        .await;
    assert_eq!(read_to_end(&mut stream).await, [1, 2]);
    assert_eq!(server.received().len(), 3);

    let server = Server::start(vec![
        Step::Reply(StatusCode::SERVICE_UNAVAILABLE, LONG_UNAVAILABLE),
        connection(vec![start(0), event(1), stream_end()]),
    ])
    .await;
    let client = short_reading(&server);
    let mut stream = client
        .query_events(Vec::new(), crate::live::live())
        .within()
        .await;
    assert_eq!(read_to_end(&mut stream).await, [1]);
    assert_eq!(server.received().len(), 2);
}
