//! Tests of `ScriptedStream`: its items, its end, a stream made by a
//! function, its answers and their defaults. Go has no such stream; each
//! case is new.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Waker};

use futures_core::Stream;
use gotoes::{
    Event, EventKey, EventMetadata, QueryStart, StartWindow, StreamEvent, StreamState, WindowEnd,
};
use serde_json::value::RawValue;
use time::macros::datetime;

use super::ScriptedStream;
use crate::seq;

/// A carrier's quote stored at `value`.
fn quote(value: i64) -> StreamEvent {
    let key = EventKey {
        owner: "team:demo".to_owned(),
        namespace: "quotes".to_owned(),
        aggregate_type: "delivery".to_owned(),
        aggregate_id: "delivery-1".to_owned(),
        id: format!("quote-{value}"),
    };
    let metadata = EventMetadata::new(
        seq(value),
        key,
        datetime!(2026-12-31 9:30 UTC),
        "quote_received_v1",
    );
    let data = RawValue::from_string(r#"{"carrier":"acme"}"#.to_owned()).expect("JSON");
    StreamEvent {
        event: Event { metadata, data },
        state: StreamState::default(),
    }
}

/// What one poll of `stream` gives, as a sequence or an error's text.
fn poll(stream: &mut ScriptedStream<String>) -> Poll<Option<Result<i64, String>>> {
    let mut context = Context::from_waker(Waker::noop());
    Pin::new(stream)
        .poll_next(&mut context)
        .map(|item| item.map(|item| item.map(|event| event.event.metadata.seq.get())))
}

/// The output of `future`, which must be ready at its first poll.
fn now<T>(future: impl Future<Output = T>) -> T {
    let mut context = Context::from_waker(Waker::noop());
    match std::pin::pin!(future).poll(&mut context) {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("the answer was not ready"),
    }
}

#[test]
fn given_items_then_each_is_yielded_in_order_an_error_among_them_then_none_at_every_poll() {
    let mut stream = ScriptedStream::new([Ok(quote(1)), Err("refused".to_owned()), Ok(quote(2))]);

    assert_eq!(poll(&mut stream), Poll::Ready(Some(Ok(1))));
    assert_eq!(
        poll(&mut stream),
        Poll::Ready(Some(Err("refused".to_owned())))
    );
    assert_eq!(poll(&mut stream), Poll::Ready(Some(Ok(2))));
    assert_eq!(poll(&mut stream), Poll::Ready(None));
    assert_eq!(poll(&mut stream), Poll::Ready(None));
}

#[test]
fn given_a_function_then_every_poll_is_its_answer_and_dropping_the_stream_drops_it() {
    struct Counted(Arc<AtomicUsize>);
    impl Drop for Counted {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    let drops = Arc::new(AtomicUsize::new(0));
    let counted = Counted(Arc::clone(&drops));
    let mut polls = 0;
    let mut stream = ScriptedStream::polled_by(move |_| {
        let _held = &counted;
        polls += 1;
        match polls {
            1 => Poll::Pending,
            2 => Poll::Ready(Some(Ok(quote(7)))),
            _ => Poll::Ready(None),
        }
    });

    assert_eq!(poll(&mut stream), Poll::Pending);
    assert_eq!(poll(&mut stream), Poll::Ready(Some(Ok(7))));
    assert_eq!(poll(&mut stream), Poll::Ready(None));
    assert_eq!(drops.load(Ordering::SeqCst), 0);
    drop(stream);
    assert_eq!(drops.load(Ordering::SeqCst), 1);
}

#[test]
fn given_no_answers_then_each_is_none_at_every_call() {
    let mut stream = ScriptedStream::<String>::new([]);

    for _ in 0..2 {
        assert_eq!(now(stream.start_after()), Ok(None));
        assert_eq!(now(stream.window()), Ok(None));
        assert_eq!(now(stream.start_time()), Ok(None));
    }
}

#[test]
fn given_answers_then_each_is_given_at_every_call_and_a_second_replaces_the_first() {
    let end = WindowEnd {
        seq: seq(4),
        created: datetime!(2026-12-31 9:30 UTC),
    };
    let window = StartWindow::Events {
        count: std::num::NonZeroU32::MIN,
        first: end,
        last: end,
    };
    let mut stream = ScriptedStream::<String>::new([])
        .with_start_after(Err("first".to_owned()))
        .with_start_after(Ok(Some(seq(3))))
        .with_window(Ok(Some(window)))
        .with_start_time(Err("no time".to_owned()));

    for _ in 0..2 {
        assert_eq!(now(stream.start_after()), Ok(Some(seq(3))));
        assert_eq!(now(stream.window()), Ok(Some(window)));
        assert_eq!(now(stream.start_time()), Err("no time".to_owned()));
    }
}

#[test]
fn given_answers_then_debug_writes_them() {
    let stream = ScriptedStream::<String>::new([]).with_start_after(Ok(Some(seq(3))));

    assert_eq!(
        format!("{stream:?}"),
        "ScriptedStream { start_after: Ok(Some(Seq(3))), window: Ok(None), start_time: Ok(None), .. }"
    );
}
