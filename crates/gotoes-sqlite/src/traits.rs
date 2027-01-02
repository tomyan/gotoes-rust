//! The store traits of `gotoes`, implemented on the `SQLite` store as the
//! memory store implements them (Go: `memorystore/store.go`,
//! `Store.WaitForSequence`, `AppendEventFromSnapshot` and `snapshotOf` of
//! `snapshot_append.go`, and `Health` of `health.go`).
//!
//! No method awaits anything but `append_event_from_snapshot`, which awaits
//! the caller's builder: the store's work is done under its lock, without
//! an `await`, so each other future completes the first time it is polled.
//! On a Tokio runtime with worker threads that work runs through
//! `tokio::task::block_in_place` (`crate::runtime`), so that a statement
//! waiting for another connection's lock does not hold up the runtime's
//! other tasks; a call panics where Tokio forbids `block_in_place` (the
//! crate's documentation, "Runtimes").

use gotoes::{
    Clock, ConsistentSnapshotStore, EraseScope, EraserStore, Event, EventBatch, EventParams,
    EventStore, Filter, Health, HealthReporter, Payload, QueryOptions, Seq, SnapshotError,
};

use crate::common;
use crate::runtime::blocking;
use crate::{Error, QueryStream, SqliteStore};

#[cfg(test)]
#[path = "../../gotoes-memorystore/src/traits/tests.rs"]
mod tests;

impl<C: Clock + 'static> EventStore for SqliteStore<C> {
    type Error = Error;
    type EventStream = QueryStream<C>;

    /// Appends one event, as a batch of one, and returns its sequence. Go:
    /// `Store.AddEvent`.
    ///
    /// # Errors
    ///
    /// As [`add_event_batch`](Self::add_event_batch). An identical retry of
    /// a stored event is [`Error::EventAlreadyExists`], which holds the
    /// stored event's sequence.
    async fn add_event<P>(&self, params: EventParams<P>) -> Result<Seq, Error>
    where
        P: Payload + Send + 'static,
    {
        let seqs = blocking(|| self.inner.append(EventBatch::from(params), no_limit))?;
        // A batch of one that is stored has one sequence; an empty result
        // cannot follow, and is read as no sequence left to give.
        seqs.into_iter().next().ok_or(Error::SequencesExhausted)
    }

    /// Appends a batch, whole or not at all, and returns the sequences of
    /// its events in batch order. Go: `Store.AddEventBatch`.
    ///
    /// Each event is prepared ([`EventBatch::prepare`]) with the owner
    /// `default` for one without an owner and the time read once for the
    /// batch; its sequence references are given the sequences of the
    /// batch's earlier events. An event whose key is stored is refused as
    /// an identical retry or a conflict, compared with the stored event;
    /// then one whose key is an earlier event's of the batch, compared
    /// with that event as written, before sequences were given.
    ///
    /// # Errors
    ///
    /// The first refusal, after which nothing is stored:
    /// [`Error::Prepare`], [`Error::SeqRef`] or [`Error::PatchedData`] for
    /// an event that cannot be prepared; [`Error::EventAlreadyExists`] or
    /// [`Error::IdempotencyConflict`] for a key that is stored or repeated;
    /// [`Error::SequencesExhausted`] when an event that is to be stored,
    /// prepared and its key not refused, would need a sequence above
    /// `i64::MAX`; [`Error::Storage`] when a statement fails;
    /// [`Error::Unusable`] when the counter is one the store did not write.
    async fn add_event_batch(&self, batch: EventBatch) -> Result<Vec<Seq>, Error> {
        blocking(|| self.inner.append(batch, no_limit))
    }

    /// The events `filters` and `options` select, as a [`QueryStream`].
    /// Go: `Store.QueryEvents`.
    ///
    /// A historical read selects an event when its expiry, if it has one,
    /// is after the clock's time read at the call,
    /// [`gotoes::matches_filters`] accepts it, it is not above
    /// `options.to_seq`, and it is at or after the start: after the
    /// sequence of `AfterSeq`; created at or after the time of `Time`, or
    /// within the `Interval` before the call; the last `n` selected for
    /// `LatestN`; for `LatestOfSchemaType`, at or above the latest event
    /// of the schema type that some filter accepts with its schema types
    /// left out, when there is one (founder decisions 103 and 106: one
    /// boundary for the whole filter list, its event returned only if the
    /// filters accept it); none for `Now`. A live read selects in the
    /// same way, and starts before the first event, after the sequence of
    /// `AfterSeq`, after the last event assigned for `Now`, or before the
    /// last `n` selected for `LatestN`.
    ///
    /// A refused query's stream yields the refusal on every poll, as Go's
    /// stream returns it from every `Next`:
    /// [`Error::StoreNotStarted`] or [`Error::StoreClosed`] for a live read
    /// before [`start`](SqliteStore::start) or after
    /// [`close`](SqliteStore::close); [`Error::SequenceNotCommitted`] when
    /// a historical read asks for at least a sequence the store has not
    /// assigned ([`QueryOptions::at_least_target`]);
    /// [`Error::NotSupported`] for a start or delivery this store does not
    /// know. Where a read fails, the stream holds the query and makes it
    /// again at each poll, yielding [`Error::Storage`] while it fails, or
    /// [`Error::Unusable`] while the counter is one the store did not write.
    async fn query_events(&self, filters: Vec<Filter>, options: QueryOptions) -> QueryStream<C> {
        QueryStream::new(blocking(|| self.inner.query(filters, options)))
    }

    /// The stored event with sequence `seq`, the caller's own copy. Go:
    /// `Store.GetEventBySeq`.
    ///
    /// # Errors
    ///
    /// [`Error::EventNotFound`] when no stored event has the sequence, or
    /// its expiry is not after the clock's time read at the call, the
    /// sequences up to a seed included; [`Error::Storage`] when the read
    /// fails.
    async fn event_by_seq(&self, seq: Seq) -> Result<Event, Error> {
        blocking(|| self.inner.event(seq))
    }

    /// Returns at once: the store's events are visible to queries when
    /// their append returns, so it never waits, and has no deadline. Go:
    /// `Store.WaitForSequence`.
    ///
    /// # Errors
    ///
    /// [`Error::SequenceNotAvailable`] when the store has not assigned
    /// `seq` (a seed counts as assigned); [`Error::Storage`] when the read
    /// of the counter fails; [`Error::Unusable`] when the counter is one
    /// the store did not write.
    async fn wait_for_sequence(&self, seq: Seq) -> Result<(), Error> {
        blocking(|| self.inner.wait_for_sequence(seq))
    }
}

impl<C: Clock + 'static> ConsistentSnapshotStore for SqliteStore<C> {
    /// Copies the visible events `filters` accept, calls `build` once with
    /// a historical [`QueryStream`] over the copy, and appends the event it
    /// returns as a batch of one. The store's lock is not held while
    /// `build` runs, so other appends go on. Go:
    /// `Store.AppendEventFromSnapshot`.
    ///
    /// # Errors
    ///
    /// [`SnapshotError::Build`] with the error `build` returns;
    /// [`SnapshotError::Store`] with the append's, as
    /// [`add_event`](EventStore::add_event), or with [`Error::Storage`]
    /// when the read of the snapshot fails, before `build` is called.
    async fn append_event_from_snapshot<B, F, P, E>(
        &self,
        filters: Vec<Filter>,
        mut build: B,
    ) -> Result<Seq, SnapshotError<Error, E>>
    where
        B: FnMut(QueryStream<C>) -> F + Send,
        F: Future<Output = Result<EventParams<P>, E>> + Send,
        P: Payload + Send + 'static,
        E: Send,
    {
        let snapshot = blocking(|| self.inner.snapshot(filters)).map_err(SnapshotError::Store)?;
        let params = build(QueryStream::new(common::SharedStream::snapshot(snapshot)))
            .await
            .map_err(SnapshotError::Build)?;
        self.add_event(params).await.map_err(SnapshotError::Store)
    }
}

impl<C: Clock + 'static> EraserStore for SqliteStore<C> {
    /// Deletes every event of exactly the aggregate `scope` names, so that
    /// its ID can be appended again, and returns the number deleted. A live
    /// stream that has not reached them goes on with the next event it
    /// would deliver. Go: `Store.EraseAggregateEvents`.
    ///
    /// # Errors
    ///
    /// [`Error::Storage`] when the delete fails; the scope was checked
    /// when it was made.
    async fn erase_aggregate_events(&self, scope: &EraseScope) -> Result<u64, Error> {
        blocking(|| self.inner.erase_aggregate(scope))
    }
}

impl<C: Clock> HealthReporter for SqliteStore<C> {
    /// The report of the erasure of expired events, as the PostgreSQL
    /// store reports its failed runs:
    /// [`HealthState::Degraded`](gotoes::HealthState::Degraded) with
    /// [`HealthCondition::ErasureOverdue`](gotoes::HealthCondition::ErasureOverdue)
    /// from a failed run at which this run and the failed run before it
    /// measured the oldest event due for erasure as due over one hour, or,
    /// when this run could not measure it, the runs have failed for over
    /// one hour; cleared at the next run that succeeds, at a failed run for
    /// which that no longer holds, and at [`close`](SqliteStore::close).
    /// Its reason's `since` is the first failed run of those since the last
    /// that succeeded, and its detail, made when it is set, names the two
    /// ages, or since when the runs have failed. Otherwise
    /// [`HealthState::Ok`](gotoes::HealthState::Ok) with no reasons, as the
    /// memory store's. `since` is when the state last changed, Go's zero
    /// time, 0001-01-01 00:00 UTC, before it changes. It takes no lock of
    /// the database. Go: `eraseExpiredAndReport`, `recordErasureRun` and
    /// `erasureOverdueAlerting`.
    fn health(&self) -> Health {
        self.erasure().health()
    }
}

/// The `SQLite` store refuses no batch as a whole: it has no size limit
/// (founder decision 100 gives one to the Durable Object store only).
#[expect(
    clippy::unnecessary_wraps,
    reason = "the shared append's refusal of a batch as a whole returns a Result"
)]
const fn no_limit(_accepted: &[Event]) -> Result<(), Error> {
    Ok(())
}
