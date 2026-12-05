//! The store: its state, the lock around it, and how it is made.
//! Go: `memorystore/store.go` (`Store`, `New`, `newStore`).

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use gotoes::{DrawMarkerError, Event, EventKey, Seq, random_seq_ref_marker};

/// The source of the markers that stand for sequence references while a
/// batch is prepared. Go: `store.SeqRefMarkerSource`.
pub(crate) type MarkerSource = dyn Fn() -> Result<i64, DrawMarkerError> + Send + Sync;

/// An event store held in memory, for tests and development. Go:
/// `memorystore.Store`.
///
/// A clone is another handle to the same events. Every method takes
/// `&self`, and the store can be used from many threads at once: an append
/// holds a write lock for its whole batch, and a read holds a read lock
/// while it copies the events it returns, so a read waits for an append in
/// progress, and an append for the reads in progress.
///
/// The store keeps each payload as the JSON its append encoded and decodes
/// nothing; a reader decodes with [`gotoes::Registry`].
///
/// # Examples
///
/// A carrier's quote appended and read back:
///
/// ```
/// use gotoes::{EventParams, Filter, Payload, QueryOptions, Seq};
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
/// let store = MemoryStore::new();
/// let quote = QuoteReceived { carrier: "acme".into(), price: "12.50".into() };
/// let seq = store.add_event(
///     EventParams::new("delivery", "delivery-1", quote).with_namespace("quotes"),
/// )?;
/// assert_eq!(seq, Seq::try_from(1)?);
///
/// let quotes = Filter::default().with_namespace("quotes");
/// let events = store.query_events(&[quotes], &QueryOptions::default())?;
/// assert_eq!(events.len(), 1);
/// assert_eq!(events[0].metadata.schema_type, "quote_received_v1");
/// assert_eq!(events[0].data.get(), r#"{"carrier":"acme","price":"12.50"}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone)]
pub struct MemoryStore {
    state: Arc<RwLock<State>>,
    markers: Arc<MarkerSource>,
}

/// What the lock guards. Go: the fields of `Store` that `mu` guards.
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
}

impl MemoryStore {
    /// An empty store. Go: `memorystore.New`.
    #[must_use]
    pub fn new() -> Self {
        Self::with_marker_source(Arc::new(random_seq_ref_marker))
    }

    /// An empty store that draws its markers from `markers`. Go:
    /// `newStore`.
    pub(crate) fn with_marker_source(markers: Arc<MarkerSource>) -> Self {
        Self {
            markers,
            ..Self::default()
        }
    }

    /// The marker source.
    pub(crate) fn markers(&self) -> &MarkerSource {
        self.markers.as_ref()
    }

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
}

impl Default for MemoryStore {
    /// An empty store, as [`MemoryStore::new`]. Every store is built here:
    /// `new` and its private constructor start from it, and it calls
    /// neither, so no constructor calls back into another.
    fn default() -> Self {
        Self {
            state: Arc::default(),
            markers: Arc::new(random_seq_ref_marker),
        }
    }
}

impl fmt::Debug for MemoryStore {
    /// Writes the type's name only, and takes no lock.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MemoryStore")
            .finish_non_exhaustive()
    }
}
