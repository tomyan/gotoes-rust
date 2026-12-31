//! What the suites share: the contract's payloads and events, reads with
//! deadlines, and the name of the case being run. Go: the helpers of
//! `internal/testutil` (`appendContractEvent`, `queryContractEventIDs`,
//! `orderingParams`, `requireNext`, `requireNothingDelivered`).

use std::fmt::Debug;
use std::future::{Future, poll_fn};
use std::panic::{self, AssertUnwindSafe};
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use futures_core::Stream;
use gotoes::{Event, EventParams, EventStore, Filter, Owners, Payload, QueryOptions, Seq};
use serde::Serialize;

use crate::{StoreFactory, next_within};

mod values;

pub(crate) use values::{case, count};

/// How long a read that must deliver may take. Go's `deliveryDeadline`
/// (`internal/testutil/stream_ordering_contract.go`): chosen, not
/// measured; a local delivery takes milliseconds.
pub(crate) const DEADLINE: Duration = Duration::from_secs(5);

/// How long a read that must deliver may take in the start-position and
/// latest-schema-type suites: the 3 s Go's cases there set
/// (`start_position_contract.go`, `from_latest_schema_type_contract.go`).
pub(crate) const START_DEADLINE: Duration = Duration::from_secs(3);

/// How long a read that a store's close must wake may take. Go's
/// `closeWakeBound` (`stream_lifecycle_contract.go`): chosen, not
/// measured; a read still waiting after a second was not woken.
pub(crate) const CLOSE_WAKE_BOUND: Duration = Duration::from_secs(1);

/// How long a factory may take to say its store's reader has caught up.
/// Go's `AwaitReaderCaughtUp` (`reader_position.go`) waits 5 s.
const CAUGHT_UP_DEADLINE: Duration = Duration::from_secs(5);

/// How long a case waits to show that a stream delivers nothing more. Go's
/// `orderingWindow` (same file): the stores' streams poll at 100 ms at
/// most, so a stream that would deliver does so well inside it.
pub(crate) const WINDOW: Duration = Duration::from_millis(300);

/// A store's stream, pinned so that it can be read whatever its type.
pub(crate) type Events<S> = Pin<Box<<S as EventStore>::EventStream>>;

/// Runs `body`, the case named `name` (Go's subtest name). When the case
/// panics, the panic goes on with the case's name in front of its
/// message, so that the failure names its case.
pub(crate) async fn named(name: impl Into<String>, body: impl Future<Output = ()>) {
    Named {
        name: name.into(),
        body: Box::pin(body),
    }
    .await;
}

/// The future of [`named`].
struct Named<F> {
    name: String,
    body: Pin<Box<F>>,
}

impl<F: Future<Output = ()>> Future for Named<F> {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        let this = &mut *self;
        let polled = panic::catch_unwind(AssertUnwindSafe(|| this.body.as_mut().poll(context)));
        polled.unwrap_or_else(|payload| {
            let message = payload
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| payload.downcast_ref::<&str>().copied())
                .unwrap_or("a panic with no message");
            panic!("contract case failed: {}: {message}", this.name)
        })
    }
}

/// The ordinary event of the contracts. Go: `LatestSchemaTailEvent`.
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct Tail {
    pub(crate) value: String,
}

impl Payload for Tail {
    const SCHEMA_TYPE: &'static str = "contract_tail_v1";
}

/// The rollup event of the contracts. Go: `LatestSchemaBoundaryEvent`.
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct Boundary {
    pub(crate) value: String,
}

impl Payload for Boundary {
    const SCHEMA_TYPE: &'static str = "contract_boundary_v1";
}

/// An event of the aggregate type `contract`. Go's `addContractEvent`.
pub(crate) fn contract_event<P: Payload>(
    id: &str,
    owner: &str,
    namespace: &str,
    aggregate_id: &str,
    payload: P,
) -> EventParams<P> {
    EventParams::new("contract", aggregate_id, payload)
        .with_id(id)
        .with_owner(owner)
        .with_namespace(namespace)
}

/// An event of `scope-a` in `domain`, aggregate `a`, with the ID `id`.
pub(crate) fn tail(id: &str) -> EventParams<Tail> {
    contract_event(id, "scope-a", "domain", "a", Tail::default())
}

/// Go's `orderingParams`: an event of aggregate `aggregate_id` with the
/// ID `id`, under the owner and namespace `ordering`.
pub(crate) fn ordering(id: &str, aggregate_id: &str) -> EventParams<Tail> {
    let payload = Tail {
        value: id.to_owned(),
    };
    contract_event(id, "ordering", "ordering", aggregate_id, payload)
}

/// A filter of the owner `owner`.
pub(crate) fn owned_by(owner: &str) -> Filter {
    Filter::default().with_owners(Owners::Only(vec![owner.to_owned()]))
}

/// Appends `params`, which must be accepted. Go's `appendContractEvent`.
pub(crate) async fn append<S, P>(store: &S, params: EventParams<P>) -> Seq
where
    S: EventStore,
    P: Payload + Send + 'static,
{
    let id = params.id.clone();
    match store.add_event(params).await {
        Ok(seq) => seq,
        Err(error) => panic!("appending {id:?}: {error}"),
    }
}

/// Opens a query of `filters` with `options`.
pub(crate) async fn open<S: EventStore>(
    store: &S,
    filters: Vec<Filter>,
    options: QueryOptions,
) -> Events<S> {
    Box::pin(store.query_events(filters, options).await)
}

/// Waits until `factory` says `store`'s reader has caught up, within 5 s.
pub(crate) async fn caught_up<F: StoreFactory>(factory: &F, store: &F::Store) {
    tokio::time::timeout(CAUGHT_UP_DEADLINE, factory.caught_up(store))
        .await
        .unwrap_or_else(|_| {
            panic!("the store's reader did not catch up within {CAUGHT_UP_DEADLINE:?}")
        });
}

/// The next event of `events`, which must come within `within`.
pub(crate) async fn next_event<S: EventStore>(events: &mut Events<S>, within: Duration) -> Event {
    match next_within(events, within).await {
        Some(Ok(item)) => item.event,
        Some(Err(error)) => panic!("an error in place of an event: {error}"),
        None => panic!("the stream ended in place of an event"),
    }
}

/// The IDs of the next `count` events of `events`, each within `within`.
/// Go's `nextContractIDs`.
pub(crate) async fn next_ids<S: EventStore>(
    events: &mut Events<S>,
    count: usize,
    within: Duration,
) -> Vec<String> {
    let mut ids = Vec::with_capacity(count);
    while ids.len() < count {
        ids.push(next_event::<S>(events, within).await.metadata.id);
    }
    ids
}

/// The sequences of the next `count` events of `events`, each within
/// [`DEADLINE`]. Go's `readSequences`.
pub(crate) async fn next_seqs<S: EventStore>(events: &mut Events<S>, count: usize) -> Vec<Seq> {
    let mut seqs = Vec::with_capacity(count);
    while seqs.len() < count {
        seqs.push(next_event::<S>(events, DEADLINE).await.metadata.seq);
    }
    seqs
}

/// Fails when `events` yields anything within [`WINDOW`]: an event, an
/// error or its end. Go's `requireNothingDelivered`.
pub(crate) async fn nothing_more<S: EventStore>(events: &mut Events<S>, reason: &str) {
    let read = poll_fn(|context| events.as_mut().poll_next(context));
    if let Ok(item) = tokio::time::timeout(WINDOW, read).await {
        let item = item.map(|item| item.map(|item| item.event.metadata.id));
        panic!("{reason}: the stream yielded {item:?}");
    }
}

/// Fails when any of `streams` yields anything within one [`WINDOW`]:
/// [`nothing_more`] for each of them at once, so that their windows run
/// together and not one after another. `reasons` names each stream's
/// failure, in the same order.
pub(crate) async fn nothing_more_from_any<S: EventStore, const N: usize>(
    mut streams: [&mut Events<S>; N],
    reasons: [&str; N],
) {
    let read = poll_fn(|context| {
        for (index, events) in streams.iter_mut().enumerate() {
            if let Poll::Ready(item) = events.as_mut().poll_next(context) {
                return Poll::Ready((index, item));
            }
        }
        Poll::Pending
    });
    if let Ok((index, item)) = tokio::time::timeout(WINDOW, read).await {
        let item = item.map(|item| item.map(|item| item.event.metadata.id));
        panic!("{}: the stream yielded {item:?}", reasons[index]);
    }
}

/// Every event a historical query of `filters` with `options` returns, in
/// order, to its end, each read within `within`.
pub(crate) async fn read_events<S: EventStore>(
    store: &S,
    filters: Vec<Filter>,
    options: QueryOptions,
    within: Duration,
) -> Vec<Event> {
    let mut events = open(store, filters, options).await;
    let mut read = Vec::new();
    while let Some(item) = next_within(&mut events, within).await {
        match item {
            Ok(item) => read.push(item.event),
            Err(error) => {
                let ids: Vec<_> = read.iter().map(|event| &event.metadata.id).collect();
                panic!("a historical read failed after {ids:?}: {error}")
            }
        }
    }
    read
}

/// The IDs of every event a historical query of `filters` with `options`
/// returns, to its end. Go's `queryContractEventIDs`.
pub(crate) async fn read_ids<S: EventStore>(
    store: &S,
    filters: Vec<Filter>,
    options: QueryOptions,
) -> Vec<String> {
    let events = read_events(store, filters, options, DEADLINE).await;
    events.into_iter().map(|event| event.metadata.id).collect()
}

/// Checks `actual` is `expected`, naming `what`.
pub(crate) fn same<T: PartialEq + Debug + ?Sized>(actual: &T, expected: &T, what: &str) {
    assert!(actual == expected, "{what}: {actual:?}, want {expected:?}");
}

/// Checks the IDs `actual` are `expected`, naming `what`.
pub(crate) fn same_ids(actual: &[String], expected: &[&str], what: &str) {
    assert!(actual == expected, "{what}: {actual:?}, want {expected:?}");
}
