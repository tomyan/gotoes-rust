//! Which stored events a query selects: the one rule a historical read, a
//! live stream and an append's wake-up of that stream all use, so that an
//! append never fails to wake a stream for an event the stream would
//! deliver. Go: `eventMatchesFilters`, `eventMatchesRange`
//! (`memorystore/store.go`) and `eventMatchesQuery`
//! (`memorystore/latest_schema.go`).

use gotoes::{Event, Filter, NotSupported, Seq, Start, matches_filters};
use time::OffsetDateTime;

use crate::Error;
use crate::latest_schema::LatestSchemaBoundaries;
use crate::store::State;
use crate::visibility::{ReadRange, within};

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
    /// The selection of `filters` from `start`, not above `range`'s
    /// `to_seq`, with each schema-type boundary resolved over `state` in
    /// `range`.
    ///
    /// # Errors
    ///
    /// [`Error::NotSupported`] for a start this store does not know, and
    /// for an `Interval` start that was not resolved to a time.
    pub(crate) fn new(
        state: &State,
        filters: Vec<Filter>,
        start: &Start,
        range: &ReadRange,
    ) -> Result<Self, Error> {
        let rule = match start {
            Start::Beginning | Start::LatestN(_) | Start::Now => Rule::Filters,
            Start::AfterSeq(after) => Rule::After(*after),
            Start::Time(from) => Rule::CreatedFrom(*from),
            Start::LatestOfSchemaType(schema_type) => Rule::Boundaries(
                LatestSchemaBoundaries::resolve(state, &filters, schema_type, range),
            ),
            _ => {
                return Err(Error::NotSupported(NotSupported::new("this start")));
            }
        };
        Ok(Self {
            filters,
            rule,
            to_seq: range.to_seq,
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

    /// The start of a `LatestOfSchemaType` selection
    /// ([`LatestSchemaBoundaries::start_after`]); `None` for any other
    /// start.
    pub(crate) fn boundary_start(&self) -> Option<Seq> {
        match &self.rule {
            Rule::Boundaries(boundaries) => boundaries.start_after(),
            _ => None,
        }
    }

    /// Whether `event` is selected at `now`.
    pub(crate) fn accepts(&self, event: &Event, now: OffsetDateTime) -> bool {
        let range = ReadRange {
            to_seq: self.to_seq,
            now,
        };
        if !within(event, &range) {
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
