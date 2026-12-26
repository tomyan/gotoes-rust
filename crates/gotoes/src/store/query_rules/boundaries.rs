//! The boundaries of a read from each filter's last event of a schema
//! type. Go: `resolveLatestSchemaBoundaries` and `eventMatchesQuery`
//! (`memorystore/latest_schema.go`).

use std::cmp::Ordering;

use time::OffsetDateTime;

use super::within;
use crate::{EventMetadata, Filter, Seq};

/// Each filter's boundary: the sequence of its last event of the schema
/// type, or `None` when it has none. A read without filters has one empty
/// filter, which accepts every event.
#[derive(Debug, Clone)]
pub(super) struct Boundaries {
    branches: Vec<(Filter, Option<Seq>)>,
}

impl Boundaries {
    /// The boundary of each of `filters` among the events of
    /// `newest_first` not expired at `now` and not above `to_seq`: the
    /// last event of `schema_type` that the filter, with its schema types
    /// left out, accepts. Reads until every filter has its boundary or
    /// the events end, or until the first `Err`, which it returns. Go:
    /// `resolveLatestSchemaBoundaries`, which reads forwards and keeps the
    /// last.
    pub(super) fn resolve<E: AsRef<EventMetadata>, X>(
        filters: &[Filter],
        schema_type: &str,
        to_seq: Option<Seq>,
        now: OffsetDateTime,
        newest_first: impl IntoIterator<Item = Result<E, X>>,
    ) -> Result<Self, X> {
        let filters = if filters.is_empty() {
            vec![Filter::default()]
        } else {
            filters.to_vec()
        };
        let any_schema_type: Vec<Filter> = filters
            .iter()
            .map(|filter| Filter {
                schema_types: Vec::new(),
                ..filter.clone()
            })
            .collect();
        let mut boundaries: Vec<Option<Seq>> = vec![None; filters.len()];
        let mut unresolved = filters.len();
        let mut events = newest_first.into_iter();
        while unresolved > 0 {
            let Some(event) = events.next() else {
                break;
            };
            let event = event?;
            let metadata = event.as_ref();
            if !within(metadata, to_seq, now) || metadata.schema_type != schema_type {
                continue;
            }
            let unfixed = boundaries
                .iter_mut()
                .zip(&any_schema_type)
                .filter(|(boundary, filter)| boundary.is_none() && filter.matches(metadata));
            for (boundary, _) in unfixed {
                *boundary = Some(metadata.seq);
                unresolved -= 1;
            }
        }
        Ok(Self {
            branches: filters.into_iter().zip(boundaries).collect(),
        })
    }

    /// Whether the event of `metadata`, visible and within the read's `to_seq`, is
    /// selected: for some filter it is the boundary, or it comes after the
    /// boundary and the filter accepts it, or the filter has no boundary
    /// and accepts it. Go: `eventMatchesQuery`.
    pub(super) fn selects(&self, metadata: &EventMetadata) -> bool {
        let seq = metadata.seq;
        self.branches.iter().any(|(filter, boundary)| {
            let order = boundary.map_or(Ordering::Greater, |boundary| seq.cmp(&boundary));
            match order {
                Ordering::Less => false,
                Ordering::Equal => true,
                Ordering::Greater => filter.matches(metadata),
            }
        })
    }
}
