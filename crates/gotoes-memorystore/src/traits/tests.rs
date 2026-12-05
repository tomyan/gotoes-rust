//! The store traits on the memory store: waiting for a sequence, the
//! snapshot append, reading through `ErrorBackoff`, the stream's refusals
//! and states, and the sequence a duplicate carries. Go:
//! `TestStore_WaitForSequence`, `TestLiveStream_GetChannel`,
//! `TestLiveStream_GetChannelWithOptions`, `TestHistoricalStream_GetChannel`
//! (`memorystore/store_extended_test.go`), `RunSnapshotAppendContract`
//! (`internal/testutil/snapshot_append_contract.go`) and the
//! `AppendEventFromSnapshot` cases of `RunReservedKeyContract`
//! (`internal/testutil/reserved_key_contract.go`).

use std::convert::Infallible;
use std::task::Poll;
use std::time::Duration;

use futures_core::{FusedStream, Stream};
use futures_util::StreamExt;
use gotoes::{
    BackoffOptions, ConsistentSnapshotStore, Delivery, ErrorBackoff, EventStore, Filter,
    QueryOptions, SnapshotError, Start, StoreError, StoreErrorKind, SystemClock,
};

use crate::fixture_tests::{
    Blocking, DEADLINE, Now, ids, live_from, next, ordering, quote, ready, seq, started,
};
use crate::{Error, MemoryStore};

// Go: TestStore_WaitForSequence. Its wait cancelled by a context has no Rust form: the memory
// store does not wait.
#[tokio::test]
async fn given_a_sequence_assigned_or_not_when_waited_for_then_it_returns_at_once_or_is_refused() {
    let store = MemoryStore::new();
    let first = store
        .add_event(quote("quote-1", "acme"))
        .await
        .expect("appended");
    assert_eq!(store.wait_for_sequence(first).await, Ok(()));

    let refused = store.wait_for_sequence(seq(2)).await;
    assert_eq!(refused, Err(Error::SequenceNotAvailable { seq: seq(2) }));
    let refused = refused.unwrap_err();
    assert_eq!(refused.to_string(), "sequence 2 not yet available");
    assert_eq!(refused.kind(), StoreErrorKind::Other);

    let second = store
        .add_event(quote("quote-2", "acme"))
        .await
        .expect("appended");
    assert_eq!(store.wait_for_sequence(second).await, Ok(()));
}

// Not in Go's test: an erased event's sequence stays assigned.
#[tokio::test]
async fn given_the_only_event_erased_when_its_sequence_is_waited_for_then_it_is_available() {
    let store = MemoryStore::new();
    let only = store
        .add_event(quote("quote-1", "acme"))
        .await
        .expect("appended");
    store.erase_now(&crate::fixture_tests::scope(
        "default",
        "quotes",
        "delivery",
        "delivery-1",
    ));

    assert_eq!(store.wait_for_sequence(only).await, Ok(()));
}

/// A live read of the namespace `quotes` through Go's channel, which is
/// `ErrorBackoff` here.
fn channel(
    store: &MemoryStore,
    delivery: Delivery,
) -> ErrorBackoff<crate::QueryStream, SystemClock> {
    let options = QueryOptions::default().with_delivery(delivery);
    let stream = store
        .query_events(vec![Filter::default().with_namespace("quotes")], options)
        .now();
    ErrorBackoff::new(stream, SystemClock, BackoffOptions::default())
}

// Go: TestLiveStream_GetChannel and TestLiveStream_GetChannelWithOptions: five events through the
// channel. Go waits 100 ms for each; here the test's deadline.
#[tokio::test]
async fn given_a_live_read_through_the_back_off_when_five_events_are_appended_then_each_comes() {
    let store = started();
    let mut events = channel(&store, Delivery::Live);

    for index in 0..5 {
        store
            .add_event(quote(&format!("quote-{index}"), "acme"))
            .await
            .expect("appended");
    }

    for index in 0..5 {
        let item = tokio::time::timeout(DEADLINE, events.next())
            .await
            .expect("in time");
        let event = item.expect("an item").expect("an event");
        assert_eq!(event.event.metadata.id, format!("quote-{index}"));
    }
}

// Go: TestHistoricalStream_GetChannel
#[tokio::test]
async fn given_three_events_when_read_historically_through_the_back_off_then_three_come_and_it_ends()
 {
    let store = MemoryStore::new();
    for index in 0..3 {
        store
            .add_event(quote(&format!("quote-{index}"), "acme"))
            .await
            .expect("appended");
    }
    let events = channel(
        &store,
        Delivery::Historical(gotoes::HistoricalRead::default()),
    );

    let read: Vec<_> = tokio::time::timeout(DEADLINE, events.collect::<Vec<_>>())
        .await
        .expect("in time");

    assert_eq!(read.len(), 3);
    for (index, item) in read.into_iter().enumerate() {
        let event = item.expect("an event");
        assert!(!event.state.online);
        assert_eq!(event.state.position.seq, Some(event.event.metadata.seq));
        assert_eq!(
            event.event.metadata.seq,
            seq(i64::try_from(index).expect("fits") + 1)
        );
    }
}

// Go's ErrorStream returns its error from every Next: a refused stream does the same, and never
// ends.
#[test]
fn given_a_refused_read_then_every_poll_yields_the_refusal_and_the_stream_does_not_end() {
    let store = MemoryStore::new();
    let mut stream = live_from(&store, Vec::new(), Start::Beginning);

    for _ in 0..3 {
        assert!(matches!(
            ready(&mut stream),
            Poll::Ready(Some(Err(Error::StoreNotStarted)))
        ));
        assert!(!stream.is_terminated());
    }
    assert_eq!(stream.size_hint(), (0, None));
    assert_eq!(
        format!("{stream:?}"),
        "QueryStream { refused: StoreNotStarted }"
    );
}

#[test]
fn given_a_historical_read_then_it_ends_after_its_last_event_and_says_so() {
    let store = MemoryStore::new();
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    let mut stream = store
        .query_events(Vec::new(), QueryOptions::default())
        .now();
    assert_eq!(stream.size_hint(), (1, Some(1)));
    assert_eq!(format!("{stream:?}"), "QueryStream { historical_left: 1 }");

    assert!(matches!(ready(&mut stream), Poll::Ready(Some(Ok(_)))));
    assert!(!stream.is_terminated());
}

#[test]
fn given_a_historical_read_of_its_last_event_then_it_ends_and_says_so() {
    let store = MemoryStore::new();
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    let mut stream = store
        .query_events(Vec::new(), QueryOptions::default())
        .now();
    assert!(matches!(ready(&mut stream), Poll::Ready(Some(Ok(_)))));

    let ends: Vec<bool> = (0..2)
        .map(|_| matches!(ready(&mut stream), Poll::Ready(None)))
        .collect();
    assert_eq!(ends, [true, true]);
    assert!(stream.is_terminated());
    assert_eq!(stream.size_hint(), (0, Some(0)));
    assert_eq!(format!("{stream:?}"), "QueryStream { ended: true }");
}

#[tokio::test]
async fn given_a_live_read_then_it_is_never_terminated_and_its_debug_names_its_position() {
    let store = started();
    store
        .add_event(quote("quote-1", "acme"))
        .await
        .expect("appended");
    let mut stream = live_from(&store, Vec::new(), Start::Beginning);
    assert_eq!(format!("{stream:?}"), "QueryStream { live_after: None }");

    next(&mut stream).await.expect("an event");

    assert!(!stream.is_terminated());
    assert_eq!(stream.size_hint(), (0, None));
    assert_eq!(
        format!("{stream:?}"),
        "QueryStream { live_after: Some(Seq(1)) }"
    );
}

// Go: RunSnapshotAppendContract, "Given a snapshot append whose builder is running, when another
// writer appends to the snapshot's scope, then that append completes before the builder returns".
// Go's bound is snapshotWaitBound, 2 s; here the test's deadline.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_snapshot_builder_running_when_another_writer_appends_then_that_append_completes_first()
 {
    let store = MemoryStore::new();
    store
        .add_event(ordering("before", "a"))
        .await
        .expect("appended");
    let scope = vec![Filter::default().with_aggregate_ids(["a"])];
    let writer = store.clone();

    let built = store
        .append_event_from_snapshot(scope, move |snapshot| {
            let writer = writer.clone();
            async move {
                let held: Vec<_> = snapshot.collect().await;
                assert_eq!(held.len(), 1, "the snapshot holds the event before");
                append_during(writer).await;
                Ok::<_, Infallible>(ordering("built", "rollup"))
            }
        })
        .await;

    assert_eq!(built, Ok(seq(3)));
    assert_eq!(
        ids(&crate::fixture_tests::all_events(&store)),
        ["before", "during", "built"]
    );
}

/// Appends on another task, which must finish within the test's deadline
/// while the snapshot builder that called this has not returned.
async fn append_during(writer: MemoryStore) {
    let during = tokio::spawn(async move { writer.add_event(ordering("during", "a")).await });
    let appended = tokio::time::timeout(DEADLINE, during).await;
    assert!(
        matches!(appended, Ok(Ok(Ok(_)))),
        "an append waited for the builder"
    );
}

// Go: AppendEventFromSnapshot (memorystore/snapshot_append.go): the snapshot holds the visible
// events the filters accept, and the builder's error is returned unchanged.
#[tokio::test]
async fn given_filters_when_a_snapshot_is_built_then_it_holds_the_visible_events_they_accept() {
    let store = MemoryStore::new();
    for (id, aggregate_id) in [("a-1", "a"), ("b-1", "b"), ("a-2", "a")] {
        store
            .add_event_now(ordering(id, aggregate_id))
            .expect("appended");
    }
    let expired = ordering("a-gone", "a").with_erasure(gotoes::ErasureConfig::at(
        time::OffsetDateTime::now_utc() - Duration::from_secs(1),
    ));
    store.add_event(expired).await.expect("appended");

    let refused = store
        .append_event_from_snapshot(
            vec![Filter::default().with_aggregate_ids(["a"])],
            |snapshot| async move {
                let held: Vec<String> = snapshot
                    .map(|item| item.expect("an event").event.metadata.id)
                    .collect()
                    .await;
                Err::<gotoes::EventParams<crate::fixture_tests::QuoteReceived>, _>(held)
            },
        )
        .await;

    assert_eq!(
        refused,
        Err(SnapshotError::Build(vec![
            "a-1".to_owned(),
            "a-2".to_owned()
        ]))
    );
    assert_eq!(
        store
            .read_events(&[], &QueryOptions::default())
            .map(|events| events.len()),
        Ok(3)
    );
}

// Go: RunReservedKeyContract, "Given an application event under namespace system and aggregate type
// <type>, when appended with AppendEventFromSnapshot, then it is refused naming the key and nothing
// is written", for both reserved aggregate types
#[tokio::test]
async fn given_a_snapshot_built_event_under_a_reserved_key_when_appended_then_it_is_refused_and_nothing_is_written()
 {
    for aggregate_type in ["watermark", "system"] {
        let store = MemoryStore::new();
        let refused = store
            .append_event_from_snapshot(Vec::new(), |_| async move {
                let params = gotoes::EventParams::new(
                    aggregate_type,
                    "contiguous",
                    crate::fixture_tests::quote_received("acme", "1"),
                )
                .with_owner("system")
                .with_namespace("system")
                .with_id("reserved");
                Ok::<_, Infallible>(params)
            })
            .await
            .expect_err("refused");

        let SnapshotError::Store(refused) = refused;
        let text = refused.to_string();
        assert!(text.contains("reserved"), "{text}");
        assert!(
            text.contains(&format!(
                r#"namespace "system", aggregate type "{aggregate_type}""#
            )),
            "{text}"
        );
        assert!(
            store
                .read_events(&[], &QueryOptions::default())
                .expect("read")
                .is_empty()
        );
    }
}

// Go: AppendEventFromSnapshot returns the stored sequence beside ErrEventAlreadyExists; here the
// error carries it, and existing_seq reads it.
#[tokio::test]
async fn given_a_snapshot_built_event_already_stored_when_appended_then_the_refusal_carries_its_sequence()
 {
    let store = MemoryStore::new();
    let stored = store
        .add_event(quote("rollup-1", "acme"))
        .await
        .expect("appended");

    let refused = store
        .append_event_from_snapshot(Vec::new(), |_| async {
            Ok::<_, Infallible>(quote("rollup-1", "acme"))
        })
        .await;

    assert_eq!(
        refused,
        Err(SnapshotError::Store(Error::EventAlreadyExists(
            gotoes::EventAlreadyExists::new(Some(stored))
        )))
    );
    let refused = refused.unwrap_err();
    assert_eq!(refused.existing_seq(), Some(stored));
    assert_eq!(Error::StreamClosed.existing_seq(), None);
}

/// A store on a clock two days before the system's, holding an event
/// expired on that clock and one expired on the system's clock only.
fn store_on_its_own_clock() -> MemoryStore<crate::manual_clock_tests::ManualClock> {
    use gotoes::Clock;
    let clock = crate::manual_clock_tests::ManualClock::new();
    let store = MemoryStore::with_clock(clock.clone());
    let expiring = |id: &str, at| ordering(id, "a").with_erasure(gotoes::ErasureConfig::at(at));
    let hour = Duration::from_hours(1);
    store
        .add_event(expiring("expired-here", clock.now() - hour))
        .now()
        .expect("appended");
    store
        .add_event(expiring("expired-on-the-system-only", clock.now() + hour))
        .now()
        .expect("appended");
    store
}

// Go reads time.Now() where this store reads its clock: a read by sequence judges expiry on it
#[tokio::test]
async fn given_a_store_on_its_own_clock_when_read_by_sequence_then_expiry_is_judged_on_that_clock()
{
    let store = store_on_its_own_clock();

    assert_eq!(
        store.event_by_seq(seq(1)).await.map(|_| ()),
        Err(Error::EventNotFound(gotoes::EventNotFound::new(seq(1))))
    );
    let kept = store.event_by_seq(seq(2)).await.expect("not expired here");
    assert_eq!(kept.metadata.id, "expired-on-the-system-only");
}

// Go reads time.Now() where this store reads its clock: a snapshot judges expiry on it
#[tokio::test]
async fn given_a_store_on_its_own_clock_when_a_snapshot_is_built_then_expiry_is_judged_on_that_clock()
 {
    let store = store_on_its_own_clock();

    let held = store
        .append_event_from_snapshot(Vec::new(), |snapshot| async move {
            let held: Vec<String> = snapshot
                .map(|item| item.expect("an event").event.metadata.id)
                .collect()
                .await;
            Err::<gotoes::EventParams<crate::fixture_tests::QuoteReceived>, _>(held)
        })
        .await;

    assert_eq!(
        held,
        Err(SnapshotError::Build(vec![
            "expired-on-the-system-only".to_owned()
        ]))
    );
}

// Go reads time.Now() where this store reads its clock: a historical read judges expiry on it
// (the adversary of slice M2, hist_selection_sysnow)
#[test]
fn given_a_store_on_its_own_clock_when_read_historically_then_expiry_is_judged_on_that_clock() {
    let store = store_on_its_own_clock();

    let read = store
        .read_events(&[], &QueryOptions::default())
        .expect("read");

    assert_eq!(ids(&read), ["expired-on-the-system-only"]);
}
