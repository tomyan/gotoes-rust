//! The shared contracts' live cases that the memory store runs: a reader
//! that falls behind, stream ordering without an append in flight, and
//! the filter contract streamed. Go: `RunBehindConsumerContract`
//! (`internal/testutil/behind_consumer_contract.go`, which
//! `memorystore/behind_consumer_test.go` runs with no buffer),
//! `RunStreamOrderingContract` (`internal/testutil/stream_ordering_*.go`,
//! `memorystore/stream_ordering_test.go`), and
//! `TestFilterContract_GivenAMemoryStore_WhenStreamed_*`
//! (`memorystore/filter_contract_test.go`).

use std::num::NonZeroU32;
use std::task::Poll;

use gotoes::{EventBatch, EventStore, Filter, Seq, Start};

use crate::MemoryStore;
use crate::filter_contract_tests::{append_fixture, filter_contract, sentinel};
use crate::fixture_tests::{
    live_from, next, next_ids, next_seqs, ordering, quote_received, started,
};

/// The size of one of the contract's payloads: Go's `behindPayloadBytes`.
const BEHIND_PAYLOAD_BYTES: usize = 1024;
/// Go's `behindAppends`.
const BEHIND_APPENDS: usize = 300;
/// Go's `behindBufferedEvents`: what a 64 KiB buffer holds of them.
const BEHIND_BUFFERED_EVENTS: usize = 64 * 1024 / BEHIND_PAYLOAD_BYTES;
/// Go's `behindBatchSize`.
const BEHIND_BATCH_SIZE: usize = 50;

/// Go's `appendBehind`: `count` events of about a kilobyte named
/// `prefix-0`, `prefix-1`, ..., in batches; their sequences.
async fn append_behind(store: &MemoryStore, prefix: &str, count: usize) -> Vec<i64> {
    let mut seqs = Vec::with_capacity(count);
    while seqs.len() < count {
        let end = count.min(seqs.len() + BEHIND_BATCH_SIZE);
        let batch: EventBatch = (seqs.len()..end)
            .map(|index| {
                let mut params = ordering(&format!("{prefix}-{index}"), "a");
                params.payload = quote_received(&"x".repeat(BEHIND_PAYLOAD_BYTES), "1");
                params
            })
            .collect();
        let appended = store.add_event_batch(batch).await.expect("appended");
        seqs.extend(appended.iter().map(|seq| seq.get()));
    }
    seqs
}

fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence")
}

// Go: RunBehindConsumerContract, "Given a live stream that stopped reading while more than the
// bound was appended, when it reads again, then it delivers every event once in sequence order and
// the next append after them"
#[tokio::test]
async fn given_a_reader_that_stopped_while_many_were_appended_when_it_reads_again_then_each_comes_once_in_order()
 {
    let store = started();
    let mut stream = live_from(&store, Vec::new(), Start::Beginning);
    let first = append_behind(&store, "first", 1).await;
    assert_eq!(next_seqs(&mut stream, 1).await, first);

    let behind = append_behind(&store, "behind", BEHIND_APPENDS).await;
    assert_eq!(next_seqs(&mut stream, behind.len()).await, behind);
    let after = append_behind(&store, "after", 1).await;
    assert_eq!(next_seqs(&mut stream, 1).await, after);
}

// Go: RunBehindConsumerContract, "Given a live stream catching up from below the buffer, when more
// is appended and evicted while it reads, then it delivers every event once in sequence order"
#[tokio::test]
async fn given_a_reader_catching_up_when_more_is_appended_while_it_reads_then_each_comes_once_in_order()
 {
    let store = started();
    let mut stream = live_from(&store, Vec::new(), Start::Beginning);
    let mut appended = append_behind(&store, "behind", BEHIND_APPENDS).await;

    let mut delivered = Vec::new();
    for round in 0..6 {
        delivered.extend(next_seqs(&mut stream, BEHIND_BUFFERED_EVENTS / 4).await);
        appended
            .extend(append_behind(&store, &format!("more-{round}"), BEHIND_BUFFERED_EVENTS).await);
    }
    delivered.extend(next_seqs(&mut stream, appended.len() - delivered.len()).await);

    assert_eq!(delivered, appended);
}

// Go: RunBehindConsumerContract, "Given SinceSequence below the buffer's oldest entry, when a live
// stream opens, then it delivers every later event once in sequence order"
#[tokio::test]
async fn given_a_live_read_after_an_old_sequence_then_every_later_event_comes_once_in_order() {
    let store = started();
    let appended = append_behind(&store, "behind", BEHIND_APPENDS).await;

    let mut stream = live_from(&store, Vec::new(), Start::AfterSeq(seq(appended[9])));

    assert_eq!(
        next_seqs(&mut stream, appended.len() - 10).await,
        appended[10..]
    );
    let after = append_behind(&store, "after", 1).await;
    assert_eq!(next_seqs(&mut stream, 1).await, after);
}

// Go: RunBehindConsumerContract, "Given SinceSequence at the boundary between the table range and
// the buffer, when a live stream opens, then it delivers every later event once in sequence
// order": with no buffer, the boundary is the middle of what was appended
#[tokio::test]
async fn given_live_reads_after_sequences_around_a_boundary_then_each_delivers_every_later_event_once()
 {
    let store = started();
    let appended = append_behind(&store, "behind", BEHIND_APPENDS).await;
    let boundary = appended[appended.len() / 2];
    let mut streams: Vec<(i64, _)> = [-2, -1, 0]
        .into_iter()
        .map(|offset| {
            let after = boundary + offset;
            (
                after,
                live_from(&store, Vec::new(), Start::AfterSeq(seq(after))),
            )
        })
        .collect();

    let after = append_behind(&store, "after", 1).await;

    for (since, stream) in &mut streams {
        let mut want: Vec<i64> = appended.iter().copied().filter(|seq| seq > since).collect();
        want.extend(&after);
        assert_eq!(next_seqs(stream, want.len()).await, want, "after {since}");
    }
}

/// Go's `appendMany`: events `prefix-0`, ... of aggregate `a`; their IDs.
async fn append_many(store: &MemoryStore, prefix: &str, count: usize) -> Vec<String> {
    let mut appended = Vec::with_capacity(count);
    for index in 0..count {
        let id = format!("{prefix}-{index}");
        store.add_event(ordering(&id, "a")).await.expect("appended");
        appended.push(id);
    }
    appended
}

// Go: RunStreamOrderingContract, "Given a live LatestN stream that has read its window, when more
// than N events commit between polls, then every one is delivered in order"
#[tokio::test]
async fn given_a_live_latest_two_that_has_read_its_window_when_five_are_appended_then_each_comes_in_order()
 {
    let store = started();
    append_many(&store, "old", 3).await;
    let window = append_many(&store, "window", 2).await;
    let two = NonZeroU32::new(2).expect("not zero");
    let mut stream = live_from(&store, Vec::new(), Start::LatestN(two));
    assert_eq!(next_ids(&mut stream, 2).await, window);

    let burst = append_many(&store, "burst", 5).await;

    assert_eq!(next_ids(&mut stream, 5).await, burst);
}

// Go: RunStreamOrderingContract, "Given many non-matching events between matching ones, when a
// filtered live stream reads, then it delivers the matching events in order within one second
// each": within the test's deadline here
#[tokio::test]
async fn given_many_events_a_filter_leaves_out_between_matching_ones_then_the_matching_ones_come_in_order()
 {
    let store = started();
    let matching = vec![
        Filter::default()
            .with_aggregate_type("contract")
            .with_aggregate_ids(["match"]),
    ];
    let first = store
        .add_event(ordering("match-1", "match"))
        .await
        .expect("appended");
    for index in 0..250 {
        store
            .add_event(ordering(&format!("skip-{index}"), "other"))
            .await
            .expect("appended");
    }
    let second = store
        .add_event(ordering("match-2", "match"))
        .await
        .expect("appended");
    let mut stream = live_from(&store, matching, Start::Beginning);
    assert_eq!(next_seqs(&mut stream, 2).await, [first.get(), second.get()]);

    for index in 0..150 {
        store
            .add_event(ordering(&format!("skip-late-{index}"), "other"))
            .await
            .expect("appended");
    }
    let third = store
        .add_event(ordering("match-3", "match"))
        .await
        .expect("appended");

    assert_eq!(next_seqs(&mut stream, 1).await, [third.get()]);
}

// Go: RunStreamOrderingContract, "Given more events than one page, when queried historically, then
// every event is returned once in sequence order"
#[tokio::test]
async fn given_more_events_than_a_page_when_read_historically_then_each_is_returned_once_in_order()
{
    let store = MemoryStore::new();
    let appended = append_many(&store, "page", 250).await;

    let mut stream = store
        .query_events(Vec::new(), gotoes::QueryOptions::default())
        .await;

    assert_eq!(next_ids(&mut stream, 250).await, appended);
    assert!(matches!(
        crate::fixture_tests::ready(&mut stream),
        Poll::Ready(None)
    ));
}

/// The IDs `stream` delivers before the event with the ID `last`.
async fn ids_before(stream: &mut crate::QueryStream, last: &str) -> Vec<String> {
    let mut read = Vec::new();
    loop {
        let id = next(stream).await.expect("an event").event.metadata.id;
        if id == last {
            return read;
        }
        read.push(id);
    }
}

// Go: TestFilterContract_GivenAMemoryStore_WhenStreamed_ThenItSelectsTheContractsEventsBeforeTheSentinel,
// against golden/filter_contract.json
#[tokio::test]
async fn given_the_filter_contract_when_each_case_is_streamed_then_it_delivers_the_contracts_events_before_the_sentinel()
 {
    let contract = filter_contract();
    for case in contract.cases {
        let store = started();
        for fixture in &contract.fixtures {
            append_fixture(&store, fixture);
        }
        let filters: Vec<Filter> = case.filters.iter().cloned().map(Filter::from).collect();
        let mut stream = live_from(&store, filters, Start::Beginning);
        let sentinel = sentinel(&case);
        append_fixture(&store, &sentinel);

        let read = ids_before(&mut stream, &sentinel.id).await;
        assert_eq!(read, case.want_ids, "case {:?}", case.name);
    }
}
