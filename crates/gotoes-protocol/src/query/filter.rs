//! Go's reading of a wire filter as a [`gotoes::Filter`].

use gotoes::Filter;

use super::QueryFilter;

impl From<QueryFilter> for Filter {
    /// Go's reading: an empty `owners` matches every owner, and any other
    /// list matches its owners, the wildcard `*` among them; an empty
    /// `namespace` matches every namespace, as Go's `Namespace` string
    /// does; an `aggregate_type` that is present matches that type, the
    /// empty type included, as Go's `AggregateType` pointer does.
    fn from(wire: QueryFilter) -> Self {
        let mut filter = Filter::default()
            .with_schema_types(wire.schema_types)
            .with_aggregate_ids(wire.aggregate_ids);
        if !wire.owners.is_empty() {
            filter = filter.with_owners(gotoes::Owners::Only(wire.owners));
        }
        if let Some(namespace) = wire.namespace {
            filter = filter.with_namespace(namespace);
        }
        if let Some(aggregate_type) = wire.aggregate_type {
            filter = filter.with_aggregate_type(aggregate_type);
        }
        filter
    }
}
