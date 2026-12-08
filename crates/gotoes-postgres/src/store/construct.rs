//! Making a store core: on a connection source, with the connector that
//! makes the connections the source does not give. The public store's
//! constructors, which build the pool, are in `postgres_store/builder.rs`
//! (founder decisions 57 and 67). Go: `NewWithTable` (`store.go`) at commit
//! d9c89c7.

use tokio_postgres::Socket;
use tokio_postgres::tls::{MakeTlsConnect, TlsConnect};

use super::{Store, StoreParts};
use crate::connector::Connector;
use crate::{ConnectionSource, TableName};

impl<S: ConnectionSource> Store<S> {
    /// A store core on `table_name` that takes its connections from
    /// `source`, and makes its `LISTEN` connection and its cancel requests
    /// with `connector`. The owner of an event without one is `default`,
    /// the clock is the system's, there is no warning handler, and the
    /// buffer's bound is [`DEFAULT_BUFFER_BYTES`](crate::DEFAULT_BUFFER_BYTES).
    /// Nothing connects until the store is used.
    /// [`PostgresStoreBuilder::build`](crate::PostgresStoreBuilder::build)
    /// calls it with the pool it built; the crate's tests call it with
    /// sources of their own. Go: `NewWithTable`.
    pub(crate) fn from_connector(source: S, connector: Connector, table_name: TableName) -> Self {
        Self {
            parts: StoreParts::new(source, connector, table_name),
        }
    }

    /// [`from_connector`](Self::from_connector) with the connector made
    /// from `config` and `tls`.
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
        Self::from_connector(source, Connector::new(config, tls), table_name)
    }
}
