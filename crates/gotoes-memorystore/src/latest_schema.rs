//! A historical read from each filter's last event of a schema type. Go:
//! `memorystore/latest_schema.go` (`resolveLatestSchemaBoundaries`,
//! `eventMatchesQuery`).

use std::cmp::Ordering;

use gotoes::{Event, Filter, Seq};
use time::OffsetDateTime;

use crate::store::State;
use crate::visibility::within;

/// Each filter's boundary: the sequence of its last event of the schema
/// type, or `None` when it has none. A read without filters has one empty
/// filter, which accepts every event.
pub(crate) struct LatestSchemaBoundaries {
    branches: Vec<(Filter, Option<Seq>)>,
}

impl LatestSchemaBoundaries {
    /// The boundary of each of `filters` among the events visible at `now`
    /// and not above `to_seq`: the last event of `schema_type` that the
    /// filter, with its schema types left out, accepts. Go:
    /// `resolveLatestSchemaBoundaries`.
    pub(crate) fn resolve(
        state: &State,
        filters: &[Filter],
        schema_type: &str,
        to_seq: Option<Seq>,
        now: OffsetDateTime,
    ) -> Self {
        let branches = if filters.is_empty() {
            vec![Filter::default()]
        } else {
            filters.to_vec()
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
                        within(event, to_seq, now)
                            && event.metadata.schema_type == schema_type
                            && any_schema_type.matches(&event.metadata)
                    })
                    .map(|event| event.metadata.seq);
                (branch, boundary)
            })
            .collect();
        Self { branches }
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
