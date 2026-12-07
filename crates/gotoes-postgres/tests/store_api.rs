//! The store's public items, used as an application uses them: a
//! `PostgresStore` on the default pool, and a connection source written
//! outside the crate. Nothing here connects.

use std::future::Future;
use std::sync::Arc;

use deadpool_postgres::{Manager, Object, Pool, PoolError};
use gotoes_postgres::{ConnectionSource, PostgresStore, TableName};
use tokio_postgres::types::Type;
use tokio_postgres::{Client, NoTls, Statement};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The `LISTEN` configuration, a pool of one connection and the table.
fn parts() -> Result<(tokio_postgres::Config, Pool, TableName), Box<dyn std::error::Error>> {
    let config: tokio_postgres::Config = "host=localhost user=quotes dbname=quotes".parse()?;
    let pool = Pool::builder(Manager::new(config.clone(), NoTls))
        .max_size(1)
        .build()?;
    let table = TableName::try_from("carrier_quotes")?;
    Ok((config, pool, table))
}

fn shared<T: Send + Sync>(value: T) -> Arc<T> {
    Arc::new(value)
}

#[test]
fn given_a_pool_when_a_store_is_made_then_it_takes_the_default_source_and_can_be_shared()
-> TestResult {
    // Given
    let (config, pool, table) = parts()?;

    // When
    let store: PostgresStore =
        PostgresStore::from_source(pool, config, tokio_postgres::NoTls, table);

    // Then
    let store = shared(store);
    assert!(format!("{store:?}").contains("carrier_quotes"));
    Ok(())
}

/// A source that keeps no statements, written outside the crate.
#[derive(Debug)]
struct UncachedPool(Pool);

impl ConnectionSource for UncachedPool {
    type Connection = Object;
    type Error = PoolError;

    fn connection(&self) -> impl Future<Output = Result<Object, PoolError>> + Send {
        self.0.get()
    }

    fn client(connection: &Object) -> &Client {
        connection
    }

    fn prepare_cached(
        &self,
        connection: &Object,
        text: &str,
        types: &[Type],
    ) -> impl Future<Output = Result<Statement, tokio_postgres::Error>> + Send {
        connection.prepare_typed(text, types)
    }

    fn remove_cached(&self, _text: &str, _types: &[Type]) {}

    fn discard(connection: Object) {
        drop(Object::take(connection));
    }
}

#[test]
fn given_a_source_written_by_an_application_when_a_store_is_made_then_it_takes_it() -> TestResult {
    // Given
    let (config, pool, table) = parts()?;

    // When
    let store =
        PostgresStore::from_source(UncachedPool(pool), config, tokio_postgres::NoTls, table);

    // Then
    let store = shared(store);
    assert!(format!("{store:?}").contains("UncachedPool"));
    Ok(())
}
