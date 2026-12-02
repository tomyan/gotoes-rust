//! The notification sent after a committed append. Go: `notifyCommitted`
//! (`notification_channel.go`).

use tokio_postgres::types::Type;

use super::Appender;
use crate::notification::NOTIFY_SQL;
use crate::table_name::notification_channel;

/// A notification that failed after its append committed: what Go's Warn
/// log names. Go logs it and the append's result stands; here it is
/// returned with the result, and slice E2c logs it.
#[derive(Debug)]
pub(crate) struct NotifyFailure {
    /// The store's table.
    pub(crate) table: String,
    /// The channel the notification was sent on.
    pub(crate) channel: String,
    /// The batch's highest sequence, the notification's payload.
    pub(crate) sequence: i64,
    /// The number of events in the batch.
    pub(crate) batch_size: usize,
    /// Why `pg_notify` failed.
    pub(crate) error: tokio_postgres::Error,
}

impl Appender<'_> {
    /// Sends one notification on the table's channel carrying the highest
    /// of `seqs`, after the append that stored them has committed, as its
    /// own statement: a batch of ten sends one. Nothing is sent for no
    /// sequences. The statement and its two text parameters are those of
    /// [`notify_statement`](crate::notification::notify_statement). A
    /// failure does not fail the append. Go: `notifyCommitted`.
    pub(crate) async fn notify_committed(&self, seqs: &[i64]) -> Option<NotifyFailure> {
        let sequence = seqs.iter().copied().max()?;
        let channel = notification_channel(self.table);
        let payload = sequence.to_string();
        let error = self
            .client
            .execute_typed(
                NOTIFY_SQL,
                &[(&channel, Type::TEXT), (&payload, Type::TEXT)],
            )
            .await
            .err()?;
        Some(NotifyFailure {
            table: self.table.to_owned(),
            channel: channel.to_owned(),
            sequence,
            batch_size: seqs.len(),
            error,
        })
    }
}
