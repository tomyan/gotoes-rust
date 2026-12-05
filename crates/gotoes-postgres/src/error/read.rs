//! The public form of a read's failure other than a refusal the crate's
//! `Error` names. Go returns these as untyped errors made with
//! `fmt.Errorf`, which a caller can only print or unwrap.

use std::error::Error as StdError;
use std::fmt;
use std::sync::Arc;

use gotoes::{Seq, StoreError, StoreErrorKind};

use crate::append::AppendError as AppendFailure;
use crate::driver_error::cause_text;
use crate::gap_fill::GapFillError;
use crate::persisted_watermark::{CheckpointError, WatermarkLoadError};

/// A read that failed: a statement, a connection the source did not give,
/// the persisted watermark's load or checkpoint, a gap fill, a row that
/// does not read as an event, or a wait that passed its deadline.
/// `Display` gives Go's text; `source()` is the error Go's `%w` wraps.
///
/// # Examples
///
/// ```
/// use gotoes::{StoreError, StoreErrorKind};
/// use gotoes_postgres::ReadError;
///
/// fn kind_of(error: &ReadError) -> StoreErrorKind {
///     error.kind()
/// }
/// # let _ = kind_of;
/// ```
#[derive(Debug, Clone)]
pub struct ReadError(Arc<Failure>);

/// What failed, with the text Go writes before the cause.
#[derive(Debug)]
pub(crate) enum Failure {
    /// A statement failed; `context` is Go's text before the cause, empty
    /// where Go returns the driver's error as it is.
    Statement {
        context: String,
        source: tokio_postgres::Error,
    },
    /// A row did not read as what the read expected. Go: the `Scan` error.
    Scan {
        context: String,
        source: Box<dyn StdError + Send + Sync>,
    },
    /// The source gave no connection.
    Connection {
        source: Box<dyn StdError + Send + Sync>,
    },
    /// A gap fill failed.
    Fill(GapFillError),
    /// The persisted watermark did not load.
    WatermarkLoad(WatermarkLoadError),
    /// A checkpoint failed other than by a refused write.
    Checkpoint(CheckpointError),
    /// The identity sequence's name did not read.
    Catalogue(AppendFailure),
    /// `wait_for_sequence` passed its deadline.
    Timeout { seq: Seq },
    /// The snapshot of a snapshot append did not read.
    Snapshot(Box<crate::Error>),
}

impl ReadError {
    /// The error for `failure`.
    pub(crate) fn new(failure: Failure) -> Self {
        Self(Arc::new(failure))
    }

    /// A failed statement, written `context: cause`, or the cause alone
    /// when `context` is empty.
    pub(crate) fn statement(context: impl Into<String>, source: tokio_postgres::Error) -> Self {
        Self::new(Failure::Statement {
            context: context.into(),
            source,
        })
    }

    /// A row that did not read, written `context: cause`, or the cause
    /// alone when `context` is empty.
    pub(crate) fn scan(
        context: impl Into<String>,
        source: Box<dyn StdError + Send + Sync>,
    ) -> Self {
        Self::new(Failure::Scan {
            context: context.into(),
            source,
        })
    }

    /// A connection the source did not give.
    pub(crate) fn connection(source: impl StdError + Send + Sync + 'static) -> Self {
        Self::new(Failure::Connection {
            source: Box::new(source),
        })
    }
}

/// `context: cause`, or `cause` alone when `context` is empty.
fn with_context(formatter: &mut fmt::Formatter<'_>, context: &str, cause: &str) -> fmt::Result {
    if context.is_empty() {
        formatter.write_str(cause)
    } else {
        write!(formatter, "{context}: {cause}")
    }
}

impl fmt::Display for ReadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &*self.0 {
            Failure::Statement { context, source } => {
                with_context(formatter, context, &cause_text(source))
            }
            Failure::Scan { context, source } => {
                with_context(formatter, context, &source.to_string())
            }
            Failure::Connection { source } => write!(formatter, "take a connection: {source}"),
            Failure::Fill(error) => fmt::Display::fmt(error, formatter),
            Failure::WatermarkLoad(error) => fmt::Display::fmt(error, formatter),
            Failure::Checkpoint(error) => fmt::Display::fmt(error, formatter),
            Failure::Catalogue(error) => fmt::Display::fmt(error, formatter),
            Failure::Timeout { seq } => write!(
                formatter,
                "timeout waiting for sequence {seq} to become visible on primary"
            ),
            Failure::Snapshot(error) => write!(formatter, "read snapshot events: {error}"),
        }
    }
}

impl StdError for ReadError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match &*self.0 {
            Failure::Statement { source, .. } => Some(source),
            Failure::Scan { source, .. } | Failure::Connection { source } => Some(&**source),
            // Written as they are, so their source is their own.
            Failure::Fill(error) => error.source(),
            Failure::WatermarkLoad(error) => error.source(),
            Failure::Checkpoint(error) => error.source(),
            Failure::Catalogue(error) => error.source(),
            Failure::Snapshot(error) => Some(&**error),
            Failure::Timeout { .. } => None,
        }
    }
}

impl StoreError for ReadError {
    /// `Other`, but for a snapshot's read, whose kind is the read's
    /// error's, as Go's `errors.Is` sees through its `%w`.
    fn kind(&self) -> StoreErrorKind {
        match &*self.0 {
            Failure::Snapshot(error) => error.kind(),
            _ => StoreErrorKind::Other,
        }
    }
}
