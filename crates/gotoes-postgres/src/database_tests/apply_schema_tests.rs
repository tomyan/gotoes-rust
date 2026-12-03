//! `apply_schema` against a real database. Go's tests assert the result
//! through `Store.Start`, which runs `checkSchema`; the store does not
//! exist yet, so these assert through `check_table`, the port of
//! `checkSchema` with its queries, and say so where they do.

use std::error::Error;
use std::time::{Duration, SystemTime};

use super::{
    applied_table, column_exists, connect, fresh_table_name, index_exists, read_catalogue,
};
use crate::TableName;
use crate::apply_schema;
use crate::schema_check::database::check_table;

// Go: TestApplySchema_GivenNoTable_WhenApplied_ThenStartSucceeds
// (apply_schema_test.go). Asserted through check_table, not Store.Start.
#[tokio::test]
async fn given_no_table_when_applied_then_the_schema_check_passes() {
    // Given
    let mut client = connect().await;
    let table = fresh_table_name("apply_");

    // When
    apply_schema(&mut client, &table).await.expect("apply");

    // Then
    check_table(&client, &table)
        .await
        .expect("the check passes");
}

// Go: TestApplySchema_GivenAnAppliedTable_WhenAppliedAgain_ThenTheCatalogueIsUnchanged
// (apply_schema_test.go).
#[tokio::test]
async fn given_an_applied_table_when_applied_again_then_the_catalogue_is_unchanged() {
    // Given
    let mut client = connect().await;
    let table = applied_table(&mut client, "again_").await;
    let before = read_catalogue(&client, &table).await;
    assert_eq!(before.columns.len(), 12, "{before:?}");
    assert_eq!(before.indexes.len(), 8, "{before:?}");
    assert_eq!(before.constraints.len(), 2, "{before:?}");

    // When
    apply_schema(&mut client, &table)
        .await
        .expect("apply again");

    // Then
    assert_eq!(read_catalogue(&client, &table).await, before);
}

// Go: TestApplySchema_GivenTheShapesTheMigrationsHandle_WhenApplied_ThenStartSucceeds
// (apply_schema_test.go), the retired column only. Asserted through
// check_table, not Store.Start. Go's test also takes the timestamps back to
// naive and drops the origin columns; those migrations are left out of the
// port (PLAN.md, section 2), so those shapes are
// given_a_table_with_naive_timestamps_... below.
#[tokio::test]
async fn given_a_retired_column_when_applied_then_the_schema_check_passes() {
    // Given
    let mut client = connect().await;
    let table = applied_table(&mut client, "retired_").await;
    client
        .batch_execute(&format!(
            "ALTER TABLE {table} ADD COLUMN erasure_on_newer_aggregate_event BOOLEAN DEFAULT FALSE"
        ))
        .await
        .expect("add the retired column");
    let refused = check_table(&client, &table).await;
    assert!(refused.is_err(), "the check must refuse the outdated table");

    // When
    apply_schema(&mut client, &table).await.expect("apply");

    // Then
    check_table(&client, &table)
        .await
        .expect("the check passes");
}

// No Go test: the other half of Go's
// TestApplySchema_GivenTheShapesTheMigrationsHandle_WhenApplied_ThenStartSucceeds.
// The timestamp and origin migrations are left out of the port (PLAN.md,
// section 2): apply_schema succeeds and leaves such a table as it is, and
// the check refuses it, naming each difference. That apply_schema reports
// success here, where Go would have migrated the table (and where Go fails
// for a timestamp column of another type or a missing one), is pending the
// founder's decision (TIDY.md, slice E1, item 1).
#[tokio::test]
async fn given_a_table_with_naive_timestamps_and_no_origin_when_applied_then_the_check_still_refuses_it()
 {
    // Given
    let mut client = connect().await;
    let table = applied_table(&mut client, "legacy_").await;
    client
        .batch_execute(&format!(
            "ALTER TABLE {table}
                ALTER COLUMN created TYPE TIMESTAMP USING created AT TIME ZONE 'UTC',
                ALTER COLUMN erasure_expires_at TYPE TIMESTAMP USING erasure_expires_at AT TIME ZONE 'UTC',
                DROP COLUMN origin_actor,
                DROP COLUMN origin_agent"
        ))
        .await
        .expect("take the table back");
    let before = read_catalogue(&client, &table).await;

    // When
    apply_schema(&mut client, &table).await.expect("apply");

    // Then
    assert_eq!(read_catalogue(&client, &table).await, before);
    let refused = check_table(&client, &table)
        .await
        .expect_err("refused")
        .to_string();
    for want in [
        "column created has type timestamp without time zone, want timestamp with time zone",
        "column erasure_expires_at has type timestamp without time zone, want timestamp with time zone",
        "missing column origin_actor",
        "missing column origin_agent",
    ] {
        assert!(refused.contains(want), "{refused:?} lacks {want:?}");
    }
}

// Go: TestApplySchema_GivenATableOfTheOldSQLFileShape_WhenApplied_ThenItFailsNamingOwnerAndStartNamesEveryDifference
// (apply_schema_test.go). Start's half is asserted through check_table.
#[tokio::test]
async fn given_a_table_of_the_old_sql_file_shape_when_applied_then_it_fails_naming_owner_and_the_check_names_every_difference()
 {
    // Given the shape of Go's deleted migrations/001_create_events_table.sql
    let mut client = connect().await;
    let table = fresh_table_name("oldfile_");
    client
        .batch_execute(&old_sql_file_shape(&table))
        .await
        .expect("create the old shape");

    // When
    let error = apply_schema(&mut client, &table)
        .await
        .expect_err("refused");

    // Then the index on owner cannot be created, and the check names what
    // the table lacks
    assert_eq!(
        error.to_string(),
        format!("create table {table}: column \"owner\" does not exist")
    );
    let source = error.source().expect("the driver's error");
    let driver = source
        .downcast_ref::<tokio_postgres::Error>()
        .expect("a tokio-postgres error");
    assert_eq!(
        driver.code(),
        Some(&tokio_postgres::error::SqlState::UNDEFINED_COLUMN)
    );
    let refused = check_table(&client, &table)
        .await
        .expect_err("refused")
        .to_string();
    assert!(refused.contains(table.as_str()), "{refused}");
    for want in [
        "missing column owner".to_owned(),
        "missing column origin_actor".to_owned(),
        "column seq is not an identity column".to_owned(),
        format!("missing constraint {table}_unique_event"),
        format!("index idx_{table}_aggregate is btree (aggregate_type, aggregate_id)"),
    ] {
        assert!(refused.contains(&want), "{refused:?} lacks {want:?}");
    }
}

// Go: TestApplySchema_GivenANewTable_WhenInspected_ThenHasNoEraseOnNewerColumn
// (erase_on_newer_migration_test.go).
#[tokio::test]
async fn given_a_new_table_when_inspected_then_it_has_no_erase_on_newer_column() {
    // Given
    let mut client = connect().await;
    let table = applied_table(&mut client, "noerase_").await;

    // Then
    assert!(column_exists(&client, &table, "owner").await);
    assert!(!column_exists(&client, &table, "erasure_on_newer_aggregate_event").await);
}

// Go: TestApplySchema_GivenTheEraseOnNewerColumnAndItsIndex_WhenRunTwice_ThenBothAreDropped
// (erase_on_newer_migration_test.go).
#[tokio::test]
async fn given_the_erase_on_newer_column_and_its_index_when_run_twice_then_both_are_dropped() {
    // Given the column, the partial index Go's old migrations/001 declared on
    // it, and a row that uses the column
    let mut client = connect().await;
    let table = applied_table(&mut client, "erase_").await;
    let index = format!("idx_{table}_erasure_aggregate");
    client
        .batch_execute(&format!(
            "ALTER TABLE {table} ADD COLUMN erasure_on_newer_aggregate_event BOOLEAN DEFAULT FALSE;
            CREATE INDEX {index} ON {table}(namespace, aggregate_type, aggregate_id, erasure_on_newer_aggregate_event)
                WHERE erasure_on_newer_aggregate_event = TRUE;
            INSERT INTO {table} (
                id, owner, created, schema_type, aggregate_type, aggregate_id,
                namespace, data, erasure_on_newer_aggregate_event
            ) VALUES (
                'quote-lease', 'default', NOW(), 'QuoteReceived', 'Quote', 'quote-lease',
                'migration-tests', '{{\"carrier\":\"acme\"}}', TRUE
            )"
        ))
        .await
        .expect("add the old shapes");
    assert!(column_exists(&client, &table, "erasure_on_newer_aggregate_event").await);
    assert!(index_exists(&client, &index).await);

    // When
    apply_schema(&mut client, &table).await.expect("apply");
    apply_schema(&mut client, &table)
        .await
        .expect("apply again");

    // Then the column and its index are gone and the row is kept
    assert!(!column_exists(&client, &table, "erasure_on_newer_aggregate_event").await);
    assert!(!index_exists(&client, &index).await);
    let kept: i64 = client
        .query_one(
            &format!("SELECT count(*) FROM {table} WHERE id = 'quote-lease'"),
            &[],
        )
        .await
        .expect("count")
        .get(0);
    assert_eq!(kept, 1);
}

// Go: TestApplySchema_GivenANewTable_WhenInspected_ThenTimeColumnsStoreInstants
// (timezone_migration_test.go).
#[tokio::test]
async fn given_a_new_table_when_inspected_then_time_columns_store_instants() {
    // Given
    let mut client = connect().await;
    let table = applied_table(&mut client, "instants_").await;

    // When
    let rows = client
        .query(
            "SELECT column_name::text, data_type::text FROM information_schema.columns
             WHERE table_schema = current_schema() AND table_name = $1
             AND column_name IN ('created', 'erasure_expires_at')
             ORDER BY column_name",
            &[&table.as_str()],
        )
        .await
        .expect("read the column types");

    // Then
    let types: Vec<(String, String)> = rows.iter().map(|row| (row.get(0), row.get(1))).collect();
    let instant = "timestamp with time zone".to_owned();
    assert_eq!(
        types,
        [
            ("created".to_owned(), instant.clone()),
            ("erasure_expires_at".to_owned(), instant)
        ]
    );
}

// Go: TestApplySchema_GivenACreatedTimeIndex_WhenATimeComparisonIsExplained_ThenTheIndexIsUsable
// (timezone_migration_test.go).
#[tokio::test]
async fn given_a_created_time_index_when_a_time_comparison_is_explained_then_the_index_is_usable() {
    // Given
    let mut client = connect().await;
    let table = applied_table(&mut client, "timeindex_").await;
    let transaction = client.transaction().await.expect("begin");
    transaction
        .batch_execute("SET LOCAL enable_seqscan = off")
        .await
        .expect("turn off sequential scans");
    let an_hour_ago = SystemTime::now() - Duration::from_hours(1);

    // When
    let rows = transaction
        .query(
            &format!("EXPLAIN (COSTS OFF) SELECT seq FROM {table} WHERE created >= $1"),
            &[&an_hour_ago],
        )
        .await
        .expect("explain");

    // Then
    let plan: Vec<String> = rows.iter().map(|row| row.get(0)).collect();
    let plan = plan.join("\n");
    assert!(plan.contains("created"), "{plan}");
    assert!(!plan.contains("Seq Scan"), "{plan}");
}

// Go: TestApplySchema_GivenARealisticScopeWhenTheBoundaryLookupIsExplainedThenTheOwnerSchemaSequenceIndexIsUsed
// (from_latest_schema_type_test.go). The rows are Go's, in the quote domain:
// one in a hundred has the scope's owner and schema type, one in two
// hundred its namespace.
#[tokio::test]
async fn given_a_realistic_scope_when_the_boundary_lookup_is_explained_then_the_owner_schema_sequence_index_is_used()
 {
    // Given
    let mut client = connect().await;
    let table = applied_table(&mut client, "boundary_").await;
    client
        .batch_execute(&format!(
            "INSERT INTO {table} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
             SELECT
                 'quote-' || number,
                 CASE WHEN number % 100 = 0 THEN 'carrier-a' ELSE 'other-carrier-' || (number % 100) END,
                 NOW(),
                 CASE WHEN number % 100 = 0 THEN 'QuoteBoundary' ELSE 'QuoteReceived' END,
                 'Quote',
                 number::text,
                 CASE WHEN number % 200 = 0 THEN 'quotes' ELSE 'other' END,
                 '{{}}'::jsonb
             FROM generate_series(1, 10000) AS number;
             ANALYSE {table}"
        ))
        .await
        .expect("load and analyse the rows");

    // When
    let rows = client
        .query(
            &format!(
                "EXPLAIN (COSTS OFF)
                 SELECT seq FROM {table}
                 WHERE owner IN ($1) AND namespace = $2 AND schema_type = $3
                 AND (erasure_expires_at IS NULL OR erasure_expires_at > NOW())
                 ORDER BY seq DESC
                 LIMIT 1"
            ),
            &[&"carrier-a", &"quotes", &"QuoteBoundary"],
        )
        .await
        .expect("explain");

    // Then the plan names the whole index: the table name is validated so
    // that no index name is truncated
    let plan: Vec<String> = rows.iter().map(|row| row.get(0)).collect();
    let plan = plan.join("\n");
    assert!(plan.contains("Index Scan"), "{plan}");
    let index = format!("idx_{table}_owner_schema_type_seq_desc");
    assert!(plan.contains(&index), "{plan}");
    assert!(!plan.contains("Seq Scan"), "{plan}");
}

/// The table Go's deleted `migrations/001_create_events_table.sql` made:
/// `BIGSERIAL`, no owner, no origin columns, the old unique key.
fn old_sql_file_shape(table: &TableName) -> String {
    format!(
        "CREATE TABLE {table} (
            seq                BIGSERIAL PRIMARY KEY,
            id                 TEXT NOT NULL,
            created            TIMESTAMPTZ NOT NULL,
            schema_type        TEXT NOT NULL,
            aggregate_type     TEXT NOT NULL,
            aggregate_id       TEXT NOT NULL,
            namespace          TEXT NOT NULL,
            data               JSONB NOT NULL,
            erasure_expires_at TIMESTAMPTZ,
            UNIQUE(namespace, aggregate_type, aggregate_id, id)
        );
        CREATE INDEX idx_{table}_aggregate ON {table}(aggregate_type, aggregate_id)"
    )
}
