//! Live streams: delivery across the history boundary, `online`, many
//! readers, erasure under a reader, and the store's wake-ups. Go:
//! `memorystore/live_stream_test.go`, `memorystore/stream_test.go`,
//! `TestSqliteStore_LiveStreaming` (`memorystore/store_test.go`) and
//! `memorystore/subscription_test.go`.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

use futures_core::Stream;
use gotoes::{EraserStore, EventStore, Filter, Start};

use crate::fixture_tests::{
    Now, QuoteReceived, live_from, next, next_seqs, quote_received, ready, scope, seqs, started,
};
use crate::{Error, SqliteStore};

/// The namespace Go's live tests read.
fn test_namespace() -> Vec<Filter> {
    vec![Filter::default().with_namespace("test")]
}

/// Go's `appendTestEvents`: `count` events of aggregate `aggregate_id` in
/// the namespace `test`.
async fn append(store: &SqliteStore, aggregate_id: &str, count: usize) {
    for index in 0..count {
        let params = gotoes::EventParams::new(
            "test",
            aggregate_id,
            quote_received("acme", &index.to_string()),
        )
        .with_namespace("test");
        store.add_event(params).await.expect("appended");
    }
}

// Go: TestLiveStreamDeliversEveryEventOnceInOrderAcrossTheHistoryBoundary
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_history_read_in_part_when_events_are_appended_while_it_reads_then_each_is_delivered_once_in_order()
 {
    const HISTORY: usize = 50;
    const FIRST_READ: usize = 10;
    const TAIL: usize = 20;
    for appended in [0, 1, 99, 100, 101, 150, 1000] {
        let store = started();
        append(&store, "a-1", HISTORY).await;
        let mut stream = live_from(&store, test_namespace(), Start::Beginning);
        let mut got = next_seqs(&mut stream, FIRST_READ).await;

        let appender = store.clone();
        let appending = tokio::spawn(async move { append(&appender, "a-1", appended).await });
        got.extend(next_seqs(&mut stream, HISTORY - FIRST_READ + appended).await);
        appending.await.expect("the appends finished");
        append(&store, "a-1", TAIL).await;
        got.extend(next_seqs(&mut stream, TAIL).await);

        let total = i64::try_from(HISTORY + appended + TAIL).expect("fits");
        assert_eq!(got, seqs(1, total), "{appended} appended during the read");
    }
}

// Go: TestLiveStreamOnlineIsFalseForHistoryAndTrueForEventsAppendedAfterItOpened
#[tokio::test]
async fn given_two_events_before_the_stream_and_one_after_then_only_the_last_is_online() {
    let store = started();
    append(&store, "a-1", 2).await;
    let mut stream = live_from(&store, test_namespace(), Start::Beginning);
    append(&store, "a-1", 1).await;

    let mut online = Vec::new();
    for _ in 0..3 {
        let event = next(&mut stream).await.expect("an event");
        assert_eq!(event.state.queued, 0);
        assert_eq!(event.state.position.seq, Some(event.event.metadata.seq));
        assert_eq!(event.state.position.timestamp, None);
        online.push(event.state.online);
    }

    assert_eq!(online, [false, false, true]);
}

// Go: TestLiveStreamNextAfterCloseReturnsStreamClosedEvenWithEventsUnread. Go closes the stream;
// a dropped Rust stream cannot be read, so the store is closed.
#[tokio::test]
async fn given_unread_events_when_the_store_is_closed_then_every_read_is_stream_closed() {
    let store = started();
    append(&store, "a-1", 5).await;
    let mut stream = live_from(&store, test_namespace(), Start::Beginning);
    next(&mut stream).await.expect("an event");

    store.close();

    for _ in 0..2 {
        assert_eq!(
            next(&mut stream).await.map(|_| ()),
            Err(Error::StreamClosed)
        );
    }
}

// Go: TestLiveStreamSubscribersAtDifferentSpeedsEachSeeEveryEventOnceInOrder
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_eight_readers_at_different_speeds_then_each_sees_every_event_once_in_order() {
    const EVENTS: usize = 10_000;
    let store = started();
    let mut readers = Vec::new();
    for reader in 0..8 {
        let mut stream = live_from(&store, test_namespace(), Start::Beginning);
        // The first two are the slow readers.
        readers.push(tokio::spawn(async move {
            read_at_speed(&mut stream, EVENTS, reader < 2).await
        }));
    }

    append(&store, "a-1", EVENTS).await;

    let want = seqs(1, i64::try_from(EVENTS).expect("fits"));
    for (reader, read) in readers.into_iter().enumerate() {
        assert_eq!(
            read.await.expect("the reader finished"),
            want,
            "reader {reader}"
        );
    }
}

/// The sequences of the next `count` events of `stream`; a slow reader
/// sleeps a millisecond every hundred events, as Go's do.
async fn read_at_speed(stream: &mut crate::QueryStream, count: usize, slow: bool) -> Vec<i64> {
    let mut read = Vec::with_capacity(count);
    while read.len() < count {
        read.extend(next_seqs(stream, 100.min(count - read.len())).await);
        if slow {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }
    read
}

/// What a thread of the deadlock test does `rounds` times: append, or
/// make a `LatestN` live stream and drop it.
fn append_or_open(store: &SqliteStore, appends: bool, rounds: usize) {
    for _ in 0..rounds {
        if appends {
            let params = gotoes::EventParams::new("test", "a-1", quote_received("acme", "1"))
                .with_namespace("test");
            store.add_event(params).now().expect("appended");
        } else {
            let five = Start::LatestN(5.try_into().expect("not zero"));
            drop(live_from(store, test_namespace(), five));
        }
    }
}

/// How long the deadlock test's two threads may take. Go's is 60 s. The
/// whole test took 0.6 s on the development machine in a debug build,
/// beside the crate's other tests
/// (2026-12-05), so 8 s leaves room for a much slower host and stays
/// inside the test runner's 10 s.
const DEADLOCK_BOUND: Duration = Duration::from_secs(8);

// Go: TestAppendsConcurrentWithLatestNStreamCreationDoNotDeadlock
#[test]
fn given_appends_on_one_thread_when_latest_n_streams_are_made_on_another_then_both_finish() {
    const ROUNDS: usize = 3000;
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("a runtime");
    runtime.block_on(async {
        store.start().expect("started");
        append(&store, "a-1", 10).await;
    });
    let (finished, done) = std::sync::mpsc::channel();
    for role in ["append", "open"] {
        let store = store.clone();
        let finished = finished.clone();
        std::thread::spawn(move || {
            append_or_open(&store, role == "append", ROUNDS);
            finished.send(role).expect("the test waits");
        });
    }

    for _ in 0..2 {
        done.recv_timeout(DEADLOCK_BOUND)
            .expect("appends and the making of LatestN streams finished: no deadlock");
    }
}

// Go: TestLiveStreamStillDeliversUnreadEventsAfterAnAggregateIsErased
#[tokio::test]
async fn given_a_reader_past_an_aggregate_when_it_is_erased_then_the_unread_events_still_come_in_order()
 {
    let store = started();
    append(&store, "a-1", 5).await;
    append(&store, "b-1", 5).await;
    let mut stream = live_from(&store, test_namespace(), Start::Beginning);
    assert_eq!(next_seqs(&mut stream, 5).await, seqs(1, 5));

    let erased = store
        .erase_aggregate_events(&scope("default", "test", "test", "a-1"))
        .await;
    append(&store, "b-1", 1).await;

    assert_eq!(erased, Ok(5));
    assert_eq!(next_seqs(&mut stream, 1).await, [6]);
    assert_eq!(next_seqs(&mut stream, 5).await, seqs(7, 11));
}

// Go: TestFromLatestSchemaTypeLiveStreamRefusesOtherStartSelectorsAndDeliversTheTail, its last
// part. Its refusals have no Rust form: `Start` holds one selector.
#[tokio::test]
async fn given_a_live_read_from_the_latest_schema_type_when_more_are_appended_then_it_delivers_the_boundary_and_the_tail()
 {
    let store = started();
    append(&store, "a-1", 3).await;
    let start =
        Start::LatestOfSchemaType(<QuoteReceived as gotoes::Payload>::SCHEMA_TYPE.to_owned());
    let mut stream = live_from(&store, test_namespace(), start);
    append(&store, "a-1", 2).await;

    assert_eq!(next_seqs(&mut stream, 3).await, seqs(3, 5));
}

// Go: TestLiveStreamEventDelivery (memorystore/stream_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_reader_waiting_when_a_second_event_is_appended_then_each_is_delivered_once() {
    let store = started();
    append(&store, "123", 1).await;
    let mut stream = live_from(&store, test_namespace(), Start::Beginning);
    let reader = tokio::spawn(async move { next_seqs(&mut stream, 2).await });

    tokio::task::yield_now().await;
    append(&store, "456", 1).await;

    assert_eq!(reader.await.expect("the reader finished"), [1, 2]);
}

// Go: TestLiveStreamSinceSequence (memorystore/stream_test.go)
#[tokio::test]
async fn given_five_events_when_read_live_after_the_third_then_the_fourth_and_fifth_come() {
    let store = started();
    append(&store, "123", 5).await;

    let mut stream = live_from(
        &store,
        test_namespace(),
        Start::AfterSeq(crate::fixture_tests::seq(3)),
    );

    assert_eq!(next_seqs(&mut stream, 2).await, [4, 5]);
    assert!(ready(&mut stream).is_pending(), "nothing after the fifth");
}

// Go: TestSqliteStore_LiveStreaming (memorystore/store_test.go)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_live_stream_when_an_event_is_appended_on_another_task_then_it_is_received() {
    let store = started();
    let mut stream = live_from(&store, test_namespace(), Start::Beginning);

    let appender = store.clone();
    tokio::spawn(async move { append(&appender, "test-1", 1).await });
    let event = next(&mut stream).await.expect("an event");

    assert_eq!(event.event.data.get(), r#"{"carrier":"acme","price":"0"}"#);
}

/// A waker that counts its wakes.
struct Counting(AtomicUsize);

impl Wake for Counting {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// Polls `stream` once with a waker that counts, which it returns.
fn poll_counting(stream: &mut crate::QueryStream) -> Arc<Counting> {
    let counting = Arc::new(Counting(AtomicUsize::new(0)));
    let waker = Waker::from(Arc::clone(&counting));
    let polled = std::pin::Pin::new(stream).poll_next(&mut Context::from_waker(&waker));
    assert!(matches!(polled, Poll::Pending), "nothing to read yet");
    counting
}

fn in_namespace(namespace: &str) -> Vec<Filter> {
    vec![Filter::default().with_namespace(namespace)]
}

async fn append_in(store: &SqliteStore, namespace: &str) {
    let params = gotoes::EventParams::new("test", "a-1", quote_received("acme", "1"))
        .with_namespace(namespace);
    store.add_event(params).await.expect("appended");
}

// Go: TestCloseRemovesTheSubscriptionFromThePublisherSet (memorystore/subscription_test.go).
// Dropping the stream is Go's Close.
#[tokio::test]
async fn given_two_live_streams_when_one_is_dropped_then_only_the_other_is_registered() {
    let store = started();
    let first = live_from(&store, in_namespace("a"), Start::Beginning);
    let second = live_from(&store, in_namespace("b"), Start::Beginning);
    assert_eq!(store.shared().subscribers().len(), 2);

    drop(first);
    assert_eq!(store.shared().subscribers().len(), 1);
    drop(second);
    assert_eq!(store.shared().subscribers().len(), 0);
}

// Go: TestPublisherSignalsOnlyTheSubscribersWhoseStreamWouldReturnTheEvent
// (memorystore/subscription_test.go): the wakes of two appends coalesce into one.
#[tokio::test]
async fn given_readers_of_two_namespaces_when_events_of_one_are_appended_then_only_its_reader_is_woken_once()
 {
    let store = started();
    let mut a = live_from(&store, in_namespace("a"), Start::Beginning);
    let mut b = live_from(&store, in_namespace("b"), Start::Beginning);
    let a_woken = poll_counting(&mut a);
    let b_woken = poll_counting(&mut b);

    append_in(&store, "a").await;
    append_in(&store, "a").await;

    assert_eq!(a_woken.0.load(Ordering::SeqCst), 1, "the wakes coalesced");
    assert_eq!(
        b_woken.0.load(Ordering::SeqCst),
        0,
        "a reader the events do not match was woken"
    );
    assert_eq!(next_seqs(&mut a, 2).await, [1, 2]);
}

// The store's close wakes a reader waiting for an append: Go's "Given a live stream blocked in
// Next, when the store is closed, then Next returns ErrStreamClosed within the wake bound".
#[tokio::test]
async fn given_a_reader_waiting_when_the_store_is_closed_then_it_is_woken() {
    let store = started();
    let mut stream = live_from(&store, in_namespace("a"), Start::Beginning);
    let woken = poll_counting(&mut stream);

    store.close();

    assert_eq!(woken.0.load(Ordering::SeqCst), 1);
    assert!(matches!(
        ready(&mut stream),
        Poll::Ready(Some(Err(Error::StreamClosed)))
    ));
    assert!(matches!(
        ready(&mut stream),
        Poll::Ready(Some(Err(Error::StreamClosed)))
    ));
}
