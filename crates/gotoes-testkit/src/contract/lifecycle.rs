//! The store lifecycle contract. Go: `RunStoreLifecycleContract`
//! (`internal/testutil/store_lifecycle_contract.go`,
//! `store_lifecycle_cases.go`).

use std::num::NonZeroU32;
use std::time::Duration;

use gotoes::{Clock, EventStore, QueryOptions, Seq, Start, StoreError, StoreErrorKind};

use super::start_position::live;
use super::support::{
    CLOSE_WAKE_BOUND, DEADLINE, Events, append, named, next_event, next_item, open, ordering, same,
};
use crate::{LifecycleFactory, ManualClock};

/// Runs every case of Go's store lifecycle contract on stores from
/// `factory`: live queries are served only between a start and a close,
/// appends and historical reads need neither, a close ends every live
/// stream, and a second start, or a start after a close, is refused. Go:
/// `testutil.RunStoreLifecycleContract`.
///
/// # Panics
///
/// When a store breaks a case; the case's name is written to standard
/// error.
pub async fn assert_store_lifecycle<F: LifecycleFactory>(factory: &F) {
    refusal_cases(factory).await;
    delivered_while_started(factory).await;
    super::lifecycle_close::close_cases(factory).await;
    historical_without_start(factory).await;
    historical_after_close(factory).await;
    super::lifecycle_close::transition_cases(factory).await;
}

async fn refusal_cases<F: LifecycleFactory>(factory: &F) {
    for start in live_selectors(&ManualClock::default()) {
        refused_before_start(factory, &start).await;
        refused_after_close(factory, &start).await;
    }
}

/// Go's `liveSelectors`: each start a live query can carry, since a store
/// may make its live streams by more than one path. `Interval` is beside
/// `Time`.
fn live_selectors(clock: &ManualClock) -> Vec<Start> {
    let hour = Duration::from_hours(1);
    vec![
        Start::Beginning,
        Start::AfterSeq(crate::seq(1)),
        Start::LatestN(NonZeroU32::MIN),
        Start::Now,
        Start::Time(clock.now() - hour),
        Start::Interval(hour),
        Start::LatestOfSchemaType("contract_boundary_v1".to_owned()),
    ]
}

/// The kind of what `events` yields next, which must be an error within
/// `within`.
pub(crate) async fn refusal<S: EventStore>(
    events: &mut Events<S>,
    within: Duration,
) -> StoreErrorKind {
    match next_item::<S>(events, within).await {
        Some(Err(error)) => error.kind(),
        Some(Ok(item)) => panic!("an event in place of a refusal: {:?}", item.event.metadata),
        None => panic!("the stream ended in place of a refusal"),
    }
}

/// Go's `requireLiveRefused`: a live read of `start` is refused as `kind`
/// on its first two reads, so the refusal is the stream's state.
pub(crate) async fn live_refused<S: EventStore>(store: &S, start: Start, kind: StoreErrorKind) {
    let what = format!("a live read from {start:?}");
    let mut events = open(store, Vec::new(), live(start)).await;
    same(&refusal::<S>(&mut events, DEADLINE).await, &kind, &what);
    same(&refusal::<S>(&mut events, DEADLINE).await, &kind, &what);
}

pub(crate) async fn started<F: LifecycleFactory>(factory: &F, store: &F::Store) {
    if let Err(error) = factory.start(store).await {
        panic!("starting a new store: {error}");
    }
}

pub(super) async fn refused_before_start<F: LifecycleFactory>(factory: &F, start: &Start) {
    named(format!(
        "Given an unstarted store, when a live {start:?} stream is read, then Next returns ErrStoreNotStarted"
    ), async {
    let store = factory.unstarted(ManualClock::default()).await;
    append(&store, ordering("before", "a")).await;

    live_refused(&store, start.clone(), StoreErrorKind::StoreNotStarted).await;
    })
    .await;
}

pub(super) async fn refused_after_close<F: LifecycleFactory>(factory: &F, start: &Start) {
    named(format!(
        "Given a closed store, when a live {start:?} stream is read, then Next returns ErrStoreClosed"
    ), async {
    let store = factory.unstarted(ManualClock::default()).await;
    append(&store, ordering("before", "a")).await;
    started(factory, &store).await;
    factory.close(&store).await;

    live_refused(&store, start.clone(), StoreErrorKind::StoreClosed).await;
    })
    .await;
}

pub(super) async fn delivered_while_started<F: LifecycleFactory>(factory: &F) {
    named(
        "Given a started store, when a live stream is read, then it delivers the appended events",
        async {
            let store = factory.unstarted(ManualClock::default()).await;
            started(factory, &store).await;
            // Go's order: the first event is stored before the stream opens.
            let first = append(&store, ordering("first", "a")).await;
            let mut events = open(&store, Vec::new(), live(Start::Beginning)).await;
            next_is::<F::Store>(&mut events, "first", first).await;

            append_and_read::<F::Store>(&store, &mut events, "second").await;
            factory.close(&store).await;
        },
    )
    .await;
}

/// Appends the event `id` and reads it from `events`.
async fn append_and_read<S: EventStore>(store: &S, events: &mut Events<S>, id: &str) {
    let seq = append(store, ordering(id, "a")).await;
    next_is::<S>(events, id, seq).await;
}

/// Reads the next event of `events`, which must be `id` at `seq`. Go's
/// `requireNext`.
async fn next_is<S: EventStore>(events: &mut Events<S>, id: &str, seq: Seq) {
    let event = next_event::<S>(events, DEADLINE).await;
    same(
        &(event.metadata.id.as_str(), event.metadata.seq),
        &(id, seq),
        "the event delivered",
    );
}

/// Reads the next event of `events`, which must be the one at `seq`.
async fn next_at<S: EventStore>(events: &mut Events<S>, seq: Seq) {
    same(
        &next_event::<S>(events, DEADLINE).await.metadata.seq,
        &seq,
        "the event delivered",
    );
}

/// Go's `requireHistoricalRead`: a historical read returns exactly the
/// events at `seqs`, and a read by sequence finds the first of them.
async fn historical_read<S: EventStore>(store: &S, seqs: &[Seq]) {
    let mut events = open(store, Vec::new(), QueryOptions::default()).await;
    for seq in seqs {
        next_at::<S>(&mut events, *seq).await;
    }
    assert!(
        next_item::<S>(&mut events, DEADLINE).await.is_none(),
        "more events than {seqs:?}"
    );
    let first = store
        .event_by_seq(seqs[0])
        .await
        .unwrap_or_else(|error| panic!("reading {}: {error}", seqs[0]));
    same(&first.metadata.seq, &seqs[0], "the event read by sequence");
}

pub(super) async fn historical_without_start<F: LifecycleFactory>(factory: &F) {
    named(
        "Given an unstarted store, when events are appended and read historically, then both work",
        async {
            let store = factory.unstarted(ManualClock::default()).await;

            let first = append(&store, ordering("first", "a")).await;
            let second = append(&store, ordering("second", "a")).await;

            historical_read(&store, &[first, second]).await;
        },
    )
    .await;
}

pub(super) async fn historical_after_close<F: LifecycleFactory>(factory: &F) {
    named(
        "Given a closed store, when events are appended and read historically, then both work",
        async {
            let store = factory.unstarted(ManualClock::default()).await;
            started(factory, &store).await;
            let first = append(&store, ordering("first", "a")).await;
            factory.close(&store).await;

            let second = append(&store, ordering("second", "a")).await;

            historical_read(&store, &[first, second]).await;
        },
    )
    .await;
}

/// `CLOSE_WAKE_BOUND`, for `lifecycle_close.rs`.
pub(crate) const WAKE: Duration = CLOSE_WAKE_BOUND;
