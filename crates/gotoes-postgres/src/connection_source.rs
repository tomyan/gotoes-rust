//! Where the store takes its connections from (founder decision 1). Go
//! takes a `*sql.DB`, whose pool hands a connection to each statement and
//! whose `PrepareContext` prepares a statement on each connection that
//! runs it.

#[cfg(feature = "deadpool")]
mod deadpool;

use std::future::Future;

use tokio_postgres::types::Type;
use tokio_postgres::{Client, Statement};

/// A source of connections for a
/// [`PostgresStore`](crate::PostgresStore), and the statements kept on
/// them.
///
/// The store takes one connection for the whole of an append, runs its
/// statements on the connection's [`client`](Self::client), and returns
/// it by dropping it. It prepares the append statement through
/// [`prepare_cached`](Self::prepare_cached), and tells the source to stop
/// keeping a statement shape the store's cache has evicted through
/// [`remove_cached`](Self::remove_cached) (founder decision 2: the store
/// keeps the 32 shapes used last).
///
/// With the default feature `deadpool`, it is implemented for
/// [`deadpool_postgres::Pool`](https://docs.rs/deadpool-postgres/0.14.2/deadpool_postgres/type.Pool.html),
/// whose connections each keep the statements
/// prepared on them. The methods return futures that are `Send`, and the
/// store is generic over its source, so no call goes through `dyn`.
pub trait ConnectionSource: Send + Sync {
    /// A connection taken from the source. It goes back to the source when
    /// dropped, unless it is given to [`discard`](Self::discard). It is
    /// `'static` because an append whose future is dropped while a
    /// statement may be running hands the connection to a task that sends
    /// the cancel request and then discards it.
    type Connection: Send + Sync + 'static;

    /// Why the source gave no connection.
    type Error: std::error::Error + Send + Sync + 'static;

    /// Takes a connection. How long this waits when none is free is the
    /// source's to bound.
    fn connection(&self) -> impl Future<Output = Result<Self::Connection, Self::Error>> + Send;

    /// The client of `connection`, which the store runs its statements on.
    fn client(connection: &Self::Connection) -> &Client;

    /// The statement for `text`, with parameters of `types`, kept on
    /// `connection`, prepared there the first time it is asked for. A
    /// source that keeps no statements prepares it on each call; the
    /// driver deallocates it when the append that used it drops it.
    fn prepare_cached(
        &self,
        connection: &Self::Connection,
        text: &str,
        types: &[Type],
    ) -> impl Future<Output = Result<Statement, tokio_postgres::Error>> + Send;

    /// Stops keeping the statement for `text`, with parameters of `types`,
    /// on every connection the source has made. The driver deallocates
    /// each copy when its last user drops it. A source that keeps no
    /// statements does nothing.
    fn remove_cached(&self, text: &str, types: &[Type]);

    /// Closes `connection` and does not give it out again. The store calls
    /// it for the connection of an append whose future was dropped, which
    /// may still be running a statement or hold one it was preparing, as
    /// Go's lib/pq marks such a connection bad and closes it.
    fn discard(connection: Self::Connection);
}
