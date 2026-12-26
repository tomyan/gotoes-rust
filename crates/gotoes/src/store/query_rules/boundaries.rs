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
    /// One filter, whose schema types are empty or hold the type: a read
    /// after one below its boundary selects what this one selects.
    resumable: bool,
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
        let resumable = resumable(&filters, schema_type);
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
            resumable,
        })
    }

    /// One below the boundary of a read with one filter whose schema
    /// types are empty or hold the type, after which a read selects what
    /// this one selects (founder decision 92): `None` when it has no
    /// boundary, and it selects from the first event, or the boundary is
    /// the first sequence. `None` for any other read, which no one sequence
    /// reproduces (`TIDY.md` "2026-12-23, slice R1" item 1).
    pub(super) fn start_after(&self) -> Option<Seq> {
        let [(_, boundary)] = self.branches.as_slice() else {
            return None;
        };
        let boundary = boundary.filter(|_| self.resumable)?;
        Seq::try_from(boundary.get() - 1).ok()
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

/// Whether a read of `filters` from the last event of `schema_type` is
/// one filter whose schema types are empty or hold the type.
fn resumable(filters: &[Filter], schema_type: &str) -> bool {
    match filters {
        [only] => {
            only.schema_types.is_empty() || only.schema_types.iter().any(|held| held == schema_type)
        }
        _ => false,
    }
}
