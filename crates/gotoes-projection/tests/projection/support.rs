//! The helpers of Go's `rollup_test.go` (`projection/` at d9c89c7): a
//! started memory store, the counter writer and loader, appends, a full
//! fold and the reducers that count and block.

use std::num::NonZeroU32;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::Duration;

use futures_util::StreamExt;
use gotoes::{
    Event, EventParams, EventStore, Filter, Origin, Owners, QueryOptions, Seq, StreamState,
};
use gotoes_memorystore::MemoryStore;
use gotoes_projection::{Fold, Loader, ProjectionScope, Reducer, Writer, WriterConfig};
use tokio::sync::oneshot;

use crate::counter::{COUNTER_SCHEMA, CounterDelta, CounterReducer, CounterState, Refused};

/// How long a test waits for another task, an append or a live stream:
/// Go's `appendWithin` and `loadCounterUpdates` wait 2 s, "chosen, not
/// measured", and the waits Go leaves without a bound take the same.
pub const DEADLINE: Duration = Duration::from_secs(2);

/// The sequence `value`, which the test knows is 1 or more.
pub fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence")
}

/// Go: `newRollupStore`. A started store, so that live queries are served.
pub fn new_rollup_store() -> MemoryStore {
    let store = MemoryStore::new();
    store.start().expect("started");
    store
}

/// Go: `scopeFilter`.
pub fn scope_filter(owner: &str, aggregate_id: &str) -> Filter {
    Filter::default()
        .with_owners(Owners::Only(vec![owner.to_owned()]))
        .with_namespace("projection-tests")
        .with_aggregate_type("counter")
        .with_aggregate_ids([aggregate_id])
}

/// Go: `counterFilter`.
pub fn counter_filter(owner: &str, aggregate_id: &str) -> Filter {
    scope_filter(owner, aggregate_id).with_schema_types([COUNTER_SCHEMA])
}

/// The scope of [`counter_filter`].
pub fn counter_scope(owner: &str, aggregate_id: &str) -> ProjectionScope {
    ProjectionScope::try_from(counter_filter(owner, aggregate_id)).expect("an exact scope")
}

/// Go: `newCounterWriter`.
pub fn new_counter_writer<R: Reducer<State = CounterState>>(
    store: &MemoryStore,
    owner: &str,
    aggregate_id: &str,
    reducer: R,
) -> Writer<MemoryStore, R> {
    let config = WriterConfig::new(
        "counter_projection",
        NonZeroU32::MIN,
        counter_scope(owner, aggregate_id),
        Origin::new("server:projection-runner"),
    )
    .expect("a configuration");
    Writer::new(store.clone(), reducer, config)
}

/// Go: `counterParams`.
pub fn counter_params(
    owner: &str,
    aggregate_id: &str,
    id: &str,
    change: i64,
) -> EventParams<CounterDelta> {
    EventParams::new("counter", aggregate_id, CounterDelta { change })
        .with_owner(owner)
        .with_namespace("projection-tests")
        .with_id(id)
}

/// Go: `appendCounterDelta`.
pub async fn append_counter_delta(
    store: &MemoryStore,
    owner: &str,
    aggregate_id: &str,
    id: &str,
    change: i64,
) -> Seq {
    store
        .add_event(counter_params(owner, aggregate_id, id, change))
        .await
        .expect("appended")
}

/// Go: `fullCounterFold`.
pub async fn full_counter_fold(
    store: &MemoryStore,
    owner: &str,
    aggregate_id: &str,
) -> (CounterState, Option<Seq>) {
    let filters = vec![counter_filter(owner, aggregate_id)];
    let events = store.query_events(filters, QueryOptions::default()).await;
    let mut fold = Fold::new(CounterReducer);
    fold.apply_stream(events).await.expect("a full fold");
    let position = fold.position();
    (fold.into_state(), position)
}

/// Go: `newCounterLoader`.
pub async fn new_counter_loader<R: Reducer<State = CounterState>>(
    store: &MemoryStore,
    reducer: R,
    owner: &str,
    aggregate_id: &str,
) -> Loader<MemoryStore, R> {
    Loader::fast_load(store, reducer, &counter_scope(owner, aggregate_id))
        .await
        .expect("fast loaded")
}

/// One step of `loader`, which fails the test when it waits past
/// [`DEADLINE`], ends or fails.
pub async fn next_step<R: Reducer<State = CounterState>>(
    loader: &mut Loader<MemoryStore, R>,
) -> StreamState
where
    R::Error: std::fmt::Debug,
{
    tokio::time::timeout(DEADLINE, loader.next())
        .await
        .expect("a step within the deadline")
        .expect("a step, not the end")
        .expect("a step without an error")
}

/// Go: `loadCounterUpdates`: `count` steps, then the state and position.
pub async fn load_counter_updates<R: Reducer<State = CounterState>>(
    loader: &mut Loader<MemoryStore, R>,
    count: usize,
) -> (CounterState, Option<Seq>)
where
    R::Error: std::fmt::Debug,
{
    for _ in 0..count {
        next_step(loader).await;
    }
    (loader.state().clone(), loader.position())
}

/// Go: `collectProjectionEvents`.
pub async fn collect_projection_events(store: &MemoryStore, filters: Vec<Filter>) -> Vec<Event> {
    let events = store.query_events(filters, QueryOptions::default()).await;
    events
        .map(|item| item.expect("an event").event)
        .collect()
        .await
}

/// Go: `countingCounterReducer`.
#[derive(Debug, Default)]
pub struct CountingReducer {
    pub calls: AtomicU64,
}

impl Reducer for CountingReducer {
    type State = CounterState;
    type Error = Refused;

    fn initial(&self) -> CounterState {
        CounterState::default()
    }

    fn reduce(&self, state: &CounterState, event: &Event) -> Result<CounterState, Refused> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        CounterReducer.reduce(state, event)
    }
}

/// Go: `blockingCounterReducer`. The first reduction says it has started
/// and then blocks its thread until it is released; a release that does
/// not come within [`DEADLINE`] fails the reduction.
#[derive(Debug)]
pub struct BlockingReducer {
    started: Mutex<Option<oneshot::Sender<()>>>,
    release: Mutex<mpsc::Receiver<()>>,
    blocked: AtomicBool,
}

impl BlockingReducer {
    /// The reducer, the receiver of its start, and the sender of its
    /// release.
    pub fn new() -> (Self, oneshot::Receiver<()>, mpsc::Sender<()>) {
        let (started, on_start) = oneshot::channel();
        let (release, on_release) = mpsc::channel();
        let reducer = Self {
            started: Mutex::new(Some(started)),
            release: Mutex::new(on_release),
            blocked: AtomicBool::new(false),
        };
        (reducer, on_start, release)
    }
}

impl Reducer for BlockingReducer {
    type State = CounterState;
    type Error = Refused;

    fn initial(&self) -> CounterState {
        CounterState::default()
    }

    fn reduce(&self, state: &CounterState, event: &Event) -> Result<CounterState, Refused> {
        if !self.blocked.swap(true, Ordering::SeqCst) {
            if let Some(started) = self.started.lock().expect("a lock").take() {
                let _ = started.send(());
            }
            let release = self.release.lock().expect("a lock");
            release
                .recv_timeout(DEADLINE)
                .map_err(|_| Refused("the reducer was not released".to_owned()))?;
        }
        CounterReducer.reduce(state, event)
    }
}
