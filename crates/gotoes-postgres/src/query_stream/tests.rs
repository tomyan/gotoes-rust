//! Tests of the stream's states that read nothing from a database: a
//! refusal, and events already read. The historical read is tested in
//! `database_tests::read_tests`.

use std::pin::Pin;
use std::task::{Context, Poll, Waker};

use futures_core::{FusedStream, Stream};
use gotoes::{
    Clock, Event, EventKey, EventMetadata, Origin, Seq, StoreError, StoreErrorKind, StreamState,
};
use serde_json::value::RawValue;
use time::macros::datetime;

use super::{QueryStream, Refusal};
use crate::{ConnectionSource, Error};

fn poll<S, C>(stream: &mut QueryStream<S, C>) -> Poll<Option<Result<gotoes::StreamEvent, Error>>>
where
    S: ConnectionSource + 'static,
    C: Clock + 'static,
{
    let mut context = Context::from_waker(Waker::noop());
    Pin::new(stream).poll_next(&mut context)
}

fn event(seq: i64) -> Event {
    let key = EventKey {
        owner: "parcel_co".to_owned(),
        namespace: "quotes".to_owned(),
        aggregate_type: "delivery".to_owned(),
        aggregate_id: "delivery-1".to_owned(),
        id: format!("quote-{seq}"),
    };
    let seq = Seq::try_from(seq).expect("a sequence from 1");
    let created = datetime!(2026-12-05 09:00:00 UTC);
    Event {
        metadata: EventMetadata::new(seq, key, created, "quote_received_v1", Origin::default()),
        data: RawValue::from_string("{}".to_owned()).expect("JSON"),
    }
}

/// The event the stream gives at once.
fn ready_event(stream: &mut Stream_) -> gotoes::StreamEvent {
    match poll(stream) {
        Poll::Ready(Some(Ok(read))) => read,
        other => panic!("want an event, got {other:?}"),
    }
}

type Stream_ = QueryStream<deadpool_postgres::Pool, gotoes::SystemClock>;

// Go: stream.ErrorStream returns its error from every Next; no Go test of
// the PostgreSQL store's refused stream.
#[test]
fn given_a_refused_query_then_every_poll_gives_its_error_and_the_stream_never_ends() {
    let mut stream: Stream_ = QueryStream::refused(Refusal::NotStarted);
    for _ in 0..3 {
        let Poll::Ready(Some(Err(error))) = poll(&mut stream) else {
            panic!("a refusal");
        };
        assert_eq!(error.kind(), StoreErrorKind::StoreNotStarted);
        assert_eq!(error.to_string(), "store not started");
    }
    assert!(!stream.is_terminated());
    assert_eq!(format!("{stream:?}"), r#"QueryStream { state: "refused" }"#);
}

// Go: no form; an option this store does not know (rows review finding 7).
#[test]
fn given_an_option_not_supported_then_each_poll_names_it() {
    let mut stream: Stream_ = QueryStream::refused(Refusal::NotSupported("this start"));
    let Poll::Ready(Some(Err(error))) = poll(&mut stream) else {
        panic!("a refusal");
    };
    assert_eq!(error.kind(), StoreErrorKind::NotSupported);
    assert_eq!(error.to_string(), "this start is not supported");
}

// Go: the snapshot builder's SliceStream carries no positions
// (snapshot_append.go:71); no Go test.
#[test]
fn given_events_already_read_then_each_is_given_in_order_without_a_position_then_the_end() {
    let mut stream: Stream_ = QueryStream::of_events(vec![event(3), event(5)]);
    assert_eq!(format!("{stream:?}"), r#"QueryStream { state: "reading" }"#);
    let read = [ready_event(&mut stream), ready_event(&mut stream)]
        .map(|read| (read.event.metadata.seq.get(), read.state));
    assert_eq!(
        read,
        [(3, StreamState::default()), (5, StreamState::default())]
    );
    let ends = [
        stream.is_terminated(),
        matches!(poll(&mut stream), Poll::Ready(None)),
        stream.is_terminated(),
        matches!(poll(&mut stream), Poll::Ready(None)),
    ];
    assert_eq!(ends, [false, true, true, true]);
    assert_eq!(format!("{stream:?}"), r#"QueryStream { state: "ended" }"#);
}

// Go: no form; the stream's Debug.
#[test]
fn given_no_events_already_read_then_the_stream_is_written_as_ended() {
    let stream: Stream_ = QueryStream::of_events(Vec::new());
    assert_eq!(format!("{stream:?}"), r#"QueryStream { state: "ended" }"#);
}
