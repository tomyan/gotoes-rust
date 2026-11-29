//! From the JSON text of a query to filters and options.

use std::fmt;
use std::time::Duration;

use gotoes::{Filter, QueryOptions};
use serde::de::{Error as _, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use time::OffsetDateTime;

use super::{LATEST_N_RANGE, QueryDecodeError};
use crate::utc_time;

/// Declares a struct whose every field is optional and gives it
/// `Deserialize` from a JSON object only. `null` is read as absent, which
/// is what an `Option` decodes it to. A field the struct does not have and
/// a field written twice are refused by name, and a refusal of a field's
/// value begins with the field's name.
macro_rules! wire_object {
    ($name:ident, $expecting:literal, { $($field:ident: $type:ty,)* }) => {
        #[derive(Default)]
        struct $name {
            $($field: Option<$type>,)*
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct ObjectVisitor;

                impl<'de> Visitor<'de> for ObjectVisitor {
                    type Value = $name;

                    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                        formatter.write_str($expecting)
                    }

                    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<$name, A::Error> {
                        let mut object = $name::default();
                        let mut seen = Vec::new();
                        while let Some(name) = map.next_key::<String>()? {
                            if seen.contains(&name) {
                                return Err(A::Error::custom(format!("duplicate field `{name}`")));
                            }
                            match name.as_str() {
                                $(stringify!($field) => {
                                    object.$field = map.next_value().map_err(|error: A::Error| {
                                        A::Error::custom(in_field(stringify!($field), &error))
                                    })?;
                                })*
                                _ => return Err(A::Error::custom(format!("unknown field `{name}`"))),
                            }
                            seen.push(name);
                        }
                        Ok(object)
                    }
                }

                deserializer.deserialize_map(ObjectVisitor)
            }
        }
    };
}

/// The message of a refusal of the value of `field`: the field's name,
/// then the reason.
fn in_field(field: &str, error: &dyn fmt::Display) -> String {
    format!("{field}: {error}")
}

wire_object!(WireQuery, "a query object", {
    filters: Vec<WireFilter>,
    options: WireOptions,
});

wire_object!(WireFilter, "a filter object", {
    owners: Vec<String>,
    namespace: String,
    schema_types: Vec<String>,
    aggregate_type: String,
    aggregate_ids: Vec<String>,
});

wire_object!(WireOptions, "an options object", {
    since_sequence: i64,
    from_time: String,
    from_interval_ms: u64,
    from_now: bool,
    from_latest_schema_type: String,
    latest_n: u32,
    to_sequence: i64,
    from_primary: bool,
    at_least_sequence: i64,
});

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
            "options: from_time: must be an RFC 3339 time in UTC: a date and time that exist, at most nine fraction digits, ending Z; it is {text:?}"
        ))
    })
}

fn latest_n(count: u32) -> Result<u32, QueryDecodeError> {
    if LATEST_N_RANGE.contains(&count) {
        Ok(count)
    } else {
        Err(invalid(format!(
            "options: latest_n: must be from 1 to 100; it is {count}"
        )))
    }
}
