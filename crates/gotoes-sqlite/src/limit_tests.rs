//! The query option `limit` (founder decision 87) on the memory store: a
//! historical read takes the first `limit` events it selects, and a live
//! read ends after its `limit`-th event. Go has no such option, so no Go
//! test is ported here; the store-independent cases run from
//! `tests/contracts.rs` through `gotoes-testkit`'s `assert_all_stores`.

use std::num::NonZeroU32;
use std::task::Poll;

use futures_core::FusedStream;
use gotoes::{Clock, Delivery, EventParams, EventStore, QueryOptions, QueryStart, Seq, Start};

use crate::SqliteStore;
use crate::fixture_tests::{Blocking, Now, ids, quote_received, ready, seq, started};

fn count(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("a test's count is 1 or more")
}

/// Appends the quote `id` from carrier `carrier`.
fn append<C: Clock + 'static>(store: &SqliteStore<C>, id: &str, carrier: &str) -> Seq {
    store
        .add_event_now(
            EventParams::new("delivery", "delivery-1", quote_received(carrier, "1")).with_id(id),
        )
        .expect("appended")
}

fn read<C: Clock + 'static>(store: &SqliteStore<C>, options: &QueryOptions) -> Vec<String> {
    ids(&store.read_events(&[], options).expect("read"))
}

/// A store, not started, holding the quotes `q1` to `q5`.
fn five() -> SqliteStore {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    for index in 1..=5 {
        append(&store, &format!("q{index}"), "acme");
    }
    store
}

#[test]
fn given_a_limit_when_read_then_the_first_that_many_are_returned() {
    let store = five();
    for (limit, expected) in [
        (1, &["q1"][..]),
        (3, &["q1", "q2", "q3"]),
        (5, &["q1", "q2", "q3", "q4", "q5"]),
        (9, &["q1", "q2", "q3", "q4", "q5"]),
    ] {
        let options = QueryOptions::default().with_limit(count(limit));
        assert_eq!(read(&store, &options), expected, "limit {limit}");
    }
}

#[test]
fn given_a_limit_after_a_sequence_then_it_counts_from_the_start() {
    let store = five();
    let options = QueryOptions::default()
        .with_start(Start::AfterSeq(seq(2)))
        .with_limit(count(2));
    assert_eq!(read(&store, &options), ["q3", "q4"]);
}

#[test]
fn given_a_limit_with_latest_n_then_the_oldest_of_the_latest_n_are_returned() {
    let store = five();
    let latest = |n, limit| {
        let options = QueryOptions::default()
            .with_start(Start::LatestN(count(n)))
            .with_limit(count(limit));
        read(&store, &options)
    };
    assert_eq!(latest(3, 2), ["q3", "q4"]);
    assert_eq!(latest(3, 3), ["q3", "q4", "q5"]);
    assert_eq!(latest(3, 7), ["q3", "q4", "q5"]);
    assert_eq!(latest(9, 2), ["q1", "q2"]);
}

#[test]
fn given_a_limit_and_an_upper_bound_then_the_read_ends_at_whichever_comes_first() {
    let store = five();
    let bounded = |to, limit| {
        let options = QueryOptions::default()
            .with_to_seq(seq(to))
            .with_limit(count(limit));
        read(&store, &options)
    };
    assert_eq!(bounded(2, 4), ["q1", "q2"]);
    assert_eq!(bounded(4, 2), ["q1", "q2"]);
}

#[test]
fn given_a_limit_on_a_historical_read_from_now_then_nothing_is_returned() {
    let store = five();
    let options = QueryOptions::default()
        .with_start(Start::Now)
        .with_limit(count(2));
    assert!(read(&store, &options).is_empty());
}

/// The next item of `stream` that is ready: an event's ID, `None` at the
/// end, or a panic when the stream waits or fails.
fn next_id<C: Clock>(stream: &mut crate::QueryStream<C>) -> Option<String> {
    match ready(stream) {
        Poll::Ready(Some(Ok(item))) => Some(item.event.metadata.id),
        Poll::Ready(None) => None,
        Poll::Ready(Some(Err(error))) => panic!("an error: {error}"),
        Poll::Pending => panic!("the stream waited"),
    }
}

fn live(start: Start, limit: u32) -> QueryOptions {
    QueryOptions::default()
        .with_start(start)
        .with_delivery(Delivery::Live)
        .with_limit(count(limit))
}

#[tokio::test]
async fn given_a_live_read_with_a_limit_then_it_ends_after_stored_and_appended_events() {
    let store = started();
    append(&store, "q1", "acme");
    append(&store, "q2", "acme");
    let mut stream = store
        .query_events(Vec::new(), live(Start::Beginning, 3))
        .now();
    assert_eq!(next_id(&mut stream).as_deref(), Some("q1"));
    assert_eq!(next_id(&mut stream).as_deref(), Some("q2"));
    assert!(ready(&mut stream).is_pending(), "the third is not appended");
    assert!(!stream.is_terminated());
    append(&store, "q3", "acme");
    assert_eq!(next_id(&mut stream).as_deref(), Some("q3"));
    assert_eq!(next_id(&mut stream), None);
    assert!(stream.is_terminated());
    append(&store, "q4", "acme");
    assert_eq!(next_id(&mut stream), None, "it stays ended");
    assert_eq!(
        store.shared().subscribers().len(),
        0,
        "its registration is dropped"
    );
}

#[tokio::test]
async fn given_a_live_read_from_now_with_a_limit_then_it_counts_appended_events_only() {
    let store = five();
    store.start().expect("started");
    let mut stream = store.query_events(Vec::new(), live(Start::Now, 1)).now();
    assert_eq!(stream.start_after().await.expect("a start"), Some(seq(5)));
    append(&store, "q6", "acme");
    append(&store, "q7", "acme");
    assert_eq!(next_id(&mut stream).as_deref(), Some("q6"));
    assert_eq!(next_id(&mut stream), None);
}

#[tokio::test]
async fn given_a_live_read_of_latest_n_with_a_larger_limit_then_appended_events_make_up_the_count()
{
    let store = five();
    store.start().expect("started");
    let mut stream = store
        .query_events(Vec::new(), live(Start::LatestN(count(2)), 3))
        .now();
    assert_eq!(next_id(&mut stream).as_deref(), Some("q4"));
    assert_eq!(next_id(&mut stream).as_deref(), Some("q5"));
    assert!(ready(&mut stream).is_pending());
    append(&store, "q6", "acme");
    assert_eq!(next_id(&mut stream).as_deref(), Some("q6"));
    assert_eq!(next_id(&mut stream), None);
}

#[tokio::test]
async fn given_a_live_read_with_a_limit_when_the_store_closes_first_then_it_is_closed() {
    let store = five();
    store.start().expect("started");
    let mut stream = store
        .query_events(Vec::new(), live(Start::Beginning, 9))
        .now();
    assert_eq!(next_id(&mut stream).as_deref(), Some("q1"));
    store.close();
    assert!(matches!(
        ready(&mut stream),
        Poll::Ready(Some(Err(crate::Error::StreamClosed)))
    ));
    assert!(!stream.is_terminated(), "an error does not end it");
}

#[tokio::test]
async fn given_a_live_read_with_a_limit_that_has_ended_when_the_store_closes_then_it_stays_ended() {
    let store = five();
    store.start().expect("started");
    let mut stream = store
        .query_events(Vec::new(), live(Start::Beginning, 1))
        .now();
    assert_eq!(next_id(&mut stream).as_deref(), Some("q1"));
    assert_eq!(next_id(&mut stream), None);
    store.close();
    assert_eq!(next_id(&mut stream), None);
}

#[test]
fn given_a_limit_with_at_least_then_at_least_is_still_checked_and_the_limit_applied() {
    let store = five();
    let at_least = |value| {
        let read = gotoes::HistoricalRead::default().with_at_least(seq(value));
        QueryOptions::default()
            .with_delivery(Delivery::Historical(read))
            .with_limit(count(1))
    };
    assert_eq!(read(&store, &at_least(5)), ["q1"]);
    let refused = store
        .read_events(&[], &at_least(6))
        .expect_err("not committed");
    assert!(
        matches!(refused, crate::Error::SequenceNotCommitted(_)),
        "{refused:?}"
    );
}

// An error is not counted against the limit: a closed stream yields
// StreamClosed on every poll (adversary, slice Q1, survivor B).
#[tokio::test]
async fn given_a_live_read_with_a_limit_when_closed_then_every_poll_is_closed() {
    let store = five();
    store.start().expect("started");
    let mut stream = store
        .query_events(Vec::new(), live(Start::Beginning, 2))
        .now();
    assert_eq!(next_id(&mut stream).as_deref(), Some("q1"));
    store.close();
    for _ in 0..3 {
        assert!(matches!(
            ready(&mut stream),
            Poll::Ready(Some(Err(crate::Error::StreamClosed)))
        ));
    }
    assert!(!stream.is_terminated());
}
