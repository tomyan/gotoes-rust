//! The store. Ported from Go's `postgresstore.Store` (`store.go`) at
//! commit d9c89c7, as far as its append and its historical reads need it:
//! the connection source, the `LISTEN` connection's configuration, the
//! table, the names read from its catalogue and the statement cache (slice
//! E2b); the clock, the default owner and the warning handler (slice E2c);
//! the persisted watermark (slice E4), shared with the store's streams
//! (slice E3).

mod append;
mod cancel;
mod contiguity;
mod read;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the reader's steps are called by `start`, which waits for the founder's approval of slice E5's rows"
    )
)]
mod reader;
mod refusals;
mod snapshot;
mod traits;
mod watermark;

pub(crate) use contiguity::AdvanceFailure;

#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use gotoes::{Clock, SystemClock};

use crate::append::AppendCatalogue;
use crate::connector::Connector;
use crate::persisted_watermark::PersistedWatermark;
use crate::statement_cache::AppendStatementCache;
use crate::warning::WarningHandler;
use crate::{ConnectionSource, DefaultOwner, TableName, Warning};

/// A GoToES event store on one PostgreSQL table. Go: `postgresstore.Store`.
///
/// It takes its connections from `S`, a [`ConnectionSource`]: by default,
/// with the feature `deadpool`, a [`deadpool_postgres::Pool`]. It reads the
/// time from `C`, a [`Clock`]: by default the [`SystemClock`]. The store is
/// not `Clone`: share it by reference or in an `Arc`. The streams it
/// returns share its caches (the statement shapes, the names read from the
/// table's catalogue and the persisted watermark) and do not borrow it.
///
/// # Examples
///
/// A store of carrier quotes on a pool of connections, which appends a
/// quote:
///
/// ```no_run
/// use deadpool_postgres::{Manager, Pool};
/// use gotoes::{EventParams, EventStore, Payload};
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
/// let pool = Pool::builder(Manager::new(config.clone(), NoTls)).max_size(8).build()?;
/// let table = TableName::try_from("carrier_quotes")?;
/// let store = PostgresStore::new(pool, config, table)
///     .with_default_owner(DefaultOwner::try_from("parcel_co")?);
///
/// let quote = QuoteReceived { carrier: "acme".to_owned(), price: "12.50".to_owned() };
/// let seq = store
///     .add_event(EventParams::new("delivery", "delivery-1", quote).with_namespace("quotes"))
///     .await?;
/// # let _ = seq;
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
/// It takes its connections from `S`, a [`ConnectionSource`]. It reads the
/// time from `C`, a [`Clock`]: by default the [`SystemClock`]. The store is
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
        }
    }
}

impl<S: ConnectionSource> PostgresStore<S> {
    /// A store on `table_name` that takes its connections from `source`
    /// and will make its `LISTEN` connection from `listen_config`, with
    /// the owner `default` for an event without one, the system clock,
    /// and no warning handler. Nothing connects until the store is used.
    /// Go: `NewWithTable`, whose checks the types have made already:
    /// `table_name` has passed Go's `validateTableName`.
    #[must_use]
    pub fn new(source: S, listen_config: tokio_postgres::Config, table_name: TableName) -> Self {
        Self {
            parts: StoreParts {
                source,
                connector: Connector::new(listen_config, tokio_postgres::NoTls),
                table_name,
                clock: SystemClock,
                default_owner: DefaultOwner::default(),
                warnings: WarningHandler::default(),
                shared: Arc::default(),
                watermark: Arc::default(),
            },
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

impl<S, C> PostgresStore<S, C> {
    /// The store with `clock` in place of its clock: the time of `created`
    /// and of an id the store makes is read from it (founder decision 6).
    /// Go calls `time.Now()`.
    #[must_use]
    pub fn with_clock<D: Clock>(self, clock: D) -> PostgresStore<S, D> {
        let StoreParts {
            source,
            connector,
            table_name,
            default_owner,
            warnings,
            shared,
            watermark,
            clock: _,
        } = self.parts;
        PostgresStore {
            parts: StoreParts {
                source,
                connector,
                table_name,
                clock,
                default_owner,
                warnings,
                shared,
                watermark,
            },
        }
    }

    /// The store with `owner` as the owner of an event appended without
    /// one, in place of `default`. Go: `NewWithOwner` and `Config.Owner`,
    /// whose refusal of an empty owner is [`DefaultOwner`]'s.
    #[must_use]
    pub fn with_default_owner(mut self, owner: DefaultOwner) -> Self {
        self.parts.default_owner = owner;
        self
    }

    /// The store with `handler` given each [`Warning`]: something that
    /// went wrong and did not fail the call that met it. The handler is
    /// called on the task of that call, before the call returns, as Go's
    /// `slog.Warn` runs in the call, so it should not block. With no
    /// handler, a warning is dropped (founder decision 3).
    #[must_use]
    pub fn with_warning_handler(
        mut self,
        handler: impl Fn(Warning) + Send + Sync + 'static,
    ) -> Self {
        self.parts.warnings = WarningHandler::new(handler);
        self
    }
}
