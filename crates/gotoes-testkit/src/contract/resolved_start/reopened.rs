//! A live stream dropped after it reported its start and before its first
//! event, and opened again from that start (founder decisions 92 and 94):
//! it must deliver what the stream would have. Each case is new.

use std::time::Duration;

use gotoes::{Delivery, EventStore, Filter, Payload, Seq, Start};
use time::OffsetDateTime;

use super::super::support::{Boundary, DEADLINE, Tail, append, named, next_ids, tail};
use super::{boundary, holding, of, query, reported};
use crate::{LifecycleFactory, ManualClock};

/// Runs every case, each on a new store from `factory`.
pub(in crate::contract) async fn each_case<F: LifecycleFactory>(factory: &F) {
    reopened_from_an_interval(factory).await;
    reopened_from_a_schema_type(factory).await;
    reopened_from_the_latest_n(factory).await;
}

/// The IDs of the next `count` events of the live stream of `filters`
/// from `start`. Compared by ID: a PostgreSQL sequence can leave a gap.
async fn delivered<S: EventStore>(
    store: &S,
    filters: &[Filter],
    start: Start,
    count: usize,
) -> Vec<String> {
    let options = query(start, Delivery::Live);
    let mut events = Box::pin(store.query_events(filters.to_vec(), options).await);
    next_ids::<S>(&mut events, count, DEADLINE).await
}

/// The start a client reopens a stream with before its first event: the
/// time it reported, or after the sequence it reported.
fn reopening(after: Option<Seq>, time: Option<OffsetDateTime>) -> Start {
    match (time, after) {
        (Some(time), _) => Start::Time(time),
        (None, Some(after)) => Start::AfterSeq(after),
        (None, None) => Start::Beginning,
    }
}

/// Opens a live stream of `filters` from `start` twice: one is kept, the
/// other is asked for its start and dropped before its first event.
/// `between` then appends; the stream opened again from the reported start
/// must deliver what the kept one delivers, `count` events, which are
/// `expected`.
async fn reopened<S, B>(store: &S, filters: &[Filter], start: Start, between: B, expected: &[&str])
where
    S: EventStore,
    B: std::future::Future<Output = ()>,
{
    let live = query(start.clone(), Delivery::Live);
    let kept = Box::pin(store.query_events(filters.to_vec(), live.clone()).await);
    let (after, time, dropped) = reported(store, filters.to_vec(), live).await;
    drop(dropped);
    between.await;
    let again = delivered(store, filters, reopening(after, time), expected.len()).await;
    let mut kept = kept;
    let kept = next_ids::<S>(&mut kept, expected.len(), DEADLINE).await;
    assert_eq!(kept, expected, "the stream kept");
    assert_eq!(again, expected, "the stream opened again");
}

// New (founder decision 92): opened again from the time it reported, a
// stream from an interval delivers an event created after that time and
// before the interval measured at the second opening.
pub(in crate::contract) async fn reopened_from_an_interval<F: LifecycleFactory>(factory: &F) {
    named("ResolvedStart/Live/ReopenedFromAnInterval", async {
        let clock = ManualClock::default();
        let store = holding(factory, clock.clone(), &["t1"]).await;
        clock.advance(Duration::from_mins(10));
        let between = async {
            append(&store, tail("t2")).await;
            clock.advance(Duration::from_mins(10));
            append(&store, tail("t3")).await;
        };
        let start = Start::Interval(Duration::from_mins(5));
        reopened(&store, &[], start, between, &["t2", "t3"]).await;
    })
    .await;
}

// New (founder decision 92): opened again after the sequence it reported,
// a stream from the latest event of a schema type delivers that event and
// the later ones of the type.
pub(in crate::contract) async fn reopened_from_a_schema_type<F: LifecycleFactory>(factory: &F) {
    named("ResolvedStart/Live/ReopenedFromASchemaType", async {
        let store = holding(factory, ManualClock::default(), &["t1", "t2"]).await;
        let between = async {
            append(&store, tail("t3")).await;
            append(&store, tail("t4")).await;
        };
        let start = Start::LatestOfSchemaType(Tail::SCHEMA_TYPE.to_owned());
        reopened(&store, &[], start, between, &["t2", "t3", "t4"]).await;
    })
    .await;
}

// New (founder decision 94): opened again after the sequence it reported,
// a `LatestN` stream delivers its window and the later events, with and
// without events matching when it started.
pub(in crate::contract) async fn reopened_from_the_latest_n<F: LifecycleFactory>(factory: &F) {
    named("ResolvedStart/Live/ReopenedFromTheLatestN", async {
        let two = Start::LatestN(std::num::NonZeroU32::new(2).expect("2 is above 0"));
        let store = holding(factory, ManualClock::default(), &["t1", "t2", "t3"]).await;
        let between = async {
            append(&store, tail("t4")).await;
            append(&store, tail("t5")).await;
        };
        reopened(&store, &[], two.clone(), between, &["t2", "t3", "t4", "t5"]).await;

        let store = holding(factory, ManualClock::default(), &["t1", "t2"]).await;
        let between = async {
            append(&store, boundary("b3")).await;
        };
        reopened(&store, &[of::<Boundary>()], two, between, &["b3"]).await;
    })
    .await;
}
