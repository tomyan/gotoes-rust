//! The read-filter rules: what a read grant must be, what a client may ask
//! for, and the intersection of the two.

use gotoes::{Filter, OWNER_WILDCARD};

use crate::ReadFilterError;

#[cfg(test)]
mod attack_tests;
#[cfg(test)]
mod intersection_tests;
#[cfg(test)]
mod property_tests;
#[cfg(test)]
mod table_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod value_tests;

/// The most filters a read grant, a client's list or their intersection
/// may have. A query selects what any one of its filters selects.
pub const MAX_FILTER_BRANCHES: usize = 64;

/// The most values the owners, the schema types or the aggregate IDs of
/// one filter may hold. A value written twice counts twice.
pub const MAX_SELECTOR_VALUES: usize = 100;

/// Checks the filters of a read grant: at least one and at most
/// [`MAX_FILTER_BRANCHES`], each with no selector above
/// [`MAX_SELECTOR_VALUES`] and with at least one owner, none of them empty
/// or the wildcard.
///
/// # Errors
///
/// The first rule broken, in this order: the number of filters; then, for
/// each filter in turn, its selector limits, its having an owner, and its
/// owners being concrete.
pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
    if filters.is_empty() {
        return Err(ReadFilterError::EmptyGrant);
    }
    if filters.len() > MAX_FILTER_BRANCHES {
        return Err(ReadFilterError::GrantBranchLimit {
            branches: filters.len(),
            limit: MAX_FILTER_BRANCHES,
        });
    }
    for (branch, filter) in filters.iter().enumerate() {
        validate_selector_cardinality("read grant", branch, filter)?;
        if filter.owners.is_empty() {
            return Err(ReadFilterError::GrantFilterWithoutOwner { branch });
        }
        if !filter.owners.iter().all(|owner| is_concrete(owner)) {
            return Err(ReadFilterError::GrantFilterNonConcreteOwner { branch });
        }
    }
    Ok(())
}

/// True for an owner that names one owner: not empty and not the wildcard.
fn is_concrete(owner: &str) -> bool {
    !owner.is_empty() && owner != OWNER_WILDCARD
}

/// Checks the filters a client sent to narrow its read: at most
/// [`MAX_FILTER_BRANCHES`], none naming owners, each with no selector above
/// [`MAX_SELECTOR_VALUES`]. No filter at all is accepted.
///
/// # Errors
///
/// The first rule broken, in this order: the number of filters; then, for
/// each filter in turn, its naming no owner and its selector limits.
pub fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError> {
    if filters.len() > MAX_FILTER_BRANCHES {
        return Err(ReadFilterError::ClientBranchLimit {
            branches: filters.len(),
            limit: MAX_FILTER_BRANCHES,
        });
    }
    for (branch, filter) in filters.iter().enumerate() {
        if !filter.owners.is_empty() {
            return Err(ReadFilterError::ClientFilterWithOwners { branch });
        }
        validate_selector_cardinality("client", branch, filter)?;
    }
    Ok(())
}

/// Refuses the first of the owners, the schema types and the aggregate IDs
/// of `filter` that holds more than [`MAX_SELECTOR_VALUES`] values.
fn validate_selector_cardinality(
    source: &'static str,
    branch: usize,
    filter: &Filter,
) -> Result<(), ReadFilterError> {
    let selectors = [
        ("owners", filter.owners.len()),
        ("schema types", filter.schema_types.len()),
        ("aggregate IDs", filter.aggregate_ids.len()),
    ];
    for (selector, values) in selectors {
        if values > MAX_SELECTOR_VALUES {
            return Err(ReadFilterError::SelectorLimit {
                source,
                branch,
                selector,
                values,
                limit: MAX_SELECTOR_VALUES,
            });
        }
    }
    Ok(())
}

/// The filters a read runs with: every conjunction of a filter of `grant`
/// with a filter of `narrowing` that an event could meet, ordered by the
/// granted filter and then by the requested one. With no `narrowing`, a
/// copy of `grant`.
///
/// `narrowing` is checked as [`validate_client_filters`] checks it. `grant`
/// is not checked: the caller validates it with [`validate_read_grant`].
///
/// # Errors
///
/// A refusal of `narrowing`; then [`ReadFilterError::IntersectionBranchLimit`]
/// when more than [`MAX_FILTER_BRANCHES`] conjunctions can be met, or
/// [`ReadFilterError::EmptyIntersection`] when none can.
pub fn intersect_read_filters(
    grant: &[Filter],
    narrowing: &[Filter],
) -> Result<Vec<Filter>, ReadFilterError> {
    validate_client_filters(narrowing)?;
    if narrowing.is_empty() {
        return Ok(grant.to_vec());
    }
    let mut effective = Vec::new();
    for granted in grant {
        for requested in narrowing {
            let Ok(conjunction) = intersect_read_filter(granted, requested) else {
                continue;
            };
            effective.push(conjunction);
            if effective.len() > MAX_FILTER_BRANCHES {
                return Err(ReadFilterError::IntersectionBranchLimit {
                    limit: MAX_FILTER_BRANCHES,
                });
            }
        }
    }
    if effective.is_empty() {
        return Err(ReadFilterError::EmptyIntersection);
    }
    Ok(effective)
}

/// No event can meet both of two filters, or both of two selectors.
struct Impossible;

/// The filter met by exactly the events that meet `granted` and
/// `requested`. Its owners are the granted ones.
fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter, Impossible> {
    Ok(Filter {
        owners: granted.owners.clone(),
        namespace: intersect_value(&granted.namespace, &requested.namespace)?,
        schema_types: intersect_values(&granted.schema_types, &requested.schema_types)?,
        aggregate_type: intersect_optional_value(
            granted.aggregate_type.as_ref(),
            requested.aggregate_type.as_ref(),
        )?,
        aggregate_ids: intersect_values(&granted.aggregate_ids, &requested.aggregate_ids)?,
    })
}

/// Two values of which an empty one matches everything: the one that is
/// set, or the value both are.
fn intersect_value(granted: &str, requested: &str) -> Result<String, Impossible> {
    if granted.is_empty() {
        Ok(requested.to_owned())
    } else if requested.is_empty() || granted == requested {
        Ok(granted.to_owned())
    } else {
        Err(Impossible)
    }
}

/// Two values of which an absent one matches everything: the one that is
/// present, or the value both are. A value that is present and empty is a
/// value.
fn intersect_optional_value(
    granted: Option<&String>,
    requested: Option<&String>,
) -> Result<Option<String>, Impossible> {
    match (granted, requested) {
        (None, other) | (other, None) => Ok(other.cloned()),
        (Some(granted), Some(requested)) if granted == requested => Ok(Some(granted.clone())),
        _ => Err(Impossible),
    }
}

/// Two lists of which an empty one matches everything. When one is empty,
/// a copy of the other as it is. Otherwise the granted values that are
/// also requested, in the granted order, each once.
fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<String>, Impossible> {
    if granted.is_empty() {
        return Ok(requested.to_vec());
    }
    if requested.is_empty() {
        return Ok(granted.to_vec());
    }
    let mut intersection: Vec<String> = Vec::new();
    for value in granted {
        if requested.contains(value) && !intersection.contains(value) {
            intersection.push(value.clone());
        }
    }
    if intersection.is_empty() {
        Err(Impossible)
    } else {
        Ok(intersection)
    }
}
