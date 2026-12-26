//! Live streams: their registration with the store, how an append wakes
//! them, and how each reads on from its position. Go:
//! `memorystore/live_stream.go`, `subscription.go`, `from_now.go`
//! (`createFromNowLiveStream`), `createLatestSchemaLiveStream`
//! (`latest_schema.go`), and `createLiveStream`, `liveStartCursor`,
//! `cursorBeforeLatestN`, `notifySubscribers` and `removeSubscription`
//! (`store.go`).
//!
//! A live stream holds no copy of the events: it is a position in the
//! store's events, and each poll delivers the next event after it that
//! the query selects. The position is a sequence, not an index, so an
//! erasure that removes events does not move it. An append wakes each
//! stream whose selection accepts an appended event; a stream registers
//! its waker before it reads, so an append either lands before the read
//! sees the events or wakes the stream after it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Waker};

use gotoes::{Clock, Event, QueryOptions, Seq, StreamEvent, StreamPosition, StreamState};
use time::OffsetDateTime;

use crate::selection::Selection;
use crate::sql;
use crate::store::{Needs, Shared, State};
use crate::stream::Started;
use crate::visibility::ReadRange;
use crate::window::live_window;
use crate::{Error, QueryStream, SqliteStore};
use cursor::{reported_start, start_position};

pub(crate) mod cursor;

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
    /// The sequence of the last event delivered, or where the stream
    /// starts; `None` before the first event.
    position: Option<Seq>,
    /// The highest sequence assigned when the stream was made: an event
    /// above it is online.
    opened_at: Option<Seq>,
    /// The sequence the stream reports it starts after: Go's cursor, which
    /// for an `AfterSeq` or `LatestN` start is not the position.
    start: Option<Seq>,
    /// How many more events the stream yields before it ends, under the
    /// query's limit; `None` for no limit.
    remaining: Option<u32>,
}

impl<C: Clock + 'static> SqliteStore<C> {
    /// The stream of a live query: refused unless the store is started.
    /// Go: `QueryEvents` with `Stream` true.
    pub(crate) fn live(
        &self,
        filters: Vec<gotoes::Filter>,
        options: &QueryOptions,
        now: OffsetDateTime,
    ) -> QueryStream<C> {
        self.open_live(filters, options, now)
            .unwrap_or_else(QueryStream::refused)
    }

    /// The stream of a live query, or its refusal.
    fn open_live(
        &self,
        filters: Vec<gotoes::Filter>,
        options: &QueryOptions,
        now: OffsetDateTime,
    ) -> Result<QueryStream<C>, Error> {
        let shared = self.shared();
        // Lock order, everywhere: lifecycle, database, subscribers.
        let lifecycle = shared.lifecycle();
        lifecycle.live_refusal()?;
        let database = shared.database();
        let range = ReadRange {
            to_seq: options.to_seq,
            now,
        };
        let (state, selection) =
            State::resolve(&database, filters, &options.start, &range, Needs::None)?;
        let position = start_position(&state, &selection, &options.start, now);
        let start = reported_start(&state, &selection, &options.start, now, position);
        let window = live_window(&state, &selection, options, now);
        let subscription = Arc::new(Subscription {
            selection,
            waker: Mutex::new(None),
            closed: AtomicBool::new(false),
        });
        let id = shared.subscribers().register(Arc::clone(&subscription));
        let read = LiveRead {
            shared: Arc::clone(shared),
            id,
            subscription,
            position,
            opened_at: state.highest,
            start,
            remaining: options.limit.map(std::num::NonZeroU32::get),
        };
        Ok(QueryStream::live(
            read,
            Started {
                after: start,
                window,
            },
        ))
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
                .any(|event| subscription.selection.accepts(event, now))
            {
                subscription.wake();
            }
        }
    }

    /// The number of registered streams.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.registered.len()
    }

    /// Closes every registered stream and forgets them. Go: the streams
    /// `Lifecycle.Close` closes.
    pub(crate) fn close_all(&mut self) {
        for (_, subscription) in self.registered.drain() {
            subscription.closed.store(true, Ordering::SeqCst);
            subscription.wake();
        }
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
        let now = self.shared.clock.now();
        let next = sql::first_after(&self.shared.database(), self.position, |event| {
            self.subscription.selection.accepts(event, now)
        });
        let event = match next {
            Ok(Some(event)) => event,
            Ok(None) => return Poll::Pending,
            Err(refusal) => return Poll::Ready(Err(refusal)),
        };
        let seq = event.metadata.seq;
        self.position = Some(seq);
        let state = StreamState::default()
            .with_online(Some(seq) > self.opened_at)
            .with_position(StreamPosition::default().with_seq(seq));
        Poll::Ready(Ok(StreamEvent { event, state }))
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

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod race_tests;
#[cfg(test)]
mod reported_start_tests;
#[cfg(test)]
mod start_tests;
#[cfg(test)]
mod tests;
