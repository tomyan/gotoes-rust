//! The public stream over the shared stream: what it yields, when it is
//! done, its size hint and its start. Not in Go; the shared stream's
//! behaviour is the `SQLite` store's, tested there. Only streams that need
//! no storage are made here: a snapshot's, and a refused query's.

use std::pin::Pin;
use std::task::{Context, Poll, Waker};

use futures_core::{FusedStream, Stream};
use gotoes::{QueryStart, StreamEvent};
use gotoes_testkit::{ready_now, seq};

use crate::binding::Sql;
use crate::common::SharedStream;
use crate::common::fixture_tests::quote;
use crate::{Error, QueryStream, WorkersClock};

fn stream(shared: SharedStream<Sql, WorkersClock>) -> QueryStream {
    QueryStream::new(shared)
}

/// The next item, polled once.
fn next(stream: &mut QueryStream) -> Poll<Option<Result<StreamEvent, Error>>> {
    Pin::new(stream).poll_next(&mut Context::from_waker(Waker::noop()))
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
    assert_eq!(ready_now(refused.start_after()), Err(refusal.clone()));
    assert_eq!(ready_now(refused.window()), Err(refusal.clone()));
    assert_eq!(ready_now(refused.start_time()), Err(refusal));
}

#[test]
fn given_a_snapshot_then_its_start_is_not_supported() {
    let mut snapshot = stream(SharedStream::snapshot(vec![quote(1)]));

    assert!(matches!(
        ready_now(snapshot.start_after()),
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
