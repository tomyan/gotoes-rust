//! The window of a `LatestN` query (`gotoes::QueryStart::window`, founder
//! decision 90): the cases that are the same on every store, run by
//! [`assert_all_stores`](crate::assert_all_stores) so that the memory
//! store, the PostgreSQL store and the client against the server on each
//! run them. Go has no window; each case is new.

use std::num::NonZeroU32;

use gotoes::{
    Delivery, Event, EventStore, Filter, QueryOptions, QueryStart, Seq, Start, StartWindow,
    WindowEnd,
};

use super::support::{
    DEADLINE, Tail, append, caught_up, contract_event, named, next_event, owned_by, tail,
};
use crate::{ManualClock, StoreFactory, next_within};

/// Runs every case of the window, each on a new store from `factory`.
pub(super) async fn window<F: StoreFactory>(factory: &F) {
    on(factory, Delivery::default()).await;
    on(factory, Delivery::Live).await;
}

/// Runs every case of the window on `delivery`.
pub(super) async fn on<F: StoreFactory>(factory: &F, delivery: Delivery) {
    fewer_than_n(factory, delivery).await;
    exactly_n(factory, delivery).await;
    more_than_n(factory, delivery).await;
    with_a_limit(factory, delivery).await;
    with_filters(factory, delivery).await;
    none_stored(factory, delivery).await;
    without_latest_n(factory, delivery).await;
}

/// A count the case knows is 1 or more.
fn count(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).unwrap_or(NonZeroU32::MIN)
}

/// The query of the latest `n` with `delivery`.
fn latest(n: u32, delivery: Delivery) -> QueryOptions {
    QueryOptions::default()
        .with_delivery(delivery)
        .with_start(Start::LatestN(count(n)))
}

/// The name of a case on `delivery`.
fn case(name: &str, delivery: Delivery) -> String {
    let delivery = if delivery == Delivery::Live {
        "Live"
    } else {
        "Historical"
    };
    format!("Window/{delivery}/{name}")
}

/// A new store from `factory` holding the tail events `t1` to `t{n}`,
/// whose reader has caught up with them, so that a live stream's window
/// holds them all.
async fn holding<F: StoreFactory>(factory: &F, n: u32) -> F::Store {
    let store = factory.store(ManualClock::default()).await;
    for index in 1..=n {
        append(&store, tail(&format!("t{index}"))).await;
    }
    caught_up(factory, &store).await;
    store
}

/// The window the query of `filters` with `options` on `store` reports,
/// within [`DEADLINE`], with the start it reports, which must be the
/// sequence before the window's first event (none for 0 and for an empty
/// window), and the events it delivers from its stored set:
/// `expected` of them, which must come within [`DEADLINE`]; a historical
/// stream must then end.
async fn window_and_events<S: EventStore>(
    store: &S,
    filters: Vec<Filter>,
    options: QueryOptions,
    expected: usize,
) -> (Option<StartWindow>, Vec<Event>) {
    let historical = options.delivery != Delivery::Live;
    let mut stream = store.query_events(filters, options).await;
    let window = reported_window(&mut stream).await;
    let mut stream = Box::pin(stream);
    let mut events = Vec::new();
    for _ in 0..expected {
        events.push(next_event::<S>(&mut stream, DEADLINE).await);
    }
    if historical && let Some(item) = next_within(&mut stream, DEADLINE).await {
        let item = item.map(|item| item.event.metadata.id);
        panic!("the historical stream yielded {item:?} past its window");
    }
    (window, events)
}

/// The window `stream` reports, within [`DEADLINE`], once its start,
/// which it then reports within [`DEADLINE`], is checked against it.
async fn reported_window<St: QueryStart>(stream: &mut St) -> Option<StartWindow>
where
    St::Error: std::fmt::Display,
{
    let window = tokio::time::timeout(DEADLINE, stream.window())
        .await
        .unwrap_or_else(|_| panic!("no window reported within {DEADLINE:?}"))
        .unwrap_or_else(|error| panic!("the window was refused: {error}"));
    let start = tokio::time::timeout(DEADLINE, stream.start_after())
        .await
        .unwrap_or_else(|_| panic!("no start reported within {DEADLINE:?}"))
        .unwrap_or_else(|error| panic!("the start was refused: {error}"));
    let before_first = window
        .and_then(|window| window.first())
        .and_then(|first| Seq::try_from(first.seq.get() - 1).ok());
    assert_eq!(start, before_first, "the start of the window {window:?}");
    window
}

/// The window of `events`, as a store must report it.
fn window_of(events: &[Event]) -> StartWindow {
    let end = |event: &Event| WindowEnd {
        seq: event.metadata.seq,
        created: event.metadata.created,
    };
    match (events.first(), events.last()) {
        (Some(first), Some(last)) => StartWindow::Events {
            count: count(u32::try_from(events.len()).unwrap_or(u32::MAX)),
            first: end(first),
            last: end(last),
        },
        _ => StartWindow::Empty,
    }
}

/// Fails unless `events` have the IDs `expected` and `window` is theirs.
fn check(window: Option<StartWindow>, events: &[Event], expected: &[&str]) {
    let ids: Vec<&str> = events.iter().map(|e| e.metadata.id.as_str()).collect();
    assert_eq!(ids, expected, "the events of the window");
    assert_eq!(window, Some(window_of(events)), "the window of {ids:?}");
}

pub(super) async fn fewer_than_n<F: StoreFactory>(factory: &F, delivery: Delivery) {
    named(case("FewerThanN", delivery), async {
        let store = holding(factory, 2).await;
        let (window, events) = window_and_events(&store, Vec::new(), latest(3, delivery), 2).await;
        check(window, &events, &["t1", "t2"]);
    })
    .await;
}

pub(super) async fn exactly_n<F: StoreFactory>(factory: &F, delivery: Delivery) {
    named(case("ExactlyN", delivery), async {
        let store = holding(factory, 3).await;
        let (window, events) = window_and_events(&store, Vec::new(), latest(3, delivery), 3).await;
        check(window, &events, &["t1", "t2", "t3"]);
    })
    .await;
}

pub(super) async fn more_than_n<F: StoreFactory>(factory: &F, delivery: Delivery) {
    named(case("MoreThanN", delivery), async {
        let store = holding(factory, 5).await;
        let (window, events) = window_and_events(&store, Vec::new(), latest(3, delivery), 3).await;
        check(window, &events, &["t3", "t4", "t5"]);
    })
    .await;
}

pub(super) async fn with_a_limit<F: StoreFactory>(factory: &F, delivery: Delivery) {
    named(case("WithALimit", delivery), async {
        let store = holding(factory, 5).await;
        let options = latest(4, delivery).with_limit(count(2));
        let (window, events) = window_and_events(&store, Vec::new(), options, 2).await;
        check(window, &events, &["t2", "t3"]);
    })
    .await;
}

pub(super) async fn with_filters<F: StoreFactory>(factory: &F, delivery: Delivery) {
    named(case("WithFilters", delivery), async {
        let store = factory.store(ManualClock::default()).await;
        for (id, owner) in [
            ("a1", "scope-a"),
            ("b1", "scope-b"),
            ("a2", "scope-a"),
            ("a3", "scope-a"),
            ("b2", "scope-b"),
        ] {
            append(
                &store,
                contract_event(id, owner, "domain", "a", Tail::default()),
            )
            .await;
        }
        caught_up(factory, &store).await;
        let filters = vec![owned_by("scope-a")];
        let (window, events) = window_and_events(&store, filters, latest(2, delivery), 2).await;
        check(window, &events, &["a2", "a3"]);
    })
    .await;
}

pub(super) async fn none_stored<F: StoreFactory>(factory: &F, delivery: Delivery) {
    named(case("NoneStored", delivery), async {
        let store = holding(factory, 0).await;
        let (window, _) = window_and_events(&store, Vec::new(), latest(3, delivery), 0).await;
        assert_eq!(window, Some(StartWindow::Empty), "the window of no event");
    })
    .await;
}

pub(super) async fn without_latest_n<F: StoreFactory>(factory: &F, delivery: Delivery) {
    named(case("WithoutLatestN", delivery), async {
        let store = holding(factory, 2).await;
        let options = QueryOptions::default().with_delivery(delivery);
        let (window, _) = window_and_events(&store, Vec::new(), options, 2).await;
        assert_eq!(window, None, "the window of a query from the beginning");
    })
    .await;
}
