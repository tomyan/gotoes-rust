//! The stream a query gives and its `QueryStart` answers: a refusal, a
//! historical read, a snapshot and a live read. Go: the three streams of
//! the memory store's `QueryEvents`; the stores' own tests run the cases
//! of Go's query and live tests on each store.

use std::future::Future;
use std::num::NonZeroU32;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use futures_core::{FusedStream, Stream};
use gotoes::{Event, NotSupported, QueryOptions, QueryStart, Seq, Start, StartWindow};

use crate::fixture_tests::{
    Source, appended_at, ended, failure, live_stream, next_event, quote_at, ready, seq,
};
use crate::{Error, QueryStream, Started, Subscribers};

type Stream_ = QueryStream<Source, String>;

/// `future` polled once: the stream's `QueryStart` futures complete the
/// first time they are polled.
fn now<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("the stream's future waited"),
    }
}

/// What `stream`'s three `QueryStart` calls answer.
type Answers = (
    Result<Option<Seq>, Error<String>>,
    Result<Option<StartWindow>, Error<String>>,
    Result<Option<time::OffsetDateTime>, Error<String>>,
);

fn answers(stream: &mut Stream_) -> Answers {
    (
        now(stream.start_after()),
        now(stream.window()),
        now(stream.start_time()),
    )
}

fn quotes(count: i64) -> Vec<Event> {
    (1..=count)
        .map(|value| quote_at(value, "quotes", &format!("quote-{value}")))
        .collect()
}

// Go: stream.ErrorStream returns its error from every Next.
#[test]
fn given_a_refused_query_then_every_poll_and_every_start_answer_is_its_refusal() {
    let refusal = Error::Store("disk I/O error".to_owned());
    let mut stream = Stream_::refused(refusal.clone());

    for _ in 0..2 {
        assert_eq!(failure(&mut stream), refusal.clone());
    }
    assert_eq!(
        answers(&mut stream),
        (
            Err(refusal.clone()),
            Err(refusal.clone()),
            Err(refusal.clone())
        )
    );
    assert!(!stream.is_terminated());
    assert_eq!(stream.size_hint(), (0, None));
    assert_eq!(
        format!("{stream:?}"),
        r#"QueryStream { refused: Store("disk I/O error") }"#
    );
}

/// Asserts that `event` is offline, and is the event at `value`, its
/// position.
fn assert_offline_at(event: &gotoes::StreamEvent, value: i64) {
    assert_eq!(event.event.metadata.seq, seq(value));
    assert!(!event.state.online);
    assert_eq!(event.state.position.seq, Some(seq(value)));
}

// Go: deliveringStream over a stream.SliceStream: each event offline, its
// sequence its position, then the end.
#[test]
fn given_a_historical_read_then_each_event_is_offline_at_its_sequence_then_the_stream_ends() {
    let mut stream = Stream_::historical(quotes(2), Started::after(None));

    for value in 1..=2 {
        assert_offline_at(&next_event(&mut stream), value);
    }
    assert!(!stream.is_terminated());
    assert!(ended(&mut stream));
    assert!(stream.is_terminated());
    assert!(ended(&mut stream));
}

#[test]
fn given_a_historical_read_then_what_it_holds_and_where_it_started_are_reported() {
    let mut stream = Stream_::historical(quotes(2), Started::after(Some(seq(7))));
    assert_eq!(stream.size_hint(), (2, Some(2)));
    assert_eq!(format!("{stream:?}"), "QueryStream { historical_left: 2 }");

    while !ended(&mut stream) {}

    assert_eq!(stream.size_hint(), (0, Some(0)));
    assert_eq!(format!("{stream:?}"), "QueryStream { ended: true }");
    assert_eq!(answers(&mut stream), (Ok(Some(seq(7))), Ok(None), Ok(None)));
}

// Go has no start for a snapshot's stream: it is not a query's.
#[test]
fn given_a_snapshot_then_its_events_are_yielded_and_its_start_is_not_supported() {
    let mut stream = Stream_::snapshot(quotes(1));
    let unsupported = Error::NotSupported(NotSupported::new("the start of a snapshot's stream"));

    assert_eq!(next_event(&mut stream).event.metadata.seq, seq(1));
    assert_eq!(
        answers(&mut stream),
        (
            Err(unsupported.clone()),
            Err(unsupported.clone()),
            Err(unsupported)
        )
    );
}

#[test]
fn given_each_start_then_the_start_reported_is_the_resolved_one_with_a_time_start_s_time() {
    let at = appended_at();
    let source = Source::holding(quotes(3));
    let subscribers = Subscribers::default();
    let starts = [
        (Start::Time(at), None, Some(at)),
        (Start::AfterSeq(seq(2)), Some(seq(2)), None),
        (Start::Now, Some(seq(3)), None),
        (Start::Beginning, None, None),
    ];
    for (start, after, time) in starts {
        let options = QueryOptions::default().with_start(start.clone());
        let mut stream = live_stream(&source, &subscribers, None, &options, Some(3));
        assert_eq!(
            answers(&mut stream),
            (Ok(after), Ok(None), Ok(time)),
            "{start:?}"
        );
    }
}

#[test]
fn given_a_latest_n_start_then_its_window_is_reported_and_the_read_starts_below_it() {
    let source = Source::holding(quotes(3));
    let latest = QueryOptions::default().with_start(Start::LatestN(NonZeroU32::MIN));
    let mut stream = live_stream(&source, &Subscribers::default(), None, &latest, Some(3));

    let (start_after, window, _) = answers(&mut stream);

    assert_eq!(start_after, Ok(Some(seq(2))));
    assert!(matches!(window, Ok(Some(StartWindow::Events { .. }))));
    assert_eq!(next_event(&mut stream).event.metadata.seq, seq(3));
}

// Go: liveEventStream.Next delivers stored events, then waits; an event
// appended after the query was made is online.
#[test]
fn given_a_live_read_then_events_stored_when_it_was_made_are_offline_and_later_ones_online() {
    let source = Source::holding(quotes(2));
    let options = QueryOptions::default();
    let mut stream = live_stream(&source, &Subscribers::default(), None, &options, Some(2));

    assert!(!next_event(&mut stream).state.online);
    let second = next_event(&mut stream);
    assert!(!second.state.online);
    assert_eq!(second.state.position.seq, Some(seq(2)));
    assert!(ready(&mut stream).is_pending());

    source.push(quote_at(3, "quotes", "quote-3"));
    let third = next_event(&mut stream);
    assert!(third.state.online);
    assert_eq!(
        source.reads(),
        [None, Some(seq(1)), Some(seq(2)), Some(seq(2))]
    );
}

#[test]
fn given_a_live_read_then_debug_writes_its_position_and_it_has_no_end() {
    let source = Source::holding(quotes(2));
    let options = QueryOptions::default();
    let mut stream = live_stream(&source, &Subscribers::default(), None, &options, Some(2));
    let live_after = |at: Option<i64>| format!("QueryStream {{ live_after: {:?} }}", at.map(seq));
    assert_eq!(format!("{stream:?}"), live_after(None));

    assert_eq!(next_event(&mut stream).event.metadata.seq, seq(1));

    assert_eq!(format!("{stream:?}"), live_after(Some(1)));
    assert_eq!(stream.size_hint(), (0, None));
    assert!(!stream.is_terminated());
}

// Not in Go, whose live streams have no limit: a live read with a limit
// ends after that many events, and its registration is removed.
#[test]
fn given_a_live_read_with_a_limit_then_it_ends_after_that_many_events() {
    let source = Source::holding(quotes(3));
    let subscribers = Subscribers::default();
    let options = QueryOptions::default().with_limit(NonZeroU32::new(2).expect("2"));
    let mut stream = live_stream(&source, &subscribers, None, &options, Some(3));
    assert_eq!(next_event(&mut stream).event.metadata.seq, seq(1));
    assert_eq!(next_event(&mut stream).event.metadata.seq, seq(2));
    assert!(!stream.is_terminated());

    assert!(ended(&mut stream));

    assert!(stream.is_terminated());
    assert!(subscribers.is_empty());
    assert_eq!(source.reads().len(), 2);
}

// The SQLite store's live read (slice SQ1): a failed read is yielded, does
// not count towards the limit, and the next poll reads again from the same
// position.
#[test]
fn given_a_live_read_whose_read_fails_then_the_failure_is_yielded_and_the_next_poll_reads_again() {
    let source = Source::holding(quotes(2));
    let subscribers = Subscribers::default();
    let options = QueryOptions::default().with_limit(NonZeroU32::new(2).expect("2"));
    let mut stream = live_stream(&source, &subscribers, None, &options, Some(2));
    assert_eq!(next_event(&mut stream).event.metadata.seq, seq(1));

    source.fail(true);
    let failed = Error::Store("disk I/O error".to_owned());
    assert_eq!(failure(&mut stream), failed.clone());
    assert_eq!(failure(&mut stream), failed);
    source.fail(false);

    assert_eq!(next_event(&mut stream).event.metadata.seq, seq(2));
    assert_eq!(
        source.reads(),
        [None, Some(seq(1)), Some(seq(1)), Some(seq(1))]
    );
    assert!(ended(&mut stream));
}

// Go: a closed live stream's start is ErrStreamClosed, as its next item is.
#[test]
fn given_a_closed_live_read_then_its_start_answers_are_stream_closed() {
    let source = Source::holding(quotes(1));
    let subscribers = Subscribers::default();
    let options = QueryOptions::default().with_start(Start::AfterSeq(seq(1)));
    let mut stream = live_stream(&source, &subscribers, None, &options, Some(1));
    assert_eq!(answers(&mut stream).0, Ok(Some(seq(1))));

    subscribers.close_all();

    assert_eq!(
        answers(&mut stream),
        (
            Err(Error::StreamClosed),
            Err(Error::StreamClosed),
            Err(Error::StreamClosed)
        )
    );
}

#[test]
fn given_two_starts_then_started_compares_by_what_it_reports() {
    assert_eq!(Started::after(Some(seq(4))), Started::after(Some(seq(4))));
    assert_ne!(Started::after(Some(seq(4))), Started::after(None));
}
