//! A historical read from each filter's last event of a schema type. Go:
//! `memorystore/latest_schema.go` (`resolveLatestSchemaBoundaries`,
//! `eventMatchesQuery`).

use std::cmp::Ordering;

use gotoes::{Event, Filter, Seq};

use crate::store::State;
use crate::visibility::{ReadRange, within};

/// Each filter's boundary: the sequence of its last event of the schema
/// type, or `None` when it has none. A read without filters has one empty
/// filter, which accepts every event.
pub(crate) struct LatestSchemaBoundaries {
    branches: Vec<(Filter, Option<Seq>)>,
    /// One filter, whose schema types are empty or hold the type: a read
    /// after one below its boundary selects what this one selects.
    resumable: bool,
}

impl LatestSchemaBoundaries {
    /// The boundary of each of `filters` among the events in `range`: the
    /// last event of `schema_type` that the filter, with its schema types
    /// left out, accepts. Go: `resolveLatestSchemaBoundaries`.
    pub(crate) fn resolve(
        state: &State,
        filters: &[Filter],
        schema_type: &str,
        range: &ReadRange,
    ) -> Self {
        let branches = if filters.is_empty() {
            vec![Filter::default()]
        } else {
            filters.to_vec()
        };
        let resumable = match branches.as_slice() {
            [only] => {
                only.schema_types.is_empty()
                    || only.schema_types.iter().any(|held| held == schema_type)
            }
            _ => false,
        };
        let branches = branches
            .into_iter()
            .map(|branch| {
                let mut any_schema_type = branch.clone();
                any_schema_type.schema_types.clear();
                let boundary = state
                    .events
                    .iter()
                    .rev()
                    .find(|event| {
                        within(event, range)
                            && event.metadata.schema_type == schema_type
                            && any_schema_type.matches(&event.metadata)
                    })
                    .map(|event| event.metadata.seq);
                (branch, boundary)
            })
            .collect();
        Self {
            branches,
            resumable,
        }
    }

    /// One below the boundary of a read with one filter whose schema
    /// types are empty or hold the type, after which a read selects what
    /// this one selects (founder decision 92): `None` when it has no
    /// boundary, and it selects from the first event, or the boundary is
    /// the first sequence. `None` for any other read, which no one sequence
    /// reproduces (`TIDY.md` "2026-12-23, slice R1" item 1).
    pub(crate) fn start_after(&self) -> Option<Seq> {
        let [(_, boundary)] = self.branches.as_slice() else {
            return None;
        };
        let boundary = boundary.filter(|_| self.resumable)?;
        Seq::try_from(boundary.get() - 1).ok()
    }

    /// Whether `event`, visible and within the read's `to_seq`, is
    /// selected: for some filter it is the boundary, or it comes after the
    /// boundary and the filter accepts it, or the filter has no boundary
    /// and accepts it. Go: `eventMatchesQuery`.
    pub(crate) fn selects(&self, event: &Event) -> bool {
        let seq = event.metadata.seq;
        self.branches.iter().any(|(filter, boundary)| {
            let order = boundary.map_or(Ordering::Greater, |boundary| seq.cmp(&boundary));
            match order {
                Ordering::Less => false,
                Ordering::Equal => true,
                Ordering::Greater => filter.matches(&event.metadata),
            }
        })
    }
}
