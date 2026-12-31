//! What the tests of a historical query share (factoring finding 161):
//! the lines of a section 6 response, a server that answers with them, and
//! the reading of a stream and of the requests sent.

use std::num::NonZeroU32;

use futures_core::FusedStream;
use gotoes::{EventStore, Filter, QueryOptions};
use gotoes_client::{Error, QueryStream};
use serde_json::Value;

use crate::support::{Piece, Server, Step, Within, event_object, next_item};

pub(crate) const NDJSON: (&str, &str) = ("content-type", "application/x-ndjson");

pub(crate) fn line(text: &str) -> Piece {
    Piece::Send(format!("{text}\n"))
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

pub(crate) fn count(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("a test's count is 1 or more")
}

pub(crate) fn event(seq: i64) -> Piece {
    line(&format!(r#"{{"event":{}}}"#, event_object(seq)))
}

pub(crate) fn done() -> Piece {
    line(r#"{"done":true}"#)
}

/// A response of these events, then the end when `ends`, or cut off.
pub(crate) fn response(seqs: &[i64], ends: bool) -> Step {
    let mut pieces: Vec<Piece> = std::iter::once(start_line())
        .chain(seqs.iter().map(|seq| event(*seq)))
        .collect();
    if ends {
        pieces.push(done());
    }
    Step::Stream(vec![NDJSON], pieces)
}

/// Every event `stream` yields, to its end; or the first error.
pub(crate) async fn read(stream: &mut QueryStream) -> Result<Vec<i64>, Error> {
    let mut seqs = Vec::new();
    while let Some(item) = next_item(stream).await {
        seqs.push(item?.event.metadata.seq.get());
    }
    assert!(stream.is_terminated());
    Ok(seqs)
}

/// The options of each request the server received.
pub(crate) fn sent_options(server: &Server) -> Vec<Value> {
    server
        .received()
        .iter()
        .map(|received| {
            let body: Value = serde_json::from_slice(&received.body).expect("JSON");
            body["options"].clone()
        })
        .collect()
}
