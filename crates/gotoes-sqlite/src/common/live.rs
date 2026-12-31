//! Live streams: their registration with the store, how an append wakes
//! them, and how each reads on from its position, as the memory store's
//! (Go: `memorystore/live_stream.go`, `subscription.go`, `from_now.go`,
//! `latest_schema.go` and `store.go`). Which events a stream selects and
//! where it starts are the shared rules of `gotoes::query_rules`.
//!
//! A live stream holds no copy of the events: it is a position, a
//! sequence, and each poll reads, for each filter, the first row after it
//! that the filter selects (`sql::oldest`), and delivers the first of them
//! its query selects. An erasure that deletes rows does not move it. A
//! read that fails is yielded as an error, and the next poll reads again
//! from the same position. The registrations, the wake-up and the stream
//! are `gotoes-localstore`'s; this module gives them the store's read
//! ([`Reader`]).

use std::sync::Arc;

use gotoes::query_rules::Selection;
use gotoes::{Clock, Event, QueryOptions, Seq};
use gotoes_localstore::LiveSource;
use time::OffsetDateTime;

use super::database::Database;
use super::query::resolve;
use super::sql::{self, Candidates, Conditions};
use super::store::{Shared, Store};
use super::stream::LocalStream;
use crate::Error;

/// A live stream's read of the store's database.
pub(crate) struct Reader<D, C> {
    shared: Arc<Shared<D, C>>,
    /// What the stream's reads select in SQL.
    conditions: Conditions,
    /// The sequence the stream starts after, below which the selection of
    /// an `AfterSeq` or `LatestOfSchemaType` stream accepts nothing.
    start: Option<Seq>,
}

impl<D: Database, C: Clock> Store<D, C> {
    /// The stream of a live query: refused unless the store is started.
    /// Go: `QueryEvents` with `Stream` true.
    pub(crate) fn live(
        &self,
        filters: Vec<gotoes::Filter>,
        options: &QueryOptions,
        now: OffsetDateTime,
    ) -> Result<LocalStream<D, C>, Error> {
        let shared = self.shared();
        // Lock order, everywhere: lifecycle, database, subscribers.
        let lifecycle = shared.lifecycle();
        lifecycle.ensure_live().map_err(Error::from_local)?;
        let database = shared.database();
        let highest = sql::highest(&*database)?;
        let conditions = Conditions::new(filters, options);
        let (selection, resolved) = resolve(&*database, &conditions, options, highest, now)?;
        let subscription = shared.subscribers().register(selection);
        let reader = Reader {
            shared: Arc::clone(shared),
            conditions,
            start: resolved.start_after(),
        };
        Ok(LocalStream::live(
            reader,
            subscription,
            &resolved,
            options,
            highest,
        ))
    }
}

impl<D: Database, C: Clock> LiveSource for Reader<D, C> {
    type Error = Error;

    /// The first stored event after `after` that `selection` accepts at
    /// the clock's time now: the first row after it of each filter, and
    /// after the start; the first failed read ends the search.
    fn next_event(
        &self,
        after: Option<Seq>,
        selection: &Selection,
    ) -> Result<Option<Event>, Error> {
        let now = self.shared.clock.now();
        let candidates = Candidates {
            conditions: &self.conditions,
            after: after.max(self.start),
            now,
        };
        let accepted = |event: &Result<Event, Error>| {
            event
                .as_ref()
                .map_or(true, |event| selection.accepts(&event.metadata, now))
        };
        let database = self.shared.database();
        sql::oldest(&*database, &candidates, Some(1), |mut events| {
            events.find(accepted).transpose()
        })?
    }
}
