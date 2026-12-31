//! `GET /v1/events/stream` (`PROTOCOL.md` section 7): a live stream's
//! connections that fail before a stream is answered, on the open and on
//! a reconnect, each made again or not as section 7 says. The tests
//! refuse the survivors of slice T16's second adversary round
//! (`reviews/T16/adversary.md`, r01, r10, r15, r16, r18 and r22).

use std::time::Duration;

use gotoes::EventStore;
use gotoes_client::Error;
use http::StatusCode;

use crate::live_support::{
    connection, event, gaps, live, open, read_to_end, read_to_error, start, stream_end,
};
use crate::support::{Server, Step, Within};

const INTERNAL: &str = r#"{"error":{"kind":"internal","message":"restarting"}}"#;

// r01: on the open, as on a reconnect, a 5xx whose body stops partway is
// made again once the body's deadline passes.
#[tokio::test(start_paused = true)]
async fn given_an_open_answered_5xx_whose_body_stops_partway_then_it_is_made_again() {
    let server = Server::start(vec![
        Step::Stalled(StatusCode::SERVICE_UNAVAILABLE, INTERNAL),
        connection(vec![start(0), event(1), stream_end()]),
    ])
    .await;
    let settings = server
        .client()
        .settings()
        .with_request_timeout(Duration::from_millis(150));
    let client = server.client().with_settings(settings);
    let mut stream = client.query_events(Vec::new(), live()).within().await;
    assert_eq!(read_to_end(&mut stream).await, [1]);
    // The request timeout of 150 ms for the body, then the wait of 100 ms.
    assert_eq!(gaps(&server), [Duration::from_millis(250)]);
}

// r10: the open checks the retry deadline with the wait it is about to
// make, not the one after it.
#[tokio::test(start_paused = true)]
async fn given_an_open_answered_5xx_with_a_retry_deadline_of_1_s_then_it_is_made_four_times() {
    let server = Server::start(vec![Step::Reply(StatusCode::SERVICE_UNAVAILABLE, INTERNAL)]).await;
    let settings = server
        .client()
        .settings()
        .with_retry_deadline(Duration::from_secs(1));
    let client = server.client().with_settings(settings);
    let mut stream = client.query_events(Vec::new(), live()).within().await;
    let error = read_to_error(&mut stream, &[]).await;
    assert!(matches!(error, Error::Refused(_)), "{error:?}");
    // Attempts at 0, 100, 300 and 700 ms; the next would be at 1.5 s.
    assert_eq!(gaps(&server), [100, 200, 400].map(Duration::from_millis));
}

// r15: an open whose head does not arrive within the request timeout is
// made again.
#[tokio::test(start_paused = true)]
async fn given_an_open_whose_head_passes_the_request_timeout_then_it_is_made_again() {
    let server = Server::start(vec![
        Step::Late(
            Duration::from_secs(3),
            StatusCode::SERVICE_UNAVAILABLE,
            INTERNAL,
        ),
        connection(vec![start(0), event(1), stream_end()]),
    ])
    .await;
    let settings = server
        .client()
        .settings()
        .with_retry_deadline(Duration::from_secs(3));
    let client = server.client().with_settings(settings);
    let mut stream = client.query_events(Vec::new(), live()).within().await;
    assert_eq!(read_to_end(&mut stream).await, [1]);
    // The test client's request timeout of 2 s, then the wait of 100 ms.
    assert_eq!(gaps(&server), [Duration::from_millis(2100)]);
}

// r15 and r16: so is a reconnect.
#[tokio::test(start_paused = true)]
async fn given_a_reconnect_whose_head_passes_the_request_timeout_then_it_is_made_again() {
    let server = Server::start(vec![
        connection(vec![start(0), event(1)]),
        Step::Late(
            Duration::from_secs(3),
            StatusCode::SERVICE_UNAVAILABLE,
            INTERNAL,
        ),
        connection(vec![start(1), event(2), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [1, 2]);
    // A wait of 100 ms; then the request timeout of 2 s and a wait of
    // 200 ms.
    assert_eq!(
        gaps(&server),
        [Duration::from_millis(100), Duration::from_millis(2200)]
    );
}

// r18, class (c): a reconnect answered 429, an error that is not 5xx,
// ends the stream.
#[tokio::test(start_paused = true)]
async fn given_a_reconnect_answered_429_then_the_stream_stops_at_it() {
    let server = Server::start(vec![
        connection(vec![start(0), event(1)]),
        Step::Reply(
            StatusCode::TOO_MANY_REQUESTS,
            r#"{"error":{"kind":"rate_limited","message":"too many requests"}}"#,
        ),
        connection(vec![start(1), event(2), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    let error = read_to_error(&mut stream, &[1]).await;
    let Error::Refused(refusal) = &error else {
        panic!("not a refusal: {error:?}")
    };
    assert_eq!(refusal.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(server.received().len(), 2);
}

// r22: an open whose connection closes before its head is made again.
#[tokio::test(start_paused = true)]
async fn given_an_open_whose_connection_closes_before_its_head_then_it_is_made_again() {
    let server = Server::start(vec![
        Step::Hang,
        connection(vec![start(0), event(1), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [1]);
    assert_eq!(gaps(&server), [Duration::from_millis(100)]);
}
