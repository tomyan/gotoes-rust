//! `check_table` in a schema other than `public`, and how it reports a
//! query that fails on the server. No Go test covers these; Go's text is in
//! `schema_check.go`. The tests come from the test adversary's review of
//! slice E1 (`reviews/E1/adversary.md`).

use std::error::Error;

use super::{connect_in_new_schema, fresh_table_name};
use crate::schema_check::database::{CheckTableError, check_table};
use crate::table_name::tests::table_name;
use crate::{TableName, apply_schema};

// No Go test. The table is found through the connection's search_path, as
// Go's queries find it, so a table in a schema of its own passes.
#[tokio::test]
async fn given_a_table_in_a_schema_of_its_own_then_the_check_passes() {
    // Given
    let mut client = connect_in_new_schema().await;
    let table = fresh_table_name("ownschema_");
    apply_schema(&mut client, &table).await.expect("apply");

    // When
    let result = check_table(&client, &table).await;

    // Then
    result.expect("the check passes");
}

// No Go test. A table named pg_attribute in the session's own schema, ahead
// of pg_catalog in its search_path, makes the columns query fail on the
// server, while the exists query still finds the table.
#[tokio::test]
async fn given_a_catalogue_query_that_fails_then_the_error_names_the_catalogue_read() {
    // Given
    let mut client = connect_in_new_schema().await;
    let table = fresh_table_name("catalogue_");
    apply_schema(&mut client, &table).await.expect("apply");
    client
        .batch_execute(
            "CREATE TABLE pg_attribute (carrier int);
             SELECT set_config('search_path', current_schema() || ', pg_catalog', false)",
        )
        .await
        .expect("shadow pg_attribute");

    // When
    let error = check_table(&client, &table)
        .await
        .expect_err("the read fails");

    // Then
    assert_eq!(
        error.to_string(),
        format!(
            "postgresstore: reading the catalogue of table {table}: column a.attrelid does not exist"
        )
    );
    let CheckTableError::CatalogueQuery { source, .. } = &error else {
        panic!("not the catalogue read: {error:?}");
    };
    assert!(source.as_db_error().is_some());
    let wrapped = error
        .source()
        .and_then(|wrapped| wrapped.downcast_ref::<tokio_postgres::Error>())
        .expect("the driver's error, as Go's %w wraps it");
    assert!(wrapped.as_db_error().is_some());
}

// No Go test. A function named to_regclass in the session's own schema,
// ahead of pg_catalog in its search_path, raises, so the exists query fails
// with a message from the server.
#[tokio::test]
async fn given_an_exists_query_that_fails_on_the_server_then_the_error_holds_the_server_message() {
    // Given
    let client = connect_in_new_schema().await;
    client
        .batch_execute(
            "CREATE FUNCTION to_regclass(text) RETURNS regclass LANGUAGE plpgsql AS $$
             BEGIN RAISE EXCEPTION 'quote catalogue unavailable'; END $$;
             SELECT set_config('search_path', current_schema() || ', pg_catalog', false)",
        )
        .await
        .expect("shadow to_regclass");

    // When
    let error = check_table(&client, &table_name("quote_events"))
        .await
        .expect_err("the query fails");

    // Then
    assert_eq!(
        error.to_string(),
        "postgresstore: checking whether table quote_events exists: quote catalogue unavailable"
    );
    assert!(matches!(error, CheckTableError::ExistsQuery { .. }));
}

/// Applies the schema to a new table, runs `shadow` in the session's own
/// schema, puts that schema ahead of `pg_catalog` in the search path, and
/// gives the table's name and the error `check_table` returns.
async fn catalogue_read_with(shadow: &str) -> (TableName, CheckTableError) {
    let mut client = connect_in_new_schema().await;
    let table = fresh_table_name("catalogue_");
    apply_schema(&mut client, &table).await.expect("apply");
    client
        .batch_execute(&format!(
            "{shadow}; SELECT set_config('search_path', current_schema() || ', pg_catalog', false)"
        ))
        .await
        .expect("shadow a catalogue object");
    let error = check_table(&client, &table)
        .await
        .expect_err("the read fails");
    (table, error)
}

/// Asserts `error` is the catalogue read's, with `message` from the server
/// and the driver's error as its source.
fn assert_catalogue_read_failed(table: &TableName, error: &CheckTableError, message: &str) {
    assert_eq!(
        error.to_string(),
        format!("postgresstore: reading the catalogue of table {table}: {message}")
    );
    assert!(matches!(error, CheckTableError::CatalogueQuery { .. }));
    let wrapped = error
        .source()
        .and_then(|wrapped| wrapped.downcast_ref::<tokio_postgres::Error>())
        .expect("the driver's error, as Go's %w wraps it");
    assert!(wrapped.as_db_error().is_some());
}

// No Go test. A table named pg_index in the session's own schema makes the
// second catalogue query, the indexes, fail on the server after the columns
// query has passed (adversary round 2, n05).
#[tokio::test]
async fn given_the_indexes_query_fails_then_the_error_names_the_catalogue_read() {
    // Given, When
    let (table, error) = catalogue_read_with("CREATE TABLE pg_index (carrier int)").await;

    // Then
    assert_catalogue_read_failed(&table, &error, "column i.indexrelid does not exist");
}

// No Go test. A raising pg_get_constraintdef in the session's own schema
// makes the third catalogue query, the constraints, fail on the server
// after the columns and indexes queries have passed (adversary round 2,
// n06).
#[tokio::test]
async fn given_the_constraints_query_fails_then_the_error_names_the_catalogue_read() {
    // Given, When
    let (table, error) = catalogue_read_with(
        "CREATE FUNCTION pg_get_constraintdef(oid) RETURNS text LANGUAGE plpgsql AS $$
         BEGIN RAISE EXCEPTION 'quote constraints unavailable'; END $$",
    )
    .await;

    // Then
    assert_catalogue_read_failed(&table, &error, "quote constraints unavailable");
}
