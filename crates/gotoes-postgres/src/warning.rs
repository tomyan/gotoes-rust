//! What the store reports and does not return: the warnings Go logs with
//! `slog.Warn`. Founder decision 3: no logging facade; an optional
//! callback given a typed record, and the record dropped when there is
//! none.

use std::fmt;
use std::sync::Arc;

use gotoes::Seq;

use crate::TableName;
use crate::driver_error::cause_text;

mod listen;

pub use listen::{ListenFailure, ListenStage};

#[cfg(test)]
mod tests;

/// A warning from the store: something went wrong that did not fail the
/// call that met it. The store hands each to the handler set with
/// [`PostgresStore::with_warning_handler`](crate::PostgresStore::with_warning_handler).
///
/// # Examples
///
/// ```
/// use gotoes_postgres::Warning;
///
/// fn report(warning: Warning) {
///     match warning {
///         Warning::NotifyFailed(failure) => {
///             eprintln!("quotes up to {} wait for the next poll: {failure}", failure.seq);
///         }
///         other => eprintln!("{other}"),
///     }
/// }
/// # let _ = report;
/// ```
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Warning {
    /// An append committed and its notification failed. Go:
    /// `notifyCommitted`'s `slog.Warn`.
    NotifyFailed(NotifyFailure),
    /// A historical read's gap fill was refused as a write; the read
    /// waits at the sequence and tries again. Handed on once per read.
    /// Go: `warnFillRefusedOnce`'s `slog.Warn`.
    FillRefused(FillRefusal),
    /// A checkpoint a historical read would have recorded was refused as
    /// a write; reads go on without it. Handed on once per store, and only
    /// by a store not started, or closed: a started store reports the
    /// refusal in its health (`writes_refused`) instead. Go:
    /// `warnCheckpointRefusedOnce`'s `slog.Warn`.
    CheckpointRefused(CheckpointRefusal),
    /// The store's `LISTEN` connection could not be opened, was lost, or
    /// could not be opened again; live streams go on reading at the
    /// reader's 100 ms poll. Go: the listener's `slog.Warn` calls.
    ListenFailed(ListenFailure),
}

impl fmt::Display for Warning {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotifyFailed(failure) => fmt::Display::fmt(failure, formatter),
            Self::FillRefused(refused) => fmt::Display::fmt(refused, formatter),
            Self::CheckpointRefused(refused) => fmt::Display::fmt(refused, formatter),
            Self::ListenFailed(failure) => fmt::Display::fmt(failure, formatter),
        }
    }
}

/// An append that committed and whose notification failed: what Go's
/// warning names. Listeners see the appended events on their next poll.
/// The append's result stands.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct NotifyFailure {
    /// The store's events table.
    pub table: TableName,
    /// The channel the notification was sent on.
    pub channel: String,
    /// The batch's highest sequence, the notification's payload.
    pub seq: Seq,
    /// The number of events in the batch.
    pub batch_size: usize,
    /// Why the notification failed.
    pub error: Arc<tokio_postgres::Error>,
}

impl fmt::Display for NotifyFailure {
    /// Go's message, then its attributes, then the error as `lib/pq`
    /// writes it.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "append committed but its notification failed; listeners will see it on their next poll: table {}, channel {}, sequence {}, batch size {}: {}",
            self.table,
            self.channel,
            self.seq,
            self.batch_size,
            cause_text(&self.error)
        )
    }
}

/// A gap fill the server refused as a write (a read-only connection, or a
/// role without INSERT), met by a historical read: what Go's warning
/// names.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct FillRefusal {
    /// The store's events table.
    pub table: TableName,
    /// The missing sequence the read waits at.
    pub seq: Seq,
    /// The server's refusal.
    pub error: Arc<tokio_postgres::Error>,
}

impl fmt::Display for FillRefusal {
    /// Go's message, then its attributes, then the error as `lib/pq`
    /// writes it.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "postgresstore: a historical read's gap fill was refused (a read-only connection, or a role without INSERT); the read waits at the sequence, looking again and retrying the fill every 100 ms, until the sequence has a row, a watermark checkpoint at or above it has been recorded, or the read's context ends: table {}, sequence {}: {}",
            self.table,
            self.seq,
            cause_text(&self.error)
        )
    }
}

/// A watermark checkpoint the server refused as a write, met by a
/// historical read: what Go's warning names.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct CheckpointRefusal {
    /// The store's events table.
    pub table: TableName,
    /// The watermark the checkpoint would have recorded.
    pub watermark: Seq,
    /// The server's refusal.
    pub error: Arc<tokio_postgres::Error>,
}

impl fmt::Display for CheckpointRefusal {
    /// Go's message, then its attributes, then the error as `lib/pq`
    /// writes it.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "postgresstore: a watermark checkpoint was refused (a read-only connection, or a role without INSERT); historical reads go on without it, and the store tries again at each later advance of a historical read at which a checkpoint is due. Logged once per store: table {}, watermark {}: {}",
            self.table,
            self.watermark,
            cause_text(&self.error)
        )
    }
}

/// The callback the store hands its warnings to, if one is set.
#[derive(Clone, Default)]
pub(crate) struct WarningHandler(Option<Arc<dyn Fn(Warning) + Send + Sync>>);

impl WarningHandler {
    /// A handler that calls `handler`.
    pub(crate) fn new(handler: impl Fn(Warning) + Send + Sync + 'static) -> Self {
        Self(Some(Arc::new(handler)))
    }

    /// Hands `warning` to the callback, or drops it when none is set.
    pub(crate) fn warn(&self, warning: Warning) {
        if let Some(handler) = &self.0 {
            handler(warning);
        }
    }
}

impl fmt::Debug for WarningHandler {
    /// Whether a callback is set; a closure has nothing more to show.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(if self.0.is_some() { "set" } else { "none" })
    }
}
