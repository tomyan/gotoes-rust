//! Live streams: their registration with the store, how an append wakes
//! them, and how each reads on from its position. Go:
//! `memorystore/live_stream.go`, `subscription.go`, `from_now.go`
//! (`createFromNowLiveStream`), `createLatestSchemaLiveStream`
//! (`latest_schema.go`), and `createLiveStream`, `liveStartCursor`,
//! `cursorBeforeLatestN`, `notifySubscribers` and `removeSubscription`
//! (`store.go`). Which events a stream selects and where it starts are
//! the shared rules of `gotoes::query_rules`, which `liveStartCursor` and
//! `cursorBeforeLatestN` are ported to.
//!
//! A live stream holds no copy of the events: it is a position in the
//! store's events, and each poll delivers the next event after it that
//! the query selects. The position is a sequence, not an index, so an
//! erasure that removes events does not move it. The registrations, the
//! wake-up and the stream are `gotoes-localstore`'s; this module gives
//! them the store's read ([`Reader`]).

use std::convert::Infallible;
use std::sync::Arc;

use gotoes::query_rules::Selection;
use gotoes::{Clock, Event, QueryOptions, Seq};
use gotoes_localstore::LiveSource;
use time::OffsetDateTime;

use crate::store::Shared;
use crate::{MemoryStore, QueryStream};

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

/// A live stream's read of the store's events.
pub(crate) struct Reader<C> {
    shared: Arc<Shared<C>>,
}

impl<C: Clock + 'static> MemoryStore<C> {
    /// The stream of a live query: refused unless the store is started.
    /// Go: `QueryEvents` with `Stream` true.
    pub(crate) fn live(
        &self,
        filters: Vec<gotoes::Filter>,
        options: &QueryOptions,
        now: OffsetDateTime,
    ) -> QueryStream<C> {
        let shared = self.shared();
        // Lock order, everywhere: lifecycle, state, subscribers.
        let lifecycle = shared.lifecycle();
        if let Err(refusal) = lifecycle.ensure_live() {
            return QueryStream::refused(refusal);
        }
        let state = shared.read();
        let (selection, resolved) = match crate::query::resolve(&state, filters, options, now) {
            Ok(resolved) => resolved,
            Err(refusal) => return QueryStream::refused(refusal),
        };
        let subscription = shared.subscribers().register(selection);
        let reader = Reader {
            shared: Arc::clone(shared),
        };
        let live = gotoes_localstore::QueryStream::live(
            reader,
            subscription,
            &resolved,
            options,
            state.highest,
        );
        QueryStream::of(live)
    }
}

impl<C: Clock> LiveSource for Reader<C> {
    type Error = Infallible;

    /// The first stored event after `after` that `selection` accepts at
    /// the clock's time now, copied. Go: `liveEventStream.Next`'s read.
    fn next_event(
        &self,
        after: Option<Seq>,
        selection: &Selection,
    ) -> Result<Option<Event>, Infallible> {
        let now = self.shared.clock.now();
        let state = self.shared.read();
        Ok(state
            .events_after(after)
            .iter()
            .find(|event| selection.accepts(&event.metadata, now))
            .cloned())
    }
}
