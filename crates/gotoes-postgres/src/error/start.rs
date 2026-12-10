//! Why a store did not start. Go: the errors `Store.Start` returns
//! (`lifecycle.go`, `schema_check.go`, `shared_reader.go`) at commit
//! d9c89c7, which are untyped.

use std::fmt;

use gotoes::{StoreError, StoreErrorKind};

use super::primary::PRIMARY;
use crate::{ReadError, TableName};

/// Why [`PostgresStore::start`](crate::PostgresStore::start) refused or
/// failed. On any of these the store is not started, and nothing the
/// start began is left running.
///
/// # Examples
///
/// ```
/// use gotoes_postgres::StartError;
///
/// fn advice(error: &StartError) -> &'static str {
///     match error {
///         StartError::TableMissing { .. } | StartError::TableDiffers { .. } => {
///             "run apply_schema on the quotes table, then start again"
///         }
///         StartError::AlreadyStarted => "the store is serving live quotes already",
///         _ => "see the error",
///     }
/// }
/// # let _ = advice;
/// ```
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum StartError {
    /// The store has been started already. Go: `store already started`.
    AlreadyStarted,
    /// The store has been closed, and a closed store cannot be started.
    Closed,
    /// `start` was not called on a Tokio runtime, which the shared reader
    /// runs on. Go has no such refusal.
    NoRuntime,
    /// The table does not exist. Go: `checkSchema`'s first refusal.
    TableMissing {
        /// The table.
        table_name: TableName,
    },
    /// The table differs from what `apply_schema` makes. Go:
    /// `checkSchema`'s second refusal.
    TableDiffers {
        /// The table.
        table_name: TableName,
        /// What differs, one sentence each, as Go writes them.
        differences: Vec<String>,
    },
    /// The schema check could not be made: a catalogue query failed, the
    /// source gave no connection, or no reply came within 10 s.
    Check {
        /// The table.
        table_name: TableName,
        /// What failed.
        source: ReadError,
    },
    /// The server could not be asked whether it is in recovery or the
    /// connection read-only. Go: `readServerRole`'s error.
    ServerRole {
        /// The table.
        table_name: TableName,
        /// What failed.
        source: ReadError,
    },
    /// A step of the shared reader's start failed.
    Reader {
        /// The table.
        table_name: TableName,
        /// The step.
        step: StartStep,
        /// What failed.
        source: ReadError,
    },
}

/// A step of the shared reader's start, as [`StartError::Reader`] names
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum StartStep {
    /// Loading the persisted watermark the reader starts from.
    LoadWatermark,
    /// Proving that every sequence up to the newest has a row, filling
    /// those that do not.
    Prove,
    /// Filling the buffer with the newest rows.
    Prefill,
}

impl fmt::Display for StartStep {
    /// Go's text for the step, without the table.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::LoadWatermark => "load the persisted watermark",
            Self::Prove => "prove contiguity",
            Self::Prefill => "prefill the buffer",
        })
    }
}

/// Go's prefix of an error of an endpoint's check (`endpointError`), which
/// the endpoint's name follows.
const ON_ENDPOINT: &str = "postgresstore: on endpoint";

impl fmt::Display for StartError {
    /// Go's texts.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyStarted => formatter.write_str("postgresstore: store already started"),
            Self::Closed => {
                formatter.write_str("postgresstore: store closed; a closed store cannot be started")
            }
            Self::NoRuntime => formatter.write_str(
                "postgresstore: start needs a Tokio runtime to run the shared reader on",
            ),
            Self::TableMissing { table_name } => write!(
                formatter,
                "{ON_ENDPOINT} {PRIMARY}: table {table_name} does not exist; run ApplySchema"
            ),
            Self::TableDiffers {
                table_name,
                differences,
            } => write!(
                formatter,
                "{ON_ENDPOINT} {PRIMARY}: table {table_name} does not match the schema ApplySchema produces \
                 (run ApplySchema): {}",
                differences.join("; ")
            ),
            Self::Check { source, .. } => write!(formatter, "{ON_ENDPOINT} {PRIMARY}: {source}"),
            Self::ServerRole { table_name, source } => write!(
                formatter,
                "postgresstore: ask whether the server of {table_name} on endpoint {PRIMARY} is in recovery or read-only: {source}"
            ),
            Self::Reader {
                table_name,
                step,
                source,
            } => write_reader(formatter, table_name, *step, source),
        }
    }
}

/// Go's text of a failed step of the shared reader's start.
fn write_reader(
    formatter: &mut fmt::Formatter<'_>,
    table_name: &TableName,
    step: StartStep,
    source: &ReadError,
) -> fmt::Result {
    write!(
        formatter,
        "postgresstore: start the shared reader on {table_name}: "
    )?;
    match step {
        StartStep::LoadWatermark => write!(formatter, "{source}"),
        StartStep::Prove | StartStep::Prefill => write_step(formatter, step, table_name, source),
    }
}

/// Go's text of a failed step of a reader's start, after any prefix: the
/// step, the table and the failure.
pub(super) fn write_step(
    formatter: &mut fmt::Formatter<'_>,
    step: StartStep,
    table_name: &TableName,
    source: &ReadError,
) -> fmt::Result {
    write!(formatter, "{step} of {table_name}: {source}")
}

impl std::error::Error for StartError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Check { source, .. }
            | Self::ServerRole { source, .. }
            | Self::Reader { source, .. } => Some(source),
            Self::AlreadyStarted
            | Self::Closed
            | Self::NoRuntime
            | Self::TableMissing { .. }
            | Self::TableDiffers { .. } => None,
        }
    }
}

impl StoreError for StartError {
    /// `Other`: no kind of the store traits is about a start.
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}
