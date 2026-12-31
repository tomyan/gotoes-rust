//! Live streams: their registration with the store, how an append wakes
//! them, and how each reads on from its position, as the memory store's
//! (Go: `memorystore/live_stream.go`, `subscription.go`, `from_now.go`,
//! `latest_schema.go` and `store.go`). Which events a stream selects and
//! where it starts are the shared rules of `gotoes::query_rules`.
//!
//! A live stream holds no copy of the events: it is a position, a
//! sequence, and each poll reads, for each filter, the first row after it
//! that the filter selects (`sql::oldest`), and delivers the first of them
//! its query selects. An erasure that deletes rows does
//! not move it. An append wakes each stream whose selection accepts an
//! appended event; a stream registers its waker before it reads, so an
//! append either commits before the read or wakes the stream after it. A
//! read that fails is yielded as an error, and the next poll reads again
//! from the same position.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Waker};

use gotoes::query_rules::Selection;
use gotoes::{Clock, Event, QueryOptions, Seq, StreamEvent, StreamPosition, StreamState};
use time::OffsetDateTime;

use crate::query::resolve;
use crate::sql::{self, Candidates, Conditions};
use crate::store::Shared;
use crate::stream::Started;
use crate::{Error, QueryStream, SqliteStore};

#[cfg(test)]
#[path = "../../gotoes-memorystore/src/live/contract_tests.rs"]
mod contract_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/live/race_tests.rs"]
mod race_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/live/reported_start_tests.rs"]
mod reported_start_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/live/start_tests.rs"]
mod start_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/live/tests.rs"]
mod tests;

/// The live streams registered with a store. Go: `Store.subscriptions`
/// and `nextSubID`, guarded by `subMu`.
#[derive(Default)]
pub(crate) struct Subscribers {
    next_id: u64,
    registered: HashMap<u64, Arc<Subscription>>,
}

/// A live stream's registration: what it selects, the waker of its last
/// poll, and whether the store has closed it. Go: `subscription`.
pub(crate) struct Subscription {
    selection: Selection,
    waker: Mutex<Option<Waker>>,
    closed: AtomicBool,
}

/// A live stream's read of the store. Go: `liveEventStream`.
pub(crate) struct LiveRead<C> {
    shared: Arc<Shared<C>>,
    id: u64,
    subscription: Arc<Subscription>,
    /// What the stream's reads select in SQL.
    conditions: Conditions,
    /// The sequence of the last event delivered, or where the stream
    /// starts; `None` before the first event.
    position: Option<Seq>,
    /// The highest sequence assigned when the stream was made: an event
    /// above it is online.
    opened_at: Option<Seq>,
    /// The sequence the stream reports it starts after
    /// (`crate::start::Starts`), which for an `AfterSeq` or
    /// `LatestOfSchemaType` start is not always the position.
    start: Option<Seq>,
    /// How many more events the stream yields before it ends, under the
    /// query's limit; `None` for no limit.
    remaining: Option<u32>,
}

impl<C: Clock> SqliteStore<C> {
    /// The stream of a live query: refused unless the store is started.
    /// Go: `QueryEvents` with `Stream` true.
    pub(crate) fn live(
        &self,
        filters: Vec<gotoes::Filter>,
        options: &QueryOptions,
        now: OffsetDateTime,
    ) -> Result<QueryStream<C>, Error> {
        let shared = self.shared();
        // Lock order, everywhere: lifecycle, database, subscribers.
        let lifecycle = shared.lifecycle();
        lifecycle.live_refusal()?;
        let connection = shared.database();
        let highest = sql::highest(&connection)?;
        let conditions = Conditions::new(filters, options);
        let (selection, resolved) = resolve(&connection, &conditions, options, highest, now)?;
        let position = resolved.position();
        let start = resolved.start_after();
        let window = resolved.window();
        let subscription = Arc::new(Subscription {
            selection,
            waker: Mutex::new(None),
            closed: AtomicBool::new(false),
        });
        let id = shared.subscribers().register(Arc::clone(&subscription));
        let started = Started {
            after: start,
            window,
            time: crate::query::time_of(&options.start),
        };
        let read = LiveRead {
            shared: Arc::clone(shared),
            id,
            subscription,
            conditions,
            position,
            opened_at: highest,
            start,
            remaining: options.limit.map(std::num::NonZeroU32::get),
        };
        Ok(QueryStream::live(read, started))
    }
}

impl Subscribers {
    /// Registers `subscription` and returns its identity.
    fn register(&mut self, subscription: Arc<Subscription>) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.registered.insert(id, subscription);
        id
    }

    /// Wakes every stream whose selection accepts one of `appended` at
    /// `now`. Go: `notifySubscribers`.
    pub(crate) fn wake(&self, appended: &[Event], now: OffsetDateTime) {
        for subscription in self.registered.values() {
            if appended
                .iter()
                .any(|event| subscription.selection.accepts(&event.metadata, now))
            {
                subscription.wake();
            }
        }
    }

    /// Closes every registered stream and forgets them. Go: the streams
    /// `Lifecycle.Close` closes.
    pub(crate) fn close_all(&mut self) {
        for (_, subscription) in self.registered.drain() {
            subscription.closed.store(true, Ordering::SeqCst);
            subscription.wake();
        }
    }

    /// The number of registered streams.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.registered.len()
    }
}

impl Subscription {
    /// Wakes the stream's last poll, if one is waiting. Go: `signal`.
    fn wake(&self) {
        let waker = self
            .waker
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    /// Keeps `waker` for the next wake.
    fn wait_with(&self, waker: &Waker) {
        let mut held = self.waker.lock().unwrap_or_else(PoisonError::into_inner);
        match held.as_mut() {
            Some(held) => held.clone_from(waker),
            None => *held = Some(waker.clone()),
        }
    }
}

impl<C: Clock> LiveRead<C> {
    /// The next event, the refusal of a closed stream, a wait, or `None`
    /// once the stream has yielded as many events as its limit allows. Go:
    /// `liveEventStream.Next`, less the limit, which Go does not have.
    pub(crate) fn poll_next(
        &mut self,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<StreamEvent, Error>>> {
        if self.remaining == Some(0) {
            return Poll::Ready(None);
        }
        self.poll_event(context).map(|item| {
            if item.is_ok() {
                self.remaining = self.remaining.map(|remaining| remaining.saturating_sub(1));
            }
            Some(item)
        })
    }

    /// The next event, the refusal of a closed stream, or a wait.
    fn poll_event(&mut self, context: &mut Context<'_>) -> Poll<Result<StreamEvent, Error>> {
        // The waker is kept before the checks, so that a close or an
        // append after them wakes this poll's task.
        self.subscription.wait_with(context.waker());
        if self.subscription.closed.load(Ordering::SeqCst) {
            return Poll::Ready(Err(Error::StreamClosed));
        }
        let event = match self.next_selected() {
            Ok(Some(event)) => event,
            Ok(None) => return Poll::Pending,
            Err(error) => return Poll::Ready(Err(error)),
        };
        let seq = event.metadata.seq;
        self.position = Some(seq);
        let state = StreamState::default()
            .with_online(Some(seq) > self.opened_at)
            .with_position(StreamPosition::default().with_seq(seq));
        Poll::Ready(Ok(StreamEvent { event, state }))
    }

    /// The first stored event after the position that the stream selects:
    /// the first row after it of each filter, and after the start, below
    /// which the selection of an `AfterSeq` or `LatestOfSchemaType` stream
    /// accepts nothing; the first failed read ends the search.
    fn next_selected(&self) -> Result<Option<Event>, Error> {
        let now = self.shared.clock.now();
        let selection = &self.subscription.selection;
        let candidates = Candidates {
            conditions: &self.conditions,
            after: self.position.max(self.start),
            now,
        };
        let accepted = |event: &Result<Event, Error>| {
            event
                .as_ref()
                .map_or(true, |event| selection.accepts(&event.metadata, now))
        };
        let database = self.shared.database();
        sql::oldest(&database, &candidates, Some(1), |mut events| {
            events.find(accepted).transpose()
        })?
    }
}

impl<C> LiveRead<C> {
    /// Where the stream is: the sequence of the last event delivered, or
    /// where it starts.
    pub(crate) fn position(&self) -> Option<Seq> {
        self.position
    }

    /// The sequence the stream starts after, or [`Error::StreamClosed`]
    /// once the store has closed it, as a poll yields then.
    pub(crate) fn start(&self) -> Result<Option<Seq>, Error> {
        if self.subscription.closed.load(Ordering::SeqCst) {
            return Err(Error::StreamClosed);
        }
        Ok(self.start)
    }
}

impl<C> Drop for LiveRead<C> {
    /// Removes the stream's registration, so that appends no longer test
    /// it. Go: `liveEventStream.Close`.
    fn drop(&mut self) {
        self.shared.subscribers().registered.remove(&self.id);
    }
}
