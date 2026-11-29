//! From filters and options to the JSON object of a query.

use std::time::Duration;

use gotoes::{Filter, QueryOptions};
use serde_json::{Map, Value};

use super::{LATEST_N_RANGE, QueryEncodeError};
use crate::utc_time;

type Object = Map<String, Value>;

/// The JSON object of one filter. A field that matches everything is left
/// out.
pub(super) fn filter(filter: &Filter) -> Value {
    let mut object = Object::new();
    insert_list(&mut object, "owners", &filter.owners);
    if !filter.namespace.is_empty() {
        insert(&mut object, "namespace", filter.namespace.as_str());
    }
    insert_list(&mut object, "schema_types", &filter.schema_types);
    insert_some(
        &mut object,
        "aggregate_type",
        filter.aggregate_type.as_deref(),
    );
    insert_list(&mut object, "aggregate_ids", &filter.aggregate_ids);
    Value::Object(object)
}

/// The JSON object of the options, without `stream`.
pub(super) fn options(options: &QueryOptions) -> Result<Object, QueryEncodeError> {
    let mut object = Object::new();
    insert_some(&mut object, "latest_n", latest_n(options)?);
    insert_some(&mut object, "from_interval_ms", from_interval_ms(options)?);
    insert_some(&mut object, "from_time", from_time(options)?);
    insert_some(&mut object, "since_sequence", options.since_sequence);
    insert_true(&mut object, "from_now", options.from_now);
    let schema_type = options.from_latest_schema_type.as_deref();
    insert_some(&mut object, "from_latest_schema_type", schema_type);
    insert_some(&mut object, "to_sequence", options.to_sequence);
    insert_true(&mut object, "from_primary", options.from_primary);
    insert_some(&mut object, "at_least_sequence", options.at_least_sequence);
    Ok(object)
}

fn latest_n(options: &QueryOptions) -> Result<Option<u32>, QueryEncodeError> {
    match options.latest_n {
        Some(count) if !LATEST_N_RANGE.contains(&count) => {
            Err(QueryEncodeError::LatestNOutOfRange(count))
        }
        count => Ok(count),
    }
}

fn from_interval_ms(options: &QueryOptions) -> Result<Option<u64>, QueryEncodeError> {
    options.from_interval.map(whole_milliseconds).transpose()
}

/// The length of `interval` in milliseconds, when it is a whole number of
/// them that a `u64` holds.
fn whole_milliseconds(interval: Duration) -> Result<u64, QueryEncodeError> {
    let refusal = QueryEncodeError::FromIntervalNotWholeMilliseconds(interval);
    if !interval.subsec_nanos().is_multiple_of(1_000_000) {
        return Err(refusal);
    }
    u64::try_from(interval.as_millis()).map_err(|_| refusal)
}

fn from_time(options: &QueryOptions) -> Result<Option<String>, QueryEncodeError> {
    let Some(time) = options.from_time else {
        return Ok(None);
    };
    utc_time::format(time)
        .map(Some)
        .ok_or(QueryEncodeError::FromTimeOutsideUtcYears(time))
}

fn insert(object: &mut Object, name: &str, value: impl Into<Value>) {
    object.insert(name.to_owned(), value.into());
}

fn insert_some(object: &mut Object, name: &str, value: Option<impl Into<Value>>) {
    if let Some(value) = value {
        insert(object, name, value);
    }
}

fn insert_true(object: &mut Object, name: &str, value: bool) {
    if value {
        insert(object, name, true);
    }
}

fn insert_list(object: &mut Object, name: &str, values: &[String]) {
    if !values.is_empty() {
        insert(object, name, values);
    }
}
