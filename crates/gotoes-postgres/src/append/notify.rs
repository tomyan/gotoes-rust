//! The notification sent after a committed append. Go: `notifyCommitted`
//! (`notification_channel.go`).

use super::Appender;
use crate::TableName;
use crate::notification::notification_channel;
use crate::notification::{notified_sequence, notify_statement};

/// A notification that failed after its append committed: what Go's Warn
/// log names. Go logs it and the append's result stands; here it is
/// returned with the result, and slice E2c logs it.
#[derive(Debug)]
pub(crate) struct NotifyFailure {
    /// The store's table.
    pub(crate) table_name: TableName,
    /// The channel the notification was sent on.
    pub(crate) channel: String,
    /// The batch's highest sequence, the notification's payload.
    pub(crate) sequence: i64,
    /// The number of events in the batch.
    pub(crate) batch_size: usize,
    /// Why `pg_notify` failed.
    pub(crate) error: tokio_postgres::Error,
}

impl<R> Appender<'_, R> {
    /// Sends one notification on the table's channel carrying the highest
    /// of `seqs`, after the append that stored them has committed, as its
    /// own statement: a batch of ten sends one. Nothing is sent for no
    /// sequences. It sends [`notify_statement`]'s statement, its two
    /// parameters as text. A failure does not fail the append. Go:
    /// `notifyCommitted`.
    pub(crate) async fn notify_committed(&self, seqs: &[i64]) -> Option<NotifyFailure> {
        let statement = notify_statement(self.table_name, seqs)?;
        let error = statement.execute(self.client).await.err()?;
        Some(NotifyFailure {
            table_name: self.table_name.clone(),
            channel: notification_channel(self.table_name).to_owned(),
            sequence: notified_sequence(seqs)?,
            batch_size: seqs.len(),
            error,
        })
    }
}
