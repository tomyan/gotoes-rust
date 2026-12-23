//! The forwarding store (founder decision 85; factoring finding 147). No
//! Go test: Go has no such store; each case below is new.

use std::sync::Arc;
use std::time::Duration;

use futures_core::Stream;
use futures_core::stream::FusedStream;
use gotoes::{
    Delivery, EventBatch, EventParams, EventStore, Filter, Health, HealthReporter, HealthState,
    Payload, QueryOptions, QueryStart, Start,
};
use gotoes_memorystore::{Error, MemoryStore};
use serde::Serialize;
use tokio::sync::Semaphore;

use crate::{Call, ForwardingStore, ManualClock, Method, next_within, seq};

/// How long a case waits for a call that must come: the store is in
/// memory, so this is far above the time taken.
const DEADLINE: Duration = Duration::from_secs(2);

/// How long a case waits to show that a held call has not returned.
const WINDOW: Duration = Duration::from_millis(50);

#[derive(Serialize)]
struct Quote {
    carrier: &'static str,
}

impl Payload for Quote {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

fn quote(carrier: &'static str) -> EventParams<Quote> {
    EventParams::new("delivery", "delivery-1", Quote { carrier })
}

fn started() -> MemoryStore {
    let store = MemoryStore::new();
    store.start().expect("a new store starts");
    store
}

fn live(start: Start) -> QueryOptions {
    QueryOptions::default()
        .with_delivery(Delivery::Live)
        .with_start(start)
}

// New: every method is forwarded, and each call is recorded with its arguments, in order.
#[tokio::test]
async fn given_calls_of_every_method_then_each_is_forwarded_and_recorded_in_order() {
    let store = ForwardingStore::new(started());
    let first = store.add_event(quote("acme")).await.expect("appended");
    let batch = EventBatch::from(quote("parcel_co"));
    let second = store.add_event_batch(batch).await.expect("appended");
    assert_eq!((first, second), (seq(1), vec![seq(2)]));
    let filters = vec![Filter::default().with_aggregate_ids(["delivery-1"])];
    let mut stream = store
        .query_events(filters.clone(), QueryOptions::default())
        .await;
    let read = next_within(&mut stream, DEADLINE).await;
    assert_eq!(
        read.expect("an item").expect("an event").event.metadata.seq,
        seq(1)
    );
    let event = store.event_by_seq(seq(2)).await.expect("an event");
    assert_eq!(event.metadata.seq, seq(2));
    assert_eq!(store.wait_for_sequence(seq(2)).await, Ok(()));
    let expected = [
        Call::AddEvent,
        Call::AddEventBatch,
        Call::QueryEvents {
            filters,
            options: QueryOptions::default(),
        },
        Call::EventBySeq(seq(2)),
        Call::WaitForSequence(seq(2)),
    ];
    assert_eq!(store.calls(), expected);
    let methods: Vec<Method> = expected.iter().map(Call::method).collect();
    let all = [
        Method::AddEvent,
        Method::AddEventBatch,
        Method::QueryEvents,
        Method::EventBySeq,
        Method::WaitForSequence,
    ];
    assert_eq!(methods, all);
}

// New: a call of each method is recorded when the method is called, before its future is
// polled.
#[tokio::test]
async fn given_calls_not_polled_then_each_is_recorded() {
    let store = ForwardingStore::new(started());
    let appending = store.add_event(quote("acme"));
    let batch = store.add_event_batch(EventBatch::from(quote("acme")));
    let querying = store.query_events(Vec::new(), QueryOptions::default());
    let reading = store.event_by_seq(seq(1));
    let waiting = store.wait_for_sequence(seq(1));
    let expected = [
        Call::AddEvent,
        Call::AddEventBatch,
        Call::QueryEvents {
            filters: Vec::new(),
            options: QueryOptions::default(),
        },
        Call::EventBySeq(seq(1)),
        Call::WaitForSequence(seq(1)),
    ];
    assert_eq!(store.calls(), expected);
    drop((appending, batch, querying, reading, waiting));
    assert!(
        store.store().event_by_seq(seq(1)).await.is_err(),
        "nothing appended"
    );
    assert_eq!(store.streams_dropped(), 0, "no stream was made");
}

// New: a call made on the store directly is not recorded.
#[tokio::test]
async fn given_a_call_on_the_store_itself_then_it_is_not_recorded() {
    let store = ForwardingStore::new(started());
    store
        .store()
        .add_event(quote("acme"))
        .await
        .expect("appended");
    assert_eq!(store.calls(), []);
    assert_eq!(
        store
            .event_by_seq(seq(1))
            .await
            .map(|event| event.metadata.seq),
        Ok(seq(1))
    );
}

// New: a held call is recorded, waits at its gate, and is forwarded once the gate opens; other
// methods are not held.
#[tokio::test]
async fn given_a_held_method_then_its_calls_wait_for_the_hold_and_are_then_forwarded() {
    let gate = Arc::new(Semaphore::new(0));
    let opened = Arc::clone(&gate);
    let store = Arc::new(ForwardingStore::new(started()).with_hold(
        Method::AddEventBatch,
        move || {
            let gate = Arc::clone(&opened);
            async move { gate.acquire().await.expect("not closed").forget() }
        },
    ));
    let calling = Arc::clone(&store);
    let appending =
        tokio::spawn(async move { calling.add_event_batch(quote("acme").into()).await });
    store
        .called_within(Method::AddEventBatch, 1, DEADLINE)
        .await;
    tokio::time::sleep(WINDOW).await;
    assert!(!appending.is_finished(), "the held append returned");
    assert!(
        store.store().event_by_seq(seq(1)).await.is_err(),
        "appended before the gate"
    );
    assert_eq!(store.add_event(quote("parcel_co")).await, Ok(seq(1)));

    gate.add_permits(1);
    let appended = tokio::time::timeout(DEADLINE, appending).await;
    assert_eq!(
        appended.expect("in time").expect("the task"),
        Ok(vec![seq(2)])
    );
}

// New: a second hold of a method replaces the first.
#[tokio::test]
async fn given_a_method_held_twice_then_the_second_hold_is_the_one() {
    let store = ForwardingStore::new(started())
        .with_hold(Method::EventBySeq, std::future::pending)
        .with_hold(Method::EventBySeq, || async {});
    store
        .store()
        .add_event(quote("acme"))
        .await
        .expect("appended");
    let read = tokio::time::timeout(DEADLINE, store.event_by_seq(seq(1))).await;
    assert_eq!(
        read.expect("not held").map(|event| event.metadata.seq),
        Ok(seq(1))
    );
}

// New: a method held for ever does not return, and is still recorded.
#[tokio::test]
async fn given_a_method_held_for_ever_then_it_does_not_return() {
    let store =
        ForwardingStore::new(started()).with_hold(Method::QueryEvents, std::future::pending);
    let opened = tokio::time::timeout(WINDOW, store.query_events(Vec::new(), live(Start::Now)));
    assert!(opened.await.is_err(), "the held query opened");
    assert_eq!(store.calls().len(), 1);
    assert_eq!(store.calls()[0].method(), Method::QueryEvents);
}

// New: a refusal answers the method's next call with the error, and the call after it is
// forwarded; for each method that returns a result.
#[tokio::test]
async fn given_a_refusal_then_the_next_call_is_refused_and_the_one_after_forwarded() {
    let store = ForwardingStore::new(started())
        .with_refusal(Method::AddEvent, Error::StoreClosed)
        .with_refusal(Method::AddEventBatch, Error::StoreClosed)
        .with_refusal(Method::EventBySeq, Error::StoreClosed)
        .with_refusal(Method::WaitForSequence, Error::StoreClosed);
    assert_eq!(
        store.add_event(quote("acme")).await,
        Err(Error::StoreClosed)
    );
    assert_eq!(store.add_event(quote("acme")).await, Ok(seq(1)));
    let batch = || EventBatch::from(quote("parcel_co"));
    assert_eq!(
        store.add_event_batch(batch()).await,
        Err(Error::StoreClosed)
    );
    assert_eq!(store.add_event_batch(batch()).await, Ok(vec![seq(2)]));
    assert_eq!(
        store.event_by_seq(seq(1)).await.map(|_| ()),
        Err(Error::StoreClosed)
    );
    assert_eq!(
        store
            .event_by_seq(seq(1))
            .await
            .map(|event| event.metadata.seq),
        Ok(seq(1))
    );
    assert_eq!(
        store.wait_for_sequence(seq(2)).await,
        Err(Error::StoreClosed)
    );
    assert_eq!(store.wait_for_sequence(seq(2)).await, Ok(()));
    assert_eq!(store.calls().len(), 8, "the refused calls are recorded too");
}

// New: a refused query's stream gives the error from every poll and every start, and never
// ends, as a refused stream of the store does; the query after it is forwarded.
#[tokio::test]
async fn given_a_refused_query_then_its_stream_gives_the_error_every_time_and_never_ends() {
    let store =
        ForwardingStore::new(started()).with_refusal(Method::QueryEvents, Error::StoreClosed);
    store
        .store()
        .add_event(quote("acme"))
        .await
        .expect("appended");
    let mut refused = store.query_events(Vec::new(), live(Start::Now)).await;
    assert_eq!(refused.start_after().await, Err(Error::StoreClosed));
    for _ in 0..3 {
        let item = next_within(&mut refused, DEADLINE)
            .await
            .expect("not ended");
        assert_eq!(item.map(|_| ()), Err(Error::StoreClosed));
    }
    assert_eq!(refused.start_after().await, Err(Error::StoreClosed));
    assert_eq!(refused.size_hint(), (0, None));
    assert!(!refused.is_terminated());

    let mut forwarded = store.query_events(Vec::new(), live(Start::Now)).await;
    assert_eq!(forwarded.start_after().await, Ok(Some(seq(1))));
}

// New: a second refusal of a method replaces the first.
#[tokio::test]
async fn given_a_method_refused_twice_then_the_second_error_is_the_answer_once() {
    let store = ForwardingStore::new(started())
        .with_refusal(Method::WaitForSequence, Error::StoreClosed)
        .with_refusal(Method::WaitForSequence, Error::StreamClosed);
    store
        .store()
        .add_event(quote("acme"))
        .await
        .expect("appended");
    assert_eq!(
        store.wait_for_sequence(seq(1)).await,
        Err(Error::StreamClosed)
    );
    assert_eq!(store.wait_for_sequence(seq(1)).await, Ok(()));
}

// New: a refused call waits for its hold first.
#[tokio::test]
async fn given_a_held_and_refused_method_then_the_refusal_comes_after_the_hold() {
    let store = ForwardingStore::new(started())
        .with_hold(Method::WaitForSequence, std::future::pending)
        .with_refusal(Method::WaitForSequence, Error::StoreClosed);
    let waited = tokio::time::timeout(WINDOW, store.wait_for_sequence(seq(1))).await;
    assert!(waited.is_err(), "the refusal came before the hold ended");
}

// New: the stream passes on the store's items, start, size hint and end, and its drop is
// counted.
#[tokio::test]
async fn given_a_forwarded_stream_then_it_passes_on_the_store_stream_and_its_drop_is_counted() {
    let store = ForwardingStore::new(started());
    store
        .store()
        .add_event(quote("acme"))
        .await
        .expect("appended");
    store
        .store()
        .add_event(quote("acme"))
        .await
        .expect("appended");
    let mut historical = store
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    assert_eq!(historical.size_hint(), (2, Some(2)));
    for expected in [1, 2] {
        let item = next_within(&mut historical, DEADLINE)
            .await
            .expect("an item");
        assert_eq!(item.expect("an event").event.metadata.seq, seq(expected));
    }
    assert!(next_within(&mut historical, DEADLINE).await.is_none());
    assert!(historical.is_terminated());
    let mut from_now = store.query_events(Vec::new(), live(Start::Now)).await;
    assert_eq!(from_now.start_after().await, Ok(Some(seq(2))));
    assert!(!from_now.is_terminated());
    assert_eq!(store.streams_dropped(), 0);
    drop(historical);
    assert_eq!(store.streams_dropped(), 1);
    drop(from_now);
    assert_eq!(store.streams_dropped(), 2);
    drop(store.with_refusal(Method::QueryEvents, Error::StoreClosed));
}

// New: a refused stream's drop is counted too.
#[tokio::test]
async fn given_a_refused_stream_dropped_then_its_drop_is_counted() {
    let store =
        ForwardingStore::new(started()).with_refusal(Method::QueryEvents, Error::StoreClosed);
    drop(store.query_events(Vec::new(), live(Start::Now)).await);
    assert_eq!(store.streams_dropped(), 1);
}

// New: the health given replaces the store's; without one, the store's is reported.
#[tokio::test]
async fn given_a_health_then_it_is_reported_in_place_of_the_store_health() {
    let store = ForwardingStore::new(started());
    assert_eq!(store.health(), store.store().health());
    let given = Health::new(HealthState::Failed, Vec::new(), ManualClock::DEFAULT_START);
    let store = ForwardingStore::new(MemoryStore::new()).with_health(given.clone());
    assert_ne!(
        store.store().health(),
        given,
        "the case needs another health"
    );
    assert_eq!(store.health(), given);
}

// New: a wait for calls returns once the count is reached, counting only the method named.
#[tokio::test]
async fn given_calls_made_later_then_called_within_returns_once_the_count_is_reached() {
    let store = Arc::new(ForwardingStore::new(started()));
    let caller = Arc::clone(&store);
    let calling = tokio::spawn(async move {
        caller.wait_for_sequence(seq(1)).await.ok();
        tokio::time::sleep(WINDOW).await;
        caller.add_event(quote("acme")).await.ok();
        tokio::time::sleep(WINDOW).await;
        caller.add_event(quote("acme")).await.ok();
    });
    store.called_within(Method::AddEvent, 2, DEADLINE).await;
    assert_eq!(store.calls().len(), 3);
    calling.await.expect("the task");
    store
        .called_within(Method::WaitForSequence, 1, Duration::ZERO)
        .await;
}

// New: a wait for calls not made fails, naming the method and both counts.
#[tokio::test]
#[should_panic(expected = "2 calls of AddEvent not made within 50ms; 1 were")]
async fn given_too_few_calls_then_called_within_fails() {
    let store = ForwardingStore::new(started());
    store.add_event(quote("acme")).await.expect("appended");
    store.wait_for_sequence(seq(1)).await.expect("waited");
    store.called_within(Method::AddEvent, 2, WINDOW).await;
}

// New: the default forwards to the store's default, and Debug names the store and the calls.
#[tokio::test]
async fn given_the_default_then_it_forwards_to_the_default_store_and_debug_shows_the_calls() {
    let store =
        ForwardingStore::<MemoryStore>::default().with_hold(Method::EventBySeq, || async {});
    assert_eq!(store.store().health(), MemoryStore::new().health());
    store.wait_for_sequence(seq(1)).await.ok();
    let text = format!("{store:?}");
    assert!(
        text.starts_with("ForwardingStore { store: MemoryStore"),
        "{text}"
    );
    assert!(text.contains("calls: [WaitForSequence(Seq(1))]"), "{text}");
    assert!(text.contains("held: [EventBySeq]"), "{text}");
    let stream = store
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    assert!(format!("{stream:?}").starts_with("ForwardedStream { stream: "));
    let refusing = store.with_refusal(Method::QueryEvents, Error::StoreClosed);
    let refused = refusing
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    assert!(format!("{refused:?}").starts_with("ForwardedStream { refused: true"));
}

// New: a held query is sent to the store once its hold ends, so that it opens on what the
// store holds then.
#[tokio::test]
async fn given_a_held_query_then_it_is_sent_to_the_store_after_its_hold() {
    let gate = Arc::new(Semaphore::new(0));
    let opened = Arc::clone(&gate);
    let store = Arc::new(ForwardingStore::new(started()).with_hold(
        Method::QueryEvents,
        move || {
            let gate = Arc::clone(&opened);
            async move { gate.acquire().await.expect("not closed").forget() }
        },
    ));
    let querying = Arc::clone(&store);
    let opening =
        tokio::spawn(async move { querying.query_events(Vec::new(), live(Start::Now)).await });
    store.called_within(Method::QueryEvents, 1, DEADLINE).await;
    store
        .store()
        .add_event(quote("acme"))
        .await
        .expect("appended");

    gate.add_permits(1);
    let opened = tokio::time::timeout(DEADLINE, opening).await;
    let mut stream = opened.expect("in time").expect("the task");
    assert_eq!(stream.start_after().await, Ok(Some(seq(1))));
}

/// How long a wait for calls with a deadline of [`WINDOW`] may take to
/// fail: chosen well above the window and below the 5 s a wait that
/// ignored its deadline might use.
const FAIL_BOUND: Duration = Duration::from_secs(2);

// New: a wait for calls not made fails at its own deadline.
#[tokio::test]
async fn given_too_few_calls_then_called_within_fails_at_its_deadline() {
    let store = Arc::new(ForwardingStore::new(started()));
    let waiting = Arc::clone(&store);
    let waited =
        tokio::spawn(async move { waiting.called_within(Method::AddEvent, 1, WINDOW).await });
    let ended = tokio::time::timeout(FAIL_BOUND, waited).await;
    let joined = ended.expect("the wait ended within its bound");
    assert!(joined.expect_err("the wait failed").is_panic());
}

// On Tokio's paused clock, a call made at LATE_CALL satisfies a wait of
// LONG_WAIT and fails any fixed wait below LATE_CALL; a wait for a call
// never made fails at exactly its own time, short (WINDOW) or long.
const LONG_WAIT: Duration = Duration::from_secs(5);
const LATE_CALL: Duration = Duration::from_secs(4);
const FAILING_WAIT: Duration = Duration::from_secs(3);

// New: a wait for calls lasts as long as it is given, not a fixed time
// (adversary, slice T21, F6b and F6c). The times are Tokio's and exact.
#[tokio::test(start_paused = true)]
async fn given_a_call_made_late_within_a_long_wait_then_called_within_returns() {
    let store = Arc::new(ForwardingStore::new(started()));
    let caller = Arc::clone(&store);
    let calling = tokio::spawn(async move {
        tokio::time::sleep(LATE_CALL).await;
        caller.add_event(quote("acme")).await.ok();
    });
    let began = tokio::time::Instant::now();
    store.called_within(Method::AddEvent, 1, LONG_WAIT).await;
    assert_eq!(began.elapsed(), LATE_CALL);
    calling.await.expect("the task");
}

// New: a wait for calls not made fails when its own time has passed, not
// before and not after, for a short wait and a long one (adversary, slice
// T21, F6b and F6c; slice T22, F1).
#[tokio::test(start_paused = true)]
async fn given_too_few_calls_then_called_within_fails_when_its_time_has_passed() {
    let store = Arc::new(ForwardingStore::new(started()));
    for wait in [WINDOW, FAILING_WAIT] {
        let waiting = Arc::clone(&store);
        let began = tokio::time::Instant::now();
        let waited =
            tokio::spawn(async move { waiting.called_within(Method::AddEvent, 1, wait).await });
        let joined = waited.await;
        assert_eq!(began.elapsed(), wait);
        assert!(joined.expect_err("the wait failed").is_panic());
    }
}
