//! A store that breaks the contracts in one chosen way, so that the kit's
//! tests can show that each case of each suite refuses a store that breaks
//! what the case checks: the faults and the factory. The store is in
//! `faulty_store_tests.rs`, its stream in `faulty_stream_tests.rs`.

use std::fmt;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use gotoes::{EventStore, Seq};
use gotoes_memorystore::{MemoryStore, StartError};

pub(super) use super::faulty_store_tests::FaultyStore;
use crate::{Buffer, LifecycleFactory, ManualClock, NowStart, StoreFactory};

/// A field of the random sequence-reference case's payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Field {
    Refs,
    Nested,
    Ints,
    Floats,
    Strings,
}

/// A start of a live query that reports no sequence on a store holding
/// events: [`Fault::StartAtOne`] breaks one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NoSequenceStart {
    Beginning,
    Time,
    Interval,
    LatestOfSchemaType,
}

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
    /// Queries leave out their limit.
    IgnoreLimit,
    /// Queries ask for one event more than their limit.
    LimitAboveByOne,
    /// Each stream yields its first event twice.
    DuplicateFirst,
    /// Each stream yields its second event twice.
    DuplicateSecond,
    /// Each stream yields its last event again before it ends.
    DuplicateLast,
    /// Each stream yields its second event before its first.
    SwapFirstTwo,
    /// Each stream ends after the number of events given.
    StopAfter(usize),
    /// Each stream ends after its first error.
    EndAfterError,
    /// Live queries are read as historical ones.
    LiveAsHistorical,
    /// Live queries from now are read as historical ones.
    NowAsHistorical,
    /// The first live query from now starts at the beginning.
    FirstNowFromBeginning,
    /// A live query from now also delivers the newest event before it.
    NowWithTheNewest,
    /// A live query from now also delivers the newest event before it, and
    /// each stream yields an event whose ID begins `racing` twice.
    RacingTwice,
    /// A live query from now also delivers the three newest events before it.
    NowFromEarlier,
    /// A live query from below the buffer's oldest entry yields its first
    /// event twice.
    BelowBufferTwice,
    /// A stream does not end when the store is closed.
    StreamsOutliveClose,
    /// Once a stream has been dropped, a close appends an event and closes
    /// nothing.
    DroppedStreamBlocksClose,
    /// Appends report success and store nothing.
    AppendsNothing,
    /// An append of aggregate type `system` reports success and stores
    /// nothing.
    AcceptsSystemType,
    /// An append of an event whose ID begins with the text given is
    /// refused.
    Refuse(&'static str),
    /// An append of an event with no ID given is refused.
    RefuseUnnamed,
    /// A wait for a sequence returns at once, whatever the sequence.
    WaitReturns,
    /// A wait for a sequence up to the one given returns at once.
    WaitReturnsUpTo(i64),
    /// An identical retry is answered as success with the first sequence.
    RetryAsSuccess,
    /// An identical retry is answered as success with the sequence above
    /// the first.
    RetryAsLaterSuccess,
    /// A duplicate's detail names the sequence above the one it holds.
    DetailOtherSeq,
    /// Every event read has the namespace `other`.
    NamespaceReplaced,
    /// Every event read has the aggregate type `other`.
    AggregateTypeReplaced,
    /// A stream reports its start one sequence above the store's, and
    /// sequence 1 for no start.
    StartAboveByOne,
    /// A stream reports no start, whatever the store's.
    StartAlwaysNone,
    /// A stream that the store refuses to report a start for reports no
    /// start.
    StartNeverRefused,
    /// A stream reports a start above sequence 2 as 2, as a store that
    /// clamps the start to its newest event would in the suite's case.
    StartAtMostTwo,
    /// A stream whose query starts as given reports sequence 1 for no
    /// start: one fault for each start, so that a case that leaves one
    /// out is refused (adversary, slice T21, L2b and L2c).
    StartAtOne(NoSequenceStart),
    /// A stream that reports no start reports instead the newest sequence
    /// the store held when the factory's `caught_up` last ran: the
    /// reader's position, which a case that reports no start must not
    /// give (adversary, slice T22, L3 and L4).
    StartAtCaughtUp,
    /// A stream's refusal to report a start as not started has another
    /// text than the store's.
    NotStartedRetold,
    /// A stream whose query starts at `LatestN` reports no start.
    LatestNStartNone,
    /// Every stream refuses to report a start.
    StartAlwaysRefused,
    /// A stream's start never comes.
    StartNeverReturns,
    /// A stream reports no start time, whatever the store's.
    StartTimeAlwaysNone,
    /// A stream that has no start time reports the clock's default start.
    StartTimeNeverNone,
    /// A stream reports no window, whatever the store's.
    WindowAlwaysNone,
    /// A stream reports an empty window, whatever the store's.
    WindowAlwaysEmpty,
    /// A stream that the store refused as not started ends in place of
    /// yielding the refusal.
    RefusalEndsStream,
    /// A stream yields an error before it ends.
    ErrorAtEnd,
    /// A stream yields an error after its first event, then goes on.
    ErrorAfterFirst,
    /// A stream yields each event 50 ms after the memory store gives it:
    /// slower than an append returns, which a store may be and keep the
    /// contracts.
    SlowDelivery,
    /// An append of an event whose ID begins with the text given never
    /// returns.
    AppendHangs(&'static str),
    /// An append of an event whose ID begins with the text given panics.
    AppendPanics(&'static str),
    /// A live query from the beginning, opened once an event is stored, is
    /// read as a live one from now that has ended: it never yields what was
    /// stored before it opened. Ending it, and not leaving it open, makes a
    /// case that reads a stored event fail at once rather than at its
    /// deadline (ninth factoring review, finding 111(a)).
    LiveFromNow,
    /// A refused append writes another event.
    RefusalWritesAnEvent,
    /// An append with an expiry also writes an event without one.
    ErasureWritesAnother,
    /// A read of an event that is not found names a sequence ten above.
    OtherSeqNotFound,
    /// A read by sequence finds nothing.
    NotFoundBySeq,
    /// Appends drop the event's expiry.
    DropErasure,
    /// Errors are of kind `Other` and carry no details.
    ErrorsAsOther,
    /// Errors carry no existing sequence.
    NoExistingSeq,
    /// Errors keep their kind, text and fields but carry no detail.
    NoDetail,
    /// Errors keep their kind, text and fields, but their detail is of
    /// another of Go's types: a duplicate's is a conflict, a conflict's a
    /// duplicate, and a not-found's a duplicate at the sequence not found.
    DetailOfAnotherType,
    /// Errors keep their kind, text and fields, but the detail of a
    /// duplicate or a conflict at no sequence names the sequence 1.
    DetailNamesASequence,
    /// Errors keep their kind, text and fields, but a conflict's detail
    /// gives the other reason.
    DetailOtherReason,
    /// Errors with no existing sequence carry the sequence 1.
    InventedExistingSeq,
    /// Errors carry no conflict reason.
    NoConflictReason,
    /// Errors read `the key is reserved`, which names no key.
    ErrorTextWithoutKey,
    /// The snapshot append fails after its builder has run.
    SnapshotFails,
    /// The factory's second close of a store panics.
    SecondClosePanics,
    /// Every time an application gives is read with its offset replaced
    /// by UTC: a query's start, and an expiry.
    OffsetsAsUtc,
    /// Errors read `the store refused`.
    ErrorTextReplaced,
    /// The data read is `{}`.
    DataReplaced,
    /// Every reference read holds the sequence 1.
    RefsAsFirstSeq,
    /// The field of the random payload read is changed, in the first event
    /// whose field holds something.
    Changed(Field),
    /// The snapshot append holds a lock that ordinary appends wait for.
    SnapshotLocks,
    /// The factory's unstarted store has been started.
    StartedAtFirst,
    /// A start's refusal is reported as success.
    StartIgnoresRefusal,
    /// A start's refusal reads `refused`.
    StartRefusalText,
    /// A close does nothing.
    CloseNothing,
    /// The factory's `caught_up` panics.
    CaughtUpPanics,
    /// The buffer evicts nothing.
    NoEviction,
    /// The buffer's oldest entry is the first of the 300 events the
    /// behind-consumer case appends.
    BufferFromFirstBehind,
}

/// A factory of [`FaultyStore`]s, with a buffer when `BUFFERED` and
/// streams from now that start at the reader's position when `READER`.
pub(super) struct Faulty<const BUFFERED: bool = false, const READER: bool = false> {
    fault: Fault,
    /// The highest sequence `buffer` last saw, and how often it has been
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

    /// What the fake buffer holds when `highest` is the newest event.
    fn held(&self, highest: Seq) -> Buffer {
        let mut last_seen = self
            .last_seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if last_seen.0 != Some(highest) {
            *last_seen = (Some(highest), 0);
        }
        last_seen.1 += 1;
        match (last_seen.1, self.fault) {
            (_, Fault::NoEviction) => Buffer::Holding(crate::seq(1)..=highest),
            (1, _) => Buffer::Empty,
            (2, _) => Buffer::Holding(crate::seq(1)..=crate::seq(1.max(highest.get() - 1))),
            (_, Fault::BufferFromFirstBehind) => {
                Buffer::Holding(crate::seq(1.max(highest.get() - 299))..=highest)
            }
            _ => Buffer::Holding(oldest_buffered(highest)..=highest),
        }
    }
}

/// How many of the behind-consumer suite's events the fake buffer holds.
const BUFFERED_EVENTS: i64 = 64;

/// The oldest entry of the fake buffer when `highest` is the newest.
pub(super) fn oldest_buffered(highest: Seq) -> Seq {
    crate::seq(1.max(highest.get() - BUFFERED_EVENTS + 1))
}

impl<const BUFFERED: bool, const READER: bool> StoreFactory for Faulty<BUFFERED, READER> {
    type Store = FaultyStore;

    const NOW_START: NowStart = if READER {
        NowStart::AfterReaderPosition
    } else {
        NowStart::AfterNewest
    };

    async fn store(&self, clock: ManualClock) -> FaultyStore {
        let store = self.unstarted(clock).await;
        assert!(store.inner().start().is_ok(), "a new store starts");
        store
    }

    async fn caught_up(&self, store: &FaultyStore) {
        assert!(self.fault != Fault::CaughtUpPanics, "caught_up was called");
        if self.fault == Fault::StartAtCaughtUp {
            store.caught_up_at(store.highest().await);
        }
    }

    async fn buffer(&self, store: &FaultyStore) -> Buffer {
        if !BUFFERED {
            return Buffer::Unbuffered;
        }
        match store.highest().await {
            Some(highest) => self.held(highest),
            None => Buffer::Empty,
        }
    }
}

/// A refused start of a [`FaultyStore`]: the memory store's, or `refused`
/// under [`Fault::StartRefusalText`].
#[derive(Debug)]
pub(super) struct FaultyStartError(String);

impl fmt::Display for FaultyStartError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl<const BUFFERED: bool, const READER: bool> LifecycleFactory for Faulty<BUFFERED, READER> {
    type StartError = FaultyStartError;

    async fn unstarted(&self, clock: ManualClock) -> FaultyStore {
        let store = FaultyStore::new(MemoryStore::with_clock(clock), self.fault);
        if self.fault == Fault::StartedAtFirst {
            assert!(store.inner().start().is_ok(), "a new store starts");
        }
        store
    }

    async fn start(&self, store: &FaultyStore) -> Result<(), FaultyStartError> {
        let started: Result<(), StartError> = store.inner().start();
        match (started, self.fault) {
            (_, Fault::StartIgnoresRefusal) | (Ok(()), _) => Ok(()),
            (Err(_), Fault::StartRefusalText) => Err(FaultyStartError("refused".to_owned())),
            (Err(error), _) => Err(FaultyStartError(error.to_string())),
        }
    }

    async fn close(&self, store: &FaultyStore) {
        let blocked =
            self.fault == Fault::DroppedStreamBlocksClose && store.dropped().load(Ordering::SeqCst);
        let closed_before = store.closes().fetch_add(1, Ordering::SeqCst) > 0;
        assert!(
            !(self.fault == Fault::SecondClosePanics && closed_before),
            "the store was closed twice"
        );
        if blocked {
            let _ = store
                .inner()
                .add_event(super::support::ordering("not-closed", "a"))
                .await;
        } else if self.fault != Fault::CloseNothing {
            store.inner().close();
        }
    }
}

/// A flag a stream sets when it is dropped.
pub(super) type Dropped = std::sync::Arc<AtomicBool>;
