//! The filter limits of `PROTOCOL.md` section 11, which the query route
//! and the stream route both check.

use gotoes_authorise::ReadGrant;
use gotoes_protocol::{ErrorBody, ErrorKind, QueryFilter};

/// The filter limits of section 11, which hold with or without
/// authorisation (W9): at most [`ReadGrant::MAX_BRANCHES`] filters, and at
/// most [`ReadGrant::MAX_SELECTOR_VALUES`] values in each list of one.
pub(super) fn check_filter_limits(filters: &[QueryFilter]) -> Result<(), ErrorBody> {
    let refused = |message: String| Err(ErrorBody::new(ErrorKind::InvalidRequest, message));
    if filters.len() > ReadGrant::MAX_BRANCHES {
        return refused(format!(
            "the query has {} filters; at most {} are accepted",
            filters.len(),
            ReadGrant::MAX_BRANCHES
        ));
    }
    for (position, filter) in filters.iter().enumerate() {
        let lists = [
            ("owners", filter.owners.len()),
            ("schema_types", filter.schema_types.len()),
            ("aggregate_ids", filter.aggregate_ids.len()),
        ];
        for (name, values) in lists {
            if values > ReadGrant::MAX_SELECTOR_VALUES {
                return refused(format!(
                    "field `filters[{position}].{name}` has {values} values; at most {} are accepted",
                    ReadGrant::MAX_SELECTOR_VALUES
                ));
            }
        }
    }
    Ok(())
}
