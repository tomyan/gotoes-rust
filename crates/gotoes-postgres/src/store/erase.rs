//! The store's erasure: the events of one aggregate, and the expired
//! events at or below the persisted watermark, each deleted and removed
//! from the store's buffer; and how long the oldest row due for erasure
//! has waited. Go: `EraseAggregateEvents`, `eraseAggregateEvents`,
//! `deleteReturningSequences` (`erase_aggregate.go`),
//! `EraseExpiredEvents`, `eraseExpiredRun`, `eraseExpiredInBatches`,
//! `erasureOverdue` (`erase_expired.go`) and `Store.dropErased`
//! (`buffer_erase.go`) at commit d9c89c7.

use std::sync::Arc;
use std::time::Duration;

use gotoes::{Clock, EraseScope, Seq};
use time::OffsetDateTime;
use tokio_postgres::Client;

use super::Store;
use super::cancel::CancelOnDrop;
use crate::bound_statement::BoundStatement;
use crate::erasure::aggregate::erase_aggregate_statement;
use crate::erasure::expired::{
    ERASURE_BATCH_SIZE, erase_expired_statement, erasure_overdue_statement,
};
use crate::erasure::expiry::erasable_before;
use crate::error::erase::EraseFailure;
use crate::error::primary::Purpose;
use crate::event_row::PgTimestamp;
use crate::send::query_typed;
use crate::{ConnectionSource, EraseError, ErasureOverdue};

/// Go's texts before the cause of each failure.
const START: &str = "start erase transaction";
const AGGREGATE: &str = "erase aggregate events";
const COMMIT: &str = "commit erase transaction";
const EXPIRED: &str = "failed to erase expired events";
const RUN: &str = "erase expired events";
const OVERDUE: &str = "read the oldest expiry due for erasure";

/// How long the commit task waits for the commit's reply. Go's
/// `listenerRequestDeadline`, 10 s, chosen, not measured, the deadline the
/// store gives a request that should answer at once; Go's `tx.Commit` has
/// none, but a task no caller can drop needs one.
const COMMIT_DEADLINE: Duration = crate::listener::REQUEST_DEADLINE;

/// Runs `statement`, a `DELETE ... RETURNING seq`, and returns the
/// sequences it deleted. Go: `deleteReturningSequences`.
async fn delete_returning(
    client: &Client,
    statement: &BoundStatement,
    context: &'static str,
) -> Result<Vec<Seq>, EraseError> {
    let rows = query_typed(client, &statement.sql, &statement.args())
        .await
        .map_err(|source| EraseError::statement(context, source))?;
    rows.iter()
        .map(|row| {
            let seq = row
                .try_get::<_, i64>(0)
                .map_err(|source| EraseError::statement(context, source))?;
            Seq::try_from(seq).map_err(|_| EraseError::new(EraseFailure::Sequence { context, seq }))
        })
        .collect()
}

/// Discards `connection` through its source, when this is its last
/// holder, so that it is not given out with a commit in flight.
fn discard<S: ConnectionSource>(connection: Arc<S::Connection>) {
    if let Ok(connection) = Arc::try_unwrap(connection) {
        S::discard(connection);
    }
}

/// The count of `seqs`, as the call returns it.
fn count(seqs: &[Seq]) -> u64 {
    u64::try_from(seqs.len()).unwrap_or(u64::MAX)
}

impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
    /// As [`EraserStore::erase_aggregate_events`](gotoes::EraserStore::erase_aggregate_events)
    /// on [`PostgresStore`](crate::PostgresStore). Until the `DELETE` has
    /// returned, the connection is held by a [`CancelOnDrop`], so that
    /// dropping the future sends a cancel request and closes the
    /// connection, which rolls the transaction back; the commit and the
    /// removal from the buffer then run on a task of their own, so that
    /// a dropped future does not leave a committed erasure in the buffer.
    pub(crate) async fn erase_aggregate_events(
        &self,
        scope: &EraseScope,
    ) -> Result<u64, EraseError> {
        let statement = erase_aggregate_statement(&self.parts.table_name, scope);
        let connection = Arc::new(
            self.parts
                .source
                .connection()
                .await
                .map_err(|error| EraseError::connection(START, error))?,
        );
        let mut guard = CancelOnDrop::of::<S>(Arc::clone(&connection), &self.parts.connector);
        // Bound again after the guard, so that this `Arc` drops first.
        let connection = connection;
        let client = S::client(&connection);
        if let Err(source) = client.batch_execute("BEGIN").await {
            // A refused BEGIN runs nothing, and Go returns its error: the
            // connection goes back to the pool, which drops it if closed.
            guard.disarm();
            return Err(EraseError::statement(START, source));
        }
        let deleted = match delete_returning(client, &statement, AGGREGATE).await {
            Ok(deleted) => deleted,
            Err(error) => {
                // Go's deferred `Rollback`. A connection the rollback
                // fails on stays with the guard, which closes it.
                if client.batch_execute("ROLLBACK").await.is_ok() {
                    guard.disarm();
                }
                return Err(error);
            }
        };
        guard.disarm();
        drop(guard);
        self.commit_and_drop(connection, deleted).await
    }

    /// Commits the erasure on `connection` and removes `deleted` from the
    /// buffer, on a task that runs to its end whether or not this future
    /// is dropped, and that `close` does not stop. It waits at most
    /// [`COMMIT_DEADLINE`] for the commit's reply; past it the connection
    /// is discarded and nothing is removed, since the outcome is not
    /// known. Outside a Tokio runtime there is no task, and it runs here.
    async fn commit_and_drop(
        &self,
        connection: Arc<S::Connection>,
        deleted: Vec<Seq>,
    ) -> Result<u64, EraseError> {
        let shared = Arc::clone(&self.parts.shared);
        let committing = async move {
            let commit = S::client(&connection).batch_execute("COMMIT");
            let Ok(committed) = tokio::time::timeout(COMMIT_DEADLINE, commit).await else {
                discard::<S>(connection);
                return Err(EraseError::new(EraseFailure::NoCommitReply {
                    deadline: COMMIT_DEADLINE,
                }));
            };
            committed.map_err(|source| EraseError::statement(COMMIT, source))?;
            shared.live.drop_erased(&deleted);
            Ok(count(&deleted))
        };
        match tokio::runtime::Handle::try_current() {
            Ok(runtime) => runtime
                .spawn(committing)
                .await
                .unwrap_or_else(|_| Err(EraseError::new(EraseFailure::TaskEnded))),
            Err(_) => committing.await,
        }
    }

    /// Deletes up to `batch_size` events, lowest sequence first, whose
    /// expiry is more than five minutes before the clock's `now` and whose
    /// sequence is at or below `watermark` (none: nothing), in one
    /// statement in autocommit, and removes them from the buffer; returns
    /// how many it deleted. While the primary is down it is refused before
    /// anything else, as Go's `refuseWriteIfReadOnly`. A batch size below 1
    /// is refused before a
    /// connection is taken. Dropping the future sends a cancel request for
    /// a statement in progress. Go: `EraseExpiredEvents`.
    pub(crate) async fn erase_expired_events(
        &self,
        watermark: Option<Seq>,
        batch_size: i64,
    ) -> Result<u64, EraseError> {
        self.refuse_while_down(Purpose::Write("EraseExpiredEvents"))
            .map_err(|refused| EraseError::new(EraseFailure::PrimaryDown(refused)))?;
        let statement = erase_expired_statement(
            &self.parts.table_name,
            self.parts.clock.now(),
            watermark,
            batch_size,
        )
        .map_err(|refusal| EraseError::new(EraseFailure::BatchSize(refusal)))?;
        let connection = Arc::new(
            self.parts
                .source
                .connection()
                .await
                .map_err(|error| EraseError::connection(EXPIRED, error))?,
        );
        let mut guard = CancelOnDrop::of::<S>(Arc::clone(&connection), &self.parts.connector);
        let connection = connection;
        let deleted = delete_returning(S::client(&connection), &statement, EXPIRED).await;
        guard.disarm();
        let deleted = deleted?;
        self.parts.shared.live.drop_erased(&deleted);
        Ok(count(&deleted))
    }

    /// One run of the erasure loop: the expired events at or below the
    /// persisted watermark, read through its cache, in batches of
    /// [`ERASURE_BATCH_SIZE`] until one is short. Go: `eraseExpiredRun`.
    pub(crate) async fn erase_expired_run(&self) -> Result<u64, EraseError> {
        let bound = self
            .persisted_watermark_value(&|| self.timestamp())
            .await
            .map_err(|source| {
                EraseError::new(EraseFailure::Watermark {
                    context: Some(RUN),
                    source,
                })
            })?;
        self.erase_expired_in_batches(bound, ERASURE_BATCH_SIZE)
            .await
    }

    /// Erases until a batch deletes fewer than `batch_size` rows, and
    /// returns the number deleted. Go: `eraseExpiredInBatches`, which
    /// returns the count of the batches before a failure beside the error;
    /// its one caller drops it.
    pub(crate) async fn erase_expired_in_batches(
        &self,
        bound: Option<Seq>,
        batch_size: i64,
    ) -> Result<u64, EraseError> {
        let mut total = 0_u64;
        loop {
            let erased = self.erase_expired_events(bound, batch_size).await?;
            total = total.saturating_add(erased);
            if i64::try_from(erased).map_or(true, |erased| erased < batch_size) {
                return Ok(total);
            }
        }
    }

    /// How long, at `now`, the oldest row a run should already have erased
    /// has been due: the earliest expiry before `erasable_before(now)` at
    /// or below the persisted watermark, measured from that instant. Go:
    /// `erasureOverdue`, whose zero is [`ErasureOverdue::NotDue`].
    pub(crate) async fn erasure_overdue(
        &self,
        now: OffsetDateTime,
    ) -> Result<ErasureOverdue, EraseError> {
        let bound = self
            .persisted_watermark_value(&|| self.timestamp())
            .await
            .map_err(|source| {
                EraseError::new(EraseFailure::Watermark {
                    context: None,
                    source,
                })
            })?;
        let statement = erasure_overdue_statement(&self.parts.table_name, now, bound);
        let connection = self
            .parts
            .source
            .connection()
            .await
            .map_err(|error| EraseError::connection(OVERDUE, error))?;
        let rows = query_typed(S::client(&connection), &statement.sql, &statement.args())
            .await
            .map_err(|source| EraseError::statement(OVERDUE, source))?;
        let oldest = match rows.first() {
            Some(row) => row
                .try_get::<_, Option<PgTimestamp>>(0)
                .map_err(|source| EraseError::statement(OVERDUE, source))?,
            None => None,
        };
        Ok(oldest.map_or(ErasureOverdue::NotDue, |oldest| {
            let age = erasable_before(now) - oldest.0;
            ErasureOverdue::By(Duration::try_from(age).unwrap_or(Duration::ZERO))
        }))
    }
}

#[cfg(test)]
mod tests;
