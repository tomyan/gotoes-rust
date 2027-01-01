//! The store: a handle to the shared code's store on a rusqlite
//! connection, and how it is made.

use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gotoes::SystemClock;
use time::OffsetDateTime;

use crate::common::Store;
#[cfg(test)]
pub(crate) use crate::common::store::MarkerSource;
use crate::common::store::Shared;
use crate::connection::StoreConnection;
use crate::health::ErasureHealth;
use crate::{OpenError, OpenOptions};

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
/// The store reads the time from its [`Clock`](gotoes::Clock),
/// [`SystemClock`] unless it is opened with [`OpenOptions::clock`]. It
/// keeps each payload as the JSON its append encoded; a reader decodes
/// with [`gotoes::Registry`]. Live queries are served between
/// [`start`](SqliteStore::start) and [`close`](SqliteStore::close).
/// Another process, or another `SqliteStore`, writing the same file at the
/// same time is not supported.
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
    pub(crate) inner: Store<StoreConnection, C>,
    /// The health of the erasure runs, which the database also holds.
    pub(crate) erasure: Arc<Mutex<ErasureHealth>>,
    /// The clock's `now`, for [`close`](Self::close), whose impl has no
    /// `Clock` bound (its row in `MAPPING.md`).
    pub(crate) now: fn(&C) -> OffsetDateTime,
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
    /// it before are kept. The file is put in WAL mode, as
    /// [`OpenOptions::open`](crate::OpenOptions::open) says.
    ///
    /// # Errors
    ///
    /// As [`OpenOptions::open`].
    pub fn open(path: impl AsRef<Path>) -> Result<Self, OpenError> {
        OpenOptions::new().open(path)
    }
}

impl<C> Clone for SqliteStore<C> {
    /// Another handle to the same store.
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            erasure: Arc::clone(&self.erasure),
            now: self.now,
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

impl<C> SqliteStore<C> {
    /// What the store's handles, live streams and erasure share.
    pub(crate) fn shared(&self) -> &Arc<Shared<StoreConnection, C>> {
        self.inner.shared()
    }

    /// The connection, locked, for the tests that write rows the store
    /// would not.
    #[cfg(test)]
    pub(crate) fn database(&self) -> MutexGuard<'_, StoreConnection> {
        self.inner.database()
    }

    /// The health of the erasure runs, locked. No code that can panic part
    /// way runs under this lock, so a poisoned one is used as it is.
    pub(crate) fn erasure(&self) -> MutexGuard<'_, ErasureHealth> {
        self.erasure.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
