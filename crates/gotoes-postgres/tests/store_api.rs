//! The store's public items, used as an application uses them: a
//! `PostgresStore` on the pool it builds. Nothing here connects.

use std::sync::Arc;

use gotoes_postgres::{PostgresStore, TableName};
use tokio_postgres::NoTls;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn shared<T: Send + Sync>(value: T) -> Arc<T> {
    Arc::new(value)
}

#[test]
fn given_settings_when_a_store_is_made_then_it_is_on_its_own_pool_and_can_be_shared() -> TestResult
{
    // Given
    let config: tokio_postgres::Config = "host=localhost user=quotes dbname=quotes".parse()?;
    let table = TableName::try_from("carrier_quotes")?;

    // When
    let store: PostgresStore = PostgresStore::new(config, NoTls, table);

    // Then
    let store = shared(store);
    assert!(format!("{store:?}").contains("carrier_quotes"));
    Ok(())
}
