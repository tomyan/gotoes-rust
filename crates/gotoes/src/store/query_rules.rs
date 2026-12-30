//! The rules by which a store that holds its own events selects them for
//! a query, finds where the query starts, and gives its window, written
//! once for every such store. The memory store uses them, and a store
//! that reads its events from `SQLite` can, so that the stores cannot
//! differ. Go: the private methods `eventMatchesFilters`,
//! `eventMatchesRange`, `eventMatchesQuery`,
//! `resolveLatestSchemaBoundaries` (`resolveLatestSchemaBoundary` since Go
//! `8fb72a1`), `liveStartCursor` and
//! `cursorBeforeLatestN` of `memorystore.Store`.
//!
//! A store hands the rules its stored events newest first, as an iterator
//! of results that it may read lazily, such as a cursor over
//! `ORDER BY seq DESC`. Each rule reads only for the starts that need it,
//! stops reading as soon as it can answer, and ends with the first failed
//! read. The iterator must yield the events in descending sequence order,
//! each once; the rules do not check it. The rules read only an event's
//! metadata: an item is a stored [`Event`](crate::Event), by reference or
//! owned, or an `Event<()>` holding metadata read without the payload.
//!
//! The PostgreSQL store resolves its starts in SQL and does not use these
//! rules.
//!
//! # Examples
//!
//! A historical read of the latest quote for one delivery, over events
//! held in a `Vec`:
//!
//! ```
//! use std::num::NonZeroU32;
//!
//! use gotoes::query_rules::{ResolvedStart, Selection};
//! use gotoes::{Event, EventKey, EventMetadata, Filter, NotSupported, QueryOptions, Seq, Start};
//! use serde_json::value::RawValue;
//! use time::OffsetDateTime;
//!
//! let now = OffsetDateTime::now_utc();
//! let quote = |seq: i64, delivery: &str| -> Result<Event, Box<dyn std::error::Error>> {
//!     let key = EventKey {
//!         owner: "carrier:acme".into(),
//!         namespace: "quotes".into(),
//!         aggregate_type: "delivery".into(),
//!         aggregate_id: delivery.into(),
//!         id: format!("quote-{seq}"),
//!     };
//!     let metadata = EventMetadata::new(Seq::try_from(seq)?, key, now, "quote_received_v1");
//!     Ok(Event { metadata, data: RawValue::from_string(r#"{"price":"12.50"}"#.into())? })
//! };
//! let events = vec![quote(1, "delivery-1")?, quote(2, "delivery-2")?, quote(3, "delivery-1")?];
//!
//! let filters = vec![Filter::default().with_aggregate_ids(["delivery-1"])];
//! let options = QueryOptions::default().with_start(Start::LatestN(NonZeroU32::MIN));
//! // The events held in memory: a read that cannot fail.
//! let newest_first = || events.iter().rev().map(Ok::<_, NotSupported>);
//! let selection = Selection::new(filters, &options, now, newest_first())?;
//! let highest = events.last().map(|event| event.metadata.seq);
//! let start = ResolvedStart::new(&selection, highest, now, newest_first())?;
//!
//! assert_eq!(start.start_after(), Some(Seq::try_from(2)?));
//! let latest = start.into_latest().unwrap_or_default();
//! assert_eq!(latest.len(), 1);
//! assert_eq!(latest[0].metadata.id, "quote-3");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::num::NonZeroU32;

use time::OffsetDateTime;

use crate::{
    Delivery, EventMetadata, Filter, NotSupported, QueryOptions, Seq, Start, matches_filters,
};
use boundaries::Boundary;

mod boundaries;
mod start;

#[cfg(test)]
mod boundaries_tests;
#[cfg(test)]
mod fixture_tests;
#[cfg(test)]
mod latest_n_tests;
#[cfg(test)]
mod start_tests;
#[cfg(test)]
mod tests;

pub use start::ResolvedStart;

/// The events a query selects, apart from a `LatestN` cut and where a
/// live stream starts: the one rule a store's historical read, its live
/// stream and an append's wake-up of that stream all apply, so that an
/// append never fails to wake a stream for an event the stream would
/// deliver. It also keeps what [`ResolvedStart`] needs of the query's
/// options. Go: `eventMatchesFilters`, `eventMatchesRange` and
/// `eventMatchesQuery` (`memorystore/store.go`, `latest_schema.go`).
#[derive(Debug, Clone)]
pub struct Selection {
    filters: Vec<Filter>,
    rule: Rule,
    to_seq: Option<Seq>,
    start: Start,
    limit: Option<NonZeroU32>,
    historical: bool,
}

/// What a start adds to the filters.
#[derive(Debug, Clone)]
enum Rule {
    /// The filters alone: `Beginning`, `LatestN` and `Now`, whose starts
    /// are a cut or a position, not a rule.
    Filters,
    /// After a sequence: `AfterSeq`.
    After(Seq),
    /// Created at or after a time: `Time`.
    CreatedFrom(OffsetDateTime),
    /// From the boundary of the whole filter list: `LatestOfSchemaType`.
    FromBoundary(Boundary),
}

impl Selection {
    /// The selection of `filters` from `options`' start, not above its
    /// `to_seq`. For a `LatestOfSchemaType(t)` start it reads
    /// `newest_first`, the store's events in descending sequence order,
    /// until it finds the boundary of the whole filter list (founder
    /// decision 103), the latest event of `t` not expired at `now` and not
    /// above `to_seq` that some filter accepts with its schema types left
    /// out, or the events end; for any other start it does not read it.
    /// Go: `resolveLatestSchemaBoundary` at `8fb72a1`.
    ///
    /// # Errors
    ///
    /// The first `Err` that `newest_first` yields; and [`NotSupported`],
    /// converted to `X`, for an `Interval` start: the store resolves it to
    /// a time first, with [`QueryOptions::resolve_time_start`].
    pub fn new<E, X>(
        filters: Vec<Filter>,
        options: &QueryOptions,
        now: OffsetDateTime,
        newest_first: impl IntoIterator<Item = Result<E, X>>,
    ) -> Result<Self, X>
    where
        E: AsRef<EventMetadata>,
        X: From<NotSupported>,
    {
        let rule = match &options.start {
            Start::Beginning | Start::LatestN(_) | Start::Now => Rule::Filters,
            Start::AfterSeq(after) => Rule::After(*after),
            Start::Time(from) => Rule::CreatedFrom(*from),
            Start::LatestOfSchemaType(schema_type) => Rule::FromBoundary(Boundary::resolve(
                &filters,
                schema_type,
                options.to_seq,
                now,
                newest_first,
            )?),
            Start::Interval(_) => return Err(NotSupported::new("this start").into()),
        };
        Ok(Self {
            filters,
            rule,
            to_seq: options.to_seq,
            start: options.start.clone(),
            limit: options.limit,
            historical: matches!(options.delivery, Delivery::Historical(_)),
        })
    }

    /// Whether the event of `metadata` is selected at `now`: it is not
    /// expired at `now`, not above the query's `to_seq`, and the start's
    /// rule and the filters accept it. For `LatestOfSchemaType` the rule
    /// is that the event is at or above the boundary, when there is one:
    /// the boundary event too is selected only if the filters, schema
    /// types included, accept it (founder decision 106).
    #[must_use]
    pub fn accepts(&self, metadata: &EventMetadata, now: OffsetDateTime) -> bool {
        if !within(metadata, self.to_seq, now) {
            return false;
        }
        match &self.rule {
            Rule::Filters => matches_filters(metadata, &self.filters),
            Rule::After(after) => metadata.seq > *after && matches_filters(metadata, &self.filters),
            Rule::CreatedFrom(from) => {
                metadata.created >= *from && matches_filters(metadata, &self.filters)
            }
            Rule::FromBoundary(boundary) => boundary.selects(metadata, &self.filters),
        }
    }

    /// The start of a `LatestOfSchemaType` selection
    /// (`Boundary::start_after`); `None` for any other start.
    fn boundary_start(&self) -> Option<Seq> {
        match &self.rule {
            Rule::FromBoundary(boundary) => boundary.start_after(),
            _ => None,
        }
    }
}

impl From<Vec<Filter>> for Selection {
    /// The selection of every event `filters` accept that is not expired,
    /// from the beginning, with no `to_seq`: what a snapshot holds. Go:
    /// `snapshotOf`.
    fn from(filters: Vec<Filter>) -> Self {
        Self {
            filters,
            rule: Rule::Filters,
            to_seq: None,
            start: Start::Beginning,
            limit: None,
            historical: true,
        }
    }
}

/// Whether the event of `metadata` is one a read sees: not expired at
/// `now` and not above `to_seq`. Go: `eventMatchesRange` with only
/// `ToSequence` set.
fn within(metadata: &EventMetadata, to_seq: Option<Seq>, now: OffsetDateTime) -> bool {
    !metadata.is_expired(now) && to_seq.is_none_or(|to_seq| metadata.seq <= to_seq)
}
