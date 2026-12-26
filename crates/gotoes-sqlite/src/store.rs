//! The store: its database, the locks around it, and how it is made.

use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gotoes::{Clock, DrawMarkerError, Event, Seq, SystemClock, random_seq_ref_marker};
use rusqlite::Connection;

use crate::Error;
use crate::lifecycle::Lifecycle;
use crate::live::Subscribers;
use crate::sql;

/// The source of the markers that stand for sequence references while a
/// batch is prepared. Go: `store.SeqRefMarkerSource`.
pub(crate) type MarkerSource = dyn Fn() -> Result<i64, DrawMarkerError> + Send + Sync;

/// A prototype event store on `SQLite` (spike SQ0).
///
/// It implements [`gotoes::EventStore`], [`gotoes::ConsistentSnapshotStore`],
/// [`gotoes::EraserStore`] and [`gotoes::HealthReporter`], as the memory
/// store does. A clone is another handle to the same database. Every
/// statement runs under one lock, so appends, reads and erasures are
/// serialised, as in a Durable Object; an append wakes the live streams
/// after its transaction commits, still under the lock.
pub struct SqliteStore<C = SystemClock> {
    shared: Arc<Shared<C>>,
}

/// What every handle of a store, its live streams and its erasure loop
/// share.
pub(crate) struct Shared<C> {
    /// The database. Every statement runs under this lock.
    pub(crate) database: Mutex<Connection>,
    /// The live streams to wake on an append.
    pub(crate) subscribers: Mutex<Subscribers>,
    /// Whether the store is started, and its erasure loop.
    pub(crate) lifecycle: Mutex<Lifecycle>,
    pub(crate) markers: Arc<MarkerSource>,
    pub(crate) clock: C,
}

/// The stored events read in one statement, in sequence order, with the
/// highest sequence given: what a query's start is resolved over.
pub(crate) struct State {
    /// The stored events, in sequence order.
    pub(crate) events: Vec<Event>,
    /// The highest sequence given, erased events included.
    pub(crate) highest: Option<Seq>,
}

impl State {
    /// Every stored event and the highest sequence, read from `connection`.
    pub(crate) fn load(connection: &Connection) -> Result<Self, Error> {
        Ok(Self {
            events: sql::all_events(connection)?,
            highest: sql::highest(connection)?,
        })
    }
}

impl SqliteStore {
    /// An empty store in a database held in memory, on the system's clock.
    ///
    /// # Errors
    ///
    /// [`Error::Storage`] when `SQLite` cannot open the database or create
    /// the tables.
    pub fn open_in_memory() -> Result<Self, Error> {
        Self::with_clock(SystemClock)
    }
}

impl<C: Clock> SqliteStore<C> {
    /// An empty store in a database held in memory, reading the time from
    /// `clock`.
    ///
    /// # Errors
    ///
    /// As [`open_in_memory`](SqliteStore::open_in_memory).
    pub fn with_clock(clock: C) -> Result<Self, Error> {
        Self::with_connection(Connection::open_in_memory()?, clock)
    }

    /// The store in the database file at `path`, created when it does not
    /// exist, reading the time from `clock`.
    ///
    /// # Errors
    ///
    /// As [`open_in_memory`](SqliteStore::open_in_memory).
    pub fn open(path: &Path, clock: C) -> Result<Self, Error> {
        Self::with_connection(Connection::open(path)?, clock)
    }

    /// The store in `connection`'s database, with its tables created.
    fn with_connection(connection: Connection, clock: C) -> Result<Self, Error> {
        sql::create_schema(&connection)?;
        Ok(Self {
            shared: Arc::new(Shared {
                database: Mutex::new(connection),
                subscribers: Mutex::default(),
                lifecycle: Mutex::default(),
                markers: Arc::new(random_seq_ref_marker),
                clock,
            }),
        })
    }
}

impl<C> SqliteStore<C> {
    /// What the store's handles share.
    pub(crate) fn shared(&self) -> &Arc<Shared<C>> {
        &self.shared
    }

    /// The database, locked.
    pub(crate) fn database(&self) -> MutexGuard<'_, Connection> {
        self.shared.database()
    }
}

impl<C> Shared<C> {
    /// The database, locked. A lock poisoned by a panic holds a consistent
    /// database: a transaction a panic leaves is rolled back when it is
    /// dropped.
    pub(crate) fn database(&self) -> MutexGuard<'_, Connection> {
        self.database.lock().unwrap_or_else(PoisonError::into_inner)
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

impl<C> Clone for SqliteStore<C> {
    /// Another handle to the same store.
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
        }
    }
}

impl<C> fmt::Debug for SqliteStore<C> {
    /// Writes the type's name only, and takes no lock.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SqliteStore")
            .finish_non_exhaustive()
    }
}
