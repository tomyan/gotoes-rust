//! The start a store resolves and reports (`gotoes::QueryStart`, founder
//! decisions 92, 94 and 103): where a `LatestN` and a `LatestOfSchemaType`
//! stream start, the time a `Time` or `Interval` stream starts from, and a
//! live stream dropped before its first event and opened again from the
//! start it reported, which must deliver what the stream would have. No Go
//! test reads a stream's start; each case is new.

use std::time::Duration;

use gotoes::{Delivery, EventStore, Filter, Payload, QueryOptions, QueryStart, Seq, Start};
use time::OffsetDateTime;

use super::support::{
    Boundary, DEADLINE, Tail, append, case, caught_up, contract_event, named, tail,
};
use crate::{LifecycleFactory, ManualClock, seq};

pub(super) mod reopened;

/// Runs every case, each on a new store from `factory`.
pub(super) async fn resolved_start<F: LifecycleFactory>(factory: &F) {
    for delivery in [Delivery::default(), Delivery::Live] {
        latest_n_with_matches(factory, delivery).await;
        latest_n_without_matches(factory, delivery).await;
        start_time(factory, delivery).await;
        latest_of_schema_type(factory, delivery).await;
    }
    reopened::each_case(factory).await;
}

/// The query of `start` with `delivery`.
fn query(start: Start, delivery: Delivery) -> QueryOptions {
    QueryOptions::default()
        .with_delivery(delivery)
        .with_start(start)
}

/// The filter of the events of `P`'s schema type.
fn of<P: Payload>() -> Filter {
    Filter::default().with_schema_types([P::SCHEMA_TYPE])
}

/// An event of the boundary schema type, which no tail filter selects.
fn boundary(id: &str) -> gotoes::EventParams<Boundary> {
    contract_event(id, "scope-a", "domain", "a", Boundary::default())
}

/// The start and the start time the stream of `filters` with `options`
/// reports, each within [`DEADLINE`], and the stream.
async fn reported<S: EventStore>(
    store: &S,
    filters: Vec<Filter>,
    options: QueryOptions,
) -> (Option<Seq>, Option<OffsetDateTime>, S::EventStream) {
    let mut stream = store.query_events(filters, options).await;
    let after = tokio::time::timeout(DEADLINE, stream.start_after()).await;
    let time = tokio::time::timeout(DEADLINE, stream.start_time()).await;
    match (after, time) {
        (Ok(Ok(after)), Ok(Ok(time))) => (after, time, stream),
        (Ok(Err(error)), _) | (_, Ok(Err(error))) => panic!("the start refused: {error}"),
        _ => panic!("no start reported within {DEADLINE:?}"),
    }
}

/// A new store from `factory` on `clock`, holding the events `appends`
/// gives, whose reader has caught up with them.
async fn holding<F: LifecycleFactory>(
    factory: &F,
    clock: ManualClock,
    events: &[&str],
) -> F::Store {
    let store = factory.store(clock).await;
    for id in events {
        if id.starts_with('b') {
            append(&store, boundary(id)).await;
        } else {
            append(&store, tail(id)).await;
        }
    }
    caught_up(factory, &store).await;
    store
}

// New (founder decision 94): a `LatestN` stream that selects events starts
// one below the first of them, on every store, also when it selects fewer
// than n (where Go's memory store reports no start).
pub(super) async fn latest_n_with_matches<F: LifecycleFactory>(factory: &F, delivery: Delivery) {
    named(
        case("ResolvedStart", "LatestNWithMatches", delivery),
        async {
            let store = holding(factory, ManualClock::default(), &["b1", "t2", "t3"]).await;
            for (n, expected) in [(5, 1), (2, 1), (1, 2)] {
                let latest = Start::LatestN(std::num::NonZeroU32::new(n).expect("n above 0"));
                let (after, _, _) =
                    reported(&store, vec![of::<Tail>()], query(latest, delivery)).await;
                assert_eq!(after, Some(seq(expected)), "the start of the latest {n}");
            }
        },
    )
    .await;
}

// New (founder decision 94): a `LatestN` stream that selects nothing
// starts at the highest sequence, as `Now` does, and before the first
// sequence on an empty store.
pub(super) async fn latest_n_without_matches<F: LifecycleFactory>(factory: &F, delivery: Delivery) {
    named(
        case("ResolvedStart", "LatestNWithoutMatches", delivery),
        async {
            let latest = || query(Start::LatestN(std::num::NonZeroU32::MIN), delivery);
            let store = holding(factory, ManualClock::default(), &["t1", "t2"]).await;
            let (after, _, _) = reported(&store, vec![of::<Boundary>()], latest()).await;
            assert_eq!(after, Some(seq(2)), "the start with none matching");
            let empty = holding(factory, ManualClock::default(), &[]).await;
            let (after, _, _) = reported(&empty, vec![of::<Boundary>()], latest()).await;
            assert_eq!(after, None, "the start on an empty store");
        },
    )
    .await;
}

// New (founder decision 92): a stream from a time reports that time, one
// from an interval the store's clock less the interval, and any other
// stream no time.
pub(super) async fn start_time<F: LifecycleFactory>(factory: &F, delivery: Delivery) {
    named(case("ResolvedStart", "StartTime", delivery), async {
        let clock = ManualClock::default();
        // A factory may give the store a clock that runs on from the
        // case's by the real time passed since the store was made (the
        // PostgreSQL suite's does), so the real time is measured from here.
        let made = std::time::Instant::now();
        let store = holding(factory, clock.clone(), &["t1"]).await;
        // An hour before the case's clock.
        let hour_before = time::macros::datetime!(2026-12-03 8:30 UTC);
        let starts = [
            (Start::Time(hour_before), Some(hour_before)),
            (Start::Beginning, None),
            (Start::Now, None),
            (Start::AfterSeq(seq(1)), None),
            (Start::LatestN(std::num::NonZeroU32::MIN), None),
        ];
        for (start, expected) in starts {
            let (_, time, _) = reported(&store, Vec::new(), query(start.clone(), delivery)).await;
            assert_eq!(time, expected, "the time of {start:?}");
        }
        // The store reads its clock when the query is made: no earlier
        // than the case's clock, and no later than that and the real time
        // passed since the store was made.
        let ten_minutes = Duration::from_mins(10);
        let earliest = gotoes::Clock::now(&clock) - ten_minutes;
        let interval = query(Start::Interval(ten_minutes), delivery);
        let (_, time, _) = reported(&store, Vec::new(), interval).await;
        let latest = earliest + made.elapsed();
        let time = time.expect("the time of an interval");
        assert!(
            earliest - Duration::from_micros(1) <= time
                && time <= latest + Duration::from_micros(1),
            "the time of the interval, {time}, from {earliest} to {latest}"
        );
    })
    .await;
}

// New (founder decisions 92, 103 and 106): a stream from the latest event
// of a schema type starts one below that event, the latest that some
// filter accepts with its schema types left out, whatever the filters: two
// filters, or one that leaves the type out, too (slice LB1; before, those
// reported no start). With no such event, it reports no start.
pub(super) async fn latest_of_schema_type<F: LifecycleFactory>(factory: &F, delivery: Delivery) {
    named(
        case("ResolvedStart", "LatestOfSchemaType", delivery),
        async {
            let store = holding(factory, ManualClock::default(), &["t1", "t2"]).await;
            let latest = || {
                query(
                    Start::LatestOfSchemaType(Tail::SCHEMA_TYPE.to_owned()),
                    delivery,
                )
            };
            let two = vec![of::<Tail>(), of::<Boundary>()];
            // One filter whose schema types are empty but which sets another
            // field, and one whose schema types hold the type among others
            // (`reviews/R1/adversary.md` S1, P1 and M1).
            let namespace = Filter::default().with_namespace("domain");
            let both =
                Filter::default().with_schema_types([Tail::SCHEMA_TYPE, Boundary::SCHEMA_TYPE]);
            // No event of the type in this namespace: no boundary.
            let elsewhere = Filter::default().with_namespace("rollup");
            let filters = [
                (Vec::new(), Some(seq(1))),
                (vec![of::<Tail>()], Some(seq(1))),
                (vec![namespace], Some(seq(1))),
                (vec![both], Some(seq(1))),
                (two, Some(seq(1))),
                (vec![of::<Boundary>()], Some(seq(1))),
                (vec![elsewhere], None),
            ];
            for (filters, expected) in filters {
                let (after, _, _) = reported(&store, filters.clone(), latest()).await;
                assert_eq!(after, expected, "the start with {filters:?}");
            }
        },
    )
    .await;
}
