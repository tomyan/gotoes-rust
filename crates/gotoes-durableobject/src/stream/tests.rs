//! The public stream over the shared stream: what it yields, when it is
//! done, its size hint and its start. Not in Go; the shared stream's
//! behaviour is the `SQLite` store's, tested there. Only streams that need
//! no storage are made here: a snapshot's, and a refused query's.

use std::pin::Pin;
use std::task::{Context, Poll, Waker};

use futures_core::{FusedStream, Stream};
use gotoes::{Event, EventKey, EventMetadata, QueryStart, StreamEvent};
use gotoes_testkit::seq;
use serde_json::value::RawValue;
use time::macros::datetime;

use crate::binding::Sql;
use crate::common::SharedStream;
use crate::{Error, QueryStream, WorkersClock};

/// The quote at `at`.
fn quote(at: i64) -> Event {
    let key = EventKey {
        owner: "carrier:acme".to_owned(),
        namespace: "quotes".to_owned(),
        aggregate_type: "delivery".to_owned(),
        aggregate_id: "delivery-1".to_owned(),
        id: format!("quote-{at}"),
    };
    Event {
        metadata: EventMetadata::new(
            seq(at),
            key,
            datetime!(2027-03-03 12:00 UTC),
            "quote_received_v1",
        ),
        data: RawValue::from_string("{\"price\":\"12.50\"}".to_owned()).expect("JSON"),
    }
}

fn stream(shared: SharedStream<Sql, WorkersClock>) -> QueryStream {
    QueryStream::new(shared)
}

/// The next item, polled once.
fn next(stream: &mut QueryStream) -> Poll<Option<Result<StreamEvent, Error>>> {
    Pin::new(stream).poll_next(&mut Context::from_waker(Waker::noop()))
}

/// The future's output, polled once: the store's futures complete then.
fn now<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("pending at the first poll"),
    }
}

/// The stream's next item is the quote at `at`.
fn yields(stream: &mut QueryStream, at: i64) {
    let Poll::Ready(Some(Ok(event))) = next(stream) else {
        panic!("no event {at}");
    };
    assert_eq!(event.event.metadata.seq, seq(at));
}

#[test]
fn given_a_snapshot_then_the_stream_yields_its_events_and_ends() {
    let mut snapshot = stream(SharedStream::snapshot(vec![quote(1), quote(2)]));

    assert_eq!(snapshot.size_hint(), (2, Some(2)));
    assert!(!snapshot.is_terminated());
    yields(&mut snapshot, 1);
    yields(&mut snapshot, 2);
    assert!(matches!(next(&mut snapshot), Poll::Ready(None)));
    assert!(snapshot.is_terminated());
    assert_eq!(snapshot.size_hint(), (0, Some(0)));
}

#[test]
fn given_a_refused_query_then_the_stream_yields_the_refusal_and_reports_it_as_its_start() {
    let refusal = Error::Storage {
        detail: "refused".to_owned(),
    };
    let mut refused = stream(SharedStream::refused(refusal.clone()));

    assert!(matches!(next(&mut refused), Poll::Ready(Some(Err(error))) if error == refusal));
    assert_eq!(now(refused.start_after()), Err(refusal.clone()));
    assert_eq!(now(refused.window()), Err(refusal.clone()));
    assert_eq!(now(refused.start_time()), Err(refusal));
}

#[test]
fn given_a_snapshot_then_its_start_is_not_supported() {
    let mut snapshot = stream(SharedStream::snapshot(vec![quote(1)]));

    assert!(matches!(
        now(snapshot.start_after()),
        Err(Error::NotSupported(_))
    ));
}

#[test]
fn given_a_snapshot_then_debug_shows_how_many_events_are_left() {
    let snapshot = stream(SharedStream::snapshot(vec![quote(1)]));

    assert_eq!(
        format!("{snapshot:?}"),
        "QueryStream { historical_left: 1 }"
    );
}
