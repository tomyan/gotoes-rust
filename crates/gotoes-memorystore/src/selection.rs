//! Which stored events a query selects: the one rule a historical read, a
//! live stream and an append's wake-up of that stream all use, so that an
//! append never fails to wake a stream for an event the stream would
//! deliver. Go: `eventMatchesFilters`, `eventMatchesRange`
//! (`memorystore/store.go`) and `eventMatchesQuery`
//! (`memorystore/latest_schema.go`).

use gotoes::{Event, Filter, Seq, Start, matches_filters};
use time::OffsetDateTime;

use crate::Error;
use crate::latest_schema::LatestSchemaBoundaries;
use crate::store::State;

/// The events a query selects, apart from a `LatestN` cut and where a
/// live stream starts.
pub(crate) struct Selection {
    filters: Vec<Filter>,
    rule: Rule,
    to_seq: Option<Seq>,
}

/// What a start adds to the filters.
enum Rule {
    /// The filters alone: `Beginning`, `LatestN` and `Now`, whose starts
    /// are a cut or a position, not a rule.
    Filters,
    /// After a sequence: `AfterSeq`.
    After(Seq),
    /// Created at or after a time: `Time`, and `Interval` once resolved.
    CreatedFrom(OffsetDateTime),
    /// From each filter's boundary: `LatestOfSchemaType`.
    Boundaries(LatestSchemaBoundaries),
}

impl Selection {
    /// The selection of `filters` from `start`, not above `to_seq`, with
    /// each schema-type boundary resolved over `state` at `now`.
    ///
    /// # Errors
    ///
    /// [`Error::NotSupported`] for a start this store does not know, and
    /// for an `Interval` start that was not resolved to a time.
    pub(crate) fn new(
        state: &State,
        filters: Vec<Filter>,
        start: &Start,
        to_seq: Option<Seq>,
        now: OffsetDateTime,
    ) -> Result<Self, Error> {
        let rule = match start {
            Start::Beginning | Start::LatestN(_) | Start::Now => Rule::Filters,
            Start::AfterSeq(after) => Rule::After(*after),
            Start::Time(from) => Rule::CreatedFrom(*from),
            Start::LatestOfSchemaType(schema_type) => Rule::Boundaries(
                LatestSchemaBoundaries::resolve(state, &filters, schema_type, to_seq, now),
            ),
            _ => {
                return Err(Error::NotSupported {
                    operation: "this start",
                });
            }
        };
        Ok(Self {
            filters,
            rule,
            to_seq,
        })
    }

    /// The selection of every visible event `filters` accept: what a
    /// snapshot holds.
    pub(crate) fn filters_only(filters: Vec<Filter>) -> Self {
        Self {
            filters,
            rule: Rule::Filters,
            to_seq: None,
        }
    }

    /// Whether `event` is selected at `now`.
    pub(crate) fn accepts(&self, event: &Event, now: OffsetDateTime) -> bool {
        if !within(event, self.to_seq, now) {
            return false;
        }
        let metadata = &event.metadata;
        match &self.rule {
            Rule::Filters => matches_filters(metadata, &self.filters),
            Rule::After(after) => metadata.seq > *after && matches_filters(metadata, &self.filters),
            Rule::CreatedFrom(from) => {
                metadata.created >= *from && matches_filters(metadata, &self.filters)
            }
            Rule::Boundaries(boundaries) => boundaries.selects(event),
        }
    }

    /// The events of `events` selected at `now`, in their order.
    pub(crate) fn select<'a>(
        &'a self,
        events: &'a [Event],
        now: OffsetDateTime,
    ) -> impl Iterator<Item = &'a Event> + 'a {
        events.iter().filter(move |event| self.accepts(event, now))
    }
}

/// Whether `event` is visible at `now` and not above `to_seq`. Go:
/// `eventMatchesRange` with only `ToSequence` set.
pub(crate) fn within(event: &Event, to_seq: Option<Seq>, now: OffsetDateTime) -> bool {
    !expired(event, now) && to_seq.is_none_or(|to_seq| event.metadata.seq <= to_seq)
}

/// Whether `event`'s expiry is not after `now`: an expired event is not
/// returned by any read.
pub(crate) fn expired(event: &Event, now: OffsetDateTime) -> bool {
    event
        .metadata
        .erasure
        .as_ref()
        .and_then(|erasure| erasure.expires_at)
        .is_some_and(|expires_at| expires_at <= now)
}
