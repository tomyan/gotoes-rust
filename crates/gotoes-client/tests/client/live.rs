//! `GET /v1/events/stream` (`PROTOCOL.md` section 7): the frames of a live
//! stream, and the client's reconnect after a connection closes. Every
//! test's server has a fixed list of answers, so a client that reconnects
//! without end gets the last one again and is stopped by the test's
//! deadline.

use std::time::Duration;

use futures_core::FusedStream;
use gotoes::{EventStore, Filter, Start};
use gotoes_client::{Error, Settings};
use gotoes_protocol::ErrorKind;
use http::StatusCode;
use serde_json::json;

use crate::live_support::{
    EVENT_STREAM, connection, event, last_event_ids, live, open, read_to_end, read_to_error, send,
    start, stream_end,
};
use crate::seq;
use crate::support::{Piece, Server, Step, Within, event_object, next_item, query_parameter};

/// A connection answered 200 with `pieces`, stating a heartbeat of 50 ms,
/// so that it is closed after 150 ms of silence.
fn quick_connection(pieces: Vec<Piece>) -> Step {
    Step::Stream(vec![EVENT_STREAM, ("gotoes-heartbeat-ms", "50")], pieces)
}

// Go: TestClient_Streaming (internal/eventclient/client_test.go), with
// section 7's frames: the stream opens on the start frame, and an event
// appended after it is delivered. Go's first Next, which returns no event
// with Online true, belongs to its long-poll client (MAPPING.md, slice K2).
#[tokio::test(start_paused = true)]
async fn given_a_stream_from_the_beginning_then_an_event_appended_later_is_delivered() {
    let server = Server::start(vec![connection(vec![
        start(0),
        Piece::Pause(Duration::from_millis(200)),
        event(1),
        Piece::Hold,
    ])])
    .await;
    let mut stream = open(&server).await;
    assert!(!stream.is_terminated());

    let item = next_item(&mut stream)
        .await
        .expect("an item")
        .expect("an event");
    assert_eq!(item.event.metadata.seq, seq(1));
    assert_eq!(item.event.metadata.id, "quote-1");
    assert!(!item.state.online);
    assert_eq!(item.state.queued, 0);
    assert_eq!(item.state.position.seq, Some(seq(1)));

    let request = server.only();
    assert_eq!(request.method, "GET");
    assert!(
        request.target.starts_with("/v1/events/stream?query="),
        "{}",
        request.target
    );
    assert_eq!(
        query_parameter(&request.target),
        json!({"filters": [], "options": {}})
    );
    assert!(request.headers.get("last-event-id").is_none());
}

#[tokio::test(start_paused = true)]
async fn given_filters_and_a_start_then_the_query_parameter_is_section_6s_object() {
    let server = Server::start(vec![connection(vec![start(41), stream_end()])]).await;
    let filter = Filter::default()
        .with_namespace("quotes & co")
        .with_schema_types(["quote_received_v1"]);
    let options = live()
        .with_start(Start::AfterSeq(seq(41)))
        .with_to_seq(seq(90));
    let mut stream = server
        .client()
        .query_events(vec![filter], options)
        .within()
        .await;
    assert!(read_to_end(&mut stream).await.is_empty());
    assert_eq!(
        query_parameter(&server.only().target),
        json!({"filters": [{"namespace": "quotes & co", "schema_types": ["quote_received_v1"]}],
               "options": {"since_sequence": 41, "to_sequence": 90}})
    );
}

#[tokio::test(start_paused = true)]
async fn given_the_future_then_it_completes_only_once_the_start_frame_is_read() {
    let server = Server::start(vec![connection(vec![
        send(": heartbeat\n\n"),
        send("event: gotoes.progress\ndata: {}\n\n"),
        Piece::Pause(Duration::from_millis(300)),
        start(7),
        Piece::Hold,
    ])])
    .await;
    let client = server.client();
    let opening = client.query_events(Vec::new(), live().with_start(Start::Now));
    let early = tokio::time::timeout(Duration::from_millis(150), opening).await;
    assert!(
        early.is_err(),
        "the future completed before the start frame"
    );
    let stream = open(&server).await;
    assert_eq!(
        format!("{stream:?}"),
        "QueryStream { reads: \"a live stream\", reading: false, failed: false, ended: false }"
    );
}

#[tokio::test(start_paused = true)]
async fn given_a_connection_that_closes_then_the_client_reconnects_from_the_last_id() {
    let server = Server::start(vec![
        connection(vec![start(0), event(1), event(2)]),
        connection(vec![start(2), event(3), stream_end(), event(4)]),
    ])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [1, 2, 3]);
    assert_eq!(last_event_ids(&server), [None, Some("2".to_owned())]);
    let requests = server.received();
    assert_eq!(requests[0].target, requests[1].target);
}

#[tokio::test(start_paused = true)]
async fn given_a_connection_closed_after_its_start_frame_then_the_reconnect_sends_its_id() {
    let server = Server::start(vec![
        connection(vec![start(5)]),
        connection(vec![start(5), event(6), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [6]);
    assert_eq!(last_event_ids(&server), [None, Some("5".to_owned())]);
}

#[tokio::test(start_paused = true)]
async fn given_a_connection_that_breaks_then_the_client_reconnects() {
    let server = Server::start(vec![
        connection(vec![start(0), event(1), Piece::Break]),
        connection(vec![start(1), event(2), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [1, 2]);
    assert_eq!(server.received().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn given_a_connection_quiet_for_three_heartbeats_then_the_client_reconnects() {
    let server = Server::start(vec![
        quick_connection(vec![start(0), event(1), Piece::Hold]),
        quick_connection(vec![start(1), event(2), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [1, 2]);
    assert_eq!(server.received().len(), 2);
    assert_eq!(server.closed(), 1);
}

#[tokio::test(start_paused = true)]
async fn given_heartbeats_within_the_interval_then_the_connection_is_kept() {
    let mut pieces = vec![start(0)];
    for _ in 0..8 {
        pieces.push(Piece::Pause(Duration::from_millis(60)));
        pieces.push(send(": heartbeat\n\n"));
    }
    pieces.extend([event(1), stream_end()]);
    let server = Server::start(vec![quick_connection(pieces)]).await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [1]);
    assert_eq!(server.received().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn given_a_heartbeat_header_of_0_or_not_an_integer_then_the_default_interval_is_kept() {
    for interval in ["0", "-50", "50ms", ""] {
        let server = Server::start(vec![Step::Stream(
            vec![EVENT_STREAM, ("gotoes-heartbeat-ms", interval)],
            vec![
                start(0),
                Piece::Pause(Duration::from_millis(100)),
                event(1),
                stream_end(),
            ],
        )])
        .await;
        let mut stream = open(&server).await;
        assert_eq!(read_to_end(&mut stream).await, [1], "{interval:?}");
        assert_eq!(server.received().len(), 1, "{interval:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn given_gotoes_error_then_it_is_a_refusal_and_the_client_does_not_reconnect() {
    let server = Server::start(vec![connection(vec![
        start(0),
        event(1),
        send("event: gotoes.error\ndata: {\"error\":{\"kind\":\"internal\",\"message\":\"read failed\"}}\n\n"),
        event(2),
    ])])
    .await;
    let mut stream = open(&server).await;
    let error = read_to_error(&mut stream, &[1]).await;
    let Error::Refused(refusal) = &error else {
        panic!("not a refusal: {error:?}")
    };
    assert_eq!(refusal.status(), StatusCode::OK);
    assert_eq!(refusal.body().kind, ErrorKind::Internal);
    assert_eq!(refusal.body().message, "read failed");
    assert!(!stream.is_terminated());
    assert_eq!(server.received().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn given_a_control_frame_of_another_name_and_other_fields_then_they_are_skipped() {
    let server = Server::start(vec![connection(vec![
        start(0),
        send("event: gotoes.progress\ndata: {}\n\n"),
        send("retry: 10\n\n"),
        send(": a comment\n"),
        event(1),
        stream_end(),
    ])])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [1]);
}

#[tokio::test(start_paused = true)]
async fn given_frames_ended_by_cr_lf_or_cr_and_split_anywhere_then_they_are_read() {
    let crlf = format!(
        "id: 1\r\nevent: quote_received_v1\r\ndata: {}\r\n\r\n",
        event_object(1)
    );
    let (head, tail) = crlf.split_at(crlf.len() - 3);
    let cr = format!(
        "id:2\revent:quote_received_v1\rdata:{}\r\r",
        event_object(2)
    );
    let server = Server::start(vec![connection(vec![
        send("id: 0\r"),
        Piece::Pause(Duration::from_millis(20)),
        send("\n\r\n"),
        send(head),
        send(tail),
        send(&cr),
        send("event: gotoes.stream_end\rdata: {}\r\r"),
    ])])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [1, 2]);
}

#[tokio::test(start_paused = true)]
async fn given_frames_section_7_does_not_define_then_each_is_a_response_error() {
    let table = [
        "data: {}\n\n".to_owned(),
        "id: 1\nevent: quote_received_v1\n\n".to_owned(),
        "id: 1\ndata: {}\n\n".to_owned(),
        "id: -1\n\n".to_owned(),
        "id: 9007199254740992\n\n".to_owned(),
        format!(
            "id: 2\nevent: quote_received_v1\ndata: {}\n\n",
            event_object(1)
        ),
        format!(
            "id: 1\nevent: quote_withdrawn_v1\ndata: {}\n\n",
            event_object(1)
        ),
        format!(
            "id: 1.0\nevent: quote_received_v1\ndata: {}\n\n",
            event_object(1)
        ),
        "id: 1\nevent: quote_received_v1\ndata: {\"metadata\":{}}\n\n".to_owned(),
        "event: gotoes.error\ndata: {}\n\n".to_owned(),
        format!(
            "id: 0\nevent: quote_received_v1\ndata: {}\n\n",
            event_object(0)
        ),
    ];
    for frame in table {
        let server = Server::start(vec![connection(vec![
            start(0),
            Piece::Send(frame.clone()),
            event(1),
        ])])
        .await;
        let mut stream = open(&server).await;
        let error = read_to_error(&mut stream, &[]).await;
        assert!(matches!(error, Error::Response(_)), "{frame:?}: {error:?}");
        assert_eq!(server.received().len(), 1, "{frame:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn given_an_event_not_above_the_last_id_then_it_is_a_response_error() {
    let server = Server::start(vec![connection(vec![start(4), event(4), event(5)])]).await;
    let mut stream = open(&server).await;
    let error = read_to_error(&mut stream, &[]).await;
    assert!(
        error
            .to_string()
            .contains("is not above the last id received"),
        "{error}"
    );

    let server = Server::start(vec![connection(vec![start(0), event(3), event(3)])]).await;
    let mut stream = open(&server).await;
    read_to_error(&mut stream, &[3]).await;
}

#[tokio::test(start_paused = true)]
async fn given_a_resumed_start_frame_that_is_not_the_last_id_sent_then_it_is_a_response_error() {
    for resumed in [2, 4] {
        let server = Server::start(vec![
            connection(vec![start(0), event(3)]),
            connection(vec![start(resumed), event(5), stream_end()]),
        ])
        .await;
        let mut stream = open(&server).await;
        let error = read_to_error(&mut stream, &[3]).await;
        assert!(matches!(error, Error::Response(_)), "{resumed}: {error:?}");
        assert!(
            error
                .to_string()
                .contains("is not the Last-Event-ID sent, 3"),
            "{error}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_frame_longer_than_the_client_reads_then_it_is_a_response_error() {
    let server = Server::start(vec![connection(vec![start(0), event(1)])]).await;
    let client = server.client().with_settings(
        Settings::default()
            .with_retry_deadline(Duration::from_millis(500))
            .with_max_response_bytes(64),
    );
    let mut stream = client.query_events(Vec::new(), live()).within().await;
    let error = read_to_error(&mut stream, &[]).await;
    assert!(
        error.to_string().contains("Settings::max_response_bytes"),
        "{error}"
    );
}

#[tokio::test(start_paused = true)]
async fn given_a_stream_dropped_then_its_connection_is_closed() {
    let server = Server::start(vec![connection(vec![start(0), event(1), Piece::Hold])]).await;
    let mut stream = open(&server).await;
    next_item(&mut stream)
        .await
        .expect("an item")
        .expect("an event");
    drop(stream);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while server.closed() == 0 && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(server.closed(), 1);
}
