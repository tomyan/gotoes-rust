//! Opening a store: its options, the database's tables and counter, and
//! why an open fails.

use std::fmt;
use std::path::Path;
use std::sync::Arc;

use gotoes::{Clock, Seq, SystemClock, random_seq_ref_marker};
use rusqlite::{Connection, TransactionBehavior};

use crate::store::MarkerSource;
use crate::{Error, SqliteStore, sql};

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
    /// `SQLite` could not open the database or create its tables, or the
    /// database is not one this store can use: a table without a column
    /// the store uses, or events and no sequence counter.
    Storage {
        /// What `SQLite`, or the check of the database, reported.
        detail: String,
    },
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
    /// # Errors
    ///
    /// [`OpenError::Storage`] when `SQLite` cannot open the file or create
    /// the tables, or the database is not one the store can use;
    /// [`OpenError::SeedMismatch`] as [`seeded_after`](Self::seeded_after)
    /// says. Nothing in the file is changed then.
    pub fn open(self, path: impl AsRef<Path>) -> Result<SqliteStore<C>, OpenError> {
        let connection = Connection::open(path).map_err(open_storage)?;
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
        self.open_connection(connection, markers)
    }

    /// The store on `connection`, its tables and counter made or checked.
    fn open_connection(
        self,
        mut connection: Connection,
        markers: Arc<MarkerSource>,
    ) -> Result<SqliteStore<C>, OpenError> {
        // rusqlite gives every connection it opens a busy timeout of 5 s;
        // the `SqliteStore` row in MAPPING.md has a statement that meets
        // another connection's lock fail at once, until slice SQ3 sets a
        // timeout of its own, so the wait is turned off.
        connection
            .busy_timeout(std::time::Duration::ZERO)
            .map_err(open_storage)?;
        prepare(&mut connection, self.seed)?;
        Ok(SqliteStore::with_connection(
            connection, self.clock, markers,
        ))
    }
}

/// Creates the tables and the counter where they are missing, or checks
/// the counter's seed against `seed`, in one transaction: a refusal
/// changes nothing.
fn prepare(connection: &mut Connection, seed: Option<Seq>) -> Result<(), OpenError> {
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(open_storage)?;
    sql::create_tables(&transaction).map_err(failed)?;
    match sql::counter(&transaction).map_err(failed)? {
        Some(counter) => check_seed(seed, counter.seed)?,
        None if sql::holds_events(&transaction).map_err(failed)? => {
            return Err(OpenError::Storage {
                detail: "the database holds events and no sequence counter".to_owned(),
            });
        }
        None => sql::insert_counter(&transaction, seed).map_err(failed)?,
    }
    transaction.commit().map_err(open_storage)
}

/// [`OpenError::SeedMismatch`] when `seed` is asked for and the database
/// was created with `stored`, another seed or none.
fn check_seed(seed: Option<Seq>, stored: Option<i64>) -> Result<(), OpenError> {
    let Some(seed) = seed else {
        return Ok(());
    };
    let stored = stored.and_then(|stored| Seq::try_from(stored).ok());
    if stored == Some(seed) {
        Ok(())
    } else {
        Err(OpenError::SeedMismatch { seed, stored })
    }
}

/// A failure of `SQLite` while opening.
fn open_storage(error: impl std::fmt::Display) -> OpenError {
    OpenError::Storage {
        detail: error.to_string(),
    }
}

/// A statement's failure while opening: the store's errors there are all
/// [`Error::Storage`].
fn failed(error: Error) -> OpenError {
    let detail = match error {
        Error::Storage { detail } => detail,
        other => other.to_string(),
    };
    OpenError::Storage { detail }
}

impl fmt::Display for OpenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Storage { detail } => write!(formatter, "sqlite: open: {detail}"),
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
