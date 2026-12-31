//! What the tests of a live stream share (factoring finding 161): the
//! frames of a section 7 stream, a connection that sends them, and the
//! reading of a stream and of the requests sent.

use std::time::Duration;

use futures_core::FusedStream;
use gotoes::{Delivery, EventStore, QueryOptions};
use gotoes_client::{Error, QueryStream};

use crate::seq;
use crate::support::{Piece, Server, Step, Within, event_object, next_item};

pub(crate) const EVENT_STREAM: (&str, &str) = ("content-type", "text/event-stream");

pub(crate) fn send(text: &str) -> Piece {
    Piece::Send(text.to_owned())
}

pub(crate) fn start(id: i64) -> Piece {
    Piece::Send(format!("id: {id}\n\n"))
}

/// A start frame with `window`, the JSON of a `latest_n` query's window,
/// on its `data:` line (slice Q2).
pub(crate) fn start_with_window(id: i64, window: &str) -> Piece {
    Piece::Send(format!("id: {id}\ndata: {{\"window\":{window}}}\n\n"))
}

pub(crate) fn event(id: i64) -> Piece {
    Piece::Send(format!(
        "id: {id}\nevent: quote_received_v1\ndata: {}\n\n",
        event_object(id)
    ))
}

pub(crate) fn stream_end() -> Piece {
    send("event: gotoes.stream_end\ndata: {}\n\n")
}

/// A connection answered 200 with `pieces`.
pub(crate) fn connection(pieces: Vec<Piece>) -> Step {
    Step::Stream(vec![EVENT_STREAM], pieces)
}

pub(crate) fn live() -> QueryOptions {
    QueryOptions::default().with_delivery(Delivery::Live)
}

pub(crate) async fn open(server: &Server) -> QueryStream {
    server
        .client()
        .query_events(Vec::new(), live())
        .within()
        .await
}

/// The sequences read from `stream` up to its end.
pub(crate) async fn read_to_end(stream: &mut QueryStream) -> Vec<i64> {
    let mut seqs = Vec::new();
    while let Some(item) = next_item(stream).await {
        seqs.push(item.expect("an event").event.metadata.seq.get());
    }
    assert!(stream.is_terminated());
    seqs
}

/// The error `stream` yields after `seqs`, which it yields again on the
/// next poll.
pub(crate) async fn read_to_error(stream: &mut QueryStream, seqs: &[i64]) -> Error {
    for &expected in seqs {
        let item = next_item(stream).await.expect("an item").expect("an event");
        assert_eq!(item.event.metadata.seq, seq(expected));
    }
    let error = next_item(stream)
        .await
        .expect("an item")
        .expect_err("an error");
    let again = next_item(stream)
        .await
        .expect("again")
        .expect_err("the error again");
    assert_eq!(again.to_string(), error.to_string());
    error
}

/// The `Last-Event-ID` of each request `server` received, each request
/// carrying at most one.
pub(crate) fn last_event_ids(server: &Server) -> Vec<Option<String>> {
    server
        .received()
        .iter()
        .map(|request| {
            assert!(request.headers.get_all("last-event-id").iter().count() <= 1);
            request
                .headers
                .get("last-event-id")
                .map(|value| value.to_str().expect("text").to_owned())
        })
        .collect()
}

/// The time between each request `server` received and the next.
pub(crate) fn gaps(server: &Server) -> Vec<Duration> {
    let times: Vec<_> = server.received().iter().map(|request| request.at).collect();
    times.windows(2).map(|pair| pair[1] - pair[0]).collect()
}
