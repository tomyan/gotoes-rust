//! From the JSON text of a query to filters and options.

use std::time::Duration;

use gotoes::{Filter, QueryOptions};
use serde::{Deserialize, Deserializer};
use time::OffsetDateTime;

use super::{LATEST_N_RANGE, QueryDecodeError};
use crate::object_only::ObjectOnly;
use crate::utc_time;

/// The query object. Every field may be absent, and `null` is read as
/// absent, which is what an `Option` decodes it to.
#[derive(Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
struct WireQuery {
    filters: Option<Vec<WireFilter>>,
    options: Option<WireOptions>,
}

#[derive(Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
struct WireFilter {
    owners: Option<Vec<String>>,
    namespace: Option<String>,
    schema_types: Option<Vec<String>>,
    aggregate_type: Option<String>,
    aggregate_ids: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
struct WireOptions {
    since_sequence: Option<i64>,
    from_time: Option<String>,
    from_interval_ms: Option<u64>,
    from_now: Option<bool>,
    from_latest_schema_type: Option<String>,
    latest_n: Option<u32>,
    to_sequence: Option<i64>,
    from_primary: Option<bool>,
    at_least_sequence: Option<i64>,
}

/// Gives a type `Deserialize` from the function its derive wrote for
/// `remote = "Self"`, decoding from a JSON object only.
macro_rules! object_only_deserialize {
    ($name:ident) => {
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                Self::deserialize(ObjectOnly(deserializer))
            }
        }
    };
}

object_only_deserialize!(WireQuery);
object_only_deserialize!(WireFilter);
object_only_deserialize!(WireOptions);

/// Reads the filters and options of a query. The options are not
/// validated and `stream` is not set: the object does not hold it.
pub(super) fn unvalidated(text: &[u8]) -> Result<(Vec<Filter>, QueryOptions), QueryDecodeError> {
    let query: WireQuery =
        serde_json::from_slice(text).map_err(|error| invalid(error.to_string()))?;
    let filters = query.filters.unwrap_or_default();
    let options = query.options.map(options).transpose()?;
    Ok((
        filters.into_iter().map(filter).collect(),
        options.unwrap_or_default(),
    ))
}

fn invalid(message: String) -> QueryDecodeError {
    QueryDecodeError::InvalidRequest(message)
}

fn filter(wire: WireFilter) -> Filter {
    Filter {
        owners: wire.owners.unwrap_or_default(),
        namespace: wire.namespace.unwrap_or_default(),
        schema_types: wire.schema_types.unwrap_or_default(),
        aggregate_type: wire.aggregate_type,
        aggregate_ids: wire.aggregate_ids.unwrap_or_default(),
    }
}

fn options(wire: WireOptions) -> Result<QueryOptions, QueryDecodeError> {
    Ok(QueryOptions {
        since_sequence: wire.since_sequence,
        from_interval: wire.from_interval_ms.map(Duration::from_millis),
        from_time: wire.from_time.as_deref().map(from_time).transpose()?,
        from_now: wire.from_now.unwrap_or(false),
        from_latest_schema_type: wire.from_latest_schema_type,
        stream: false,
        latest_n: wire.latest_n.map(latest_n).transpose()?,
        to_sequence: wire.to_sequence,
        from_primary: wire.from_primary.unwrap_or(false),
        at_least_sequence: wire.at_least_sequence,
    })
}

fn from_time(text: &str) -> Result<OffsetDateTime, QueryDecodeError> {
    utc_time::parse(text).ok_or_else(|| {
        invalid(format!(
            "options.from_time must be an RFC 3339 time in UTC ending Z; it is {text:?}"
        ))
    })
}

fn latest_n(count: u32) -> Result<u32, QueryDecodeError> {
    if LATEST_N_RANGE.contains(&count) {
        Ok(count)
    } else {
        Err(invalid(format!(
            "options.latest_n must be from 1 to 100; it is {count}"
        )))
    }
}
