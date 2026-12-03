//! The schema check with its queries run against a real database. Go's
//! tests are in `start_schema_check_test.go` and assert through
//! `Store.Start`, which runs `checkSchema`; the store does not exist yet, so
//! these assert through `check_table`, the port of `checkSchema`.

use std::error::Error;

use super::{applied_table, closed_client, connect, fresh_table_name, read_catalogue};
use crate::apply_schema;
use crate::schema_check::SchemaCheckError;
use crate::schema_check::database::{CheckTableError, check_table};
use crate::table_name::tests::table_name;

// Go: TestStart_GivenNoTable_ThenTheErrorNamesTheTable.
#[tokio::test]
async fn given_no_table_then_the_error_names_the_table() {
    // Given
    let client = connect().await;
    let table = fresh_table_name("absent_");

    // When
    let error = check_table(&client, &table).await.expect_err("refused");

    // Then
    let text = error.to_string();
    assert_eq!(
        text,
        format!("postgresstore: table {table} does not exist; run ApplySchema")
    );
    assert!(matches!(
        error,
        CheckTableError::Refused(SchemaCheckError::TableMissing { .. })
    ));
    assert!(error.source().is_none(), "Go wraps no error in a refusal");
}

/// A way to take an applied table to a shape the check must refuse. Go:
/// `schemaBreak`. Each statement runs in its own message; the last fails
/// with `alter_fails` when that is set. In `alter` and `wanted`, `{t}` is
/// the table name.
struct SchemaBreak {
    name: &'static str,
    alter: &'static [&'static str],
    alter_fails: Option<&'static str>,
    /// Substrings the error must hold besides the table name.
    wanted: &'static [&'static str],
}

/// Go: `schemaBreaks`, case for case.
const SCHEMA_BREAKS: [SchemaBreak; 9] = [
    SchemaBreak {
        name: "a missing column",
        alter: &["ALTER TABLE {t} DROP COLUMN origin_agent"],
        alter_fails: None,
        wanted: &["missing column origin_agent"],
    },
    SchemaBreak {
        name: "a differently typed column",
        alter: &[
            "ALTER TABLE {t} ALTER COLUMN created TYPE TIMESTAMP USING created AT TIME ZONE 'UTC'",
        ],
        alter_fails: None,
        wanted: &[
            "column created",
            "timestamp without time zone",
            "timestamp with time zone",
        ],
    },
    SchemaBreak {
        name: "a nullable column that must be NOT NULL",
        alter: &["ALTER TABLE {t} ALTER COLUMN owner DROP NOT NULL"],
        alter_fails: None,
        wanted: &["column owner", "NOT NULL"],
    },
    SchemaBreak {
        name: "a retired column",
        alter: &[
            "ALTER TABLE {t} ADD COLUMN erasure_on_newer_aggregate_event BOOLEAN DEFAULT FALSE",
        ],
        alter_fails: None,
        wanted: &[
            "column erasure_on_newer_aggregate_event was retired",
            "outdated",
        ],
    },
    SchemaBreak {
        name: "a missing index",
        alter: &["DROP INDEX idx_{t}_created"],
        alter_fails: None,
        wanted: &["missing index idx_{t}_created"],
    },
    SchemaBreak {
        name: "an index on other columns",
        alter: &[
            "DROP INDEX idx_{t}_aggregate; CREATE INDEX idx_{t}_aggregate ON {t} (aggregate_type, aggregate_id)",
        ],
        alter_fails: None,
        wanted: &[
            "index idx_{t}_aggregate",
            "(aggregate_type, aggregate_id)",
            "(owner, namespace, aggregate_type, aggregate_id)",
        ],
    },
    SchemaBreak {
        name: "a unique index with the right name and columns",
        alter: &["DROP INDEX idx_{t}_owner; CREATE UNIQUE INDEX idx_{t}_owner ON {t} (owner)"],
        alter_fails: None,
        wanted: &["index idx_{t}_owner is UNIQUE, want non-unique"],
    },
    // Two rows with the same created, then the created index rebuilt as a
    // unique index CONCURRENTLY: that fails and leaves the index INVALID.
    SchemaBreak {
        name: "an invalid index",
        alter: &[
            "INSERT INTO {t} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
             VALUES ('a', 'default', TIMESTAMPTZ '2026-01-01 00:00:00+00', 'QuoteReceived', 'Quote', 'a', 'invalid-index', '{}'),
                    ('b', 'default', TIMESTAMPTZ '2026-01-01 00:00:00+00', 'QuoteReceived', 'Quote', 'b', 'invalid-index', '{}');
             DROP INDEX idx_{t}_created",
            "CREATE UNIQUE INDEX CONCURRENTLY idx_{t}_created ON {t} (created)",
        ],
        alter_fails: Some("could not create unique index"),
        wanted: &["index idx_{t}_created is INVALID"],
    },
    SchemaBreak {
        name: "a missing unique constraint",
        alter: &["ALTER TABLE {t} DROP CONSTRAINT {t}_unique_event"],
        alter_fails: None,
        wanted: &["missing constraint {t}_unique_event"],
    },
];

/// Runs the break's statements, each in its own message. Go: `applyBreak`.
async fn apply_break(
    client: &tokio_postgres::Client,
    table: &crate::TableName,
    case: &SchemaBreak,
) {
    let last = case.alter.len() - 1;
    for (index, statement) in case.alter.iter().enumerate() {
        let result = client
            .batch_execute(&statement.replace("{t}", table.as_str()))
            .await;
        match case.alter_fails.filter(|_| index == last) {
            Some(want) => {
                let error = result.expect_err("the last statement fails by design");
                let message = error.as_db_error().expect("a server error").message();
                assert!(message.contains(want), "{}: {message:?}", case.name);
            }
            None => result.unwrap_or_else(|error| panic!("{}: {error:?}", case.name)),
        }
    }
}

// Go: TestStart_GivenATableThatDiffersFromApplySchema_ThenTheErrorNamesTheTableAndEveryDifference,
// every case of schemaBreaks, with "Start changed the table" asserted of
// check_table.
#[tokio::test]
async fn given_a_table_that_differs_from_apply_schema_then_the_error_names_the_table_and_every_difference()
 {
    let mut client = connect().await;
    for case in &SCHEMA_BREAKS {
        // Given
        let table = applied_table(&mut client, "break_").await;
        apply_break(&client, &table, case).await;
        let before = read_catalogue(&client, &table).await;

        // When
        let error = check_table(&client, &table).await.expect_err(case.name);

        // Then
        let text = error.to_string();
        assert!(text.contains(table.as_str()), "{}: {text}", case.name);
        for want in case.wanted {
            let want = want.replace("{t}", table.as_str());
            assert!(
                text.contains(&want),
                "{}: {text:?} lacks {want:?}",
                case.name
            );
        }
        assert!(matches!(
            error,
            CheckTableError::Refused(SchemaCheckError::Differs { .. })
        ));
        assert_eq!(
            read_catalogue(&client, &table).await,
            before,
            "{}: the check changed the table",
            case.name
        );
    }
}

// Go: TestStart_GivenAColumnTheOperatorAdded_ThenStartSucceeds.
#[tokio::test]
async fn given_a_column_the_operator_added_then_the_check_passes() {
    // Given a column GoToES does not name
    let mut client = connect().await;
    let table = applied_table(&mut client, "operator_").await;
    client
        .batch_execute(&format!("ALTER TABLE {table} ADD COLUMN audit_note TEXT"))
        .await
        .expect("add a column");

    // When
    let result = check_table(&client, &table).await;

    // Then
    result.expect("the check passes");
}

// Go: TestStart_GivenAFailedStart_WhenTheSchemaIsFixed_ThenStartSucceeds,
// through check_table. Go's test drops the column origin_agent, which Go's
// ApplySchema puts back with its origin migration; that migration is left
// out of the port (PLAN.md, section 2), so this drops an index, which
// apply_schema puts back. Go's test also asserts that a live read on the
// store whose start failed reports ErrStoreNotStarted; that is the store's
// state and comes with the store.
#[tokio::test]
async fn given_a_failed_check_when_the_schema_is_fixed_then_the_check_passes() {
    // Given a table missing an index, so the check failed once
    let mut client = connect().await;
    let table = applied_table(&mut client, "fixed_").await;
    client
        .batch_execute(&format!("DROP INDEX idx_{table}_created"))
        .await
        .expect("drop an index");
    let refused = check_table(&client, &table).await;
    assert!(refused.is_err(), "the check must refuse the table");

    // When
    apply_schema(&mut client, &table).await.expect("apply");

    // Then
    check_table(&client, &table)
        .await
        .expect("the check passes");
}

// No Go test: Go's "checking whether table %s exists: %w", here with a
// client whose connection has closed.
#[tokio::test]
async fn given_a_closed_connection_then_the_error_says_which_query_failed() {
    // Given
    let client = closed_client().await;

    // When
    let error = check_table(&client, &table_name("quote_events"))
        .await
        .expect_err("refused");

    // Then
    assert_eq!(
        error.to_string(),
        "postgresstore: checking whether table quote_events exists: connection closed"
    );
    let CheckTableError::ExistsQuery { source, .. } = &error else {
        panic!("not the exists query: {error:?}");
    };
    assert!(source.is_closed());
    let wrapped = error
        .source()
        .expect("the driver's error, as Go's %w wraps it");
    let driver = wrapped
        .downcast_ref::<tokio_postgres::Error>()
        .expect("a tokio-postgres error");
    assert!(driver.is_closed());
}
