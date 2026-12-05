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
//! succeeds and leaves the table as it is (founder decision 10, 2026-12-03).

use std::fmt;

use gotoes::{StoreError, StoreErrorKind};
use tokio_postgres::Client;

use crate::TableName;
use crate::driver_error::cause_text;
use crate::schema::{RETIRED_COLUMNS, create_table_sql};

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
/// Go checks the table name first; here making the [`TableName`] is that
/// check.
///
/// Dropping the returned future stops it at its next `await`. A statement
/// already sent runs to its end on the server; the retired columns are
/// dropped in a transaction, which a dropped future rolls back.
///
/// # Errors
///
/// [`ApplySchemaError`] when a statement fails, naming the statement. Its
/// text is Go's context for the statement and the cause, where the cause is
/// the server's message without the `pq: ` that Go's driver writes before
/// it, or the driver's own text when the server sent no error. Its source
/// is the driver's error.
///
/// # Examples
///
/// ```no_run
/// use gotoes_postgres::{TableName, apply_schema};
///
/// # async fn run(client: &mut tokio_postgres::Client) -> Result<(), gotoes_postgres::Error> {
/// let table: TableName = "carrier_quotes".parse()?;
/// apply_schema(client, &table).await?;
/// # Ok(())
/// # }
/// ```
pub async fn apply_schema(
    client: &mut Client,
    table_name: &TableName,
) -> Result<(), ApplySchemaError> {
    client
        .batch_execute(&create_table_sql(table_name))
        .await
        .map_err(|source| ApplySchemaError::CreateTable {
            table_name: table_name.clone(),
            source,
        })?;
    drop_retired_columns(client, table_name).await
}

/// Removes every retired column the table still has, in a transaction that
/// locks the table first. Go: `dropRetiredColumns`.
async fn drop_retired_columns(
    client: &mut Client,
    table_name: &TableName,
) -> Result<(), ApplySchemaError> {
    let transaction = client
        .transaction()
        .await
        .map_err(|source| ApplySchemaError::StartRetiredColumnMigration { source })?;
    transaction
        .batch_execute(&format!("LOCK TABLE {table_name} IN ACCESS EXCLUSIVE MODE"))
        .await
        .map_err(|source| ApplySchemaError::LockForRetiredColumnMigration { source })?;
    let drops = RETIRED_COLUMNS.map(|column| format!("DROP COLUMN IF EXISTS {column}"));
    transaction
        .batch_execute(&format!("ALTER TABLE {table_name} {}", drops.join(", ")))
        .await
        .map_err(|source| ApplySchemaError::DropRetiredColumns { source })?;
    transaction
        .commit()
        .await
        .map_err(|source| ApplySchemaError::CommitRetiredColumnMigration { source })
}

/// Why [`apply_schema`] failed: the statement that failed, with the
/// driver's error. `Display` gives Go's text: the step's context, `: ` and
/// the cause. Where Go's cause is `lib/pq`'s text (`pq: ` and the server's
/// message), this gives the server's message; an error without one is
/// written as the driver writes it, followed by its causes. The source is
/// the driver's error, whose `code()` is the SQLSTATE.
#[derive(Debug)]
#[non_exhaustive]
pub enum ApplySchemaError {
    /// Creating the table and its indexes failed. Go: `create table <name>`.
    CreateTable {
        /// The table.
        table_name: TableName,
        /// The driver's error.
        source: tokio_postgres::Error,
    },
    /// Starting the transaction that drops the retired columns failed. Go:
    /// `start retired column migration`.
    StartRetiredColumnMigration {
        /// The driver's error.
        source: tokio_postgres::Error,
    },
    /// Locking the table for that transaction failed. Go: `lock events
    /// table for retired column migration`.
    LockForRetiredColumnMigration {
        /// The driver's error.
        source: tokio_postgres::Error,
    },
    /// Dropping the retired columns failed. Go: `drop retired columns`.
    DropRetiredColumns {
        /// The driver's error.
        source: tokio_postgres::Error,
    },
    /// Committing that transaction failed. Go: `commit retired column
    /// migration`.
    CommitRetiredColumnMigration {
        /// The driver's error.
        source: tokio_postgres::Error,
    },
}

impl ApplySchemaError {
    /// The driver's error of whichever statement failed.
    fn driver_error(&self) -> &tokio_postgres::Error {
        match self {
            Self::CreateTable { source, .. }
            | Self::StartRetiredColumnMigration { source }
            | Self::LockForRetiredColumnMigration { source }
            | Self::DropRetiredColumns { source }
            | Self::CommitRetiredColumnMigration { source } => source,
        }
    }
}

impl fmt::Display for ApplySchemaError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CreateTable { table_name, .. } => write!(formatter, "create table {table_name}"),
            Self::StartRetiredColumnMigration { .. } => {
                formatter.write_str("start retired column migration")
            }
            Self::LockForRetiredColumnMigration { .. } => {
                formatter.write_str("lock events table for retired column migration")
            }
            Self::DropRetiredColumns { .. } => formatter.write_str("drop retired columns"),
            Self::CommitRetiredColumnMigration { .. } => {
                formatter.write_str("commit retired column migration")
            }
        }?;
        write!(formatter, ": {}", cause_text(self.driver_error()))
    }
}

/// Every step's kind is [`StoreErrorKind::Other`]: Go wraps the driver's
/// error, which is none of Go's sentinel errors.
impl StoreError for ApplySchemaError {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}

impl std::error::Error for ApplySchemaError {
    /// The driver's error, as Go's `%w` lets a caller reach the `*pq.Error`.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.driver_error())
    }
}
