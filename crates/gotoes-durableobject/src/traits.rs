//! The store traits of `gotoes`, implemented on the Durable Object store
//! as the `SQLite` store implements them, with the size limit, the sequence
//! limit and the alarm (Go: the memory store's `memorystore/store.go`,
//! `Store.WaitForSequence`, `AppendEventFromSnapshot` and `snapshotOf` of
//! `snapshot_append.go`, and `Health` of `health.go`).
//!
//! No method awaits anything but `append_event_from_snapshot`, which awaits
//! the caller's builder, and an append whose batch holds an erasure time,
//! which awaits the alarm's storage calls before its transaction: the
//! store's work is done under its lock, without an `await`, so each other
//! future completes the first time it is polled.

use gotoes::{
    Clock, ConsistentSnapshotStore, EraseScope, EraserStore, Event, EventBatch, EventParams,
    EventStore, Filter, Health, HealthReporter, HealthState, Payload, QueryOptions, Seq,
    SnapshotError,
};
use time::macros::datetime;

use crate::common;
use crate::{DurableObjectStore, Error, QueryStream, alarm, limits};

impl<C: Clock + 'static> EventStore for DurableObjectStore<C> {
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
        let seqs = self.add_event_batch(EventBatch::from(params)).await?;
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
    /// [`Error::EventTooLarge`] for the first accepted event whose row is
    /// above [`EVENT_SIZE_LIMIT`](crate::EVENT_SIZE_LIMIT);
    /// [`Error::SequencesExhausted`] when an event that is to be stored,
    /// prepared and its key not refused, would need a sequence above
    /// [`SEQ_LIMIT`](crate::SEQ_LIMIT); [`Error::Storage`] when a statement
    /// fails, or, for a batch with an erasure time, before any of these,
    /// when the storage refuses the alarm (`run_alarm`'s rules);
    /// [`Error::Unusable`] when the counter is one the store did not write.
    /// An expiry whose alarm would be outside the times workerd takes is
    /// not refused: the alarm is set at the nearest time it takes
    /// ([`DurableObjectStore::run_alarm`]).
    async fn add_event_batch(&self, batch: EventBatch) -> Result<Vec<Seq>, Error> {
        if let Some(at) = batch.earliest_expiry().and_then(alarm::alarm_at) {
            self.alarm.ask(at).await?;
        }
        self.inner.append(batch, limits::refuse)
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
    /// stream returns it from every `Next`: [`Error::SequenceNotCommitted`] when
    /// a historical read asks for at least a sequence the store has not
    /// assigned ([`QueryOptions::at_least_target`]);
    /// [`Error::NotSupported`] for a start or delivery this store does not
    /// know. Where a read fails, the stream holds the query and makes it
    /// again at each poll, yielding [`Error::Storage`] while it fails, or
    /// [`Error::Unusable`] while the counter is one the store did not write.
    async fn query_events(&self, filters: Vec<Filter>, options: QueryOptions) -> QueryStream<C> {
        QueryStream::new(self.inner.query(filters, options))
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
        self.inner.event(seq)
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
        self.inner.wait_for_sequence(seq)
    }
}

impl<C: Clock + 'static> ConsistentSnapshotStore for DurableObjectStore<C> {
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
        let snapshot = self.inner.snapshot(filters).map_err(SnapshotError::Store)?;
        let params = build(QueryStream::new(common::SharedStream::snapshot(snapshot)))
            .await
            .map_err(SnapshotError::Build)?;
        self.add_event(params).await.map_err(SnapshotError::Store)
    }
}

impl<C: Clock + 'static> EraserStore for DurableObjectStore<C> {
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
        self.inner.erase_aggregate(scope)
    }
}

impl<C: Clock> HealthReporter for DurableObjectStore<C> {
    /// [`HealthState::Ok`] with no reasons, always: a refused alarm is the
    /// `Err` of the append or of `run_alarm`, and a failed erasure is
    /// `run_alarm`'s `Err`, which the object's `alarm()` handler has at
    /// every failed run. The `SQLite` store's rule for a failed erasure
    /// needs failed runs an hour into one problem, kept in the store's
    /// memory, which goes when the object is evicted or hibernates between
    /// alarms, so it is not applied here (`MAPPING.md`, Area O, the trait
    /// row). `since` is Go's zero time, 0001-01-01 00:00 UTC.
    fn health(&self) -> Health {
        Health::new(HealthState::Ok, Vec::new(), datetime!(0001-01-01 00:00 UTC))
    }
}
