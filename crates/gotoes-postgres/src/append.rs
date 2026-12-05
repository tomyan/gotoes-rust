//! The one-statement append: a batch is appended by one autocommit
//! statement, so no transaction holds an identity value between insert and
//! commit (Go's `docs/design/event-storage.md`, section "Stream ordering
//! invariant"). Ported from Go's `postgresstore` at commit d9c89c7:
//! `appendBatch` (`append.go`), `appendBatchStatement`,
//! `runAppendStatement`, `prepareBatch` and `readAppendResult`
//! (`append_statement.go`), `sequenceTaken` and the two catalogue reads
//! (`sequence_taken.go`), and `notifyCommitted` (`notification_channel.go`).
//!
//! Slice E2a has no public item (`MAPPING.md`, Area E, "Append (slice
//! E2a)"). The append runs over one `tokio_postgres::Client`. Slice E2b's
//! store gives it a connection from its source and sends the append
//! statement prepared, through the store's statement cache ([`Cached`]):
//! a named statement, which the connection keeps while its shape is
//! cached. The clock and the Warn log of a failed notification come with
//! slice E2c.
//!
//! Every other statement the append runs is the unnamed statement, as in
//! lib/pq, and so is the append statement when it is sent [`Unprepared`],
//! so those leave the connection with no prepared statement whatever
//! happens to the future. A future dropped while the cached statement is
//! being prepared leaves that named statement on the connection (`TIDY.md`,
//! "2026-12-05, slice E2b", item 2). Here its parse, bind, execute and sync go to the server
//! in one message; lib/pq sends the parse, waits for its reply, and only
//! then sends the bind and execute. Dropping the future of
//! [`Appender::append_batch`] stops it at its next `await`; the statement
//! sent before that await runs to its end on the server whether or not
//! anyone waits for its answer. An append whose caller saw no answer may
//! be stored, and an identical append made again reports it as a
//! duplicate with its sequence (`PLAN.md`, section 4, "Dropped futures").
//! This differs from Go: a Go call whose context ends while the parse
//! waits, or while the statement runs, is cancelled by lib/pq's cancel
//! request (SQLSTATE 57014) and stores nothing. The store settles this
//! with `withContextError` in slice E2c (`MAPPING.md`, and `PLAN.md`
//! section 8); `TIDY.md`, 2026-12-02, slice E2a, item 10.

mod catalogue;
mod error;
mod failure;
mod notify;
mod parameters;
mod prepared;
mod result;
mod sending;

#[cfg(test)]
mod tests;

use gotoes::PreparedEvent;
use time::OffsetDateTime;
use tokio_postgres::Client;

pub(crate) use catalogue::AppendCatalogue;
pub(crate) use error::{AppendError, Duplicate, PrimaryKeyReadError};
pub(crate) use failure::sequence_taken;
pub(crate) use notify::NotifyFailure;
pub(crate) use prepared::{PrepareRefusal, prepare_batch};
pub(crate) use result::JsonbText;
pub(crate) use sending::{Cached, SendStatement, StatementFailure, Unprepared};

use crate::TableName;
use crate::append_statement_sql::append_statement_text;
use prepared::PreparedBatchEvent;
use result::{ResultRow, read_append_result};

/// How many times a batch is appended before a gap marker taking its
/// sequence fails it. Go: `maxSequenceAttempts`, which Go says is chosen,
/// not measured: five consecutive collisions mean something other than the
/// race the retry exists for is inserting rows at sequences.
pub(crate) const MAX_SEQUENCE_ATTEMPTS: usize = 5;

/// What the append runs on: a client, the table, the names read from its
/// catalogue, and the way the append statement is sent. In Go these are
/// fields of the `Store`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Appender<'a, R = Unprepared> {
    /// The connection the statements run on. Go uses the write endpoint's
    /// pool.
    pub(crate) client: &'a Client,
    /// The names read from the catalogue, kept across appends.
    pub(crate) catalogue: &'a AppendCatalogue,
    /// The table.
    pub(crate) table_name: &'a TableName,
    /// How the append statement is sent: [`Unprepared`], or [`Cached`]
    /// through the store's statement cache.
    pub(crate) statements: R,
}

/// A committed append: the sequences in batch order, and the notification
/// that failed after it committed, if one did.
#[derive(Debug)]
pub(crate) struct Appended {
    /// The sequences of the batch's events, in batch order.
    pub(crate) seqs: Vec<i64>,
    /// The notification's failure; the append stands.
    pub(crate) notify_failure: Option<NotifyFailure>,
}

impl<R: SendStatement> Appender<'_, R> {
    /// Appends `batch` in one statement, and runs the statement again, at
    /// most [`MAX_SEQUENCE_ATTEMPTS`] times in all, while a gap marker takes
    /// one of its sequences first. `now` gives the creation time and is
    /// read once for each attempt, where Go reads `time.Now()`. Go:
    /// `appendBatch`.
    pub(crate) async fn append_batch(
        &self,
        batch: &[PreparedEvent],
        now: &(dyn Fn() -> OffsetDateTime + Sync),
    ) -> Result<Appended, AppendError> {
        let mut lost = Vec::new();
        for _ in 0..MAX_SEQUENCE_ATTEMPTS {
            match self.append_batch_statement(batch, now).await {
                Err(AppendError::SequenceTaken { detail }) => lost.push(detail),
                outcome => return outcome,
            }
        }
        Err(AppendError::SequenceTakenOnEveryAttempt { lost })
    }

    /// One attempt, and the notification after it commits: a gap marker
    /// that takes one of its sequences is [`AppendError::SequenceTaken`].
    /// Go: `appendBatchStatement`.
    pub(crate) async fn append_batch_statement(
        &self,
        batch: &[PreparedEvent],
        now: &(dyn Fn() -> OffsetDateTime + Sync),
    ) -> Result<Appended, AppendError> {
        let seqs = self.run_append_statement(batch, now).await?;
        let notify_failure = self.notify_committed(&seqs).await;
        Ok(Appended {
            seqs,
            notify_failure,
        })
    }

    /// One attempt without the notification. An empty batch runs nothing.
    /// Go: `runAppendStatement`.
    async fn run_append_statement(
        &self,
        batch: &[PreparedEvent],
        now: &(dyn Fn() -> OffsetDateTime + Sync),
    ) -> Result<Vec<i64>, AppendError> {
        if batch.is_empty() {
            return Ok(Vec::new());
        }
        let prepared = match prepare_batch(batch) {
            Ok(prepared) => prepared,
            Err(PrepareRefusal::Error(error)) => return Err(error),
            Err(PrepareRefusal::Repeated(repeated)) => {
                return Err(self.in_batch_duplicate_error(&repeated).await);
            }
        };
        let sequence_name = self
            .catalogue
            .identity_sequence_name(self.client, self.table_name)
            .await?;
        let rows = match self
            .query_append_statement(&prepared, &sequence_name, now())
            .await
        {
            Ok(rows) => rows,
            Err(StatementFailure::Prepare(source)) => {
                return Err(AppendError::Driver {
                    step: error::DriverStep::PrepareStatement,
                    source,
                });
            }
            Err(StatementFailure::Run(statement)) => {
                return Err(self.statement_failure(&prepared, statement).await);
            }
        };
        let rows = rows
            .iter()
            .map(ResultRow::scan)
            .collect::<Result<Vec<_>, _>>()?;
        read_append_result(&rows, &prepared)
    }

    /// Builds the statement for the batch's shape and sends it as
    /// `statements` sends it, every parameter declared `text`
    /// (`parameters`). Go: `queryAppendStatement`.
    async fn query_append_statement(
        &self,
        prepared: &[PreparedBatchEvent<'_>],
        sequence_name: &str,
        created: OffsetDateTime,
    ) -> Result<Vec<tokio_postgres::Row>, StatementFailure> {
        let references: Vec<Vec<usize>> = prepared
            .iter()
            .map(|batch_event| {
                let markers = &batch_event.event.markers;
                markers.iter().map(|marker| marker.batch_index).collect()
            })
            .collect();
        let text = append_statement_text(self.table_name, sequence_name, &references);
        let values = parameters::parameter_values(&text.parameters, prepared, created);
        self.statements.query(self.client, &text.sql, &values).await
    }
}
