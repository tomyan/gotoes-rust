//! Queries: what a historical read returns, and reads by sequence, as the
//! memory store's (Go: `memorystore/store.go`, `QueryEvents`,
//! `GetEventBySeq`, `refuseUncommitted`, and the historical answer of
//! `from_now.go`). The selection, the `LatestN` cut and the start reported
//! are the shared rules of `gotoes::query_rules`, over the rows that the
//! statements of `crate::sql` select.

use std::iter;

use gotoes::query_rules::{ResolvedStart, Selection};
use gotoes::{
    Clock, Delivery, Event, EventNotFound, Filter, NotSupported, QueryOptions, Seq,
    SequenceNotCommitted, Start,
};
use rusqlite::Connection;
use time::OffsetDateTime;

use gotoes_localstore::Started;

use crate::sql::{self, Candidates, Conditions};
use crate::stream::LocalStream;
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
        let opened = self.try_open(filters.clone(), &options);
        self.stream_of(opened, filters, options)
    }

    /// The stream of the query of `filters` and `options` that `opened`
    /// gives: the stream it opened, the refusal, or the query held
    /// unresolved after a failed read.
    pub(crate) fn stream_of(
        &self,
        opened: Result<LocalStream<C>, Error>,
        filters: Vec<Filter>,
        options: QueryOptions,
    ) -> QueryStream<C> {
        match opened {
            Ok(stream) => QueryStream::opened(stream),
            Err(failure @ Error::Storage { .. }) => {
                QueryStream::unresolved(self.clone(), filters, options, failure)
            }
            Err(refusal) => QueryStream::refused(refusal),
        }
    }

    /// The query's events or live read, or its refusal or failed read.
    pub(crate) fn try_open(
        &self,
        filters: Vec<Filter>,
        options: &QueryOptions,
    ) -> Result<LocalStream<C>, Error> {
        let now = self.now();
        match options.delivery {
            Delivery::Historical(_) => self
                .historical(filters, options, now)
                .map(|(events, started)| LocalStream::historical(events, started)),
            Delivery::Live => self.live(filters, options, now),
            _ => Err(Error::NotSupported(NotSupported::new("this delivery"))),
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
            return Ok((Vec::new(), Started::after(highest)));
        }
        refuse_uncommitted(highest, options)?;
        let conditions = Conditions::new(filters, options);
        let (selection, resolved) = resolve(&connection, &conditions, options, highest, now)?;
        let started = Started::of(&resolved, &options.start);
        // A read of any start but `LatestN` reads from the start's lower
        // bound: after the sequence of an `AfterSeq` start, from the
        // boundary of a `LatestOfSchemaType` one; `None` for any other.
        let from_start = Candidates {
            conditions: &conditions,
            after: resolved.start_after(),
            now,
        };
        let events = if let Some(latest) = resolved.into_latest() {
            latest
        } else {
            selected(&connection, &from_start, &selection, options.limit)?
        };
        Ok((events, started))
    }

    /// The visible event with sequence `seq`. Go: `Store.GetEventBySeq`.
    pub(crate) fn event(&self, seq: Seq) -> Result<Event, Error> {
        let now = self.now();
        sql::event(&self.database(), seq)?
            // A read by sequence does not return an expired event. Go: the
            // expiry check of `GetEventBySeq`.
            .filter(|event| !event.metadata.is_expired(now))
            .ok_or(Error::EventNotFound(EventNotFound::new(seq)))
    }
}

/// The selection of `conditions`' filters from `options`' start. For a
/// `LatestOfSchemaType(t)` start it reads the boundary rows of `t`, one
/// for each filter, newest first (`sql::boundary`); for any other it
/// reads nothing.
fn selection(
    connection: &Connection,
    conditions: &Conditions,
    options: &QueryOptions,
    now: OffsetDateTime,
) -> Result<Selection, Error> {
    let filters = conditions.filters.clone();
    let selected = match &options.start {
        Start::LatestOfSchemaType(schema_type) => {
            let candidates = Candidates {
                conditions,
                after: None,
                now,
            };
            sql::boundary(connection, &candidates, schema_type, |events| {
                Selection::new(
                    filters,
                    options,
                    now,
                    events.map(|event| event.map_err(Failed)),
                )
            })?
        }
        _ => Selection::new(
            filters,
            options,
            now,
            iter::empty::<Result<Event, Failed>>(),
        ),
    };
    selected.map_err(|Failed(error)| error)
}

/// The selection of a query of `conditions` and `options` at `now`, and
/// where it starts, when the highest sequence given is `highest`.
pub(crate) fn resolve(
    connection: &Connection,
    conditions: &Conditions,
    options: &QueryOptions,
    highest: Option<Seq>,
    now: OffsetDateTime,
) -> Result<(Selection, ResolvedStart<Event>), Error> {
    let selection = selection(connection, conditions, options, now)?;
    let candidates = Candidates {
        conditions,
        after: None,
        now,
    };
    let start = resolve_start(connection, &candidates, &options.start, &selection, highest)?;
    Ok((selection, start))
}

/// Where a query of `selection` from `start` starts, when the highest
/// sequence given is `highest`. For a `LatestN(n)` start it reads the
/// newest `n` rows of each filter of `candidates`, newest first
/// (`sql::newest`); for any other it reads nothing.
fn resolve_start(
    connection: &Connection,
    candidates: &Candidates<'_>,
    start: &Start,
    selection: &Selection,
    highest: Option<Seq>,
) -> Result<ResolvedStart<Event>, Error> {
    let now = candidates.now;
    let resolved = match start {
        Start::LatestN(latest) => sql::newest(connection, candidates, latest.get(), |events| {
            ResolvedStart::new(
                selection,
                highest,
                now,
                events.map(|event| event.map_err(Failed)),
            )
        })?,
        _ => ResolvedStart::new(
            selection,
            highest,
            now,
            iter::empty::<Result<Event, Failed>>(),
        ),
    };
    resolved.map_err(|Failed(error)| error)
}

/// The rows of `candidates` that `selection` accepts, the oldest `limit`
/// of them: a historical read of any start but `LatestN`.
fn selected(
    connection: &Connection,
    candidates: &Candidates<'_>,
    selection: &Selection,
    limit: Option<std::num::NonZeroU32>,
) -> Result<Vec<Event>, Error> {
    let limit = limit.map(std::num::NonZeroU32::get);
    let now = candidates.now;
    let taken = limit.map_or(usize::MAX, |limit| {
        usize::try_from(limit).unwrap_or(usize::MAX)
    });
    sql::oldest(connection, candidates, limit, |events| {
        events
            .filter(|event| {
                event
                    .as_ref()
                    .map_or(true, |event| selection.accepts(&event.metadata, now))
            })
            .take(taken)
            .collect()
    })?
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
