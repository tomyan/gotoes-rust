//! Making a store: from the connection settings and one TLS choice, with a
//! builder for the pool (founder decision 57); the pool is the only source
//! (founder decision 67). Go: `New`, `NewWithTable` and `NewWithConfig`
//! (`store.go`, `config.go`) at commit d9c89c7.

use std::num::NonZeroUsize;
use std::time::Duration;

use tokio_postgres::Socket;
use tokio_postgres::tls::{MakeTlsConnect, TlsConnect};

use super::{Store, StoreParts};
use crate::PostgresStore;
use crate::connector::Connector;
use crate::{ConnectionSource, TableName};

impl<S: ConnectionSource> Store<S> {
    /// A store core on `table_name` that takes its connections from
    /// `source`, and makes its `LISTEN` connection and its cancel requests
    /// from `config` with `tls`. The owner of an event without one is
    /// `default`, the clock is the system's, there is no warning handler,
    /// and the buffer's bound is [`DEFAULT_BUFFER_BYTES`](crate::DEFAULT_BUFFER_BYTES).
    /// Nothing connects until the store is used. [`PostgresStoreBuilder::build`]
    /// calls it with the pool it built; the crate's tests call it with
    /// sources of their own. Go: `NewWithTable`.
    pub(crate) fn from_source<T>(
        source: S,
        config: tokio_postgres::Config,
        tls: T,
        table_name: TableName,
    ) -> Self
    where
        T: MakeTlsConnect<Socket> + Clone + Send + Sync + 'static,
        T::Stream: Send + Sync,
        T::TlsConnect: Send + Sync,
        <T::TlsConnect as TlsConnect<Socket>>::Future: Send,
    {
        Self {
            parts: StoreParts::new(source, Connector::new(config, tls), table_name),
        }
    }
}

impl PostgresStore {
    /// A store on `table_name` whose every connection, the pool's, the
    /// `LISTEN` connection and each cancel request, is made from `config`
    /// with `tls`, and whose pool has deadpool's defaults. The owner of an
    /// event without one is `default`, the clock is the system's, there is
    /// no warning handler, and the buffer's bound is
    /// [`DEFAULT_BUFFER_BYTES`](crate::DEFAULT_BUFFER_BYTES). Nothing
    /// connects until the store is used. Go: `NewWithTable`.
    ///
    /// # Examples
    ///
    /// A store of carrier quotes on a server that admits connections
    /// without TLS:
    ///
    /// ```no_run
    /// use gotoes_postgres::{PostgresStore, TableName};
    /// use tokio_postgres::NoTls;
    ///
    /// # fn build() -> Result<(), Box<dyn std::error::Error>> {
    /// let config: tokio_postgres::Config = "host=localhost user=quotes dbname=quotes".parse()?;
    /// let store = PostgresStore::new(config, NoTls, TableName::try_from("carrier_quotes")?);
    /// # let _ = store;
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn new<T>(config: tokio_postgres::Config, tls: T, table_name: TableName) -> Self
    where
        T: MakeTlsConnect<Socket> + Clone + Send + Sync + 'static,
        T::Stream: Send + Sync,
        T::TlsConnect: Send + Sync,
        <T::TlsConnect as TlsConnect<Socket>>::Future: Send,
    {
        Self::builder(config, tls, table_name).build()
    }

    /// A builder of a store as [`new`](Self::new) makes it, whose pool can
    /// be tuned first.
    pub const fn builder<T>(
        config: tokio_postgres::Config,
        tls: T,
        table_name: TableName,
    ) -> PostgresStoreBuilder<T> {
        PostgresStoreBuilder {
            config,
            tls,
            table_name,
            max_connections: None,
            connection_wait: None,
        }
    }
}

/// Builds a [`PostgresStore`] on a pool of connections that it tunes: made
/// by [`PostgresStore::builder`], ended by [`build`](Self::build). Go's
/// caller tunes its own `*sql.DB`.
///
/// # Examples
///
/// A store of carrier quotes on at most eight connections, whose
/// operations wait at most two seconds for a free one:
///
/// ```no_run
/// use std::num::NonZeroUsize;
/// use std::time::Duration;
///
/// use gotoes_postgres::{PostgresStore, TableName};
/// use tokio_postgres::NoTls;
///
/// # fn build() -> Result<(), Box<dyn std::error::Error>> {
/// let config: tokio_postgres::Config = "host=localhost user=quotes dbname=quotes".parse()?;
/// let store = PostgresStore::builder(config, NoTls, TableName::try_from("carrier_quotes")?)
///     .max_connections(NonZeroUsize::new(8).ok_or("eight is not zero")?)
///     .connection_wait(Duration::from_secs(2))
///     .build();
/// # let _ = store;
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
#[must_use = "a builder makes no store until `build` is called"]
pub struct PostgresStoreBuilder<T> {
    config: tokio_postgres::Config,
    tls: T,
    table_name: TableName,
    max_connections: Option<NonZeroUsize>,
    connection_wait: Option<Duration>,
}

impl<T> PostgresStoreBuilder<T>
where
    T: MakeTlsConnect<Socket> + Clone + Send + Sync + 'static,
    T::Stream: Send + Sync,
    T::TlsConnect: Send + Sync,
    <T::TlsConnect as TlsConnect<Socket>>::Future: Send,
{
    /// The most connections the pool holds at once. Without it, deadpool's
    /// default: twice the logical processors.
    pub const fn max_connections(mut self, max: NonZeroUsize) -> Self {
        self.max_connections = Some(max);
        self
    }

    /// How long an operation waits for a free connection before it fails.
    /// Without it, an operation waits until a connection is free or its
    /// future is dropped.
    pub const fn connection_wait(mut self, wait: Duration) -> Self {
        self.connection_wait = Some(wait);
        self
    }

    /// The store.
    ///
    /// # Panics
    ///
    /// Never: deadpool's `build` fails only for a timeout set without a
    /// runtime, and this sets the runtime.
    #[expect(
        clippy::expect_used,
        reason = "deadpool's `build` fails only when a timeout is set without a runtime (`BuildError::NoRuntimeSpecified`), and the runtime is always set here"
    )]
    pub fn build(self) -> PostgresStore {
        use deadpool_postgres::{Manager, Pool, Runtime};
        let manager = Manager::new(self.config.clone(), self.tls.clone());
        let mut pool = Pool::builder(manager)
            .runtime(Runtime::Tokio1)
            .wait_timeout(self.connection_wait);
        if let Some(max) = self.max_connections {
            pool = pool.max_size(max.get());
        }
        let pool = pool.build().expect("a pool with its runtime set builds");
        PostgresStore::wrapping(Store::from_source(
            pool,
            self.config,
            self.tls,
            self.table_name,
        ))
    }
}
