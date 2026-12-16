//! A start frame whose `id` is empty (founder decision 78; `PROTOCOL.md`
//! section 7): a stream that does not start at a sequence. The client then
//! holds no last `id`, so a reconnect before any event repeats the request
//! as it was, with no `Last-Event-ID`; once an event has arrived its `id`
//! governs. Also the frames that may come before the start frame
//! (founder decision 79). No Go test: Go has no client of section 7's
//! stream.

use gotoes::{EventStore, LiveStart, Start, StoreError, StoreErrorKind};
use gotoes_client::Error;

use crate::live::{
    connection, event, gaps, last_event_ids, live, open, read_to_end, read_to_error, send, start,
    stream_end,
};
use crate::seq;
use crate::support::{Piece, Server, Within, next_item};

/// The start frame of a stream that does not start at a sequence.
fn empty_start() -> Piece {
    send("id:\n\n")
}

// New: a start frame with an empty id is a start at no sequence, and the
// stream delivers the events after it.
#[tokio::test(start_paused = true)]
async fn given_a_start_frame_with_an_empty_id_then_the_stream_reports_no_start_and_delivers_events()
{
    let server = Server::start(vec![connection(vec![
        send(": heartbeat\n\n"),
        empty_start(),
        event(4),
        stream_end(),
    ])])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(stream.start_after().within().await.expect("a start"), None);
    assert_eq!(read_to_end(&mut stream).await, [4]);
    assert_eq!(stream.start_after().within().await.expect("a start"), None);
}

// New: an id field with no colon is an id with an empty value, as the
// Server-Sent Events format reads it.
#[tokio::test(start_paused = true)]
async fn given_a_start_frame_of_an_id_field_with_no_colon_then_it_is_a_start_at_no_sequence() {
    let server = Server::start(vec![connection(vec![
        send("id\n\n"),
        event(2),
        stream_end(),
    ])])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(stream.start_after().within().await.expect("a start"), None);
    assert_eq!(read_to_end(&mut stream).await, [2]);
}

// New: a connection closed after a start frame with an empty id, before
// any event, is made again with the request as it was and no
// Last-Event-ID, so the server applies the start again.
#[tokio::test(start_paused = true)]
async fn given_a_connection_closed_after_an_empty_start_frame_then_the_reconnect_repeats_the_request_without_last_event_id()
 {
    let server = Server::start(vec![
        connection(vec![empty_start()]),
        connection(vec![empty_start()]),
        connection(vec![empty_start(), event(7), stream_end()]),
    ])
    .await;
    let options = live().with_start(Start::Interval(std::time::Duration::from_mins(1)));
    let mut stream = server
        .client()
        .query_events(Vec::new(), options)
        .within()
        .await;
    assert_eq!(read_to_end(&mut stream).await, [7]);
    assert_eq!(last_event_ids(&server), [None, None, None]);
    let requests = server.received();
    assert!(
        requests
            .iter()
            .all(|request| request.target == requests[0].target)
    );
    assert_eq!(stream.start_after().within().await.expect("a start"), None);
}

// New: once an event has arrived after a start frame with an empty id,
// the event's id is the Last-Event-ID of the reconnect.
#[tokio::test(start_paused = true)]
async fn given_an_event_after_an_empty_start_frame_then_the_reconnect_sends_its_id() {
    let server = Server::start(vec![
        connection(vec![empty_start(), event(5)]),
        connection(vec![start(5), event(6), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [5, 6]);
    assert_eq!(last_event_ids(&server), [None, Some("5".to_owned())]);
    assert_eq!(stream.start_after().within().await.expect("a start"), None);
}

// New: a reconnect after a start frame with an empty id may be answered
// with a start frame that has a sequence; the stream then resumes after it.
#[tokio::test(start_paused = true)]
async fn given_an_empty_start_frame_then_a_reconnect_with_a_sequence_then_the_stream_resumes_after_it()
 {
    let server = Server::start(vec![
        connection(vec![empty_start()]),
        connection(vec![start(3), event(4)]),
        connection(vec![start(4), event(5), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [4, 5]);
    assert_eq!(last_event_ids(&server), [None, None, Some("4".to_owned())]);
    assert_eq!(stream.start_after().within().await.expect("a start"), None);
}

// New: a resumed stream starts after the Last-Event-ID sent, so a start
// frame with an empty id in answer to one is a malformed response.
#[tokio::test(start_paused = true)]
async fn given_a_resumed_start_frame_with_an_empty_id_then_it_is_a_response_error() {
    let server = Server::start(vec![
        connection(vec![start(0), event(3)]),
        connection(vec![empty_start(), event(5), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    let error = read_to_error(&mut stream, &[3]).await;
    assert!(matches!(error, Error::Response(_)), "{error:?}");
    assert!(
        error
            .to_string()
            .contains("a start frame with an empty id is not the Last-Event-ID sent, 3"),
        "{error}"
    );
    assert_eq!(last_event_ids(&server), [None, Some("3".to_owned())]);
}

// New (founder decision 79): heartbeats before gotoes.error in place of
// the start frame; the error is the stream's start and its first item,
// and the client does not reconnect.
#[tokio::test(start_paused = true)]
async fn given_heartbeats_then_gotoes_error_in_place_of_the_start_frame_then_it_is_the_error_and_no_reconnect()
 {
    let server = Server::start(vec![
        connection(vec![
            send(": heartbeat\n\n"),
            send(": heartbeat\n\n"),
            send(
                "event: gotoes.error\ndata: {\"error\":{\"kind\":\"store_closed\",\"message\":\"store closed\"}}\n\n",
            ),
        ]),
        connection(vec![start(0), event(1), Piece::Hold]),
    ])
    .await;
    let mut stream = open(&server).await;
    let reported = stream.start_after().within().await.expect_err("no start");
    assert_eq!(reported.kind(), StoreErrorKind::StoreClosed);
    let item = read_to_error(&mut stream, &[]).await;
    assert_eq!(item.to_string(), reported.to_string());
    assert!(matches!(item, Error::Refused(_)), "{item:?}");
    assert_eq!(server.received().len(), 1);
}

// New: a start frame with an empty id, then an event whose id is a
// sequence, is read whatever the sequence: no last id bounds it.
#[tokio::test(start_paused = true)]
async fn given_an_empty_start_frame_then_the_first_event_may_have_any_sequence() {
    let server = Server::start(vec![connection(vec![
        empty_start(),
        event(1),
        event(2),
        stream_end(),
    ])])
    .await;
    let mut stream = open(&server).await;
    let first = next_item(&mut stream)
        .await
        .expect("an item")
        .expect("an event");
    assert_eq!(first.event.metadata.seq, seq(1));
    assert_eq!(read_to_end(&mut stream).await, [2]);
}

// New: a start frame with an empty id is a frame with an id line, and
// resets the wait before the next connection as a start frame with a
// sequence does (live_timing.rs).
#[tokio::test(start_paused = true)]
async fn given_reconnects_that_send_only_an_empty_start_frame_then_each_waits_100_ms_again() {
    let server = Server::start(vec![
        connection(vec![empty_start()]),
        connection(vec![empty_start()]),
        connection(vec![empty_start()]),
        connection(vec![empty_start(), event(1), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [1]);
    assert_eq!(gaps(&server), [std::time::Duration::from_millis(100); 3]);
}

// New: a connection sends one start frame (section 7), so a second on the
// same connection is a malformed response, whatever its id: after an
// empty one it would otherwise move the point a reconnect resumes from.
#[tokio::test(start_paused = true)]
async fn given_a_second_start_frame_on_one_connection_then_it_is_a_response_error() {
    let cases = [
        (vec![empty_start(), start(7)], Vec::new()),
        (vec![empty_start(), empty_start()], Vec::new()),
        (vec![start(5), start(5)], Vec::new()),
        (vec![start(5), event(6), start(6)], vec![6]),
    ];
    for (pieces, seqs) in cases {
        let mut pieces = pieces;
        pieces.extend([event(9), stream_end()]);
        let server = Server::start(vec![connection(pieces)]).await;
        let mut stream = open(&server).await;
        let error = read_to_error(&mut stream, &seqs).await;
        assert!(matches!(error, Error::Response(_)), "{error:?}");
        assert!(
            error
                .to_string()
                .contains("a second start frame on one connection"),
            "{error}"
        );
        assert_eq!(server.received().len(), 1);
    }
}

// New: a start frame after an event on a reconnected connection must be
// the last id received; the Last-Event-ID sent is no longer the last id,
// so the error names the last id received.
#[tokio::test(start_paused = true)]
async fn given_a_start_frame_after_an_event_on_a_reconnect_that_is_not_the_last_id_then_it_names_the_last_id_received()
 {
    let server = Server::start(vec![
        connection(vec![start(0), event(3)]),
        connection(vec![event(4), start(3), event(5), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    let error = read_to_error(&mut stream, &[3, 4]).await;
    assert!(matches!(error, Error::Response(_)), "{error:?}");
    assert!(
        error
            .to_string()
            .contains("a start frame whose id 3 is not the last id received, 4"),
        "{error}"
    );
    assert_eq!(last_event_ids(&server), [None, Some("3".to_owned())]);
}

// New (slice T20; `reviews/B7/adversary.md` N2): a second start frame is
// refused on a reconnected connection too, after a reconnect that sent no
// Last-Event-ID and after one that sent it.
#[tokio::test(start_paused = true)]
async fn given_a_second_start_frame_on_a_reconnected_connection_then_it_is_a_response_error() {
    let cases = [
        (
            vec![empty_start()],
            vec![empty_start(), start(7), event(9), stream_end()],
            Vec::new(),
        ),
        (
            vec![start(0), event(3)],
            vec![start(3), start(3), event(9), stream_end()],
            vec![3],
        ),
    ];
    for (first, second, seqs) in cases {
        let server = Server::start(vec![connection(first), connection(second)]).await;
        let mut stream = open(&server).await;
        let error = read_to_error(&mut stream, &seqs).await;
        assert!(matches!(error, Error::Response(_)), "{error:?}");
        assert!(
            error
                .to_string()
                .contains("a second start frame on one connection"),
            "{error}"
        );
        assert_eq!(server.received().len(), 2);
    }
}
