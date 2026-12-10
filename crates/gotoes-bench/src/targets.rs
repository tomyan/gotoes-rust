//! The stores measured: a memory store or a PostgreSQL store, used
//! embedded or through the server and its client on a loopback port in
//! this process. Each case has a store of its own, new and started.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gotoes::{EventStore, HealthReporter};
use gotoes_client::Client;
use gotoes_memorystore::MemoryStore;
use gotoes_postgres::{PostgresStore, TableName, apply_schema};
use gotoes_server::Server;
use tokio::task::JoinHandle;
use tokio_postgres::{Config, NoTls};

use crate::deadline::within;
use crate::error::BenchError;

#[cfg(test)]
mod tests;

/// The tables made in this process so far, which numbers the next.
static TABLES: AtomicUsize = AtomicUsize::new(0);

/// A store a case is measured on, which the case closes when it ends.
pub(crate) trait Shut {
    /// Closes the store, within [`CALL_DEADLINE`](crate::deadline::CALL_DEADLINE).
    fn shut(&self) -> impl Future<Output = Result<(), BenchError>> + Send;
}

impl Shut for MemoryStore {
    async fn shut(&self) -> Result<(), BenchError> {
        self.close();
        Ok(())
    }
}

impl Shut for PostgresStore {
    async fn shut(&self) -> Result<(), BenchError> {
        within("closing a PostgreSQL store", self.close()).await
    }
}

/// A new memory store, started.
pub(crate) fn memory_store() -> Result<MemoryStore, BenchError> {
    let store = MemoryStore::new();
    store
        .start()
        .map_err(|error| BenchError::new(format!("a memory store did not start: {error}")))?;
    Ok(store)
}

/// A new PostgreSQL store on `config`, without TLS, over a new table whose
/// schema is applied first, started. Each step has the deadline
/// [`CALL_DEADLINE`](crate::deadline::CALL_DEADLINE).
pub(crate) async fn postgres_store(config: &Config) -> Result<PostgresStore, BenchError> {
    let name = format!(
        "bench_rust_{}_{}",
        std::process::id(),
        TABLES.fetch_add(1, Ordering::Relaxed)
    );
    let table = TableName::try_from(name.as_str())
        .map_err(|error| BenchError::new(format!("table name {name}: {error}")))?;
    let (mut client, connection) = within("connecting to PostgreSQL", config.connect(NoTls))
        .await?
        .map_err(|error| BenchError::new(format!("cannot connect to PostgreSQL: {error}")))?;
    let connection = tokio::spawn(connection);
    let applied = within("applying the schema", apply_schema(&mut client, &table)).await;
    drop(client);
    connection.abort();
    applied?.map_err(|error| BenchError::new(format!("table {name}: {error}")))?;
    let store = PostgresStore::new(config.clone(), NoTls, table);
    within("starting a PostgreSQL store", store.start())
        .await?
        .map_err(|error| BenchError::new(format!("a PostgreSQL store did not start: {error}")))?;
    Ok(store)
}

/// A server of `store` as the development server serves one: the default
/// settings, no authorisation, and a listener whose writes time out after
/// the default write timeout. It listens on a loopback port. Returns a
/// client of it with its default settings, and the task serving it, which
/// the caller stops with [`stop`] once the case is measured.
pub(crate) async fn served<S: EventStore + HealthReporter + 'static>(
    store: Arc<S>,
) -> Result<(Client, JoinHandle<std::io::Result<()>>), BenchError> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|error| BenchError::new(format!("cannot listen on loopback: {error}")))?;
    let address = listener
        .local_addr()
        .map_err(|error| BenchError::new(format!("no address bound: {error}")))?;
    let server = Server::new(store);
    let listener = server.write_timeout_listener(listener);
    let router = server.into_router();
    let serving = tokio::spawn(async move { axum::serve(listener, router).await });
    let base = format!("http://{address}")
        .parse()
        .map_err(|error| BenchError::new(format!("base URL: {error}")))?;
    let client =
        Client::new(base).map_err(|error| BenchError::new(format!("base URL: {error}")))?;
    Ok((client, serving))
}

/// Stops the task serving a case, and fails when the server had stopped
/// before it was asked to.
pub(crate) async fn stop(serving: JoinHandle<std::io::Result<()>>) -> Result<(), BenchError> {
    if !serving.is_finished() {
        serving.abort();
        return Ok(());
    }
    match serving.await {
        Ok(Ok(())) => Err(BenchError::new("the server stopped during the case")),
        Ok(Err(error)) => Err(BenchError::new(format!("the server failed: {error}"))),
        Err(error) => Err(BenchError::new(format!(
            "the server's task failed: {error}"
        ))),
    }
}
