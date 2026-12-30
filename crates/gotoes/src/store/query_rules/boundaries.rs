//! The boundary of a read from the latest event of a schema type: one for
//! the whole filter list (founder decision 103), from which the read
//! selects the events the filters accept, the boundary event only if they
//! accept it (founder decision 106). Go: `resolveLatestSchemaBoundary` and
//! `eventMatchesQuery` (`memorystore/latest_schema.go`) at `8fb72a1`; at
//! `d9c89c7` Go resolves one boundary for each filter and selects each
//! boundary event whatever the filter's schema types (`GO-FINDINGS.md` 32
//! and 34).

use time::OffsetDateTime;

use super::within;
use crate::{EventMetadata, Filter, Seq, matches_filters};

/// The read's boundary: the sequence of the latest event of the schema
/// type that some filter accepts with its schema types left out, or
/// `None` when there is none.
#[derive(Debug, Clone, Copy)]
pub(super) struct Boundary(Option<Seq>);

impl Boundary {
    /// The boundary of `filters` among the events of `newest_first` not
    /// expired at `now` and not above `to_seq`: the first of them, newest
    /// first, of `schema_type` that some filter, with its schema types left
    /// out, accepts; any event of `schema_type` when there are no filters.
    /// Reads until it finds that event or the events end, or until the
    /// first `Err`, which it returns. Go: `resolveLatestSchemaBoundary`,
    /// which reads forwards and keeps the last.
    pub(super) fn resolve<E: AsRef<EventMetadata>, X>(
        filters: &[Filter],
        schema_type: &str,
        to_seq: Option<Seq>,
        now: OffsetDateTime,
        newest_first: impl IntoIterator<Item = Result<E, X>>,
    ) -> Result<Self, X> {
        let any_schema_type: Vec<Filter> = filters
            .iter()
            .map(|filter| Filter {
                schema_types: Vec::new(),
                ..filter.clone()
            })
            .collect();
        for event in newest_first {
            let event = event?;
            let metadata = event.as_ref();
            if within(metadata, to_seq, now)
                && metadata.schema_type == schema_type
                && matches_filters(metadata, &any_schema_type)
            {
                return Ok(Self(Some(metadata.seq)));
            }
        }
        Ok(Self(None))
    }

    /// One below the boundary, after which a read of the same filters
    /// selects what this one selects, whatever the filters (founder
    /// decisions 92, 103 and 106): `None` when there is no boundary, and
    /// the read selects from the first event, or the boundary is the first
    /// sequence.
    pub(super) fn start_after(self) -> Option<Seq> {
        let boundary = self.0?;
        Seq::try_from(boundary.get() - 1).ok()
    }

    /// Whether the event of `metadata`, visible and within the read's
    /// `to_seq`, is selected: `filters` accept it, schema types included,
    /// and, when there is a boundary, it is at or above it. Go:
    /// `eventMatchesQuery`.
    pub(super) fn selects(self, metadata: &EventMetadata, filters: &[Filter]) -> bool {
        self.0.is_none_or(|boundary| metadata.seq >= boundary) && matches_filters(metadata, filters)
    }
}
