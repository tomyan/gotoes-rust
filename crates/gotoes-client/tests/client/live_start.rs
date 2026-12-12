//! The start a live stream reports (`gotoes::LiveStart`, founder decision
//! 77): the start frame's `id` received when the stream opened. No Go
//! test: Go has no client of section 7's stream, and no Go stream reports
//! its start. Each case below is new.

use gotoes::StoreErrorKind;
use gotoes::{Delivery, EventStore, Filter, LiveStart, Owners, QueryOptions, StoreError};
use gotoes_client::{Error, UnsupportedReason};
use http::StatusCode;

use crate::live::{connection, event, live, open, read_to_error, send, start, stream_end};
use crate::query::{answering, line, query};
use crate::seq;
use crate::support::{Piece, Server, Step, Within, next_item};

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
            "a live stream whose first frame is not a start frame",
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

// New: a query refused before it is sent reports its own refusal, not that it is not live.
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

// New: a historical query's stream is not live.
#[tokio::test(start_paused = true)]
async fn given_a_historical_query_then_the_stream_reports_that_it_is_not_live() {
    let server = answering(vec![line(r#"{"done":true}"#)]).await;
    let options = QueryOptions::default()
        .with_delivery(Delivery::Historical(gotoes::HistoricalRead::default()));
    let mut stream = query(&server, Vec::new(), options).await;
    let reported = stream.start_after().within().await.expect_err("not live");
    let Error::NotSupported(unsupported) = &reported else {
        panic!("not unsupported: {reported:?}")
    };
    assert_eq!(unsupported.reason(), UnsupportedReason::NotLive);
    assert_eq!(reported.kind(), StoreErrorKind::NotSupported);
    assert_eq!(
        reported.to_string(),
        "the start of a stream that is not live is not supported"
    );
}

// New: a historical query refused at its open reports the refusal, not that it is not live.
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
