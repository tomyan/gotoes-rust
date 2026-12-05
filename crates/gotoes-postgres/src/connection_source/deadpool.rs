//! The default connection source: a `deadpool_postgres::Pool`.

use std::future::Future;

use deadpool_postgres::{Object, Pool, PoolError};
use tokio_postgres::types::Type;
use tokio_postgres::{Client, Statement};

use super::ConnectionSource;

/// Connections from the pool. Each keeps the statements prepared on it in
/// its own `StatementCache`, and the pool's manager reaches the cache of
/// every connection it has made, checked out or idle.
impl ConnectionSource for Pool {
    type Connection = Object;
    type Error = PoolError;

    /// [`Pool::get`]: waits as long as the pool's `wait` timeout allows,
    /// or until a connection is returned when the pool has none.
    fn connection(&self) -> impl Future<Output = Result<Object, PoolError>> + Send {
        self.get()
    }

    /// The client inside the connection's `ClientWrapper`.
    fn client(connection: &Object) -> &Client {
        connection
    }

    /// The connection's `prepare_typed_cached`.
    fn prepare_cached(
        &self,
        connection: &Object,
        text: &str,
        types: &[Type],
    ) -> impl Future<Output = Result<Statement, tokio_postgres::Error>> + Send {
        connection.prepare_typed_cached(text, types)
    }

    /// Removes the statement from the cache of every connection the pool
    /// has made (`Manager::statement_caches`).
    fn remove_cached(&self, text: &str, types: &[Type]) {
        self.manager().statement_caches.remove(text, types);
    }

    /// Takes the connection out of the pool (`Object::take`) and drops it,
    /// which closes it; the pool makes a new one when it needs one.
    fn discard(connection: Object) {
        drop(Object::take(connection));
    }
}
