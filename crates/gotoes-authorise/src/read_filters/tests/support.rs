//! The filter builders and the validation steps the read-filter tests
//! share.

use gotoes::{Filter, Owners};

use crate::{ClientFilters, ReadFilterError, ReadGrant};

/// The owners of a Go filter's list, as Go reads it: an empty list is
/// every owner.
pub(crate) fn go_owners(owners: Vec<String>) -> Owners {
    if owners.is_empty() {
        Owners::Any
    } else {
        Owners::Only(owners)
    }
}

pub(crate) fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

/// A filter that names only owners.
pub(crate) fn owned_by(owners: &[&str]) -> Filter {
    Filter::default().with_owners(go_owners(strings(owners)))
}

/// A filter that names owners and a namespace.
pub(crate) fn owned_in(owners: &[&str], namespace: &str) -> Filter {
    owned_by(owners).with_namespace(namespace.to_owned())
}

pub(crate) fn in_namespace(namespace: &str) -> Filter {
    owned_in(&[], namespace)
}

pub(crate) fn of_schema_types(schema_types: &[&str]) -> Filter {
    Filter::default().with_schema_types(strings(schema_types))
}

pub(crate) fn of_aggregate_ids(aggregate_ids: Vec<String>) -> Filter {
    Filter::default().with_aggregate_ids(aggregate_ids)
}

pub(crate) fn of_aggregate_type(aggregate_type: &str) -> Filter {
    Filter::default().with_aggregate_type(aggregate_type.to_owned())
}

pub(crate) fn with_owner(filter: Filter) -> Filter {
    filter.with_owners(go_owners(strings(&["owner-a"])))
}

/// `count` distinct values: `prefix-0`, `prefix-1` and so on.
pub(crate) fn numbered(count: usize, prefix: &str) -> Vec<String> {
    (0..count)
        .map(|index| format!("{prefix}-{index}"))
        .collect()
}

/// `ReadGrant::try_from` with a copy of `filters`, and on success a check
/// that the grant holds them as they were given.
pub(crate) fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
    let grant = ReadGrant::try_from(filters.to_vec())?;
    assert_eq!(grant.filters(), filters);
    Ok(())
}

/// `ClientFilters::try_from` with a copy of `filters`, and on success a
/// check that the list holds them as they were given.
pub(crate) fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError> {
    let client = ClientFilters::try_from(filters.to_vec())?;
    assert_eq!(client.filters(), filters);
    Ok(())
}

/// What Go's `intersectReadFilters` does with a grant Go's client has
/// already validated: the client's filters are validated, then the two are
/// intersected. A grant that is not valid fails the test. Every result is
/// checked against the grant rules, as Go's client checks it again.
pub(crate) fn narrow(
    grant: &[Filter],
    narrowing: &[Filter],
) -> Result<Vec<Filter>, ReadFilterError> {
    let grant = ReadGrant::try_from(grant.to_vec()).expect("the test's grant is valid");
    let narrowed = grant.narrow(&ClientFilters::try_from(narrowing.to_vec())?)?;
    assert_eq!(validate_read_grant(narrowed.filters()), Ok(()));
    Ok(narrowed.filters().to_vec())
}
