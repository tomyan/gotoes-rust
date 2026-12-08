//! The public items of slice E7, used as an application uses them: the
//! store's erasure through `gotoes::EraserStore`, and its error. Nothing
//! here connects but the database test, which runs against the run's
//! cluster.

use gotoes::{EraseScope, EraserStore, StoreError, StoreErrorKind};
use gotoes_postgres::{EraseError, Error, PostgresStore};

fn assert_eraser<S: EraserStore<Error = Error>>() {}

fn assert_erase_error<T: StoreError + Clone + std::fmt::Debug + Send + Sync + 'static>() {}

// Go: `var _ gotoes.EraserStore = (*postgresstore.Store)(nil)`
// (erase_aggregate_test.go).
#[test]
fn given_the_store_then_it_is_an_eraser_store_whose_error_holds_an_erase_error() {
    assert_eraser::<PostgresStore>();
    assert_erase_error::<EraseError>();
}

/// What an application does with the store's error from an erasure.
fn advice(error: &Error) -> Option<(StoreErrorKind, String)> {
    match error {
        Error::Erase(erase) => Some((erase.kind(), erase.to_string())),
        _ => None,
    }
}

#[cfg(test)]
mod database_tests {
    use gotoes::{EventParams, EventStore, Payload};
    use serde::Serialize;
    use tokio_postgres::{Config, NoTls};

    use super::{EraseScope, EraserStore, PostgresStore, StoreErrorKind, advice};

    #[derive(Serialize)]
    struct Quote {
        carrier: String,
    }

    impl Payload for Quote {
        const SCHEMA_TYPE: &'static str = "quote_received_v1";
    }

    fn env(name: &str) -> String {
        std::env::var(name).unwrap_or_else(|_| panic!("{name} is set by scripts/test-postgres"))
    }

    fn config() -> Config {
        let mut config = Config::new();
        config
            .host(env("GOTOES_TEST_PGHOST"))
            .port(env("GOTOES_TEST_PGPORT").parse().expect("a port"))
            .user(env("GOTOES_TEST_PGUSER"))
            .dbname("postgres")
            // As the crate's own database tests: far above the milliseconds
            // a local cluster takes, below nextest's 10 s.
            .connect_timeout(std::time::Duration::from_secs(5));
        config
    }

    /// A client on the run's cluster, and a table of its own, its name
    /// unique to this run.
    async fn table() -> (tokio_postgres::Client, gotoes_postgres::TableName) {
        let (mut client, connection) = config().connect(NoTls).await.expect("connect");
        tokio::spawn(connection);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("after 1970")
            .as_nanos();
        let name = format!("erase_api_{:x}{:x}", nanos % (1 << 40), std::process::id());
        let table = gotoes_postgres::TableName::try_from(name.as_str()).expect("a table name");
        gotoes_postgres::apply_schema(&mut client, &table)
            .await
            .expect("apply the schema");
        (client, table)
    }

    // Go: TestPostgresEraseAggregateEventsDeletesAllSchemasForExactlyOneAggregate,
    // through the public items alone.
    #[tokio::test]
    async fn given_a_quote_when_its_aggregate_is_erased_through_the_trait_then_it_is_deleted_and_counted()
     {
        let (_client, table) = table().await;
        let store = PostgresStore::new(config(), NoTls, table);
        let carrier = "parcel_co".to_owned();
        let params =
            EventParams::new("delivery", "delivery-1", Quote { carrier }).with_namespace("quotes");
        let seq = store.add_event(params).await.expect("append");
        let scope =
            EraseScope::new("default", "quotes", "delivery", "delivery-1").expect("a scope");

        let erased = store.erase_aggregate_events(&scope).await;

        assert_eq!(erased.expect("the erasure"), 1);
        let read = store.event_by_seq(seq).await;
        assert!(read.is_err(), "the quote is gone");
    }

    // No Go test: Go's error is untyped. An erasure whose `DELETE` fails
    // is `Error::Erase`, with Go's text and the kind `Other`.
    #[tokio::test]
    async fn given_a_dropped_table_when_an_aggregate_is_erased_then_the_error_is_an_erase_error() {
        let (client, table) = table().await;
        let store = PostgresStore::new(config(), NoTls, table.clone());
        client
            .batch_execute(&format!("DROP TABLE {table}"))
            .await
            .expect("drop the table");
        let scope =
            EraseScope::new("default", "quotes", "delivery", "delivery-1").expect("a scope");

        let failed = store
            .erase_aggregate_events(&scope)
            .await
            .expect_err("no table");

        let (kind, text) = advice(&failed).expect("an erase error");
        assert_eq!(kind, StoreErrorKind::Other);
        assert!(text.starts_with("erase aggregate events: "), "{text}");
        assert!(
            text.contains("does not exist"),
            "the server's message: {text}"
        );
        assert!(
            std::error::Error::source(&failed).is_some(),
            "the driver's error"
        );
    }
}
