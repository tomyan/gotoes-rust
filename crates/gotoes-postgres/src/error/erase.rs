//! The public form of an erasure's failure. Go returns these as untyped
//! errors made with `fmt.Errorf`, which a caller can only print or unwrap.

use std::error::Error as StdError;
use std::fmt;
use std::sync::Arc;

use gotoes::{StoreError, StoreErrorKind};

use crate::driver_error::cause_text;
use crate::erasure::expired::BatchSizeBelowOne;
use crate::persisted_watermark::WatermarkLoadError;

/// An erasure that failed: of one aggregate's events
/// ([`EraserStore::erase_aggregate_events`](gotoes::EraserStore::erase_aggregate_events)),
/// or a run of the store's time-based erasure, which the reader failure
/// handler is given. `Display` gives Go's text, such as
/// `erase aggregate events: <cause>`; `source()` is the error Go's `%w`
/// wraps. Its kind is [`StoreErrorKind::Other`].
///
/// # Examples
///
/// ```
/// use gotoes::{StoreError, StoreErrorKind};
/// use gotoes_postgres::EraseError;
///
/// fn kind_of(error: &EraseError) -> StoreErrorKind {
///     error.kind()
/// }
/// # let _ = kind_of;
/// ```
#[derive(Debug, Clone)]
pub struct EraseError(Arc<EraseFailure>);

/// What failed.
#[derive(Debug)]
pub(crate) enum EraseFailure {
    /// A statement failed; `context` is Go's text before the cause.
    Statement {
        context: &'static str,
        source: tokio_postgres::Error,
    },
    /// The source gave no connection to the call `context` names.
    Connection {
        context: &'static str,
        source: Box<dyn StdError + Send + Sync>,
    },
    /// The persisted watermark did not load: written after `context`, or
    /// as it is when there is none, as Go returns it unwrapped.
    Watermark {
        context: Option<&'static str>,
        source: WatermarkLoadError,
    },
    /// A batch size below 1.
    BatchSize(BatchSizeBelowOne),
    /// The server returned a deleted sequence below 1.
    Sequence { context: &'static str, seq: i64 },
    /// The task that ran the commit ended before the commit returned.
    TaskEnded,
    /// The commit's reply did not come within the deadline.
    NoCommitReply { deadline: std::time::Duration },
    /// The expired erasure, refused while the primary is down.
    PrimaryDown(crate::PrimaryUnavailable),
}

impl EraseError {
    /// The error for `failure`.
    pub(crate) fn new(failure: EraseFailure) -> Self {
        Self(Arc::new(failure))
    }

    /// A failed statement, written `context: cause`.
    pub(crate) fn statement(context: &'static str, source: tokio_postgres::Error) -> Self {
        Self::new(EraseFailure::Statement { context, source })
    }

    /// A connection the source did not give, written `context: cause`.
    pub(crate) fn connection(
        context: &'static str,
        source: impl StdError + Send + Sync + 'static,
    ) -> Self {
        Self::new(EraseFailure::Connection {
            context,
            source: Box::new(source),
        })
    }
}

impl fmt::Display for EraseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &*self.0 {
            EraseFailure::Statement { context, source } => {
                write!(formatter, "{context}: {}", cause_text(source))
            }
            EraseFailure::Connection { context, source } => {
                write!(formatter, "{context}: {source}")
            }
            EraseFailure::Watermark {
                context: Some(context),
                source,
            } => write!(formatter, "{context}: {source}"),
            EraseFailure::Watermark {
                context: None,
                source,
            } => fmt::Display::fmt(source, formatter),
            EraseFailure::BatchSize(refusal) => fmt::Display::fmt(refusal, formatter),
            EraseFailure::Sequence { context, seq } => {
                write!(formatter, "{context}: the server returned sequence {seq}")
            }
            EraseFailure::NoCommitReply { deadline } => write!(
                formatter,
                "commit erase transaction: no reply within {}s",
                deadline.as_secs()
            ),
            EraseFailure::PrimaryDown(refused) => fmt::Display::fmt(refused, formatter),
            EraseFailure::TaskEnded => formatter.write_str(
                "commit erase transaction: the erasure's task ended before its commit returned",
            ),
        }
    }
}

impl StdError for EraseError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match &*self.0 {
            EraseFailure::Statement { source, .. } => Some(source),
            EraseFailure::Connection { source, .. } => Some(&**source),
            EraseFailure::Watermark {
                context: Some(_),
                source,
            } => Some(source),
            // Written as it is, so its source is its own.
            EraseFailure::Watermark {
                context: None,
                source,
            } => source.source(),
            // Written as it is, so its source is its own.
            EraseFailure::PrimaryDown(refused) => refused.source(),
            EraseFailure::BatchSize(_)
            | EraseFailure::Sequence { .. }
            | EraseFailure::TaskEnded
            | EraseFailure::NoCommitReply { .. } => None,
        }
    }
}

impl StoreError for EraseError {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}

#[cfg(test)]
mod tests;
