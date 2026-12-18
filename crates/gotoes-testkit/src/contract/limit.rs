//! The query option `limit` (founder decision 87): the cases that are the
//! same on every store, run by [`assert_all_stores`](crate::assert_all_stores)
//! so that the memory store, the PostgreSQL store and the client against
//! the server on each run them. Go has no such option; each case is new.

use std::num::NonZeroU32;
use std::time::Duration;

use gotoes::{Delivery, EventParams, EventStore, QueryOptions, Start};
use time::macros::datetime;

use super::support::{
    Boundary, DEADLINE, Events, append, caught_up, contract_event, named, next_ids, open, read_ids,
    same_ids, tail,
};
use crate::{ManualClock, StoreFactory, next_within, seq};

/// An interval longer than any store's clock is from the events the cases
/// append: about ten years.
const TEN_YEARS: Duration = Duration::from_hours(87_600);

/// Runs every case of `limit`, each on a new store from `factory`.
pub(super) async fn limit<F: StoreFactory>(factory: &F) {
    alone(factory).await;
    with_each_start(factory).await;
    with_latest_n(factory).await;
    with_an_upper_bound(factory).await;
    live_from_the_beginning(factory).await;
    live_from_now(factory).await;
}

/// The limit `value`, which the case knows is 1 or more.
fn count(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).unwrap_or(NonZeroU32::MIN)
}

/// A new store from `factory` holding the tail events `t1` to `t5`,
/// sequences 1 to 5.
async fn five<F: StoreFactory>(factory: &F) -> F::Store {
    let store = factory.store(ManualClock::default()).await;
    for index in 1..=5 {
        append(&store, tail(&format!("t{index}"))).await;
    }
    store
}

/// The IDs a historical query with `options` reads from `store`.
async fn ids<S: EventStore>(store: &S, options: QueryOptions) -> Vec<String> {
    read_ids(store, Vec::new(), options).await
}

fn limited(limit: u32) -> QueryOptions {
    QueryOptions::default().with_limit(count(limit))
}

pub(super) async fn alone<F: StoreFactory>(factory: &F) {
    named("Limit/Alone", async {
        let store = five(factory).await;
        let cases: [(u32, &[&str]); 4] = [
            (1, &["t1"]),
            (3, &["t1", "t2", "t3"]),
            (5, &["t1", "t2", "t3", "t4", "t5"]),
            (9, &["t1", "t2", "t3", "t4", "t5"]),
        ];
        for (limit, expected) in cases {
            let read = ids(&store, limited(limit)).await;
            same_ids(&read, expected, &format!("a limit of {limit}"));
        }
    })
    .await;
}

pub(super) async fn with_each_start<F: StoreFactory>(factory: &F) {
    named("Limit/EachStart", async {
        let store = factory.store(ManualClock::default()).await;
        append(&store, tail("t1")).await;
        let boundary = Boundary {
            value: "b".to_owned(),
        };
        let params: EventParams<Boundary> = contract_event("b", "scope-a", "domain", "a", boundary);
        append(&store, params).await;
        for id in ["t3", "t4"] {
            append(&store, tail(id)).await;
        }
        let from = |start| limited(2).with_start(start);
        let cases: [(Start, &[&str]); 6] = [
            (Start::Beginning, &["t1", "b"]),
            (Start::AfterSeq(seq(1)), &["b", "t3"]),
            (Start::Time(datetime!(2000-01-01 0:00 UTC)), &["t1", "b"]),
            (Start::Interval(TEN_YEARS), &["t1", "b"]),
            (Start::Now, &[]),
            (
                Start::LatestOfSchemaType("contract_boundary_v1".to_owned()),
                &["b", "t3"],
            ),
        ];
        for (start, expected) in cases {
            let what = format!("a limit of 2 from {start:?}");
            same_ids(&ids(&store, from(start)).await, expected, &what);
        }
    })
    .await;
}

pub(super) async fn with_latest_n<F: StoreFactory>(factory: &F) {
    named("Limit/LatestN", async {
        let store = five(factory).await;
        let latest = |n, limit| limited(limit).with_start(Start::LatestN(count(n)));
        let cases: [(u32, u32, &[&str]); 4] = [
            (3, 2, &["t3", "t4"]),
            (3, 3, &["t3", "t4", "t5"]),
            (2, 5, &["t4", "t5"]),
            (9, 2, &["t1", "t2"]),
        ];
        for (n, limit, expected) in cases {
            let what = format!("a limit of {limit} with the latest {n}");
            same_ids(&ids(&store, latest(n, limit)).await, expected, &what);
        }
    })
    .await;
}

pub(super) async fn with_an_upper_bound<F: StoreFactory>(factory: &F) {
    named("Limit/ToSequence", async {
        let store = five(factory).await;
        let bounded = |to, limit| limited(limit).with_to_seq(seq(to));
        let below = ids(&store, bounded(2, 4)).await;
        same_ids(&below, &["t1", "t2"], "an upper bound below the limit");
        let above = ids(&store, bounded(4, 3)).await;
        same_ids(&above, &["t1", "t2", "t3"], "a limit below the upper bound");
    })
    .await;
}

/// A live query from `start` with a limit of `limit`.
fn live(start: Start, limit: u32) -> QueryOptions {
    limited(limit)
        .with_start(start)
        .with_delivery(Delivery::Live)
}

/// Fails unless `events` ends within [`DEADLINE`].
async fn ends<S: EventStore>(events: &mut Events<S>, what: &str) {
    if let Some(item) = next_within(events, DEADLINE).await {
        let item = item.map(|item| item.event.metadata.id);
        panic!("{what}: the stream yielded {item:?} in place of its end");
    }
}

pub(super) async fn live_from_the_beginning<F: StoreFactory>(factory: &F) {
    named("Limit/LiveFromTheBeginning", async {
        let store = factory.store(ManualClock::default()).await;
        append(&store, tail("t1")).await;
        append(&store, tail("t2")).await;
        let mut events = open(&store, Vec::new(), live(Start::Beginning, 3)).await;
        let stored = next_ids::<F::Store>(&mut events, 2, DEADLINE).await;
        same_ids(&stored, &["t1", "t2"], "the stored events");
        for id in ["t3", "t4"] {
            append(&store, tail(id)).await;
        }
        let appended = next_ids::<F::Store>(&mut events, 1, DEADLINE).await;
        same_ids(&appended, &["t3"], "the appended event");
        ends::<F::Store>(&mut events, "after the third event").await;
    })
    .await;
}

pub(super) async fn live_from_now<F: StoreFactory>(factory: &F) {
    named("Limit/LiveFromNow", async {
        let store = factory.store(ManualClock::default()).await;
        append(&store, tail("t1")).await;
        caught_up(factory, &store).await;
        let mut events = open(&store, Vec::new(), live(Start::Now, 2)).await;
        for id in ["t2", "t3", "t4"] {
            append(&store, tail(id)).await;
        }
        let appended = next_ids::<F::Store>(&mut events, 2, DEADLINE).await;
        same_ids(&appended, &["t2", "t3"], "the appended events");
        ends::<F::Store>(&mut events, "after the second event").await;
    })
    .await;
}
