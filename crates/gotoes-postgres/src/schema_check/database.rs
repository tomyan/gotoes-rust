//! Running the catalogue queries of [`super::queries`] and checking their
//! rows: the part of Go's `checkSchema` (`schema_check.go`) that talks to
//! the database, with `readTableCatalogue`, `readColumns`, `readIndexes`
//! and `readNamed`.
//!
//! Each query takes the table's name as `$1`. Go's driver leaves the
//! parameter's type to the server, which takes `$1::regclass` to make it a
//! `regclass` and parses the text as one. `tokio-postgres` must encode the
//! value as the type the server names, and has no encoding of a string as
//! a `regclass`, so the queries are prepared with `$1` declared `text`, and
//! `$1::regclass` is the cast from text, which reads the name the same way.
//! The query text is Go's unchanged.

use std::fmt;

use tokio_postgres::types::Type;
use tokio_postgres::{Client, Row};

use super::queries::{
    COLUMNS_QUERY, CONSTRAINTS_QUERY, ColumnRow, ConstraintRow, INDEXES_QUERY, IndexRow,
    TABLE_EXISTS_QUERY,
};
use super::{SchemaCheckError, TableCatalogue, check_schema};
use crate::TableName;
use crate::driver_error::cause_text;

/// Why [`check_table`] refused a table or could not check it. `Display`
/// gives Go's text, with the cause written as [`cause_text`] writes it.
#[derive(Debug)]
pub(crate) enum CheckTableError {
    /// The query whether the table exists failed. Go: "checking whether
    /// table %s exists: %w".
    ExistsQuery {
        table_name: TableName,
        source: tokio_postgres::Error,
    },
    /// A catalogue query failed, or one of its rows did not scan. Go:
    /// "reading the catalogue of table %s: %w".
    CatalogueQuery {
        table_name: TableName,
        source: tokio_postgres::Error,
    },
    /// The table is missing or differs from the definition.
    Refused(SchemaCheckError),
}

impl fmt::Display for CheckTableError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExistsQuery { table_name, source } => write!(
                formatter,
                "postgresstore: checking whether table {table_name} exists: {}",
                cause_text(source)
            ),
            Self::CatalogueQuery { table_name, source } => write!(
                formatter,
                "postgresstore: reading the catalogue of table {table_name}: {}",
                cause_text(source)
            ),
            Self::Refused(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for CheckTableError {
    /// The driver's error when a query failed, as Go wraps it with `%w`;
    /// nothing for a refusal, which Go makes with no error to wrap.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ExistsQuery { source, .. } | Self::CatalogueQuery { source, .. } => Some(source),
            Self::Refused(_) => None,
        }
    }
}

/// Compares the table `table_name` with the definition in
/// [`crate::schema`], through `client`, and changes nothing. Go:
/// `checkSchema`.
pub(crate) async fn check_table(
    client: &Client,
    table_name: &TableName,
) -> Result<(), CheckTableError> {
    let exists =
        table_exists(client, table_name)
            .await
            .map_err(|source| CheckTableError::ExistsQuery {
                table_name: table_name.clone(),
                source,
            })?;
    let catalogue = if exists {
        let catalogue = read_table_catalogue(client, table_name)
            .await
            .map_err(|source| CheckTableError::CatalogueQuery {
                table_name: table_name.clone(),
                source,
            })?;
        Some(catalogue)
    } else {
        None
    };
    check_schema(table_name, catalogue.as_ref()).map_err(CheckTableError::Refused)
}

async fn table_exists(
    client: &Client,
    table_name: &TableName,
) -> Result<bool, tokio_postgres::Error> {
    let row = client
        .query_one(TABLE_EXISTS_QUERY, &[&table_name.as_str()])
        .await?;
    row.try_get(0)
}

/// Go: `readTableCatalogue`. A row that does not scan, a `NULL` where text
/// is read among them, fails the read, as Go's `Scan` fails it.
async fn read_table_catalogue(
    client: &Client,
    table_name: &TableName,
) -> Result<TableCatalogue, tokio_postgres::Error> {
    let columns = read_rows(client, COLUMNS_QUERY, table_name, |row| {
        Ok(ColumnRow {
            name: row.try_get(0)?,
            data_type: row.try_get(1)?,
            not_null: row.try_get(2)?,
            identity: row.try_get(3)?,
            default_sql: row.try_get(4)?,
        })
    })
    .await?;
    let indexes = read_rows(client, INDEXES_QUERY, table_name, |row| {
        Ok(IndexRow {
            name: row.try_get(0)?,
            definition: row.try_get(1)?,
            unique: row.try_get(2)?,
            valid: row.try_get(3)?,
        })
    })
    .await?;
    let constraints = read_rows(client, CONSTRAINTS_QUERY, table_name, |row| {
        Ok(ConstraintRow {
            name: row.try_get(0)?,
            definition: row.try_get(1)?,
        })
    })
    .await?;
    Ok(TableCatalogue::from_rows(columns, indexes, constraints))
}

/// Runs `query` with the table name as its one `text` parameter and scans
/// each row with `scan`.
async fn read_rows<T>(
    client: &Client,
    query: &str,
    table_name: &TableName,
    scan: impl Fn(&Row) -> Result<T, tokio_postgres::Error>,
) -> Result<Vec<T>, tokio_postgres::Error> {
    let statement = client.prepare_typed(query, &[Type::TEXT]).await?;
    let rows = client.query(&statement, &[&table_name.as_str()]).await?;
    rows.iter().map(scan).collect()
}
