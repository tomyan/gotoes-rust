//! Queries: what a historical read returns, and reads by sequence, as the
//! memory store's (Go: `memorystore/store.go`, `QueryEvents`,
//! `GetEventBySeq`, `refuseUncommitted`, and the historical answer of
//! `from_now.go`). The selection, the `LatestN` cut and the start reported
//! are the shared rules of `gotoes::query_rules`, over the rows read from
//! `SQLite`.

use gotoes::query_rules::{ResolvedStart, Selection};
use gotoes::{
    Clock, Delivery, Event, EventNotFound, Filter, NotSupported, QueryOptions, Seq,
    SequenceNotCommitted, Start,
};
use rusqlite::Connection;
use time::OffsetDateTime;

use crate::sql;
use crate::stream::Started;
use crate::{Error, QueryStream, SqliteStore};

#[cfg(test)]
#[path = "../../gotoes-memorystore/src/query/at_least_tests.rs"]
mod at_least_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/query/latest_schema_tests.rs"]
mod latest_schema_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/query/start_tests.rs"]
mod start_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/query/tests.rs"]
mod tests;

/// The error of a read the shared rules make: the store's error, which
/// the rules hand back as they get it, or their refusal of an `Interval`
/// start.
pub(crate) struct Failed(pub(crate) Error);

impl From<NotSupported> for Failed {
    fn from(refusal: NotSupported) -> Self {
        Self(Error::NotSupported(refusal))
    }
}

impl<C: Clock> SqliteStore<C> {
    /// The stream `filters` and `options` give. Go: `Store.QueryEvents`.
    pub(crate) fn query(&self, filters: Vec<Filter>, options: QueryOptions) -> QueryStream<C> {
        let options = options.resolve_time_start(self.now());
        self.open_query(filters, options)
    }

    /// The stream of a query whose time start is resolved: the query's
    /// events or live read, its refusal, or, when a read fails, the query
    /// held unresolved, to be tried again at the next poll.
    pub(crate) fn open_query(&self, filters: Vec<Filter>, options: QueryOptions) -> QueryStream<C> {
        let now = self.now();
        let opened = match options.delivery {
            Delivery::Historical(_) => self
                .historical(filters.clone(), &options, now)
                .map(|(events, started)| QueryStream::historical(events, started)),
            Delivery::Live => self.live(filters.clone(), &options, now),
            _ => Err(Error::NotSupported(NotSupported::new("this delivery"))),
        };
        match opened {
            Ok(stream) => stream,
            Err(failure @ Error::Storage { .. }) => {
                QueryStream::unresolved(self.clone(), filters, options, failure)
            }
            Err(refusal) => QueryStream::refused(refusal),
        }
    }

    /// The events a historical read returns, in sequence order, and where
    /// the read started. Go: `QueryEvents` with `Stream` false.
    fn historical(
        &self,
        filters: Vec<Filter>,
        options: &QueryOptions,
        now: OffsetDateTime,
    ) -> Result<(Vec<Event>, Started), Error> {
        let connection = self.database();
        let highest = sql::highest(&connection)?;
        // A historical `Now` read returns no event before the at-least
        // check and the selection, as Go's does (`from_now.go`), and
        // reports the highest sequence given.
        if options.start == Start::Now {
            let started = Started {
                after: highest,
                window: None,
                time: None,
            };
            return Ok((Vec::new(), started));
        }
        refuse_uncommitted(highest, options)?;
        let selection = selection(&connection, filters, options, now)?;
        let resolved = resolve(&connection, &selection, highest, now)?;
        let started = Started {
            after: resolved.start_after(),
            window: resolved.window(),
            time: time_of(&options.start),
        };
        let events = match resolved.into_latest() {
            Some(latest) => latest,
            None => selected(&connection, &selection, options, now)?,
        };
        Ok((events, started))
    }

    /// The visible event with sequence `seq`. Go: `Store.GetEventBySeq`.
    pub(crate) fn event(&self, seq: Seq) -> Result<Event, Error> {
        let now = self.now();
        sql::event(&self.database(), seq)?
            .filter(|event| !expired(event, now))
            .ok_or(Error::EventNotFound(EventNotFound::new(seq)))
    }
}

/// Whether `event` is expired at `now`: a read by sequence does not return
/// it. Go: the expiry check of `GetEventBySeq`.
fn expired(event: &Event, now: OffsetDateTime) -> bool {
    event.metadata.is_expired(now)
}

/// The selection of `filters` from `options`' start, over the stored
/// events newest first.
pub(crate) fn selection(
    connection: &Connection,
    filters: Vec<Filter>,
    options: &QueryOptions,
    now: OffsetDateTime,
) -> Result<Selection, Error> {
    sql::newest_first(connection, |events| {
        Selection::new(
            filters,
            options,
            now,
            events.map(|event| event.map_err(Failed)),
        )
    })?
    .map_err(|Failed(error)| error)
}

/// Where a query of `selection` starts, over the stored events newest
/// first, when the highest sequence given is `highest`.
pub(crate) fn resolve(
    connection: &Connection,
    selection: &Selection,
    highest: Option<Seq>,
    now: OffsetDateTime,
) -> Result<ResolvedStart<Event>, Error> {
    sql::newest_first(connection, |events| {
        ResolvedStart::new(
            selection,
            highest,
            now,
            events.map(|event| event.map_err(Failed)),
        )
    })?
    .map_err(|Failed(error)| error)
}

/// The stored events that `selection` accepts at `now`, the oldest
/// `options.limit` of them: a historical read of any start but `LatestN`.
fn selected(
    connection: &Connection,
    selection: &Selection,
    options: &QueryOptions,
    now: OffsetDateTime,
) -> Result<Vec<Event>, Error> {
    let limit = options.limit.map_or(usize::MAX, |limit| {
        usize::try_from(limit.get()).unwrap_or(usize::MAX)
    });
    sql::oldest_after(connection, None, |events| {
        events
            .filter(|event| {
                event
                    .as_ref()
                    .map_or(true, |event| selection.accepts(&event.metadata, now))
            })
            .take(limit)
            .collect()
    })?
}

/// The time a resolved start starts from: a `Time` start's, which an
/// `Interval` start has become; `None` for any other start.
pub(crate) const fn time_of(start: &Start) -> Option<OffsetDateTime> {
    match start {
        Start::Time(time) => Some(*time),
        _ => None,
    }
}

/// [`Error::SequenceNotCommitted`] when the read's target is above
/// `highest`, the highest sequence given. Go: `refuseUncommitted`.
fn refuse_uncommitted(highest: Option<Seq>, options: &QueryOptions) -> Result<(), Error> {
    match options.at_least_target() {
        Some(wanted) if highest < Some(wanted) => Err(Error::SequenceNotCommitted(
            SequenceNotCommitted::new(wanted, highest),
        )),
        _ => Ok(()),
    }
}
