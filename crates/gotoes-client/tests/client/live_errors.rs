//! `GET /v1/events/stream` (`PROTOCOL.md` section 7): error responses to
//! opening a live stream and to its reconnects. Every test's server has a
//! fixed list of answers, so a client that reconnects without end gets
//! the last one again and is stopped by the test's deadline.

use std::time::Duration;

use gotoes::StoreErrorKind;
use gotoes::{EventStore, StoreError};
use gotoes_client::{Error, Settings};
use http::StatusCode;
use tokio::time::Instant;

use crate::live_support::{
    connection, event, gaps, last_event_ids, open, read_to_end, read_to_error, send, start,
    stream_end,
};
use crate::support::{Piece, Reserved, Server, Step, Within, next_item};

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
    let returned = Instant::now();
    let error = read_to_error(&mut stream, &[]).await;
    assert!(matches!(error, Error::Refused(_)), "{error:?}");
    // The test client's retry deadline of 500 ms allows attempts at 0, 100
    // and 300 ms (support::Server::client).
    let received = server.received();
    assert_eq!(received.len(), 3);
    // The last attempt's error is the stream's at once, with no wait after
    // it (the adversary's round-2 survivor n01, reviews/T14/adversary.md).
    assert_eq!(returned - received[0].at, Duration::from_millis(300));
    assert_eq!(returned, received[2].at);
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
        .query_events(Vec::new(), crate::live_support::live())
        .within()
        .await;
    let error = read_to_error(&mut stream, &[1]).await;
    assert!(matches!(error, Error::Response(_)), "{error:?}");
    assert_eq!(server.received().len(), 2);

    let server = Server::start(vec![Step::Reply(StatusCode::FORBIDDEN, LONG_FORBIDDEN)]).await;
    let client = short_reading(&server);
    let mut stream = client
        .query_events(Vec::new(), crate::live_support::live())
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
        .query_events(Vec::new(), crate::live_support::live())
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
        .query_events(Vec::new(), crate::live_support::live())
        .within()
        .await;
    assert_eq!(read_to_end(&mut stream).await, [1]);
    assert_eq!(server.received().len(), 2);
}

// The adversary's round-2 survivor n07 (reviews/T14/adversary.md): the
// body of an error response to an open is read within the request
// timeout, whether the response is 5xx, after which the open may be made
// again, or not.
#[tokio::test(start_paused = true)]
async fn given_an_error_response_whose_body_stops_partway_then_it_is_a_timeout_one_request_timeout_after_the_request()
 {
    for (status, body) in [
        (StatusCode::SERVICE_UNAVAILABLE, INTERNAL),
        (StatusCode::FORBIDDEN, FORBIDDEN),
    ] {
        let server = Server::start(vec![Step::Stalled(status, body)]).await;
        let settings = Settings::default()
            .with_request_timeout(Duration::from_millis(150))
            .with_retry_deadline(Duration::ZERO);
        let client = server.client().with_settings(settings);
        let mut stream = client
            .query_events(Vec::new(), crate::live_support::live())
            .within()
            .await;
        let returned = Instant::now();
        let error = read_to_error(&mut stream, &[]).await;
        assert!(
            matches!(&error, Error::Transport(transport) if transport.is_timeout()),
            "{status}: {error:?}"
        );
        assert_eq!(
            error.to_string(),
            "no answer to GET /v1/events/stream within 150ms",
            "{status}"
        );
        assert_eq!(
            returned - server.only().at,
            Duration::from_millis(150),
            "{status}"
        );
    }
}

// The adversary's round-2 survivor n13 (reviews/T14/adversary.md): a
// connection refused is an interruption, after which the stream connects
// again, as after a 5xx.
#[tokio::test(start_paused = true)]
async fn given_no_server_until_later_then_the_live_stream_opens_once_it_listens() {
    let port = Reserved::new();
    let client =
        gotoes_client::Client::new(format!("http://{}", port.address()).parse().expect("a URL"))
            .expect("a client")
            .with_settings(Settings::default().with_retry_deadline(Duration::from_secs(2)));
    let started = Instant::now();
    let later = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(250)).await;
        port.serve(vec![connection(vec![
            start(0),
            event(1),
            event(2),
            stream_end(),
        ])])
    });

    let mut stream = client
        .query_events(Vec::new(), crate::live_support::live())
        .within()
        .await;
    assert_eq!(read_to_end(&mut stream).await, [1, 2]);

    let server = later.within().await.expect("the server started");
    // Connections refused at 0 and 100 ms, and made at 300 ms.
    assert_eq!(server.only().at - started, Duration::from_millis(300));
}

// The adversary's survivor q01 of slice T16 (reviews/T16/adversary.md): a
// connection refused after the stream opened is an interruption too, as
// when the server restarts.
#[tokio::test(start_paused = true)]
async fn given_a_server_that_restarts_then_the_live_stream_reconnects_once_it_listens() {
    let port = Reserved::reusable();
    let first = port.serve(vec![connection(vec![start(0), event(1), Piece::Hold])]);
    let client = first.client();
    let mut stream = client
        .query_events(Vec::new(), crate::live_support::live())
        .within()
        .await;
    let item = next_item(&mut stream)
        .await
        .expect("an item")
        .expect("an event");
    assert_eq!(item.event.metadata.seq.get(), 1);

    let stopped = Instant::now();
    let port = first.stop().await;
    let later = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(250)).await;
        port.serve(vec![connection(vec![start(1), event(2), stream_end()])])
    });
    assert_eq!(read_to_end(&mut stream).await, [2]);

    let second = later.within().await.expect("the server started");
    // A connection refused 100 ms after the stop, and one made at 300 ms,
    // from the last id received.
    assert_eq!(second.only().at - stopped, Duration::from_millis(300));
    assert_eq!(last_event_ids(&second), [Some("1".to_owned())]);
}

// The adversary's survivor q03 of slice T16 (reviews/T16/adversary.md): a
// reconnect answered 5xx whose body stops partway is made again once the
// body's deadline passes.
#[tokio::test(start_paused = true)]
async fn given_a_reconnect_answered_5xx_whose_body_stops_partway_then_the_client_reconnects_again()
{
    let server = Server::start(vec![
        connection(vec![start(0), event(1)]),
        Step::Stalled(StatusCode::SERVICE_UNAVAILABLE, INTERNAL),
        connection(vec![start(1), event(2), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [1, 2]);
    // The test client's request timeout of 2 s for the body, then a wait
    // of 200 ms.
    assert_eq!(
        gaps(&server),
        [Duration::from_millis(100), Duration::from_millis(2200)]
    );
}

// The adversary's survivor q08 of slice T16 (reviews/T16/adversary.md):
// the open's retry deadline is counted from the start of its first
// attempt, not from its first failure.
#[tokio::test(start_paused = true)]
async fn given_an_open_whose_first_attempt_fails_after_the_retry_deadline_then_it_is_not_made_again()
 {
    let late = Step::Late(
        Duration::from_millis(600),
        StatusCode::SERVICE_UNAVAILABLE,
        INTERNAL,
    );
    let server = Server::start(vec![late]).await;
    let mut stream = open(&server).await;
    let returned = Instant::now();
    let error = read_to_error(&mut stream, &[]).await;
    assert!(matches!(error, Error::Refused(_)), "{error:?}");
    // The test client's retry deadline is 500 ms.
    assert_eq!(returned - server.only().at, Duration::from_millis(600));
}
