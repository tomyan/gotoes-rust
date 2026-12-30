//! The store: its database, the locks around it, and how it is made.

use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gotoes::{Clock, DrawMarkerError, SystemClock};
use rusqlite::Connection;

use crate::lifecycle::Lifecycle;
use crate::live::Subscribers;
use crate::{OpenError, OpenOptions};

/// The source of the markers that stand for sequence references while a
/// batch is prepared. Go: `store.SeqRefMarkerSource`.
pub(crate) type MarkerSource = dyn Fn() -> Result<i64, DrawMarkerError> + Send + Sync;

/// An event store in one `SQLite` database, in a file or held in memory.
///
/// It implements [`gotoes::EventStore`], [`gotoes::ConsistentSnapshotStore`],
/// [`gotoes::EraserStore`] and [`gotoes::HealthReporter`], as
/// `gotoes_memorystore::MemoryStore` does and with the same behaviour. A
/// clone is another handle to the same database. Every statement runs
/// under one lock, so appends, reads and erasures do not interleave; an
/// append is one transaction, which reads and moves a one-row counter of
/// the highest sequence given, so sequences are given in order with no gap
/// and are never given again. The store's work runs on the thread that
/// polls its future or stream: on a file, `SQLite`'s reads and writes of the
/// disk block that thread. None of its futures waits on anything else, so
/// each completes the first time it is polled, except that of
/// [`append_event_from_snapshot`](gotoes::ConsistentSnapshotStore::append_event_from_snapshot),
/// which awaits the caller's builder.
///
/// The store reads the time from its [`Clock`], [`SystemClock`] unless it
/// is opened with [`OpenOptions::clock`]. It keeps each payload as the JSON
/// its append encoded; a reader decodes with [`gotoes::Registry`]. Live
/// queries are served between [`start`](SqliteStore::start) and
/// [`close`](SqliteStore::close). Another process, or another
/// `SqliteStore`, writing the same file at the same time is not supported.
///
/// # Examples
///
/// A carrier's quote appended and read back:
///
/// ```
/// use futures_util::StreamExt;
/// use gotoes::{EventParams, EventStore, Filter, Payload, QueryOptions, Seq};
/// use gotoes_sqlite::SqliteStore;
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
/// let store = SqliteStore::open_in_memory()?;
/// let quote = QuoteReceived { carrier: "acme".into(), price: "12.50".into() };
/// let seq = store
///     .add_event(EventParams::new("delivery", "delivery-1", quote).with_namespace("quotes"))
///     .await?;
/// assert_eq!(seq, Seq::try_from(1)?);
///
/// let quotes = Filter::default().with_namespace("quotes");
/// let mut events = store.query_events(vec![quotes], QueryOptions::default()).await;
/// let first = events.next().await.expect("one event")?;
/// assert_eq!(first.event.data.get(), r#"{"carrier":"acme","price":"12.50"}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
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

impl SqliteStore {
    /// Opens a new, empty database held in memory, on the system's clock.
    /// The database ends when the last handle and stream of the store are
    /// dropped.
    ///
    /// # Errors
    ///
    /// [`OpenError::Storage`] when `SQLite` cannot open the database or
    /// create the tables.
    pub fn open_in_memory() -> Result<Self, OpenError> {
        OpenOptions::new().open_in_memory()
    }

    /// Opens the database file at `path`, created when it does not exist,
    /// on the system's clock and with no seed; the events a store wrote to
    /// it before are kept.
    ///
    /// # Errors
    ///
    /// As [`OpenOptions::open`].
    pub fn open(path: impl AsRef<Path>) -> Result<Self, OpenError> {
        OpenOptions::new().open(path)
    }
}

impl<C> SqliteStore<C> {
    /// The store on `connection`, whose tables and counter are ready.
    pub(crate) fn with_connection(
        connection: Connection,
        clock: C,
        markers: Arc<MarkerSource>,
    ) -> Self {
        Self {
            shared: Arc::new(Shared {
                database: Mutex::new(connection),
                subscribers: Mutex::default(),
                lifecycle: Mutex::default(),
                markers,
                clock,
            }),
        }
    }

    /// What the store's handles share.
    pub(crate) fn shared(&self) -> &Arc<Shared<C>> {
        &self.shared
    }

    /// The database, locked.
    pub(crate) fn database(&self) -> MutexGuard<'_, Connection> {
        self.shared.database()
    }
}

impl<C: Clock> SqliteStore<C> {
    /// The time on the store's clock.
    pub(crate) fn now(&self) -> time::OffsetDateTime {
        self.shared.clock.now()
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
