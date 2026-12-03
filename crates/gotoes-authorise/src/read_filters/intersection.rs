//! The intersection of a read grant with a client's filters.

use gotoes::Filter;

use super::ReadGrant;
use crate::ReadFilterError;

/// The filters a read runs with: every conjunction of a filter of `grant`
/// with a filter of `narrowing` that an event could meet, ordered by the
/// granted filter and then by the requested one. With no `narrowing`, a
/// copy of `grant`.
pub(super) fn intersect_read_filters(
    grant: &[Filter],
    narrowing: &[Filter],
) -> Result<Vec<Filter>, ReadFilterError> {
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
            if effective.len() > ReadGrant::MAX_BRANCHES {
                return Err(ReadFilterError::IntersectionBranchLimit {
                    limit: ReadGrant::MAX_BRANCHES,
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
