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
pub struct ReadError(Arc<ReadFailure>);

/// What failed, with the text Go writes before the cause.
#[derive(Debug)]
pub(crate) enum ReadFailure {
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
    /// The source gave no connection; `context` is the text of the call
    /// that needed it, as Go's `database/sql` takes a connection inside
    /// each statement and its failure is in that statement's text.
    Connection {
        context: String,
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
    /// No reply came within the deadline of a check at start. Go:
    /// `errNoReply`.
    NoReply { deadline: std::time::Duration },
    /// The shared reader stopped on this failure, at this watermark (0 for
    /// none). Go: the failure `sharedReader.fail` keeps.
    ReaderStopped {
        table_name: crate::TableName,
        watermark: i64,
        source: ReadError,
    },
    /// The snapshot of a snapshot append did not read.
    Snapshot(Box<crate::Error>),
    /// The persisted watermark that bounds a live stream opened while the
    /// reader is starting did not load.
    OpenBound(WatermarkLoadError),
}

impl ReadError {
    /// The error for `failure`.
    pub(crate) fn new(failure: ReadFailure) -> Self {
        Self(Arc::new(failure))
    }

    /// A failed statement, written `context: cause`, or the cause alone
    /// when `context` is empty.
    pub(crate) fn statement(context: impl Into<String>, source: tokio_postgres::Error) -> Self {
        Self::new(ReadFailure::Statement {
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
        Self::new(ReadFailure::Scan {
            context: context.into(),
            source,
        })
    }

    /// A connection the source did not give to the call `context` names.
    pub(crate) fn connection(
        context: impl Into<String>,
        source: impl StdError + Send + Sync + 'static,
    ) -> Self {
        Self::new(ReadFailure::Connection {
            context: context.into(),
            source: Box::new(source),
        })
    }
}

/// `error`'s text followed by each cause in its chain, separated by `: `,
/// as Go's wrapped errors read.
fn chain_text(error: &(dyn StdError + 'static)) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(next) = cause {
        text.push_str(": ");
        text.push_str(&next.to_string());
        cause = next.source();
    }
    text
}

/// The text of a source's failure to give a connection: the server's
/// message when the server refused it, as Go's `database/sql` returns
/// lib/pq's error; otherwise the source's own text.
fn connection_text(source: &(dyn StdError + 'static)) -> String {
    let mut cause = Some(source);
    while let Some(next) = cause {
        if let Some(driver) = next.downcast_ref::<tokio_postgres::Error>()
            && driver.as_db_error().is_some()
        {
            return cause_text(driver);
        }
        cause = next.source();
    }
    source.to_string()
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
            ReadFailure::Statement { context, source } => {
                with_context(formatter, context, &cause_text(source))
            }
            // A driver's error leaves its cause out of its text.
            ReadFailure::Scan { context, source } => {
                with_context(formatter, context, &chain_text(&**source))
            }
            // A source's error writes its cause itself, as deadpool's does,
            // but a server's refusal is written as lib/pq writes it.
            ReadFailure::Connection { context, source } => {
                with_context(formatter, context, &connection_text(&**source))
            }
            ReadFailure::Fill(error) => fmt::Display::fmt(error, formatter),
            ReadFailure::WatermarkLoad(error) => fmt::Display::fmt(error, formatter),
            ReadFailure::Checkpoint(error) => fmt::Display::fmt(error, formatter),
            ReadFailure::Catalogue(error) => fmt::Display::fmt(error, formatter),
            ReadFailure::Timeout { seq } => write!(
                formatter,
                "timeout waiting for sequence {seq} to become visible on primary"
            ),
            ReadFailure::Snapshot(error) => write!(formatter, "read snapshot events: {error}"),
            ReadFailure::OpenBound(error) => write!(
                formatter,
                "read the persisted watermark of {} for a live stream opened while the reader is starting: {error}",
                crate::endpoint::PRIMARY
            ),
            ReadFailure::NoReply { deadline } => {
                write!(formatter, "no reply within {}s", deadline.as_secs())
            }
            ReadFailure::ReaderStopped {
                table_name,
                watermark,
                source,
            } => write!(
                formatter,
                "postgresstore: the shared reader on {table_name} stopped at sequence {watermark}: {source}"
            ),
        }
    }
}

impl StdError for ReadError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match &*self.0 {
            ReadFailure::Statement { source, .. } => Some(source),
            ReadFailure::Scan { source, .. } | ReadFailure::Connection { source, .. } => {
                Some(&**source)
            }
            // Written as they are, so their source is their own.
            ReadFailure::Fill(error) => error.source(),
            ReadFailure::WatermarkLoad(error) => error.source(),
            ReadFailure::Checkpoint(error) => error.source(),
            ReadFailure::Catalogue(error) => error.source(),
            ReadFailure::Snapshot(error) => Some(&**error),
            ReadFailure::OpenBound(error) => Some(error),
            ReadFailure::Timeout { .. } | ReadFailure::NoReply { .. } => None,
            ReadFailure::ReaderStopped { source, .. } => Some(source),
        }
    }
}

impl StoreError for ReadError {
    /// `WaitTimeout` for `wait_for_sequence`'s own deadline, so that a
    /// server answers it as it answers its own time limit (founder
    /// decisions 55 and 66); `Other` for every other failure: a
    /// snapshot's read, whose error Go wraps with `%w`, fails only with
    /// errors of that kind, since it reads historically.
    fn kind(&self) -> StoreErrorKind {
        match &*self.0 {
            ReadFailure::Timeout { .. } => StoreErrorKind::WaitTimeout,
            _ => StoreErrorKind::Other,
        }
    }
}

impl ReadError {
    /// Whether the failure is a stored checkpoint that does not read,
    /// which the reader cannot pass. Go: `malformedCheckpointError`.
    pub(crate) fn is_malformed_checkpoint(&self) -> bool {
        matches!(
            &*self.0,
            ReadFailure::WatermarkLoad(WatermarkLoadError::Malformed(_))
                | ReadFailure::Checkpoint(CheckpointError::Load(WatermarkLoadError::Malformed(_)))
        )
    }

    /// Whether no reply came within the deadline of a check. Go:
    /// `errNoReply`.
    pub(crate) fn is_no_reply(&self) -> bool {
        matches!(&*self.0, ReadFailure::NoReply { .. })
    }

    /// The step of an advance this failure came from: the fill for a gap
    /// fill whose statement or connection failed, which Go wraps in
    /// `gapFillError`, and for one with no random bits for its marker's id,
    /// where Go's `ulid.Make` panics (the port's choice); the read
    /// otherwise, a marker that did not encode among them, which Go returns
    /// unwrapped. Go: `readerStep`.
    pub(crate) fn reader_step(&self) -> crate::ReaderStep {
        match &*self.0 {
            ReadFailure::Fill(
                GapFillError::Statement { .. }
                | GapFillError::Connection { .. }
                | GapFillError::Random { .. },
            ) => crate::ReaderStep::Fill,
            _ => crate::ReaderStep::Read,
        }
    }
}
