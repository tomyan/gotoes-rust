//! Filters: which events a query selects.

use crate::EventMetadata;

#[cfg(test)]
mod list_tests;
#[cfg(test)]
mod tests;

/// In [`Filter::owners`], matches every owner.
pub const OWNER_WILDCARD: &str = "*";

/// Criteria for selecting events. Every field that is set must match.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    /// Owners to include. Empty, or containing [`OWNER_WILDCARD`], matches
    /// every owner.
    pub owners: Vec<String>,
    /// The namespace. Empty matches every namespace.
    pub namespace: String,
    /// Schema types to include. Empty matches every schema type.
    pub schema_types: Vec<String>,
    /// The aggregate type. `None` matches every aggregate type.
    pub aggregate_type: Option<String>,
    /// Aggregate IDs to include. Empty matches every aggregate ID.
    pub aggregate_ids: Vec<String>,
}

impl Filter {
    /// Reports whether every field set in this filter matches `metadata`.
    #[must_use]
    pub fn matches(&self, metadata: &EventMetadata) -> bool {
        self.matches_owner(&metadata.owner)
            && (self.namespace.is_empty() || self.namespace == metadata.namespace)
            && self
                .aggregate_type
                .as_ref()
                .is_none_or(|wanted| *wanted == metadata.aggregate_type)
            && matches_any(&metadata.aggregate_id, &self.aggregate_ids)
            && matches_any(&metadata.schema_type, &self.schema_types)
    }

    fn matches_owner(&self, owner: &str) -> bool {
        self.owners.iter().any(|listed| listed == OWNER_WILDCARD)
            || matches_any(owner, &self.owners)
    }
}

/// True when `values` is empty or contains `value`.
fn matches_any(value: &str, values: &[String]) -> bool {
    values.is_empty() || values.iter().any(|listed| listed == value)
}

/// Reports whether an event with `metadata` is selected by `filters`: by
/// any one of them, or by every event when there are none.
#[must_use]
pub fn matches_filters(metadata: &EventMetadata, filters: &[Filter]) -> bool {
    filters.is_empty() || filters.iter().any(|filter| filter.matches(metadata))
}
