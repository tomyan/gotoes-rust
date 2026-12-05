//! The start-selector contract. Go: `RunStartPositionContract`
//! (`internal/testutil/start_position_contract.go`); its time cases are in
//! `start_time.rs`.

use std::num::NonZeroU32;
use std::sync::Arc;

use gotoes::{Delivery, EventStore, QueryOptions, Start};

use super::support::{
    Events, START_DEADLINE, Tail, append, caught_up, contract_event, named, next_event, next_ids,
    nothing_more, open, owned_by, read_ids, same, same_ids, tail,
};
use super::{start_race, start_time};
use crate::{ManualClock, NowStart, StoreFactory};

/// Runs every case of Go's start-selector contract on stores from
/// `factory`. Go: `testutil.RunStartPositionContract`.
///
/// Go's cases that combine two start selectors have no form here: a
/// [`Start`] holds one. The time cases move the store's clock where Go
/// sleeps.
///
/// # Panics
///
/// When a store breaks a case; the case's name is written to standard
/// error. On a runtime of one thread, before any store is made: the race
/// case needs a writer that runs beside its reader.
pub async fn assert_start_position<F: StoreFactory>(factory: &F) {
    let flavor = tokio::runtime::Handle::current().runtime_flavor();
    assert!(
        flavor == tokio::runtime::RuntimeFlavor::MultiThread,
        "the suites need a runtime of more than one thread, so that a writer races the open: run them on the multi-thread flavour of the Tokio runtime"
    );
    historical_cases(factory).await;
    live_cases(factory).await;
    start_time::time_cases(factory).await;
}

async fn historical_cases<F: StoreFactory>(factory: &F) {
    from_the_beginning(factory).await;
    after_a_sequence(factory).await;
    historical_from_now(factory).await;
    upper_bound(factory).await;
}

async fn live_cases<F: StoreFactory>(factory: &F) {
    live_from_now(factory).await;
    live_from_now_racing_appends(factory).await;
    live_latest_window(factory).await;
    live_latest_then_appends(factory).await;
    live_latest_schema_type_then_appends(factory).await;
}

/// A query from `start`, historical.
pub(crate) fn from(start: Start) -> QueryOptions {
    QueryOptions::default().with_start(start)
}

/// A live query from `start`.
pub(crate) fn live(start: Start) -> QueryOptions {
    from(start).with_delivery(Delivery::Live)
}

fn latest(n: u32) -> Start {
    Start::LatestN(NonZeroU32::new(n).expect("not zero"))
}

pub(super) async fn from_the_beginning<F: StoreFactory>(factory: &F) {
    let name = "Given authorised events when queried without a selector then the scope is returned from the beginning";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;
        append(&store, tail("a-first")).await;
        let other = contract_event("b-first", "scope-b", "domain", "b", Tail::default());
        append(&store, other).await;
        append(&store, tail("a-second")).await;

        let read = read_ids(&store, vec![owned_by("scope-a")], QueryOptions::default()).await;

        same_ids(&read, &["a-first", "a-second"], "the events read");
    })
    .await;
}

pub(super) async fn after_a_sequence<F: StoreFactory>(factory: &F) {
    let name = "Given a sequence boundary when queried since that sequence then only later events are returned";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;
        let boundary = append(&store, tail("first")).await;
        append(&store, tail("second")).await;
        append(&store, tail("third")).await;

        let read = read_ids(&store, Vec::new(), from(Start::AfterSeq(boundary))).await;

        same_ids(&read, &["second", "third"], "the events read");
    })
    .await;
}

pub(super) async fn live_from_now<F: StoreFactory>(factory: &F) {
    let name = "Given visible events when a live query starts from now then the later event is delivered once";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;
        append(&store, tail("before")).await;
        let mut events = open(&store, Vec::new(), live(Start::Now)).await;
        append(&store, tail("after")).await;

        let id = first_after_open::<F>(&mut events).await;

        same(id.as_str(), "after", "the event delivered");
        nothing_more::<F::Store>(&mut events, "the later event was delivered once").await;
    })
    .await;
}

/// The ID of the first event a live stream from now delivers that the
/// store's start allows: on a store that starts at its reader's position,
/// the event appended just before the open may come first, once.
async fn first_after_open<F: StoreFactory>(events: &mut Events<F::Store>) -> String {
    let id = next_event::<F::Store>(events, START_DEADLINE)
        .await
        .metadata
        .id;
    if F::NOW_START == NowStart::AfterReaderPosition && id == "before" {
        return next_event::<F::Store>(events, START_DEADLINE)
            .await
            .metadata
            .id;
    }
    id
}

pub(super) async fn live_from_now_racing_appends<F: StoreFactory>(factory: &F) {
    let name = "Given concurrent appends around query setup when live queries start from now then before events are excluded or delivered once as the store allows and later events are not missed";
    named(name, async {
        let store = Arc::new(factory.store(ManualClock::default()).await);
        for iteration in 0..20 {
            start_race::race_once::<F>(&store, iteration).await;
        }
    })
    .await;
}

pub(super) async fn historical_from_now<F: StoreFactory>(factory: &F) {
    let name = "Given visible events when a historical query starts from now then it returns an empty result";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;
        append(&store, tail("before")).await;

        let read = read_ids(&store, Vec::new(), from(Start::Now)).await;

        same_ids(&read, &[], "the events read");
    })
    .await;
}

pub(super) async fn live_latest_window<F: StoreFactory>(factory: &F) {
    let name = "Given more events than the latest window when queried with LatestN then the existing initial window is retained";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;
        for id in ["first", "second", "third"] {
            append(&store, tail(id)).await;
        }
        caught_up(factory, &store).await;

        let mut events = open(&store, Vec::new(), live(latest(2))).await;

        same_ids(
            &next_ids::<F::Store>(&mut events, 2, START_DEADLINE).await,
            &["second", "third"],
            "the window",
        );
    })
    .await;
}

pub(super) async fn live_latest_then_appends<F: StoreFactory>(factory: &F) {
    let name = "Given a live LatestN stream when events are appended before its first Next then it delivers the latest N at its open and then every one of them";
    named(name, async {
        live_start_then_appends(factory, latest(1)).await;
    })
    .await;
}

pub(super) async fn live_latest_schema_type_then_appends<F: StoreFactory>(factory: &F) {
    let name = "Given a live FromLatestSchemaType stream when events of the type are appended before its first Next then it delivers from the latest one at its open and then every one of them";
    named(name, async {
        live_start_then_appends(factory, Start::LatestOfSchemaType(tail_type())).await;
    })
    .await;
}

fn tail_type() -> String {
    <Tail as gotoes::Payload>::SCHEMA_TYPE.to_owned()
}

/// Appends an event of `scope-a` for each of `ids`.
async fn append_tails<S: EventStore>(store: &S, ids: &[&str]) {
    for id in ids {
        append(store, tail(id)).await;
    }
}

/// Two events, a live stream from `start` that resolves to the second,
/// and two more events appended before it is read.
async fn live_start_then_appends<F: StoreFactory>(factory: &F, start: Start) {
    let store = factory.store(ManualClock::default()).await;
    append_tails(&store, &["first", "second"]).await;
    caught_up(factory, &store).await;
    let mut events = open(&store, Vec::new(), live(start)).await;
    append_tails(&store, &["after-1", "after-2"]).await;

    let read = next_ids::<F::Store>(&mut events, 3, START_DEADLINE).await;

    same_ids(
        &read,
        &["second", "after-1", "after-2"],
        "the events delivered",
    );
}

pub(super) async fn upper_bound<F: StoreFactory>(factory: &F) {
    let name = "Given lower and upper sequence bounds when queried then the inclusive upper bound is honoured";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;
        let mut seqs = Vec::new();
        for id in ["first", "second", "third", "fourth"] {
            seqs.push(append(&store, tail(id)).await);
        }

        let bounded = from(Start::AfterSeq(seqs[0])).with_to_seq(seqs[2]);

        same_ids(
            &read_ids(&store, Vec::new(), bounded).await,
            &["second", "third"],
            "the events read",
        );
    })
    .await;
}
