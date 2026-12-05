//! The store. Ported from Go's `postgresstore.Store` (`store.go`) at
//! commit d9c89c7, as far as its append needs it (slice E2b): the
//! connection source, the `LISTEN` connection's configuration, the table,
//! the names read from its catalogue and the statement cache.

use gotoes::PreparedEvent;
use time::OffsetDateTime;

use crate::append::{AppendCatalogue, AppendError, Appended, Appender, Cached};
use crate::persisted_watermark::PersistedWatermark;
use crate::statement_cache::AppendStatementCache;
use crate::{ConnectionSource, TableName};

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the store's readers, slices E3 and E5, call it; until then only its tests do"
    )
)]
mod watermark;

/// A GoToES event store on one PostgreSQL table. Go: `postgresstore.Store`.
///
/// It takes its connections from `S`, a [`ConnectionSource`]: by default,
/// with the feature `deadpool`, a [`deadpool_postgres::Pool`]. The store is
/// not `Clone`: it keeps one cache of statement shapes and one copy of
/// the names read from the table's catalogue, so share it by reference or
/// in an `Arc`.
///
/// # Examples
///
/// A store of carrier quotes on a pool of connections:
///
/// ```no_run
/// use deadpool_postgres::{Manager, Pool};
/// use gotoes_postgres::{PostgresStore, TableName};
/// use tokio_postgres::NoTls;
///
/// # fn build() -> Result<(), Box<dyn std::error::Error>> {
/// let config: tokio_postgres::Config = "host=localhost user=quotes dbname=quotes".parse()?;
/// let pool = Pool::builder(Manager::new(config.clone(), NoTls)).max_size(8).build()?;
/// let table = TableName::try_from("carrier_quotes")?;
/// let store = PostgresStore::new(pool, config, table);
/// # let _ = store;
/// # Ok(())
/// # }
/// ```
#[cfg(feature = "deadpool")]
#[derive(Debug)]
pub struct PostgresStore<S = deadpool_postgres::Pool> {
    parts: StoreParts<S>,
}

/// A GoToES event store on one PostgreSQL table. Go: `postgresstore.Store`.
///
/// It takes its connections from `S`, a [`ConnectionSource`]. The store is
/// not `Clone`: it keeps one cache of statement shapes and one copy of
/// the names read from the table's catalogue, so share it by reference or
/// in an `Arc`.
#[cfg(not(feature = "deadpool"))]
#[derive(Debug)]
pub struct PostgresStore<S> {
    parts: StoreParts<S>,
}

/// The store's fields, written once for both forms of [`PostgresStore`].
#[derive(Debug)]
struct StoreParts<S> {
    /// Where connections come from. Go: the write endpoint's `*sql.DB`.
    source: S,
    /// The `LISTEN` connection's configuration. Go: the connection string.
    #[expect(
        dead_code,
        reason = "the listener, slice E5, reads it; until then nothing does"
    )]
    listen_config: tokio_postgres::Config,
    /// The table. Go: `tableName`.
    table_name: TableName,
    /// The names read from the table's catalogue, kept across appends. Go:
    /// `primaryKeyCache` and the identity sequence's name.
    catalogue: AppendCatalogue,
    /// The shapes of append statement kept prepared. Go:
    /// `appendStatements`.
    statements: AppendStatementCache,
    /// The highest persisted watermark the store has loaded or recorded.
    /// Go: the endpoint's `persisted`; the store has one endpoint.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the store's readers, slices E3 and E5, read it; until then only its tests do"
        )
    )]
    watermark: PersistedWatermark,
}

impl<S: ConnectionSource> PostgresStore<S> {
    /// A store on `table_name` that takes its connections from `source`
    /// and will make its `LISTEN` connection from `listen_config`. Nothing
    /// connects until the store is used. Go: `NewWithTable`, whose checks
    /// the types have made already: `table_name` has passed Go's
    /// `validateTableName`.
    #[must_use]
    pub fn new(source: S, listen_config: tokio_postgres::Config, table_name: TableName) -> Self {
        Self {
            parts: StoreParts {
                source,
                listen_config,
                table_name,
                catalogue: AppendCatalogue::default(),
                statements: AppendStatementCache::default(),
                watermark: PersistedWatermark::default(),
            },
        }
    }

    /// Appends `batch` on one connection from the source, the append
    /// statement prepared through the store's cache. An empty batch takes
    /// no connection. `now` gives the creation time, read once for each
    /// attempt. Go: `appendBatch` on the store's write endpoint.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the store's append on the store trait, slice E2c, calls it; until then only its tests do"
        )
    )]
    pub(crate) async fn append_batch(
        &self,
        batch: &[PreparedEvent],
        now: &(dyn Fn() -> OffsetDateTime + Sync),
    ) -> Result<Appended, AppendError> {
        if batch.is_empty() {
            return Ok(Appended {
                seqs: Vec::new(),
                notify_failure: None,
            });
        }
        let parts = &self.parts;
        let connection =
            parts
                .source
                .connection()
                .await
                .map_err(|error| AppendError::Connection {
                    source: Box::new(error),
                })?;
        let appender = Appender {
            client: S::client(&connection),
            catalogue: &parts.catalogue,
            table_name: &parts.table_name,
            statements: Cached {
                source: &parts.source,
                connection: &connection,
                cache: &parts.statements,
            },
        };
        appender.append_batch(batch, now).await
    }
}
