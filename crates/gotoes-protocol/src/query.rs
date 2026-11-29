//! The query request (`PROTOCOL.md`, sections 6 and 7): the JSON object
//! `{"filters": [...], "options": {...}}`, which is the body of the
//! historical route and, URL-encoded, the `query` parameter of the stream
//! route.
//!
//! The object has no `stream` field. The route says whether the query is
//! live, so [`encode_query`] leaves `QueryOptions::stream` out and
//! [`decode_query`] is told it.

use std::fmt;
use std::time::Duration;

use gotoes::{Filter, QueryOptions, QueryOptionsError};
use serde_json::{Map, Value};
use time::OffsetDateTime;

mod decode;
mod encode;

#[cfg(test)]
mod encode_tests;
#[cfg(test)]
mod example_tests;
#[cfg(test)]
mod field_name_tests;
#[cfg(test)]
mod refusal_tests;
#[cfg(test)]
mod shape_tests;
#[cfg(test)]
mod table_tests;
#[cfg(test)]
mod tests;

/// The fewest and the most events `latest_n` may ask for.
const LATEST_N_RANGE: std::ops::RangeInclusive<u32> = 1..=100;

/// Why [`encode_query`] could not write a set of options: the wire form
/// has no value for one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryEncodeError {
    /// `latest_n` is outside 1 to 100; the value is carried.
    LatestNOutOfRange(u32),
    /// `from_interval` is not a whole number of milliseconds that an
    /// unsigned 64-bit integer holds; the value is carried.
    FromIntervalNotWholeMilliseconds(Duration),
    /// `from_time`, as an instant in UTC, is outside the years 0 to 9999;
    /// the value is carried.
    FromTimeOutsideUtcYears(OffsetDateTime),
}

impl fmt::Display for QueryEncodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LatestNOutOfRange(value) => {
                write!(formatter, "latest_n must be from 1 to 100; it is {value}")
            }
            Self::FromIntervalNotWholeMilliseconds(value) => write!(
                formatter,
                "from_interval must be a whole number of milliseconds; it is {value:?}"
            ),
            Self::FromTimeOutsideUtcYears(value) => write!(
                formatter,
                "from_time must be in the years 0 to 9999 in UTC; it is {value}"
            ),
        }
    }
}

impl std::error::Error for QueryEncodeError {}

/// Why [`decode_query`] or
/// [`decode_query_parameter`](crate::decode_query_parameter) refused a
/// request. A server answers with status 400, the kind [`Self::kind`]
/// returns, and the text `Display` writes as the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryDecodeError {
    /// The request is not one JSON value of the shape `PROTOCOL.md` states,
    /// or has a field it does not define. The message is carried; for an
    /// undefined field it names the field.
    InvalidRequest(String),
    /// The options have the stated shape and `QueryOptions::validate`
    /// refuses them. The message is the store's.
    InvalidQueryOptions(QueryOptionsError),
}

impl QueryDecodeError {
    /// The error kind of `PROTOCOL.md`, section 10: `invalid_request` or
    /// `invalid_query_options`.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::InvalidRequest(_) => "invalid_request",
            Self::InvalidQueryOptions(_) => "invalid_query_options",
        }
    }
}

impl fmt::Display for QueryDecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRequest(message) => formatter.write_str(message),
            Self::InvalidQueryOptions(refusal) => refusal.fmt(formatter),
        }
    }
}

impl std::error::Error for QueryDecodeError {}

/// Writes the JSON text of a query: `{"filters": [...], "options": {...}}`.
/// It is the body of the historical route as it is, and the `query`
/// parameter of the stream route once
/// [`encode_query_parameter`](crate::encode_query_parameter) has encoded
/// it. `options.stream` is not written: the caller sends the text to the
/// stream route when it is set and to the historical route when it is not.
///
/// A field that is not set is left out: an empty list, an empty
/// `namespace`, a `false` flag. `from_time` is written as the same instant
/// in UTC. The options are not validated; the server refuses invalid ones.
///
/// # Errors
///
/// Returns the first option, in the order of [`QueryEncodeError`]'s
/// variants, that the wire form has no value for.
pub fn encode_query(
    filters: &[Filter],
    options: &QueryOptions,
) -> Result<String, QueryEncodeError> {
    let mut query = Map::new();
    let filters = filters.iter().map(encode::filter).collect();
    query.insert("filters".to_owned(), Value::Array(filters));
    query.insert(
        "options".to_owned(),
        Value::Object(encode::options(options)?),
    );
    Ok(Value::Object(query).to_string())
}

/// Reads the JSON text of a query and validates its options. `stream` is
/// what the route says: `false` for the body of the historical route,
/// `true` for the decoded `query` parameter of the stream route; it
/// becomes `QueryOptions::stream`. For every pair of filters and options
/// that is valid and that [`encode_query`] writes, this returns the pair.
///
/// `filters` and `options` may each be absent. A field whose value is
/// `null` is read as absent. That holds for fields only: text that is
/// `null`, and `null` as an element of `filters` or of a list of strings,
/// are refused.
///
/// # Errors
///
/// Returns [`QueryDecodeError::InvalidRequest`] when `text` is not one
/// JSON object of the stated shape: a field `PROTOCOL.md` does not define
/// (the message names it), a field written twice, a value of the wrong
/// JSON type, a number with a fraction or exponent where an integer is
/// required (`-0` among them), a negative `from_interval_ms`, a `latest_n`
/// outside 1 to 100, or a `from_time` that is not an RFC 3339 time in UTC:
/// one that does not end `Z`, has more than nine fraction digits, or names
/// a 60th second or a date or time of day that does not exist. The message
/// of a refused value begins with the names of the fields down to it.
///
/// Returns [`QueryDecodeError::InvalidQueryOptions`] when
/// `QueryOptions::validate` refuses the options, which for a live query
/// includes `from_primary` and `at_least_sequence`.
pub fn decode_query(
    text: &[u8],
    stream: bool,
) -> Result<(Vec<Filter>, QueryOptions), QueryDecodeError> {
    let (filters, mut options) = decode::unvalidated(text)?;
    options.stream = stream;
    options
        .validate()
        .map_err(QueryDecodeError::InvalidQueryOptions)?;
    Ok((filters, options))
}
