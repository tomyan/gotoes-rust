//! Creating the events table and bringing an existing one up to date. A
//! port of Go's `postgresstore/apply_schema.go` and of `dropRetiredColumns`
//! from `retired_columns.go`, at Go commit d9c89c7.
//!
//! Go's `ApplySchema` also converts naive timestamp columns to
//! `TIMESTAMPTZ` (`timestamp_migration.go`) and adds and backfills the
//! origin columns (`origin_migration.go`). Those two migrations upgrade
//! tables made by older Go versions and are left out of the port
//! (`PLAN.md`, section 2); the start-up check refuses such a table. Where
//! Go's timestamp migration fails (a `created` or `erasure_expires_at`
//! column missing or of a type that is not a timestamp), `apply_schema`
//! succeeds and leaves the table as it is; that difference waits for the
//! founder's decision (`TIDY.md`, slice E1).

use std::fmt;

use tokio_postgres::Client;

use crate::driver_error::cause_text;
use crate::schema::{RETIRED_COLUMNS, create_table_sql};
use crate::table_name::{TableNameError, validate_table_name};

/// Creates the events table `table_name` if it does not exist, and drops
/// from an existing one the columns `GoToES` has retired. It is
/// idempotent. Go: `ApplySchema`.
///
/// It is run out of band, by a migration job or by tests that make their
/// own tables; the store's start checks the result and changes nothing.
/// Dropping the retired columns takes an `ACCESS EXCLUSIVE` lock on the
/// table for the time it runs, whether or not there is one to drop. It does
/// not add the owner column to a table from before owners existed, and,
/// unlike Go's, it does not migrate timestamps or add the origin columns.
///
/// `table_name` must be an unquoted identifier (`[a-z_][a-z0-9_]*`) whose
/// derived index names fit `PostgreSQL`'s 63 bytes; any other name is
/// refused before the database is touched.
///
/// Dropping the returned future stops it at its next `await`. A statement
/// already sent runs to its end on the server; the retired columns are
/// dropped in a transaction, which a dropped future rolls back.
///
/// # Errors
///
/// [`ApplySchemaError`] when the name is refused or a statement fails. For
/// a refused name its text is Go's word for word. For a failed statement it
/// is Go's context for the step and the cause, where the cause is the
/// server's message without the `pq: ` that Go's driver writes before it, or
/// the driver's own text when the server sent no error; its source is then
/// the driver's error.
pub async fn apply_schema(client: &mut Client, table_name: &str) -> Result<(), ApplySchemaError> {
    validate_table_name(table_name).map_err(|error| ApplySchemaError(Cause::TableName(error)))?;
    client
        .batch_execute(&create_table_sql(table_name))
        .await
        .map_err(|source| statement_failed(format!("create table {table_name}"), source))?;
    drop_retired_columns(client, table_name).await
}

/// Removes every retired column the table still has, in a transaction that
/// locks the table first. Go: `dropRetiredColumns`.
async fn drop_retired_columns(
    client: &mut Client,
    table_name: &str,
) -> Result<(), ApplySchemaError> {
    let transaction = client
        .transaction()
        .await
        .map_err(|source| statement_failed("start retired column migration".to_owned(), source))?;
    transaction
        .batch_execute(&format!("LOCK TABLE {table_name} IN ACCESS EXCLUSIVE MODE"))
        .await
        .map_err(|source| {
            statement_failed(
                "lock events table for retired column migration".to_owned(),
                source,
            )
        })?;
    let drops = RETIRED_COLUMNS.map(|column| format!("DROP COLUMN IF EXISTS {column}"));
    transaction
        .batch_execute(&format!("ALTER TABLE {table_name} {}", drops.join(", ")))
        .await
        .map_err(|source| statement_failed("drop retired columns".to_owned(), source))?;
    transaction
        .commit()
        .await
        .map_err(|source| statement_failed("commit retired column migration".to_owned(), source))
}

fn statement_failed(context: String, source: tokio_postgres::Error) -> ApplySchemaError {
    ApplySchemaError(Cause::Statement { context, source })
}

/// Why [`apply_schema`] failed. `Display` gives Go's text: the refusal of
/// the table name word for word, or the step that failed followed by the
/// cause. Where Go's cause is `lib/pq`'s text (`pq: ` and the server's
/// message), this gives the server's message; an error without one is
/// written as the driver writes it, followed by its causes.
#[derive(Debug)]
pub struct ApplySchemaError(Cause);

#[derive(Debug)]
enum Cause {
    TableName(TableNameError),
    Statement {
        context: String,
        source: tokio_postgres::Error,
    },
}

impl fmt::Display for ApplySchemaError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Cause::TableName(error) => error.fmt(formatter),
            Cause::Statement { context, source } => {
                write!(formatter, "{context}: {}", cause_text(source))
            }
        }
    }
}

impl std::error::Error for ApplySchemaError {
    /// The driver's error when a statement failed; nothing for a refused
    /// table name, which Go returns unwrapped.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.0 {
            Cause::TableName(_) => None,
            Cause::Statement { source, .. } => Some(source),
        }
    }
}
