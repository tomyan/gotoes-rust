//! The start a live stream reports (`gotoes::QueryStart`, founder decision
//! 77): the start frame's `id` received when the stream opened. No Go
//! test: Go has no client of section 7's stream, and no Go stream reports
//! its start. Each case below is new.

use gotoes::StoreErrorKind;
use gotoes::{Delivery, EventStore, Filter, Owners, QueryOptions, QueryStart, StoreError};
use gotoes_client::{Error, UnsupportedReason};
use http::StatusCode;

use crate::historical_support::{answering_lines, line, query};
use crate::live_support::{connection, event, live, open, read_to_error, send, start, stream_end};
use crate::seq;
use crate::support::{Piece, Server, Step, Within, event_object, next_item};

const FORBIDDEN: &str = r#"{"error":{"kind":"forbidden","message":"no read grant"}}"#;

// New: the start frame's id, before and after the stream delivers events.
#[tokio::test(start_paused = true)]
async fn given_a_start_frame_then_the_stream_reports_its_id_before_and_after_delivering() {
    let server = Server::start(vec![connection(vec![start(7), event(8), Piece::Hold])]).await;
    let mut stream = open(&server).await;
    assert_eq!(
        stream.start_after().within().await.expect("a start"),
        Some(seq(7))
    );
    let item = next_item(&mut stream)
        .await
        .expect("an item")
        .expect("an event");
    assert_eq!(item.event.metadata.seq, seq(8));
    assert_eq!(
        stream.start_after().within().await.expect("a start"),
        Some(seq(7))
    );
}

// New: a start frame of id 0 is a start before the first sequence.
#[tokio::test(start_paused = true)]
async fn given_a_start_frame_of_id_0_then_the_stream_reports_no_start() {
    let server = Server::start(vec![connection(vec![start(0), Piece::Hold])]).await;
    let mut stream = open(&server).await;
    assert_eq!(stream.start_after().within().await.expect("a start"), None);
}

// New: a reconnect's start frame does not change where the stream started.
#[tokio::test(start_paused = true)]
async fn given_a_reconnect_then_the_stream_still_reports_the_first_start_frame() {
    let server = Server::start(vec![
        connection(vec![start(3), event(4)]),
        connection(vec![start(4), event(5), Piece::Hold]),
    ])
    .await;
    let mut stream = open(&server).await;
    for expected in [4, 5] {
        let item = next_item(&mut stream)
            .await
            .expect("an item")
            .expect("an event");
        assert_eq!(item.event.metadata.seq, seq(expected));
    }
    assert_eq!(server.received().len(), 2);
    assert_eq!(
        stream.start_after().within().await.expect("a start"),
        Some(seq(3))
    );
}

// New: a stream whose first frame is gotoes.error reports that error, which is its first item.
#[tokio::test(start_paused = true)]
async fn given_gotoes_error_in_place_of_the_start_frame_then_the_stream_reports_that_error() {
    let server = Server::start(vec![connection(vec![send(
        "event: gotoes.error\ndata: {\"error\":{\"kind\":\"store_not_started\",\"message\":\"store not started\"}}\n\n",
    )])])
    .await;
    let mut stream = open(&server).await;
    let reported = stream.start_after().within().await.expect_err("no start");
    assert_eq!(reported.kind(), StoreErrorKind::StoreNotStarted);
    let item = read_to_error(&mut stream, &[]).await;
    assert_eq!(item.to_string(), reported.to_string());
}

// New: a stream whose first frame is an event frame or gotoes.stream_end has no start frame.
#[tokio::test(start_paused = true)]
async fn given_a_first_frame_that_is_not_a_start_frame_then_the_stream_reports_a_malformed_response()
 {
    let cases = [
        (
            event(1),
            "an event frame before the connection's start frame",
        ),
        (
            stream_end(),
            "a live stream whose first frame is gotoes.stream_end",
        ),
    ];
    for (first, problem) in cases {
        let server = Server::start(vec![connection(vec![first, Piece::Hold])]).await;
        let mut stream = open(&server).await;
        let reported = stream.start_after().within().await.expect_err("no start");
        let Error::Response(response) = &reported else {
            panic!("not a malformed response: {reported:?}")
        };
        assert_eq!(response.status(), StatusCode::OK);
        assert!(reported.to_string().contains(problem), "{reported}");
    }
}

// New (founder decision 83; PROTOCOL.md section 7, gotoes-meta a61a75a: "It
// treats as a malformed response, and does not reconnect after, an event
// frame before the connection's start frame"): on the first connection the
// event is not yielded; the stream's start and its first item are that
// error, and no other connection is made.
#[tokio::test(start_paused = true)]
async fn given_an_event_frame_before_the_first_start_frame_then_it_is_a_response_error_and_no_reconnect()
 {
    let cases = [
        vec![event(1), start(1), event(2), stream_end()],
        vec![send(": heartbeat\n\n"), event(1), stream_end()],
        vec![event(1)],
    ];
    for pieces in cases {
        let server = Server::start(vec![connection(pieces), connection(vec![start(1)])]).await;
        let mut stream = open(&server).await;
        let reported = stream.start_after().within().await.expect_err("no start");
        let Error::Response(response) = &reported else {
            panic!("not a malformed response: {reported:?}")
        };
        assert_eq!(response.status(), StatusCode::OK);
        let problem = "an event frame before the connection's start frame";
        assert!(reported.to_string().contains(problem), "{reported}");
        assert_eq!(response.body(), event_object(1).as_bytes());
        let item = read_to_error(&mut stream, &[]).await;
        assert_eq!(item.to_string(), reported.to_string());
        assert_eq!(server.received().len(), 1);
    }
}

// New (founder decision 83, as above): on a reconnected connection too, an
// event frame before its start frame is a malformed response after which
// the client does not reconnect, whether the reconnect sent Last-Event-ID
// or not, and whatever the event's id.
#[tokio::test(start_paused = true)]
async fn given_an_event_frame_before_the_start_frame_of_a_reconnect_then_it_is_a_response_error_and_no_reconnect()
 {
    let cases = [
        (vec![start(0), event(3)], 4, vec![start(4)], vec![3]),
        (vec![start(0), event(3)], 4, Vec::new(), vec![3]),
        (vec![start(5)], 6, vec![stream_end()], Vec::new()),
        (vec![send("id:\n\n")], 1, vec![start(1)], Vec::new()),
    ];
    for (first, early, rest, seqs) in cases {
        let mut second = vec![event(early)];
        second.extend(rest);
        let server = Server::start(vec![
            connection(first),
            connection(second),
            connection(vec![start(9), stream_end()]),
        ])
        .await;
        let mut stream = open(&server).await;
        let error = read_to_error(&mut stream, &seqs).await;
        let Error::Response(response) = &error else {
            panic!("not a malformed response: {error:?}")
        };
        let problem = "an event frame before the connection's start frame";
        assert!(error.to_string().contains(problem), "{error}");
        // The body is the data of the event frame read before the start.
        assert_eq!(response.body(), event_object(early).as_bytes());
        assert_eq!(server.received().len(), 2);
    }
}

// New: a live stream refused at its open reports the refusal.
#[tokio::test(start_paused = true)]
async fn given_an_open_refused_then_the_stream_reports_the_refusal() {
    let server = Server::start(vec![Step::Reply(StatusCode::FORBIDDEN, FORBIDDEN)]).await;
    let mut stream = server
        .client()
        .query_events(Vec::new(), live())
        .within()
        .await;
    let reported = stream.start_after().within().await.expect_err("no start");
    let Error::Refused(refusal) = &reported else {
        panic!("not a refusal: {reported:?}")
    };
    assert_eq!(refusal.status(), StatusCode::FORBIDDEN);
}

// New: a query refused before it is sent reports its own refusal.
#[tokio::test(start_paused = true)]
async fn given_a_query_refused_before_sending_then_the_stream_reports_that_refusal() {
    let server = Server::start(Vec::new()).await;
    let filter = Filter::default().with_owners(Owners::Only(Vec::new()));
    let mut stream = server
        .client()
        .query_events(vec![filter], live())
        .within()
        .await;
    let reported = stream.start_after().within().await.expect_err("no start");
    let Error::NotSupported(unsupported) = &reported else {
        panic!("not unsupported: {reported:?}")
    };
    assert_eq!(
        unsupported.reason(),
        UnsupportedReason::NoOwners { filter: 0 }
    );
}

// New (slice Q2): a historical query's stream reports the `after` of its
// start line, `None` for 0 and for null, and no window without `latest_n`.
#[tokio::test(start_paused = true)]
async fn given_a_historical_query_then_the_stream_reports_its_start_lines_after() {
    for (after, expected) in [("9", Some(seq(9))), ("0", None), ("null", None)] {
        let server = answering_lines(vec![
            line(&format!(r#"{{"start":{{"after":{after}}}}}"#)),
            line(r#"{"done":true}"#),
        ])
        .await;
        let options = QueryOptions::default()
            .with_delivery(Delivery::Historical(gotoes::HistoricalRead::default()));
        let mut stream = query(&server, Vec::new(), options).await;
        assert_eq!(
            stream.start_after().within().await.expect("a start"),
            expected
        );
        assert_eq!(stream.window().within().await.expect("a window"), None);
        assert!(next_item(&mut stream).await.is_none());
        assert_eq!(
            stream.start_after().within().await.expect("a start"),
            expected
        );
    }
}

// New: a historical query refused at its open reports the refusal.
#[tokio::test(start_paused = true)]
async fn given_a_historical_query_refused_then_the_stream_reports_the_refusal() {
    let server = Server::start(vec![Step::Reply(StatusCode::FORBIDDEN, FORBIDDEN)]).await;
    let options = QueryOptions::default()
        .with_delivery(Delivery::Historical(gotoes::HistoricalRead::default()));
    let mut stream = server
        .client()
        .query_events(Vec::new(), options)
        .within()
        .await;
    let reported = stream.start_after().within().await.expect_err("no start");
    let Error::Refused(refusal) = &reported else {
        panic!("not a refusal: {reported:?}")
    };
    assert_eq!(refusal.status(), StatusCode::FORBIDDEN);
}
