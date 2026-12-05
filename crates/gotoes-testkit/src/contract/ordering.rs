//! The stream ordering contract's cases that need no append in flight.
//! Go: `RunStreamOrderingContract` (`internal/testutil/stream_ordering_*.go`).

use std::num::NonZeroU32;
use std::time::Duration;

use gotoes::{EventStore, Filter, QueryOptions, Seq, Start};

use super::start_position::live;
use super::support::{
    DEADLINE, Events, append, caught_up, named, next_event, next_ids, open, ordering, read_ids,
    same,
};
use crate::{ManualClock, StoreFactory};

/// How quickly a filtered stream must step over events it does not
/// select. Go's `filteredDeliveryBound`: chosen, not measured; the
/// PostgreSQL stream polls at 100 ms and a few hundred skipped sequences
/// cost a few queries.
const FILTERED_DELIVERY_BOUND: Duration = Duration::from_secs(1);

/// Runs the cases of Go's stream ordering contract that need no append in
/// flight on stores from `factory`: streams deliver events in strictly
/// increasing sequence order. Go: `testutil.RunStreamOrderingContract`.
///
/// Go's cases that hold an append between its insert and its commit, or
/// write a gap marker into the table, reach below the store traits
/// (`SequenceControl`) and are not here.
///
/// # Panics
///
/// When a store breaks a case; the case's name is written to standard
/// error.
pub async fn assert_stream_ordering<F: StoreFactory>(factory: &F) {
    latest_then_burst(factory).await;
    filtered_over_many(factory).await;
    more_than_a_page(factory).await;
}

/// Go's `appendMany`: `count` events named `prefix-0`, `prefix-1`, ...
async fn append_many<S: EventStore>(store: &S, prefix: &str, count: usize) -> Vec<String> {
    let mut ids = Vec::with_capacity(count);
    for index in 0..count {
        let id = format!("{prefix}-{index}");
        append(store, ordering(&id, "a")).await;
        ids.push(id);
    }
    ids
}

/// Three old events and the two of a window, whose IDs are returned.
async fn old_then_window<S: EventStore>(store: &S) -> Vec<String> {
    append_many(store, "old", 3).await;
    append_many(store, "window", 2).await
}

/// `count` events of the aggregate `other`, named `skip-<id>-0`, ...,
/// then the event `id` of the aggregate `match`, whose sequence is
/// returned.
async fn after_others<S: EventStore>(store: &S, count: usize, id: &str) -> Seq {
    for index in 0..count {
        append(store, ordering(&format!("skip-{id}-{index}"), "other")).await;
    }
    append(store, ordering(id, "match")).await
}

pub(super) async fn latest_then_burst<F: StoreFactory>(factory: &F) {
    let name = "Given a live LatestN stream that has read its window, when more than N events commit between polls, then every one is delivered in order";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;
        let window = old_then_window(&store).await;
        caught_up(factory, &store).await;
        let two = NonZeroU32::new(2).expect("not zero");
        let mut events = open(&store, Vec::new(), live(Start::LatestN(two))).await;
        same(
            &next_ids::<F::Store>(&mut events, 2, DEADLINE).await,
            &window,
            "the window",
        );

        let burst = append_many(&store, "burst", 5).await;

        same(
            &next_ids::<F::Store>(&mut events, 5, DEADLINE).await,
            &burst,
            "the burst",
        );
    })
    .await;
}

/// Reads the next event of `events` within one second; it must be `id`
/// at `seq`.
async fn next_within_a_second<S: EventStore>(events: &mut Events<S>, id: &str, seq: Seq) {
    let event = next_event::<S>(events, FILTERED_DELIVERY_BOUND).await;
    same(
        &(event.metadata.id.as_str(), event.metadata.seq),
        &(id, seq),
        "the event delivered",
    );
}

pub(super) async fn filtered_over_many<F: StoreFactory>(factory: &F) {
    let name = "Given many non-matching events between matching ones, when a filtered live stream reads, then it delivers the matching events in order within one second each";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;
        let matching = vec![
            Filter::default()
                .with_aggregate_type("contract")
                .with_aggregate_ids(["match"]),
        ];
        let first = append(&store, ordering("match-1", "match")).await;
        let second = after_others(&store, 250, "match-2").await;
        let mut events = open(&store, matching, live(Start::Beginning)).await;

        next_within_a_second::<F::Store>(&mut events, "match-1", first).await;
        next_within_a_second::<F::Store>(&mut events, "match-2", second).await;
        next_after_others::<F::Store>(&store, &mut events, "match-3").await;
    })
    .await;
}

/// 150 other events and then the event `id`, which `events` must deliver
/// within a second.
async fn next_after_others<S: EventStore>(store: &S, events: &mut Events<S>, id: &str) {
    let seq = after_others(store, 150, id).await;
    next_within_a_second::<S>(events, id, seq).await;
}

pub(super) async fn more_than_a_page<F: StoreFactory>(factory: &F) {
    let name = "Given more events than one page, when queried historically, then every event is returned once in sequence order";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;
        let want = append_many(&store, "page", 250).await;

        same(
            &read_ids(&store, Vec::new(), QueryOptions::default()).await,
            &want,
            "the events read",
        );
    })
    .await;
}
