//! The store of `faulty_tests.rs`: the memory store, broken by one fault.

use std::fmt;
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicBool, Ordering};

use futures_core::Stream;
use gotoes::{
    ConsistentSnapshotStore, Delivery, Event, EventAlreadyExists, EventBatch, EventParams,
    EventStore, Filter, IdempotencyConflict, IdempotencyConflictReason, Payload, QueryOptions, Seq,
    SnapshotError, Start, StoreError, StoreErrorDetail, StoreErrorKind,
};
use gotoes_memorystore::{MemoryStore, QueryStream};

use super::faulty_stream_tests::{FaultyStream, changed_data};
use super::faulty_tests::{Dropped, Fault, oldest_buffered};
use super::support::ordering;
use crate::ManualClock;

/// The memory store, broken by one [`Fault`].
pub(in crate::contract) struct FaultyStore {
    inner: MemoryStore<ManualClock>,
    fault: Fault,
    lock: tokio::sync::Mutex<()>,
    first_now: AtomicBool,
    dropped: Dropped,
    closes: std::sync::atomic::AtomicUsize,
    /// The newest sequence when the factory's `caught_up` last ran, for
    /// [`Fault::StartAtCaughtUp`].
    caught_up: std::sync::Mutex<Option<Seq>>,
}

impl FaultyStore {
    /// Whether an append of an event of ID `id` is refused: under
    /// [`Fault::Refuse`] when the ID begins with its text, and under
    /// [`Fault::RefuseUnnamed`] when there is none.
    fn refuses(&self, id: Option<&str>) -> bool {
        match self.fault {
            Fault::Refuse(prefix) => id.is_some_and(|id| id.starts_with(prefix)),
            Fault::RefuseUnnamed => id.is_none(),
            _ => false,
        }
    }

    /// Never returns under [`Fault::AppendHangs`], and panics under
    /// [`Fault::AppendPanics`], for an ID that begins with its text.
    async fn hang_if_due(&self, id: Option<&str>) {
        let named = |prefix: &str| id.is_some_and(|id| id.starts_with(prefix));
        match self.fault {
            Fault::AppendHangs(prefix) if named(prefix) => {
                std::future::pending::<()>().await;
            }
            Fault::AppendPanics(prefix) if named(prefix) => {
                panic!("the append of {prefix} panics");
            }
            _ => {}
        }
    }

    pub(super) fn new(inner: MemoryStore<ManualClock>, fault: Fault) -> Self {
        Self {
            inner,
            fault,
            lock: tokio::sync::Mutex::new(()),
            first_now: AtomicBool::new(true),
            dropped: Dropped::default(),
            closes: std::sync::atomic::AtomicUsize::new(0),
            caught_up: std::sync::Mutex::new(None),
        }
    }

    /// Records `newest` as the store's newest sequence when the factory's
    /// `caught_up` ran.
    pub(super) fn caught_up_at(&self, newest: Option<Seq>) {
        *self
            .caught_up
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = newest;
    }

    pub(super) const fn inner(&self) -> &MemoryStore<ManualClock> {
        &self.inner
    }

    /// How many times the factory has closed the store.
    pub(super) const fn closes(&self) -> &std::sync::atomic::AtomicUsize {
        &self.closes
    }

    /// Whether a stream of the store has been dropped.
    pub(super) fn dropped(&self) -> &AtomicBool {
        &self.dropped
    }

    pub(super) async fn highest(&self) -> Option<Seq> {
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
            Fault::IgnoreLimit => options.limit = None,
            Fault::LimitAboveByOne => {
                options.limit = options.limit.and_then(|limit| limit.checked_add(1));
            }
            Fault::LiveAsHistorical if live => options.delivery = Delivery::default(),
            Fault::NowAsHistorical if now => options.delivery = Delivery::default(),
            Fault::NowWithTheNewest | Fault::RacingTwice if now => {
                options.start = self.before_newest(1).await;
            }
            Fault::NowFromEarlier if now => options.start = self.before_newest(3).await,
            _ => options.start = self.start(options.start, now),
        }
        options
    }

    /// A start from `back` events before the newest.
    async fn before_newest(&self, back: i64) -> Start {
        let newest = self
            .highest()
            .await
            .map(|seq| seq.get() - back)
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
            Fault::OffsetsAsUtc => match start {
                Start::Time(time) => Start::Time(time.replace_offset(time::UtcOffset::UTC)),
                other => other,
            },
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

    fn error(&self, inner: gotoes_memorystore::Error) -> FaultyError {
        FaultyError::new(inner, self.fault)
    }

    /// `appended`, an append's answer, as the store gives it: an identical
    /// retry answered as success under [`Fault::RetryAsSuccess`] and
    /// [`Fault::RetryAsLaterSuccess`], and otherwise as [`Self::refused`]
    /// gives it.
    async fn answered(
        &self,
        appended: Result<Seq, gotoes_memorystore::Error>,
    ) -> Result<Seq, FaultyError> {
        let retried = match &appended {
            Err(gotoes_memorystore::Error::EventAlreadyExists(exists)) => exists.seq,
            _ => None,
        };
        match (self.fault, retried) {
            (Fault::RetryAsSuccess, Some(first)) => Ok(first),
            (Fault::RetryAsLaterSuccess, Some(first)) => Ok(crate::seq(first.get() + 1)),
            _ => self.refused(appended).await,
        }
    }

    /// `refused`, after writing another event under
    /// [`Fault::RefusalWritesAnEvent`].
    async fn refused<T>(
        &self,
        refused: Result<T, gotoes_memorystore::Error>,
    ) -> Result<T, FaultyError> {
        if refused.is_err() && self.fault == Fault::RefusalWritesAnEvent {
            let _ = self.inner.add_event(ordering("written", "junk")).await;
        }
        refused.map_err(|error| self.error(error))
    }
}

/// An error of a [`FaultyStore`]: the memory store's, changed by the
/// store's fault.
#[derive(Debug)]
pub(in crate::contract) struct FaultyError {
    inner: gotoes_memorystore::Error,
    fault: Fault,
    /// The detail the fault gives in place of the memory store's.
    changed: Option<ChangedDetail>,
}

/// A detail of one of Go's types that the error owns.
#[derive(Debug)]
enum ChangedDetail {
    AlreadyExists(EventAlreadyExists),
    Conflict(IdempotencyConflict),
}

impl FaultyError {
    pub(super) fn new(inner: gotoes_memorystore::Error, fault: Fault) -> Self {
        let changed = changed_detail(inner.detail(), fault);
        Self {
            inner,
            fault,
            changed,
        }
    }

    /// The same error with another text: that of
    /// [`Fault::ErrorTextReplaced`], which changes nothing else.
    pub(super) const fn retold(mut self) -> Self {
        self.fault = Fault::ErrorTextReplaced;
        self
    }
}

/// The detail an error whose detail is `detail` gives under `fault`, where
/// the fault changes it.
fn changed_detail(detail: Option<StoreErrorDetail<'_>>, fault: Fault) -> Option<ChangedDetail> {
    let other = |reason| match reason {
        IdempotencyConflictReason::PayloadDiffers => IdempotencyConflictReason::SchemaTypeDiffers,
        _ => IdempotencyConflictReason::PayloadDiffers,
    };
    let named = |seq: Option<Seq>| seq.or(Some(crate::seq(1)));
    Some(match (fault, detail?) {
        (Fault::DetailOfAnotherType, StoreErrorDetail::EventAlreadyExists(error)) => {
            ChangedDetail::Conflict(IdempotencyConflict::new(
                error.seq,
                IdempotencyConflictReason::PayloadDiffers,
            ))
        }
        (Fault::DetailOfAnotherType, StoreErrorDetail::IdempotencyConflict(error)) => {
            ChangedDetail::AlreadyExists(EventAlreadyExists::new(error.seq))
        }
        (Fault::DetailOfAnotherType, StoreErrorDetail::EventNotFound(error)) => {
            ChangedDetail::AlreadyExists(EventAlreadyExists::new(Some(error.seq)))
        }
        (Fault::DetailNamesASequence, StoreErrorDetail::EventAlreadyExists(error)) => {
            ChangedDetail::AlreadyExists(EventAlreadyExists::new(named(error.seq)))
        }
        (Fault::DetailNamesASequence, StoreErrorDetail::IdempotencyConflict(error)) => {
            ChangedDetail::Conflict(IdempotencyConflict::new(named(error.seq), error.reason))
        }
        (Fault::DetailOtherSeq, StoreErrorDetail::EventAlreadyExists(error)) => {
            let above = error.seq.map(|seq| crate::seq(seq.get() + 1));
            ChangedDetail::AlreadyExists(EventAlreadyExists::new(above))
        }
        (Fault::DetailOtherReason, StoreErrorDetail::IdempotencyConflict(error)) => {
            ChangedDetail::Conflict(IdempotencyConflict::new(error.seq, other(error.reason)))
        }
        _ => return None,
    })
}

impl fmt::Display for FaultyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.fault {
            Fault::ErrorTextReplaced => return formatter.write_str("the store refused"),
            Fault::ErrorTextWithoutKey => return formatter.write_str("the key is reserved"),
            _ => {}
        }
        self.inner.fmt(formatter)
    }
}

impl std::error::Error for FaultyError {}

impl StoreError for FaultyError {
    fn kind(&self) -> StoreErrorKind {
        if self.fault == Fault::ErrorsAsOther {
            StoreErrorKind::Other
        } else {
            self.inner.kind()
        }
    }

    fn detail(&self) -> Option<StoreErrorDetail<'_>> {
        match &self.changed {
            Some(ChangedDetail::AlreadyExists(error)) => {
                return Some(StoreErrorDetail::EventAlreadyExists(error));
            }
            Some(ChangedDetail::Conflict(error)) => {
                return Some(StoreErrorDetail::IdempotencyConflict(error));
            }
            None => {}
        }
        let dropped = matches!(self.fault, Fault::ErrorsAsOther | Fault::NoDetail);
        self.inner.detail().filter(|_| !dropped)
    }

    fn existing_seq(&self) -> Option<Seq> {
        match self.fault {
            Fault::ErrorsAsOther | Fault::NoExistingSeq => None,
            Fault::InventedExistingSeq => Some(self.inner.existing_seq().unwrap_or(crate::seq(1))),
            _ => self.inner.existing_seq(),
        }
    }

    fn conflict_reason(&self) -> Option<IdempotencyConflictReason> {
        let dropped = matches!(self.fault, Fault::ErrorsAsOther | Fault::NoConflictReason);
        self.inner.conflict_reason().filter(|_| !dropped)
    }
}

impl EventStore for FaultyStore {
    type Error = FaultyError;
    type EventStream = FaultyStream;

    async fn add_event<P: Payload + Send + 'static>(
        &self,
        mut params: EventParams<P>,
    ) -> Result<Seq, FaultyError> {
        let _waited = self.lock.lock().await;
        let system = params.aggregate_type == "system";
        if self.refuses(params.id.as_deref()) {
            return Err(self.error(gotoes_memorystore::Error::StoreClosed));
        }
        self.hang_if_due(params.id.as_deref()).await;
        match self.fault {
            Fault::AppendsNothing => return Ok(crate::seq(1)),
            Fault::AcceptsSystemType if system => return Ok(crate::seq(1)),
            Fault::DropErasure => params.erasure = None,
            Fault::OffsetsAsUtc => {
                if let Some(expires_at) = params
                    .erasure
                    .as_mut()
                    .and_then(|erasure| erasure.expires_at.as_mut())
                {
                    *expires_at = expires_at.replace_offset(time::UtcOffset::UTC);
                }
            }
            Fault::ErasureWritesAnother if params.erasure.is_some() => {
                let _ = self.inner.add_event(ordering("visible", "a")).await;
            }
            _ => {}
        }
        let appended = self.inner.add_event(params).await;
        self.answered(appended).await
    }

    async fn add_event_batch(&self, batch: EventBatch) -> Result<Vec<Seq>, FaultyError> {
        if self.fault == Fault::AppendsNothing {
            return Ok(Vec::new());
        }
        let appended = self.inner.add_event_batch(batch).await;
        self.refused(appended).await
    }

    async fn query_events(&self, filters: Vec<Filter>, options: QueryOptions) -> FaultyStream {
        let single = self.fault == Fault::IgnoreSingleFilter && filters.len() == 1;
        let filters = if self.fault == Fault::IgnoreFilters || single {
            Vec::new()
        } else {
            filters
        };
        let twice = self.twice(&options).await;
        let start = options.start.clone();
        let from_beginning =
            options.delivery == Delivery::Live && options.start == Start::Beginning;
        let skips_stored = self.fault == Fault::LiveFromNow
            && from_beginning
            && self.inner.event_by_seq(crate::seq(1)).await.is_ok();
        let options = if skips_stored {
            options.with_start(Start::Now)
        } else {
            self.options(options).await
        };
        let inner: QueryStream<ManualClock> = self.inner.query_events(filters, options).await;
        let stream = FaultyStream::new(inner, self.fault, twice, Dropped::clone(&self.dropped))
            .starting_at(start)
            .caught_up_at(
                *self
                    .caught_up
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner),
            );
        if skips_stored {
            stream.ended_at_once()
        } else {
            stream
        }
    }

    async fn event_by_seq(&self, seq: Seq) -> Result<Event, FaultyError> {
        let read = match self.fault {
            Fault::NotFoundBySeq => Err(gotoes_memorystore::Error::EventNotFound(
                gotoes::EventNotFound::new(seq),
            )),
            _ => self.inner.event_by_seq(seq).await,
        };
        let read = match read {
            Err(gotoes_memorystore::Error::EventNotFound(_))
                if self.fault == Fault::OtherSeqNotFound =>
            {
                Err(gotoes_memorystore::Error::EventNotFound(
                    gotoes::EventNotFound::new(crate::seq(seq.get() + 10)),
                ))
            }
            other => other,
        };
        let mut event = read.map_err(|error| self.error(error))?;
        event.data = changed_data(event.data, self.fault);
        Ok(event)
    }

    async fn wait_for_sequence(&self, seq: Seq) -> Result<(), FaultyError> {
        match self.fault {
            Fault::WaitReturns => return Ok(()),
            Fault::WaitReturnsUpTo(highest) if seq.get() <= highest => return Ok(()),
            _ => {}
        }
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
        if self.fault == Fault::SnapshotFails {
            return Err(SnapshotError::Store(
                self.error(gotoes_memorystore::Error::StoreClosed),
            ));
        }
        self.add_event(params).await.map_err(SnapshotError::Store)
    }
}
