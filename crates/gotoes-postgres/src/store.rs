//! The store. Ported from Go's `postgresstore.Store` (`store.go`) at
//! commit d9c89c7, as far as its append and its historical reads need it:
//! the connection source, the `LISTEN` connection's configuration, the
//! table, the names read from its catalogue and the statement cache (slice
//! E2b); the clock, the default owner and the warning handler (slice E2c);
//! the persisted watermark (slice E4), shared with the store's streams
//! (slice E3).

mod append;
mod cancel;
mod construct;
mod contiguity;
mod failure;
mod health;
mod lifecycle;
mod read;
mod reader;
mod refusals;
mod run;
mod settings;
mod snapshot;
mod start;
mod traits;
mod watermark;

pub use construct::PostgresStoreBuilder;
pub(crate) use contiguity::AdvanceFailure;

#[cfg(test)]
mod tests;

use std::fmt;
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use gotoes::{Clock, Health, SystemClock};

use crate::append::AppendCatalogue;
use crate::connector::Connector;
use crate::handler::Handler;
use crate::health::HealthTracker;
use crate::persisted_watermark::PersistedWatermark;
use crate::reader_problem::Timestamp;
use crate::statement_cache::AppendStatementCache;
use crate::warning::WarningHandler;
use crate::{DefaultOwner, ReaderFailure, TableName};
use lifecycle::{CloseOnDrop, Live};

/// The store core of [`PostgresStore`](crate::PostgresStore), on any
/// connection source; the public store wraps it on a pool. Go:
/// `postgresstore.Store`.
pub(crate) struct Store<S = deadpool_postgres::Pool, C = SystemClock> {
    parts: StoreParts<S, C>,
}

/// Written as the public store's: `PostgresStore` and its fields.
impl<S: fmt::Debug, C: fmt::Debug> fmt::Debug for Store<S, C> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PostgresStore")
            .field("parts", &self.parts)
            .finish()
    }
}

/// The store's fields.
#[derive(Debug)]
struct StoreParts<S, C> {
    /// Where connections come from. Go: the write endpoint's `*sql.DB`.
    source: S,
    /// The connection settings and the TLS choice of the connections the
    /// store makes itself: the `LISTEN` connection and each cancel
    /// request. Go: the connection string.
    connector: Connector,
    /// The table. Go: `tableName`.
    table_name: TableName,
    /// Where the time comes from. Go calls `time.Now()`.
    clock: C,
    /// Reads `clock`, made where its type is known to be a `Clock`, so
    /// that `close`, which has no `Clock` bound, reads the store's clock.
    read_clock: fn(&C) -> Timestamp,
    /// The owner of an event without one. Go: `defaultOwner`.
    default_owner: DefaultOwner,
    /// Where warnings go. Go logs them with `slog.Warn`.
    warnings: WarningHandler,
    /// What the store and every stream read from it share.
    shared: Arc<Shared>,
    /// The highest persisted watermark the store has loaded or recorded,
    /// shared with the store's streams. Go: the endpoint's `persisted`;
    /// the store has one endpoint.
    watermark: Arc<PersistedWatermark>,
    /// The bound of the buffer `start` makes. Go: `bufferBytes`.
    buffer_bytes: NonZeroUsize,
    /// Closes the live half when the store itself is dropped; a stream's
    /// handle holds none.
    closer: CloseOnDrop,
}

/// The state the store shares with the streams it returns, which read as
/// they are polled and do not borrow the store.
#[derive(Debug)]
struct Shared {
    /// The names read from the table's catalogue, kept across appends. Go:
    /// `primaryKeyCache` and the identity sequence's name.
    catalogue: AppendCatalogue,
    /// The shapes of append statement kept prepared. Go:
    /// `appendStatements`.
    statements: AppendStatementCache,
    /// Whether a checkpoint a historical read had refused has been handed
    /// to the warning handler. Go: `checkpointRefusalWarned`.
    checkpoint_refusal_warned: AtomicBool,
    /// The live half: started or not, the shared reader and its tasks.
    /// Go: `lifecycle` and `reader`.
    live: Live,
    /// The store's health. Go: `health`.
    health: HealthTracker,
    /// Where the reader's failures go. Go: `onReaderError`.
    reader_failure_handler: Handler<ReaderFailure>,
    /// Where changes of the store's health go. Go: `onHealthChange`.
    health_change_handler: Handler<Health>,
}

impl Shared {
    /// The state of a store built at `created_at`.
    fn new(created_at: Timestamp) -> Self {
        Self {
            catalogue: AppendCatalogue::default(),
            statements: AppendStatementCache::default(),
            checkpoint_refusal_warned: AtomicBool::default(),
            live: Live::default(),
            health: HealthTracker::new(created_at),
            reader_failure_handler: Handler::default(),
            health_change_handler: Handler::default(),
        }
    }
}

impl<S: Clone, C: Clone> StoreParts<S, C> {
    /// A second handle on the same store: its source, clock and settings
    /// cloned, its caches shared. A stream holds one.
    fn handle(&self) -> Self {
        Self {
            source: self.source.clone(),
            connector: self.connector.clone(),
            table_name: self.table_name.clone(),
            clock: self.clock.clone(),
            read_clock: self.read_clock,
            default_owner: self.default_owner.clone(),
            warnings: self.warnings.clone(),
            shared: Arc::clone(&self.shared),
            watermark: Arc::clone(&self.watermark),
            buffer_bytes: self.buffer_bytes,
            closer: CloseOnDrop::default(),
        }
    }
}

impl<S> StoreParts<S, SystemClock> {
    /// The parts of a new store: its source, its settings and TLS choice,
    /// its table, and the defaults of everything else.
    fn new(source: S, connector: Connector, table_name: TableName) -> Self {
        let shared = Arc::new(Shared::new(Timestamp {
            wall: SystemClock.now(),
            monotonic: SystemClock.instant(),
        }));
        Self {
            source,
            connector,
            table_name,
            clock: SystemClock,
            read_clock: read_clock::<SystemClock>,
            default_owner: DefaultOwner::default(),
            warnings: WarningHandler::default(),
            closer: CloseOnDrop::of(&shared),
            shared,
            watermark: Arc::default(),
            buffer_bytes: crate::DEFAULT_BUFFER_BYTES,
        }
    }
}

/// Both readings of `clock`.
fn read_clock<C: Clock>(clock: &C) -> Timestamp {
    Timestamp {
        wall: clock.now(),
        monotonic: clock.instant(),
    }
}

impl<S: Clone, C: Clone> Store<S, C> {
    /// A second handle on this store, for a stream to hold: the source,
    /// the clock and the settings cloned, the caches shared.
    pub(crate) fn handle(&self) -> Self {
        Self {
            parts: self.parts.handle(),
        }
    }
}
