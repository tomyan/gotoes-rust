//! Queries: what a historical read returns, and reads by sequence. Go:
//! `memorystore/store.go` (`QueryEvents`, `GetEventBySeq`,
//! `refuseUncommitted`) and the historical answer of `from_now.go`.

use gotoes::{
    Clock, Delivery, Event, EventNotFound, Filter, NotSupported, QueryOptions, Seq,
    SequenceNotCommitted, Start,
};
use time::OffsetDateTime;

use crate::live::cursor::reported_start;
use crate::sql;
use crate::store::{Needs, State};
use crate::stream::Started;
use crate::visibility::{ReadRange, expired};
use crate::window::window_of;
use crate::{Error, QueryStream, SqliteStore};

impl<C: Clock + 'static> SqliteStore<C> {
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
        let database = self.database();
        if options.start == Start::Now {
            let started = Started {
                after: sql::highest(&database)?,
                window: None,
            };
            return Ok((Vec::new(), started));
        }
        refuse_uncommitted(sql::highest(&database)?, options)?;
        let range = ReadRange {
            to_seq: options.to_seq,
            now,
        };
        let (state, selection) =
            State::resolve(&database, filters, &options.start, &range, Needs::All)?;
        drop(database);
        let selected: Vec<&Event> = selection.select(&state.events, now).collect();
        let keep = match &options.start {
            Start::LatestN(latest) => usize::try_from(latest.get()).unwrap_or(usize::MAX),
            _ => usize::MAX,
        };
        let skip = selected.len().saturating_sub(keep);
        let limit = options.limit.map_or(usize::MAX, |limit| {
            usize::try_from(limit.get()).unwrap_or(usize::MAX)
        });
        let events: Vec<Event> = selected
            .into_iter()
            .skip(skip)
            .take(limit)
            .cloned()
            .collect();
        let started = Started {
            after: reported_start(&state, &selection, &options.start, now, None),
            window: matches!(options.start, Start::LatestN(_)).then(|| window_of(&events)),
        };
        Ok((events, started))
    }

    /// The visible event with sequence `seq`, the caller's own copy. Go:
    /// `Store.GetEventBySeq`.
    pub(crate) fn event(&self, seq: Seq) -> Result<Event, Error> {
        let now = self.shared().clock.now();
        let event = sql::event(&self.database(), seq)?;
        event
            .filter(|event| !expired(event, now))
            .ok_or(Error::EventNotFound(EventNotFound::new(seq)))
    }
}

/// [`Error::SequenceNotCommitted`] when the read's target is above the
/// highest sequence assigned. Go: `refuseUncommitted`.
fn refuse_uncommitted(highest: Option<Seq>, options: &QueryOptions) -> Result<(), Error> {
    match options.at_least_target() {
        Some(wanted) if highest < Some(wanted) => Err(Error::SequenceNotCommitted(
            SequenceNotCommitted::new(wanted, highest),
        )),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod at_least_tests;
#[cfg(test)]
mod latest_schema_tests;
#[cfg(test)]
mod start_tests;
#[cfg(test)]
mod tests;
