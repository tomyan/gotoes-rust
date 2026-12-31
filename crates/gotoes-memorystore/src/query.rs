//! Queries: what a historical read returns, and reads by sequence. Go:
//! `memorystore/store.go` (`QueryEvents`, `GetEventBySeq`,
//! `refuseUncommitted`) and the historical answer of `from_now.go`. The
//! selection, the `LatestN` cut and the start reported are the shared
//! rules of `gotoes::query_rules`.

use std::convert::Infallible;

use gotoes::query_rules::{ResolvedStart, Selection};
use gotoes::{
    Clock, Delivery, Event, EventNotFound, Filter, NotSupported, QueryOptions, Seq,
    SequenceNotCommitted, Start,
};
use time::OffsetDateTime;

use crate::store::{State, newest_first};
use crate::stream::Started;
use crate::{Error, MemoryStore, QueryStream};

#[cfg(test)]
mod at_least_tests;
#[cfg(test)]
mod latest_schema_tests;
#[cfg(test)]
mod start_tests;
#[cfg(test)]
mod tests;

impl<C: Clock + 'static> MemoryStore<C> {
    /// The stream `filters` and `options` give. Go: `Store.QueryEvents`.
    pub(crate) fn query(&self, filters: Vec<Filter>, options: QueryOptions) -> QueryStream<C> {
        let now = self.shared().clock.now();
        let options = options.resolve_time_start(now);
        match options.delivery {
            Delivery::Historical(_) => self
                .historical(filters, &options, now)
                .map_or_else(QueryStream::refused, |(events, started)| {
                    QueryStream::historical(events, started)
                }),
            Delivery::Live => self.live(filters, &options, now),
            _ => QueryStream::refused(Error::NotSupported(NotSupported::new("this delivery"))),
        }
    }

    /// The events a historical read returns, in sequence order, each the
    /// caller's own copy, and where the read started: the start a live
    /// read of the same events reports, and the window of a `LatestN`
    /// read. Go: `QueryEvents` with `Stream` false.
    fn historical(
        &self,
        filters: Vec<Filter>,
        options: &QueryOptions,
        now: OffsetDateTime,
    ) -> Result<(Vec<Event>, Started), Error> {
        let state = self.read();
        // A historical `Now` read returns no event before the at-least
        // check and the selection, as Go's does (`from_now.go`); it reports
        // the start `ResolvedStart::start_after` gives for `Now`: the
        // highest sequence assigned.
        if options.start == Start::Now {
            let started = Started {
                after: state.highest,
                window: None,
                time: None,
            };
            return Ok((Vec::new(), started));
        }
        refuse_uncommitted(&state, options)?;
        let (selection, resolved) = resolve(&state, filters, options, now)?;
        let started = Started::of(&resolved, &options.start);
        let events = resolved.into_latest().map_or_else(
            || selected(&state, &selection, options, now),
            |latest| latest.into_iter().cloned().collect(),
        );
        Ok((events, started))
    }

    /// The visible event with sequence `seq`, the caller's own copy. Go:
    /// `Store.GetEventBySeq`.
    pub(crate) fn event(&self, seq: Seq) -> Result<Event, Error> {
        let now = self.shared().clock.now();
        let state = self.read();
        state
            .event(seq)
            .filter(|event| !expired(event, now))
            .cloned()
            .ok_or(Error::EventNotFound(EventNotFound::new(seq)))
    }
}

/// The events of `state` that `selection` accepts at `now`, the oldest
/// `options.limit` of them, copied: a historical read of any start but
/// `LatestN`.
fn selected(
    state: &State,
    selection: &Selection,
    options: &QueryOptions,
    now: OffsetDateTime,
) -> Vec<Event> {
    let limit = options.limit.map_or(usize::MAX, |limit| {
        usize::try_from(limit.get()).unwrap_or(usize::MAX)
    });
    state
        .events
        .iter()
        .filter(|event| selection.accepts(&event.metadata, now))
        .take(limit)
        .cloned()
        .collect()
}

/// Whether `event` is expired at `now`: a read by sequence does not return
/// it. Go: the expiry check of `GetEventBySeq`.
fn expired(event: &Event, now: OffsetDateTime) -> bool {
    event.metadata.is_expired(now)
}

/// What a query of `filters` and `options` selects from `state` at `now`,
/// and where it starts: the rules of `gotoes::query_rules`, applied once
/// for a historical read and a live stream alike. [`Error::NotSupported`]
/// for a start the selection refuses.
pub(crate) fn resolve<'a>(
    state: &'a State,
    filters: Vec<Filter>,
    options: &QueryOptions,
    now: OffsetDateTime,
) -> Result<(Selection, ResolvedStart<&'a Event>), Error> {
    let selection =
        Selection::new(filters, options, now, newest_first(state)).map_err(Error::NotSupported)?;
    let Ok(resolved) = ResolvedStart::new(
        &selection,
        state.highest,
        now,
        newest_first::<Infallible>(state),
    );
    Ok((selection, resolved))
}

/// [`Error::SequenceNotCommitted`] when the read's target is above the
/// highest sequence assigned. Go: `refuseUncommitted`.
fn refuse_uncommitted(state: &State, options: &QueryOptions) -> Result<(), Error> {
    match options.at_least_target() {
        Some(wanted) if state.highest < Some(wanted) => Err(Error::SequenceNotCommitted(
            SequenceNotCommitted::new(wanted, state.highest),
        )),
        _ => Ok(()),
    }
}
