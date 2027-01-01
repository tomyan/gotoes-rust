//! Opening a store: its options, the database's tables and counter, and
//! why an open fails.

use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex};

use gotoes::{Clock, Seq, SystemClock, random_seq_ref_marker};
use gotoes_localstore::Lifecycle;
use rusqlite::Connection;

use crate::common::store::MarkerSource;
use crate::common::{Settings, Store, prepare};
use crate::connection::StoreConnection;
use crate::health::ErasureReport;
use crate::{SqliteStore, UnusableDatabase};

#[cfg(test)]
mod tests;

/// How a [`SqliteStore`] is opened: the clock it reads and the seed of its
/// sequences, as `std::fs::OpenOptions` says how a file is opened.
///
/// # Examples
///
/// A store for a fork of a document taken at sequence 120, whose first
/// quote is sequence 121:
///
/// ```
/// use gotoes::{EventParams, EventStore, Payload, Seq};
/// use gotoes_sqlite::OpenOptions;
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
/// let store = OpenOptions::new().seeded_after(Seq::try_from(120)?).open_in_memory()?;
/// let quote = QuoteReceived { carrier: "acme".into(), price: "12.50".into() };
/// let seq = store.add_event(EventParams::new("delivery", "delivery-1", quote)).await?;
/// assert_eq!(seq, Seq::try_from(121)?);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone)]
pub struct OpenOptions<C = SystemClock> {
    clock: C,
    seed: Option<Seq>,
}

/// Why a [`SqliteStore`] could not be opened.
///
/// # Examples
///
/// ```
/// use gotoes::Seq;
/// use gotoes_sqlite::OpenError;
///
/// let refused = OpenError::SeedMismatch { seed: Seq::try_from(120)?, stored: None };
/// assert_eq!(
///     refused.to_string(),
///     "sqlite: the database was created without a seed, not seeded after 120"
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum OpenError {
    /// `SQLite` could not open the database, put a file in WAL mode or
    /// create the tables, or a statement failed, or a stored value is not
    /// of the type the store writes.
    Storage {
        /// What `SQLite`, or the reader of a value, reported.
        detail: String,
    },
    /// The database is not one this store wrote, for the reason held.
    Unusable(UnusableDatabase),
    /// [`OpenOptions::seeded_after`] on a database created with another
    /// seed, or with none.
    SeedMismatch {
        /// The seed asked for.
        seed: Seq,
        /// The seed the database was created with; `None` for none.
        stored: Option<Seq>,
    },
}

impl OpenOptions {
    /// Options for a store on the system's clock, with no seed.
    #[must_use]
    pub fn new() -> Self {
        Self {
            clock: SystemClock,
            seed: None,
        }
    }
}

impl Default for OpenOptions {
    /// The same options as [`OpenOptions::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl<C: Clock> OpenOptions<C> {
    /// The same options, with the store reading the time from `clock`.
    #[must_use]
    pub fn clock<D: Clock>(self, clock: D) -> OpenOptions<D> {
        OpenOptions {
            clock,
            seed: self.seed,
        }
    }

    /// The same options, with the store's sequences starting after `seq`
    /// (founder decision 97): a new database gives `seq + 1` to its first
    /// event and treats the sequences up to `seq` as given, their events
    /// not here, as erased events are. A database created before is
    /// checked, not changed: one created with another seed, or none, is
    /// refused with [`OpenError::SeedMismatch`].
    #[must_use]
    pub fn seeded_after(self, seq: Seq) -> Self {
        Self {
            seed: Some(seq),
            ..self
        }
    }

    /// Opens the database file at `path`, created when it does not exist.
    ///
    /// The file is put in WAL mode, which is kept in the file: `SQLite`
    /// keeps two files beside it while it is open, `{path}-wal` and
    /// `{path}-shm`, and appends may be in the `-wal` file until a
    /// checkpoint. Copy a database that is open with `SQLite`'s backup
    /// (`sqlite3 quotes.db ".backup copy.db"`, or `VACUUM INTO`), not by
    /// copying the file alone. A statement that meets another connection's
    /// lock waits for it up to 1 s, then fails with
    /// [`Error::Storage`](crate::Error::Storage). One store per file: the
    /// store does not support another process or store writing the file.
    ///
    /// # Errors
    ///
    /// [`OpenError::Storage`] when `SQLite` cannot open the file, put it in
    /// WAL mode or create the tables;
    /// [`OpenError::Unusable`] when the database is not one this store
    /// wrote (among them, one whose schema version is not 1, the one
    /// version this store reads and writes, and a file of an earlier store
    /// of this crate, which lacks a column);
    /// [`OpenError::SeedMismatch`] as [`seeded_after`](Self::seeded_after)
    /// says. Nothing in the file is changed then.
    pub fn open(self, path: impl AsRef<Path>) -> Result<SqliteStore<C>, OpenError> {
        let connection = Connection::open(path).map_err(open_storage)?;
        connection
            .busy_timeout(BUSY_TIMEOUT)
            .map_err(open_storage)?;
        let mode: String = connection
            .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
            .map_err(open_storage)?;
        journal_mode_taken(&mode)?;
        self.open_connection(connection, Arc::new(random_seq_ref_marker))
    }

    /// Opens a new, empty database held in memory, which ends when the
    /// last handle and stream of the store are dropped.
    ///
    /// # Errors
    ///
    /// [`OpenError::Storage`] when `SQLite` cannot open the database or
    /// create the tables.
    pub fn open_in_memory(self) -> Result<SqliteStore<C>, OpenError> {
        self.open_in_memory_with(Arc::new(random_seq_ref_marker))
    }

    /// As [`open_in_memory`](Self::open_in_memory), drawing the markers of
    /// sequence references from `markers`. Go: `newStore`.
    pub(crate) fn open_in_memory_with(
        self,
        markers: Arc<MarkerSource>,
    ) -> Result<SqliteStore<C>, OpenError> {
        let connection = Connection::open_in_memory().map_err(open_storage)?;
        // rusqlite gives every connection it opens a busy timeout of 5 s;
        // no other connection can reach a database in memory, so none is
        // needed (the `SqliteStore` row in MAPPING.md).
        connection
            .busy_timeout(std::time::Duration::ZERO)
            .map_err(open_storage)?;
        self.open_connection(connection, markers)
    }

    /// The store on `connection`, its tables, schema version and counter
    /// made or checked.
    fn open_connection(
        self,
        connection: Connection,
        markers: Arc<MarkerSource>,
    ) -> Result<SqliteStore<C>, OpenError> {
        let mut connection = connection;
        prepare(&mut connection, self.seed)?;
        let erasure = Arc::new(Mutex::new(ErasureReport::default()));
        let database = StoreConnection {
            connection,
            erasure: Arc::clone(&erasure),
        };
        let settings = Settings {
            clock: self.clock,
            markers,
            lifecycle: Lifecycle::default(),
            last_seq: i64::MAX,
        };
        Ok(SqliteStore {
            inner: Store::new(database, settings),
            erasure,
            now: C::now,
        })
    }
}

/// How long a statement on a file waits for another connection's lock
/// before it fails. The only such connection decision 105 leaves is a
/// tool's (an operator's `sqlite3` shell, a backup), which in WAL mode
/// blocks the store only while it opens the file or checkpoints: measured
/// in slice SQ3, a checkpoint of a WAL of `SQLite`'s automatic size (1000
/// pages, about 3.7 MB) held an append for under 9 ms, so 1 s is over 100
/// times that (`TIDY.md`, "2027-01-01, slice SQ3", item 2).
const BUSY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(1);

/// `Ok` when `PRAGMA journal_mode = WAL` answered `wal`. `SQLite` answers
/// with the mode the database is in and raises no error when it cannot
/// change it, so any other answer is refused.
fn journal_mode_taken(mode: &str) -> Result<(), OpenError> {
    if mode.eq_ignore_ascii_case("wal") {
        Ok(())
    } else {
        Err(OpenError::Storage {
            detail: format!("the journal mode is {mode}, not wal"),
        })
    }
}

/// A failure of `SQLite` while opening.
fn open_storage(error: impl std::fmt::Display) -> OpenError {
    OpenError::Storage {
        detail: error.to_string(),
    }
}

impl fmt::Display for OpenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Storage { detail } => write!(formatter, "sqlite: open: {detail}"),
            Self::Unusable(reason) => write!(formatter, "sqlite: open: {reason}"),
            Self::SeedMismatch {
                seed,
                stored: Some(stored),
            } => write!(
                formatter,
                "sqlite: the database's sequences start after {stored}, not after {seed}"
            ),
            Self::SeedMismatch { seed, stored: None } => write!(
                formatter,
                "sqlite: the database was created without a seed, not seeded after {seed}"
            ),
        }
    }
}

impl std::error::Error for OpenError {}
