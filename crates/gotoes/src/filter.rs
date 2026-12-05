//! Filters: which events a query selects.

use crate::EventMetadata;

#[cfg(test)]
mod list_tests;
#[cfg(test)]
mod owners_tests;
#[cfg(test)]
mod tests;

/// Criteria for selecting events. Every field that is set must match.
///
/// Outside this crate a filter is built from [`Filter::default`], which
/// matches every event, with the `with_*` setters.
///
/// # Examples
///
/// The quotes one carrier sent for deliveries:
///
/// ```
/// use gotoes::{Filter, Owners};
///
/// let quotes = Filter::default()
///     .with_owners(Owners::Only(vec!["carrier:acme".to_owned()]))
///     .with_namespace("quotes")
///     .with_aggregate_type("delivery")
///     .with_schema_types(["quote_received_v1"]);
/// assert_eq!(quotes.namespace.as_deref(), Some("quotes"));
/// assert!(quotes.owners.matches("carrier:acme"));
/// assert!(!quotes.owners.matches("carrier:other"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Filter {
    /// The owners to include.
    pub owners: Owners,
    /// The namespace. `None` matches every namespace; `Some("")` matches
    /// only the namespace `""`.
    pub namespace: Option<String>,
    /// Schema types to include. Empty matches every schema type.
    pub schema_types: Vec<String>,
    /// The aggregate type. `None` matches every aggregate type.
    pub aggregate_type: Option<String>,
    /// Aggregate IDs to include. Empty matches every aggregate ID.
    pub aggregate_ids: Vec<String>,
}

impl Filter {
    /// This filter with `owners`.
    #[must_use]
    pub fn with_owners(mut self, owners: Owners) -> Self {
        self.owners = owners;
        self
    }

    /// This filter with `namespace`; with every namespace when `namespace`
    /// is empty, as Go reads an empty namespace.
    #[must_use]
    pub fn with_namespace(mut self, namespace: impl Into<String>) -> Self {
        self.namespace = Some(namespace.into()).filter(|namespace| !namespace.is_empty());
        self
    }

    /// This filter with the schema types `schema_types`, in the order
    /// given.
    #[must_use]
    pub fn with_schema_types(
        mut self,
        schema_types: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        self.schema_types = schema_types.into_iter().map(Into::into).collect();
        self
    }

    /// This filter with `aggregate_type`.
    #[must_use]
    pub fn with_aggregate_type(mut self, aggregate_type: impl Into<String>) -> Self {
        self.aggregate_type = Some(aggregate_type.into());
        self
    }

    /// This filter with the aggregate IDs `aggregate_ids`, in the order
    /// given.
    #[must_use]
    pub fn with_aggregate_ids(
        mut self,
        aggregate_ids: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        self.aggregate_ids = aggregate_ids.into_iter().map(Into::into).collect();
        self
    }

    /// Reports whether every field set in this filter matches `metadata`.
    #[must_use]
    pub fn matches(&self, metadata: &EventMetadata) -> bool {
        self.owners.matches(&metadata.owner)
            && matches_optional(self.namespace.as_ref(), &metadata.namespace)
            && matches_optional(self.aggregate_type.as_ref(), &metadata.aggregate_type)
            && matches_any(&metadata.aggregate_id, &self.aggregate_ids)
            && matches_any(&metadata.schema_type, &self.schema_types)
    }
}

/// The owners a [`Filter`] includes.
///
/// Go's filter holds a list in which empty means every owner; that is
/// [`Owners::Any`], and a list that is not empty is [`Owners::Only`]. A list
/// may also hold [`Owners::WILDCARD`], which
/// matches every owner, as in Go: the wire form carries it, and the read
/// grant rules of `gotoes-authorise` refuse it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Owners {
    /// Every owner.
    #[default]
    Any,
    /// The owners listed. A list holding [`Owners::WILDCARD`] matches every
    /// owner; an empty list matches none.
    Only(Vec<String>),
}

impl Owners {
    /// In [`Owners::Only`], matches every owner. Go: `store.OwnerWildcard`.
    pub const WILDCARD: &str = "*";

    /// Reports whether `owner` is one of these owners.
    #[must_use]
    pub fn matches(&self, owner: &str) -> bool {
        self.listed()
            .is_none_or(|listed| listed.iter().any(|listed| listed == owner))
    }

    /// The owners listed: `None` when every owner matches, which is
    /// [`Owners::Any`] or a list holding [`Owners::WILDCARD`]. A list that
    /// is given and empty matches no owner.
    #[must_use]
    pub fn listed(&self) -> Option<&[String]> {
        match self {
            Self::Only(owners) if !owners.iter().any(|owner| owner == Self::WILDCARD) => {
                Some(owners)
            }
            Self::Any | Self::Only(_) => None,
        }
    }
}

/// True when `wanted` is absent or equals `value`.
fn matches_optional(wanted: Option<&String>, value: &str) -> bool {
    wanted.is_none_or(|wanted| wanted == value)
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
