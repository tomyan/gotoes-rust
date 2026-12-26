//! The store: its state, the locks around it, and how it is made.
//! Go: `memorystore/store.go` (`Store`, `New`, `newStore`).

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use gotoes::{
    Clock, DrawMarkerError, Event, EventKey, EventMetadata, Seq, SystemClock, random_seq_ref_marker,
};

use crate::lifecycle::Lifecycle;
use crate::live::Subscribers;

/// The source of the markers that stand for sequence references while a
/// batch is prepared. Go: `store.SeqRefMarkerSource`.
pub(crate) type MarkerSource = dyn Fn() -> Result<i64, DrawMarkerError> + Send + Sync;

/// An event store held in memory, for tests and development. Go:
/// `memorystore.Store`.
///
/// It implements [`gotoes::EventStore`], [`gotoes::ConsistentSnapshotStore`],
/// [`gotoes::EraserStore`] and [`gotoes::HealthReporter`]. A clone is
/// another handle to the same events, and the store can be used from many
/// tasks at once: an append holds a write lock for its whole batch, and a
/// read holds a read lock while it copies the events it returns, so a read
/// waits for an append in progress, and an append for the reads in
/// progress. None of its futures waits on anything else, so each completes
/// the first time it is polled, except that of
/// [`append_event_from_snapshot`](gotoes::ConsistentSnapshotStore::append_event_from_snapshot),
/// which awaits the caller's builder.
///
/// The store reads the time from its [`Clock`], [`SystemClock`] unless it
/// is made [`with_clock`](MemoryStore::with_clock). It keeps each payload
/// as the JSON its append encoded and decodes nothing; a reader decodes
/// with [`gotoes::Registry`]. Live queries are served between
/// [`start`](MemoryStore::start) and [`close`](MemoryStore::close).
///
/// # Examples
///
/// A carrier's quote appended and read back:
///
/// ```
/// use futures_util::StreamExt;
/// use gotoes::{EventParams, EventStore, Filter, Payload, QueryOptions, Seq};
/// use gotoes_memorystore::MemoryStore;
///
/// #[derive(serde::Serialize)]
/// struct QuoteReceived {
///     carrier: String,
///     price: String,
/// }
///
/// impl Payload for QuoteReceived {
///     const SCHEMA_TYPE: &'static str = "quote_received_v1";
/// }
///
/// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
/// let store = MemoryStore::new();
/// let quote = QuoteReceived { carrier: "acme".into(), price: "12.50".into() };
/// let seq = store
///     .add_event(EventParams::new("delivery", "delivery-1", quote).with_namespace("quotes"))
///     .await?;
/// assert_eq!(seq, Seq::try_from(1)?);
///
/// let quotes = Filter::default().with_namespace("quotes");
/// let mut events = store.query_events(vec![quotes], QueryOptions::default()).await;
/// let first = events.next().await.expect("one event")?;
/// assert_eq!(first.event.metadata.schema_type, "quote_received_v1");
/// assert_eq!(first.event.data.get(), r#"{"carrier":"acme","price":"12.50"}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct MemoryStore<C = SystemClock> {
    shared: Arc<Shared<C>>,
}

/// What every handle of a store, its live streams and its erasure loop
/// share.
pub(crate) struct Shared<C> {
    /// The events, the idempotency index and the highest sequence.
    pub(crate) state: RwLock<State>,
    /// The live streams to wake on an append.
    pub(crate) subscribers: Mutex<Subscribers>,
    /// Whether the store is started, and its erasure loop.
    pub(crate) lifecycle: Mutex<Lifecycle>,
    pub(crate) markers: Arc<MarkerSource>,
    pub(crate) clock: C,
}

/// What the state lock guards. Go: the fields of `Store` that `mu` guards.
#[derive(Default)]
pub(crate) struct State {
    /// The stored events, in sequence order.
    pub(crate) events: Vec<Event>,
    /// The sequence of the stored event with each key. Go's `eventKeys`
    /// also holds the content; here it is read from the event.
    pub(crate) keys: HashMap<EventKey, Seq>,
    /// The highest sequence assigned, erased events included. Go keeps
    /// the next one, `nextSeq`.
    pub(crate) highest: Option<Seq>,
}

impl State {
    /// The stored event with sequence `seq`.
    pub(crate) fn event(&self, seq: Seq) -> Option<&Event> {
        self.events
            .binary_search_by_key(&seq, |event| event.metadata.seq)
            .ok()
            .and_then(|index| self.events.get(index))
    }

    /// The stored events after `after`, in sequence order: every event
    /// for `None`.
    pub(crate) fn events_after(&self, after: Option<Seq>) -> &[Event] {
        let start = self
            .events
            .partition_point(|event| Some(event.metadata.seq) <= after);
        self.events.get(start..).unwrap_or_default()
    }
}

/// The stored events of `state` newest first, as the shared query rules
/// read them: a read of memory, which cannot fail. The error type is the
/// caller's choice, since no item is an error.
pub(crate) fn newest_first<X>(state: &State) -> impl Iterator<Item = Result<&Event, X>> {
    state.events.iter().rev().map(Ok)
}

/// The key `metadata` is stored under. Go: `eventKey`.
pub(crate) fn key_of(metadata: &EventMetadata) -> EventKey {
    EventKey {
        owner: metadata.owner.clone(),
        namespace: metadata.namespace.clone(),
        aggregate_type: metadata.aggregate_type.clone(),
        aggregate_id: metadata.aggregate_id.clone(),
        id: metadata.id.clone(),
    }
}

impl MemoryStore {
    /// An empty store on the system's clock. Go: `memorystore.New`.
    #[must_use]
    pub fn new() -> Self {
        Self::with_clock(SystemClock)
    }
}

impl<C: Clock> MemoryStore<C> {
    /// An empty store that reads the time from `clock`.
    #[must_use]
    pub fn with_clock(clock: C) -> Self {
        Self::with_parts(clock, Arc::new(random_seq_ref_marker))
    }

    /// An empty store that reads `clock` and draws its markers from
    /// `markers`. Go: `newStore`.
    pub(crate) fn with_parts(clock: C, markers: Arc<MarkerSource>) -> Self {
        Self {
            shared: Arc::new(Shared {
                state: RwLock::default(),
                subscribers: Mutex::default(),
                lifecycle: Mutex::default(),
                markers,
                clock,
            }),
        }
    }
}

impl<C> MemoryStore<C> {
    /// What the store's handles share.
    pub(crate) fn shared(&self) -> &Arc<Shared<C>> {
        &self.shared
    }

    /// The state, for reading.
    pub(crate) fn read(&self) -> RwLockReadGuard<'_, State> {
        self.shared.read()
    }

    /// The state, for changing.
    pub(crate) fn write(&self) -> RwLockWriteGuard<'_, State> {
        self.shared.write()
    }
}

impl<C> Shared<C> {
    /// The state, for reading. A lock poisoned by a panic holds a
    /// consistent state: an append changes the state only in its commit,
    /// and an erasure only by removing events with their keys, and neither
    /// can panic part way.
    pub(crate) fn read(&self) -> RwLockReadGuard<'_, State> {
        self.state.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// The state, for changing; poisoning as for [`read`](Self::read).
    pub(crate) fn write(&self) -> RwLockWriteGuard<'_, State> {
        self.state.write().unwrap_or_else(PoisonError::into_inner)
    }

    /// The live streams' registrations. No code that can panic part way
    /// runs under this lock, so a poisoned one is used as it is.
    pub(crate) fn subscribers(&self) -> MutexGuard<'_, Subscribers> {
        self.subscribers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The lifecycle; poisoning as for
    /// [`subscribers`](Self::subscribers).
    pub(crate) fn lifecycle(&self) -> MutexGuard<'_, Lifecycle> {
        self.lifecycle
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl<C: Clock + Default> Default for MemoryStore<C> {
    /// An empty store on `C::default()`: for [`MemoryStore`], the same
    /// store as [`MemoryStore::new`].
    fn default() -> Self {
        Self::with_clock(C::default())
    }
}

impl<C> Clone for MemoryStore<C> {
    /// Another handle to the same store.
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
        }
    }
}

impl<C> fmt::Debug for MemoryStore<C> {
    /// Writes the type's name only, and takes no lock.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MemoryStore")
            .finish_non_exhaustive()
    }
}
