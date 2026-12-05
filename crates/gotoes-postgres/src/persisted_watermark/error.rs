//! The errors of the persisted watermark's load and of recording a
//! checkpoint, with Go's texts.

use std::error::Error;
use std::fmt;

use gotoes::Seq;

use crate::TableName;
use crate::append::{MAX_SEQUENCE_ATTEMPTS, PrimaryKeyReadError};
use crate::checkpoint::MalformedCheckpointError;
use crate::driver_error::cause_text;
use crate::system::EncodeError;

/// Why the persisted watermark could not be loaded. Go:
/// `loadPersistedWatermark`'s errors.
#[derive(Debug)]
pub(crate) enum WatermarkLoadError {
    /// The store's connection source gave no connection. Go's
    /// `database/sql` takes the connection inside the query, so its failure
    /// has the query's text: `load the persisted watermark: %w`.
    Connection {
        /// The source's error.
        source: Box<dyn Error + Send + Sync>,
    },
    /// The query failed. Go: `load the persisted watermark: %w`.
    Query(tokio_postgres::Error),
    /// The stored checkpoint with the highest id cannot be read. Go
    /// returns it unwrapped.
    Malformed(MalformedCheckpointError),
}

impl fmt::Display for WatermarkLoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Connection { source } => {
                write!(formatter, "load the persisted watermark: {source}")
            }
            Self::Query(source) => write!(
                formatter,
                "load the persisted watermark: {}",
                cause_text(source)
            ),
            Self::Malformed(malformed) => malformed.fmt(formatter),
        }
    }
}

impl Error for WatermarkLoadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Connection { source } => Some(&**source),
            Self::Query(source) => Some(source),
            Self::Malformed(malformed) => malformed.source(),
        }
    }
}

/// Why a checkpoint was not recorded. Go: `recordWatermarkIfDue`'s and
/// `recordWatermark`'s errors.
#[derive(Debug)]
pub(crate) enum CheckpointError {
    /// Loading the persisted watermark, to see whether a checkpoint is
    /// due, failed.
    Load(WatermarkLoadError),
    /// The store's connection source gave no connection for the insert.
    /// Go's `database/sql` takes the connection inside `ExecContext`, so its
    /// failure has the insert's text: `record watermark checkpoint %d: %w`.
    Connection {
        /// The watermark the checkpoint records.
        watermark: Seq,
        /// The source's error.
        source: Box<dyn Error + Send + Sync>,
    },
    /// The payload could not be encoded. Go:
    /// `encode watermark checkpoint %d: %w`.
    Encode(EncodeError),
    /// The insert failed with something other than a taken sequence. Go:
    /// `record watermark checkpoint %d: %w`, of the insert's error joined
    /// with the error of reading the primary key's name, if that failed.
    Insert {
        /// The watermark the checkpoint records.
        watermark: Seq,
        /// The insert's error. A refused write carries its SQLSTATE here.
        source: tokio_postgres::Error,
        /// The failure to tell whether the insert lost its sequence.
        classify: Option<ClassifyFailure>,
    },
    /// A gap marker took the insert's sequence on each attempt; each text
    /// names the sequence lost. Go:
    /// `record watermark checkpoint %d: a gap marker took its sequence on all %d attempts (%s)`.
    SequenceTakenOnEveryAttempt {
        /// The watermark the checkpoint records.
        watermark: Seq,
        /// What each attempt lost.
        lost: Vec<String>,
    },
}

/// Reading the primary key's name of `table_name` failed, so a unique
/// violation could not be told to be a taken sequence. Go: the error of
/// `primaryKeyName`, `read primary key name of %s: %w`.
#[derive(Debug)]
pub(crate) struct ClassifyFailure {
    /// The table.
    pub(crate) table_name: TableName,
    /// Why the read failed.
    pub(crate) cause: PrimaryKeyReadError,
}

impl fmt::Display for CheckpointError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Load(load) => load.fmt(formatter),
            Self::Connection { watermark, source } => {
                write!(
                    formatter,
                    "record watermark checkpoint {watermark}: {source}"
                )
            }
            Self::Encode(encode) => encode.fmt(formatter),
            Self::Insert {
                watermark,
                source,
                classify,
            } => {
                write!(
                    formatter,
                    "record watermark checkpoint {watermark}: {}",
                    cause_text(source)
                )?;
                // Go's `errors.Join` writes each error on a line of its own.
                match classify {
                    Some(failure) => write!(
                        formatter,
                        "\nread primary key name of {}: {}",
                        failure.table_name, failure.cause
                    ),
                    None => Ok(()),
                }
            }
            Self::SequenceTakenOnEveryAttempt { watermark, lost } => write!(
                formatter,
                "record watermark checkpoint {watermark}: a gap marker took its sequence on all {MAX_SEQUENCE_ATTEMPTS} attempts ({})",
                lost.join("; ")
            ),
        }
    }
}

impl Error for CheckpointError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            // `Display` writes these two as they are, so their sources are
            // theirs.
            Self::Load(load) => load.source(),
            Self::Encode(encode) => encode.source(),
            Self::Connection { source, .. } => Some(&**source),
            Self::Insert { source, .. } => Some(source),
            Self::SequenceTakenOnEveryAttempt { .. } => None,
        }
    }
}
