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

#[cfg(feature = "deadpool")]
pub use construct::PostgresStoreBuilder;
pub(crate) use contiguity::AdvanceFailure;

#[cfg(test)]
mod tests;

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use gotoes::SystemClock;

use crate::append::AppendCatalogue;
use crate::connector::Connector;
use crate::persisted_watermark::PersistedWatermark;
use crate::statement_cache::AppendStatementCache;
use crate::warning::WarningHandler;
use crate::{DefaultOwner, TableName};
use lifecycle::{CloseOnDrop, Live};

/// A GoToES event store on one PostgreSQL table. Go: `postgresstore.Store`.
///
/// It takes its connections from `S`, a [`ConnectionSource`](crate::ConnectionSource): by default,
/// with the feature `deadpool`, a [`deadpool_postgres::Pool`]. It reads the
/// time from `C`, a [`Clock`](gotoes::Clock): by default the [`SystemClock`]. The store is
/// not `Clone`: share it by reference or in an `Arc`. The streams it
/// returns share its caches (the statement shapes, the names read from the
/// table's catalogue and the persisted watermark) and do not borrow it.
/// Dropping the store closes it, as [`close`](Self::close) does, but
/// without waiting for the reader's tasks to end.
///
/// # Examples
///
/// A store of carrier quotes, which appends a quote and then reads the
/// quotes appended from now on as they come:
///
/// ```no_run
/// use gotoes::{Delivery, EventParams, EventStore, Payload, QueryOptions, Start};
/// use gotoes_postgres::{DefaultOwner, PostgresStore, TableName};
/// use serde::Serialize;
/// use tokio_postgres::NoTls;
///
/// #[derive(Serialize)]
/// struct QuoteReceived {
///     carrier: String,
///     price: String,
/// }
///
/// impl Payload for QuoteReceived {
///     const SCHEMA_TYPE: &'static str = "quote_received_v1";
/// }
///
/// # async fn build() -> Result<(), Box<dyn std::error::Error>> {
/// let config: tokio_postgres::Config = "host=localhost user=quotes dbname=quotes".parse()?;
/// let store = PostgresStore::new(config, NoTls, TableName::try_from("carrier_quotes")?)
///     .with_default_owner(DefaultOwner::try_from("parcel_co")?);
/// store.start().await?;
///
/// let quotes = store.query_events(Vec::new(), QueryOptions::default().with_delivery(Delivery::Live).with_start(Start::Now)).await;
/// let quote = QuoteReceived { carrier: "acme".to_owned(), price: "12.50".to_owned() };
/// store
///     .add_event(EventParams::new("delivery", "delivery-1", quote).with_namespace("quotes"))
///     .await?;
/// # drop(quotes);
/// store.close().await;
/// # Ok(())
/// # }
/// ```
#[cfg(feature = "deadpool")]
#[derive(Debug)]
pub struct PostgresStore<S = deadpool_postgres::Pool, C = SystemClock> {
    parts: StoreParts<S, C>,
}

/// A GoToES event store on one PostgreSQL table. Go: `postgresstore.Store`.
///
/// It takes its connections from `S`, a [`ConnectionSource`](crate::ConnectionSource). It reads the
/// time from `C`, a [`Clock`](gotoes::Clock): by default the [`SystemClock`]. The store is
/// not `Clone`: share it by reference or in an `Arc`. The streams it
/// returns share its caches (the statement shapes, the names read from the
/// table's catalogue and the persisted watermark) and do not borrow it.
#[cfg(not(feature = "deadpool"))]
#[derive(Debug)]
pub struct PostgresStore<S, C = SystemClock> {
    parts: StoreParts<S, C>,
}

/// The store's fields, written once for both forms of [`PostgresStore`].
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
#[derive(Debug, Default)]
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
        let shared = Arc::<Shared>::default();
        Self {
            source,
            connector,
            table_name,
            clock: SystemClock,
            default_owner: DefaultOwner::default(),
            warnings: WarningHandler::default(),
            closer: CloseOnDrop::of(&shared),
            shared,
            watermark: Arc::default(),
            buffer_bytes: crate::DEFAULT_BUFFER_BYTES,
        }
    }
}

impl<S: Clone, C: Clone> PostgresStore<S, C> {
    /// A second handle on this store, for a stream to hold: the source,
    /// the clock and the settings cloned, the caches shared.
    pub(crate) fn handle(&self) -> Self {
        Self {
            parts: self.parts.handle(),
        }
    }
}
