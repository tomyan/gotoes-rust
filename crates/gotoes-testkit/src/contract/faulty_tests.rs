//! A store that breaks the contracts in one chosen way, so that the kit's
//! tests can show that each case of each suite refuses a store that breaks
//! what the case checks. It wraps the memory store and changes what goes in
//! or what comes out.

use std::fmt;
use std::num::NonZeroU32;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use futures_core::Stream;
use gotoes::{
    ConsistentSnapshotStore, Delivery, Event, EventBatch, EventParams, EventStore, Filter,
    IdempotencyConflictReason, Payload, QueryOptions, Seq, SnapshotError, Start, StoreError,
    StoreErrorKind,
};
use gotoes_memorystore::{MemoryStore, QueryStream};
use serde_json::value::RawValue;

use crate::{Buffer, LifecycleFactory, ManualClock, NowStart, StoreFactory};

/// The one way a [`Faulty`] store breaks the contracts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fault {
    /// None: the store keeps the contracts.
    Nothing,
    /// Queries leave out their filters.
    IgnoreFilters,
    /// Queries of one filter leave it out.
    IgnoreSingleFilter,
    /// Queries start at the beginning, whatever their start.
    IgnoreStart,
    /// Queries that start at a time or an interval start at the beginning.
    IgnoreTimeStart,
    /// Queries leave out their upper bound.
    IgnoreToSeq,
    /// Each stream yields its first event twice.
    DuplicateFirst,
    /// Each stream ends after the number of events given.
    StopAfter(usize),
    /// Live queries are read as historical ones.
    LiveAsHistorical,
    /// Live queries from now are read as historical ones.
    NowAsHistorical,
    /// The first live query from now starts at the beginning.
    FirstNowFromBeginning,
    /// A live query from now also delivers the newest event before it.
    NowWithTheNewest,
    /// A live query from below the buffer's oldest entry yields its first
    /// event twice.
    BelowBufferTwice,
    /// A stream does not end when the store is closed.
    StreamsOutliveClose,
    /// Appends report success and store nothing.
    AppendsNothing,
    /// A read of an event that is not found names a sequence ten above.
    OtherSeqNotFound,
    /// Appends drop the event's expiry.
    DropErasure,
    /// Errors are of kind `Other` and carry no details.
    ErrorsAsOther,
    /// The data read is `{}`.
    DataReplaced,
    /// The snapshot append holds a lock that ordinary appends wait for.
    SnapshotLocks,
    /// The factory's unstarted store has been started.
    StartedAtFirst,
    /// A start's refusal is reported as success.
    StartIgnoresRefusal,
    /// A close does nothing.
    CloseNothing,
    /// The factory's `caught_up` panics.
    CaughtUpPanics,
    /// The buffer evicts nothing.
    NoEviction,
}

/// A factory of [`FaultyStore`]s, with a buffer when `BUFFERED` and
/// streams from now that start at the reader's position when `READER`.
pub(super) struct Faulty<const BUFFERED: bool = false, const READER: bool = false> {
    fault: Fault,
    /// The highest sequence `buffered` last saw, and how often it has been
    /// asked since: after an append, a buffer reads as empty the first
    /// time it is asked and as lagging the second.
    last_seen: Mutex<(Option<Seq>, usize)>,
}

impl<const BUFFERED: bool, const READER: bool> Faulty<BUFFERED, READER> {
    pub(super) const fn new(fault: Fault) -> Self {
        Self {
            fault,
            last_seen: Mutex::new((None, 0)),
        }
    }
}

/// How many of the behind-consumer suite's events the fake buffer holds.
const BUFFERED_EVENTS: i64 = 64;

impl<const BUFFERED: bool, const READER: bool> StoreFactory for Faulty<BUFFERED, READER> {
    type Store = FaultyStore;

    const NOW_START: NowStart = if READER {
        NowStart::AfterReaderPosition
    } else {
        NowStart::AfterNewest
    };

    async fn store(&self, clock: ManualClock) -> FaultyStore {
        let store = self.unstarted(clock).await;
        assert!(store.inner.start().is_ok(), "a new store starts");
        store
    }

    async fn caught_up(&self, _: &FaultyStore) {
        assert!(self.fault != Fault::CaughtUpPanics, "caught_up was called");
    }

    async fn buffer(&self, store: &FaultyStore) -> Buffer {
        if !BUFFERED {
            return Buffer::Unbuffered;
        }
        let Some(highest) = store.highest().await else {
            return Buffer::Empty;
        };
        let mut last_seen = self
            .last_seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.fault == Fault::NoEviction {
            return Buffer::Holding(crate::seq(1)..=highest);
        }
        if last_seen.0 != Some(highest) {
            *last_seen = (Some(highest), 0);
        }
        last_seen.1 += 1;
        if last_seen.1 == 1 {
            return Buffer::Empty;
        }
        if last_seen.1 == 2 {
            return Buffer::Holding(crate::seq(1)..=crate::seq(1.max(highest.get() - 1)));
        }
        Buffer::Holding(oldest_buffered(highest)..=highest)
    }
}

/// The oldest entry of the fake buffer when `highest` is the newest.
fn oldest_buffered(highest: Seq) -> Seq {
    crate::seq(1.max(highest.get() - BUFFERED_EVENTS + 1))
}

impl<const BUFFERED: bool, const READER: bool> LifecycleFactory for Faulty<BUFFERED, READER> {
    type StartError = gotoes_memorystore::StartError;

    async fn unstarted(&self, clock: ManualClock) -> FaultyStore {
        let store = FaultyStore {
            inner: MemoryStore::with_clock(clock),
            fault: self.fault,
            lock: tokio::sync::Mutex::new(()),
            first_now: AtomicBool::new(true),
        };
        if self.fault == Fault::StartedAtFirst {
            assert!(store.inner.start().is_ok(), "a new store starts");
        }
        store
    }

    async fn start(&self, store: &FaultyStore) -> Result<(), Self::StartError> {
        let started = store.inner.start();
        if self.fault == Fault::StartIgnoresRefusal {
            return Ok(());
        }
        started
    }

    async fn close(&self, store: &FaultyStore) {
        if self.fault != Fault::CloseNothing {
            store.inner.close();
        }
    }
}

/// The memory store, broken by one [`Fault`].
pub(super) struct FaultyStore {
    inner: MemoryStore<ManualClock>,
    fault: Fault,
    lock: tokio::sync::Mutex<()>,
    first_now: AtomicBool,
}

impl FaultyStore {
    async fn highest(&self) -> Option<Seq> {
        let latest = QueryOptions::default().with_start(Start::LatestN(NonZeroU32::MIN));
        let mut events = Box::pin(self.inner.query_events(Vec::new(), latest).await);
        let item = std::future::poll_fn(|context| events.as_mut().poll_next(context)).await;
        item.and_then(Result::ok)
            .map(|item| item.event.metadata.seq)
    }

    /// The options a query is made with under the store's fault.
    async fn options(&self, mut options: QueryOptions) -> QueryOptions {
        let live = options.delivery == Delivery::Live;
        let now = live && options.start == Start::Now;
        match self.fault {
            Fault::IgnoreToSeq => options.to_seq = None,
            Fault::LiveAsHistorical if live => options.delivery = Delivery::default(),
            Fault::NowAsHistorical if now => options.delivery = Delivery::default(),
            Fault::NowWithTheNewest if now => options.start = self.newest_before().await,
            _ => options.start = self.start(options.start, now),
        }
        options
    }

    /// A start from just before the newest event.
    async fn newest_before(&self) -> Start {
        let newest = self
            .highest()
            .await
            .map(|seq| seq.get() - 1)
            .filter(|seq| *seq > 0);
        newest.map_or(Start::Beginning, |seq| Start::AfterSeq(crate::seq(seq)))
    }

    /// The start a query with `start` is made with under the store's
    /// fault; `now` when it is a live query from now.
    fn start(&self, start: Start, now: bool) -> Start {
        let time = matches!(start, Start::Time(_) | Start::Interval(_));
        let first_now = now && self.first_now.swap(false, Ordering::SeqCst);
        match self.fault {
            Fault::IgnoreStart => Start::Beginning,
            Fault::IgnoreTimeStart if time => Start::Beginning,
            Fault::FirstNowFromBeginning if first_now => Start::Beginning,
            _ => start,
        }
    }

    /// Whether a query with `options` yields its first event twice under
    /// the store's fault: a live query from below the fake buffer's oldest
    /// entry.
    async fn twice(&self, options: &QueryOptions) -> bool {
        let Start::AfterSeq(after) = options.start else {
            return false;
        };
        let below = match self.highest().await {
            Some(highest) => after < oldest_buffered(highest),
            None => false,
        };
        self.fault == Fault::BelowBufferTwice && below
    }
}

/// An error of a [`FaultyStore`]: the memory store's, of kind `Other`
/// with no details under [`Fault::ErrorsAsOther`].
#[derive(Debug)]
pub(super) struct FaultyError {
    inner: gotoes_memorystore::Error,
    as_other: bool,
}

impl fmt::Display for FaultyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.fmt(formatter)
    }
}

impl std::error::Error for FaultyError {}

impl StoreError for FaultyError {
    fn kind(&self) -> StoreErrorKind {
        if self.as_other {
            StoreErrorKind::Other
        } else {
            self.inner.kind()
        }
    }

    fn existing_seq(&self) -> Option<Seq> {
        self.inner.existing_seq().filter(|_| !self.as_other)
    }

    fn conflict_reason(&self) -> Option<IdempotencyConflictReason> {
        self.inner.conflict_reason().filter(|_| !self.as_other)
    }
}

impl FaultyError {
    pub(super) fn new(inner: gotoes_memorystore::Error, fault: Fault) -> Self {
        Self {
            inner,
            as_other: fault == Fault::ErrorsAsOther,
        }
    }
}

impl FaultyStore {
    fn error(&self, inner: gotoes_memorystore::Error) -> FaultyError {
        FaultyError::new(inner, self.fault)
    }

    fn event(&self, mut event: Event) -> Event {
        if self.fault == Fault::DataReplaced {
            event.data = RawValue::from_string("{}".to_owned()).expect("JSON");
        }
        event
    }
}

pub(super) use super::faulty_stream_tests::FaultyStream;

impl EventStore for FaultyStore {
    type Error = FaultyError;
    type EventStream = FaultyStream;

    async fn add_event<P: Payload + Send + 'static>(
        &self,
        mut params: EventParams<P>,
    ) -> Result<Seq, FaultyError> {
        let _waited = self.lock.lock().await;
        match self.fault {
            Fault::AppendsNothing => return Ok(crate::seq(1)),
            Fault::DropErasure => params.erasure = None,
            _ => {}
        }
        self.inner
            .add_event(params)
            .await
            .map_err(|error| self.error(error))
    }

    async fn add_event_batch(&self, batch: EventBatch) -> Result<Vec<Seq>, FaultyError> {
        if self.fault == Fault::AppendsNothing {
            return Ok(Vec::new());
        }
        self.inner
            .add_event_batch(batch)
            .await
            .map_err(|error| self.error(error))
    }

    async fn query_events(&self, filters: Vec<Filter>, options: QueryOptions) -> FaultyStream {
        let single = self.fault == Fault::IgnoreSingleFilter && filters.len() == 1;
        let filters = if self.fault == Fault::IgnoreFilters || single {
            Vec::new()
        } else {
            filters
        };
        let twice = self.twice(&options).await;
        let options = self.options(options).await;
        let inner: QueryStream<ManualClock> = self.inner.query_events(filters, options).await;
        FaultyStream::new(inner, self.fault, twice)
    }

    async fn event_by_seq(&self, seq: Seq) -> Result<Event, FaultyError> {
        let read = self.inner.event_by_seq(seq).await;
        let read = match read {
            Err(gotoes_memorystore::Error::EventNotFound { .. })
                if self.fault == Fault::OtherSeqNotFound =>
            {
                Err(gotoes_memorystore::Error::EventNotFound {
                    seq: crate::seq(seq.get() + 10),
                })
            }
            other => other,
        };
        let event = read.map_err(|error| self.error(error))?;
        Ok(self.event(event))
    }

    async fn wait_for_sequence(&self, seq: Seq) -> Result<(), FaultyError> {
        self.inner
            .wait_for_sequence(seq)
            .await
            .map_err(|error| self.error(error))
    }
}

impl ConsistentSnapshotStore for FaultyStore {
    async fn append_event_from_snapshot<B, F, P, E>(
        &self,
        filters: Vec<Filter>,
        mut build: B,
    ) -> Result<Seq, SnapshotError<FaultyError, E>>
    where
        B: FnMut(FaultyStream) -> F + Send,
        F: Future<Output = Result<EventParams<P>, E>> + Send,
        P: Payload + Send + 'static,
        E: Send,
    {
        let held = if self.fault == Fault::SnapshotLocks {
            Some(self.lock.lock().await)
        } else {
            None
        };
        let snapshot = self.query_events(filters, QueryOptions::default()).await;
        let params = build(snapshot).await.map_err(SnapshotError::Build)?;
        drop(held);
        self.add_event(params).await.map_err(SnapshotError::Store)
    }
}
