//! The live streams' registrations, their wake-up and their close. Go:
//! `memorystore/subscription.go`, `notifySubscribers` and
//! `removeSubscription` (`memorystore/store.go`); the stores' own
//! `live/tests.rs` run the cases of Go's live tests on each store.

use std::sync::Arc;
use std::task::{Poll, Waker};

use gotoes::QueryOptions;

use crate::fixture_tests::{
    Counting, Source, appended_at, live_stream, poll_with, quote_at, ready, selection_of,
};
use crate::{Error, Subscribers};

#[test]
fn given_registrations_when_each_is_dropped_then_only_its_own_is_removed() {
    let subscribers = Subscribers::default();
    assert!(subscribers.is_empty());

    let first = subscribers.register(selection_of(None));
    let second = subscribers.register(selection_of(None));
    let third = subscribers.clone().register(selection_of(None));
    assert_eq!(subscribers.len(), 3);
    assert!(!subscribers.is_empty());

    drop(second);
    assert_eq!(subscribers.len(), 2);
    drop(first);
    assert_eq!(subscribers.len(), 1);
    drop(third);
    assert!(subscribers.is_empty());
}

#[test]
fn given_a_registration_then_debug_writes_the_count_and_whether_it_is_closed() {
    let subscribers = Subscribers::default();
    let subscription = subscribers.register(selection_of(None));

    assert_eq!(
        format!("{subscribers:?}"),
        "Subscribers { registered: 1, .. }"
    );
    assert_eq!(
        format!("{subscription:?}"),
        "Subscription { closed: false, .. }"
    );
    subscribers.close_all();
    assert_eq!(
        format!("{subscription:?}"),
        "Subscription { closed: true, .. }"
    );
    assert_eq!(
        format!("{subscribers:?}"),
        "Subscribers { registered: 0, .. }"
    );
}

// Go: notifySubscribers signals each subscription whose query matches an
// appended event, and no other.
#[test]
fn given_waiting_streams_when_events_are_appended_then_only_those_that_select_one_are_woken() {
    let subscribers = Subscribers::default();
    let source = Source::default();
    let options = QueryOptions::default();
    let mut quotes = live_stream(&source, &subscribers, Some("quotes"), &options, None);
    let mut orders = live_stream(&source, &subscribers, Some("orders"), &options, None);
    let quotes_waker = Arc::new(Counting::default());
    let orders_waker = Arc::new(Counting::default());
    assert!(poll_with(&mut quotes, &Waker::from(Arc::clone(&quotes_waker))).is_pending());
    assert!(poll_with(&mut orders, &Waker::from(Arc::clone(&orders_waker))).is_pending());

    let appended = [
        quote_at(1, "quotes", "quote-1"),
        quote_at(2, "news", "note-1"),
    ];
    subscribers.wake(&appended, appended_at());

    assert_eq!(quotes_waker.wakes(), 1);
    assert_eq!(orders_waker.wakes(), 0);
    // A wake takes the waker: a second append before the next poll finds
    // none to wake.
    subscribers.wake(&appended, appended_at());
    assert_eq!(quotes_waker.wakes(), 1);
}

// Go: the streams Lifecycle.Close closes are marked closed, woken, and
// forgotten; each then yields ErrStreamClosed at every poll, before any
// event it has not delivered.
#[test]
fn given_waiting_streams_when_all_are_closed_then_each_is_woken_and_yields_stream_closed() {
    let subscribers = Subscribers::default();
    let source = Source::default();
    let options = QueryOptions::default();
    let mut stream = live_stream(&source, &subscribers, None, &options, None);
    let waker = Arc::new(Counting::default());
    assert!(poll_with(&mut stream, &Waker::from(Arc::clone(&waker))).is_pending());

    source.push(quote_at(1, "quotes", "quote-1"));
    subscribers.close_all();

    assert_eq!(waker.wakes(), 1);
    assert!(subscribers.is_empty());
    for _ in 0..2 {
        assert!(matches!(
            ready(&mut stream),
            Poll::Ready(Some(Err(Error::StreamClosed)))
        ));
    }
    // Only the poll before the close read the store.
    assert_eq!(source.reads(), [None]);
}

// A poll keeps its waker before it reads, and a later poll's waker takes
// its place.
#[test]
fn given_a_stream_polled_twice_when_an_event_is_appended_then_the_last_poll_s_waker_is_woken() {
    let subscribers = Subscribers::default();
    let source = Source::default();
    let mut stream = live_stream(&source, &subscribers, None, &QueryOptions::default(), None);
    let first = Arc::new(Counting::default());
    let second = Arc::new(Counting::default());
    assert!(poll_with(&mut stream, &Waker::from(Arc::clone(&first))).is_pending());
    assert!(poll_with(&mut stream, &Waker::from(Arc::clone(&second))).is_pending());

    subscribers.wake(&[quote_at(1, "quotes", "quote-1")], appended_at());

    assert_eq!(first.wakes(), 0);
    assert_eq!(second.wakes(), 1);
}

#[test]
fn given_a_live_stream_when_it_is_dropped_then_its_registration_is_removed() {
    let subscribers = Subscribers::default();
    let source = Source::default();
    let stream = live_stream(&source, &subscribers, None, &QueryOptions::default(), None);
    assert_eq!(subscribers.len(), 1);

    drop(stream);

    assert!(subscribers.is_empty());
}
