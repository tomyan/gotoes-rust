//! The public store's erasure of one aggregate. Go: `EraseAggregateEvents`
//! (`erase_aggregate.go`) at commit d9c89c7.

use gotoes::{Clock, EraseScope, EraserStore};

use super::PostgresStore;
use crate::Error;
use crate::error::primary::Purpose;

impl<C: Clock + Clone + 'static> EraserStore for PostgresStore<C> {
    /// Deletes, in one transaction, every event of exactly the scope's
    /// owner, namespace, aggregate type and aggregate ID, whatever its
    /// schema type, with its idempotency key, so that an erased event's id
    /// can be appended again; returns how many it deleted. No notification
    /// is sent, and deliveries already made are not recalled. Before it
    /// returns, the deleted events are removed from this store's buffer,
    /// so a live stream of this store that has not reached them does not
    /// receive them. A stream that had already read them (a page from the
    /// table, or the event it is delivering) still delivers them, and
    /// another store on the table keeps what it has buffered. It works before [`start`](Self::start) and after
    /// [`close`](Self::close). Dropping the future before the `DELETE` has
    /// returned sends a cancel request, as dropping an append does, so the
    /// transaction rolls back; once it has returned, the commit and the
    /// removal from the buffer run to their end. Go:
    /// `EraseAggregateEvents`.
    ///
    /// # Errors
    ///
    /// [`Error::Erase`] when the transaction does not start, the `DELETE`
    /// fails or the commit fails.
    /// [`Error::PrimaryUnavailable`] while the primary has been down since
    /// `start`, before anything is sent.
    async fn erase_aggregate_events(&self, scope: &EraseScope) -> Result<u64, Error> {
        self.core
            .refuse_while_down(Purpose::Write("EraseAggregateEvents"))?;
        Ok(self.core.erase_aggregate_events(scope).await?)
    }
}
