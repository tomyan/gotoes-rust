//! The store's state, which every handle, live stream and erasure run
//! shares: its database, the locks around it, its clock, and the highest
//! sequence it may give.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gotoes::{Clock, DrawMarkerError};
use gotoes_localstore::{Lifecycle, Subscribers};

/// The source of the markers that stand for sequence references while a
/// batch is prepared. Go: `store.SeqRefMarkerSource`.
pub(crate) type MarkerSource = dyn Fn() -> Result<i64, DrawMarkerError> + Send + Sync;

/// A handle to a store on a database `D`, reading the time from `C`. A
/// clone is another handle to the same store.
pub(crate) struct Store<D, C> {
    shared: Arc<Shared<D, C>>,
}

/// How a store is made, apart from its database.
pub(crate) struct Settings<C> {
    /// The clock the store reads.
    pub(crate) clock: C,
    /// The source of sequence-reference markers.
    pub(crate) markers: Arc<MarkerSource>,
    /// The lifecycle the store starts in: not started for the `SQLite`
    /// store; serving live queries for the Durable Object store.
    pub(crate) lifecycle: Lifecycle,
    /// The highest sequence the store may give; an append past it is
    /// refused as `SequencesExhausted`.
    pub(crate) last_seq: i64,
}

/// What every handle of a store, its live streams and its erasure share.
pub(crate) struct Shared<D, C> {
    /// The database. Every statement runs under this lock.
    database: Mutex<D>,
    /// The live streams to wake on an append.
    subscribers: Subscribers,
    /// Whether the store serves live queries, and its erasure loop.
    lifecycle: Mutex<Lifecycle>,
    pub(crate) markers: Arc<MarkerSource>,
    pub(crate) clock: C,
    pub(crate) last_seq: i64,
}

impl<D, C> Store<D, C> {
    /// The store on `database`, whose tables and counter are ready.
    pub(crate) fn new(database: D, settings: Settings<C>) -> Self {
        let Settings {
            clock,
            markers,
            lifecycle,
            last_seq,
        } = settings;
        Self {
            shared: Arc::new(Shared {
                database: Mutex::new(database),
                subscribers: Subscribers::default(),
                lifecycle: Mutex::new(lifecycle),
                markers,
                clock,
                last_seq,
            }),
        }
    }

    /// What the store's handles share.
    pub(crate) fn shared(&self) -> &Arc<Shared<D, C>> {
        &self.shared
    }

    /// The database, locked.
    pub(crate) fn database(&self) -> MutexGuard<'_, D> {
        self.shared.database()
    }
}

impl<D, C: Clock> Store<D, C> {
    /// The time on the store's clock.
    pub(crate) fn now(&self) -> time::OffsetDateTime {
        self.shared.clock.now()
    }
}

impl<D, C> Shared<D, C> {
    /// The database, locked. A lock poisoned by a panic holds a consistent
    /// database: a transaction a panic leaves is rolled back.
    pub(crate) fn database(&self) -> MutexGuard<'_, D> {
        self.database.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The live streams' registrations.
    pub(crate) fn subscribers(&self) -> &Subscribers {
        &self.subscribers
    }

    /// The lifecycle. No code that can panic part way runs under this
    /// lock, so a poisoned one is used as it is.
    pub(crate) fn lifecycle(&self) -> MutexGuard<'_, Lifecycle> {
        self.lifecycle
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl<D, C> Clone for Store<D, C> {
    /// Another handle to the same store.
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
        }
    }
}
