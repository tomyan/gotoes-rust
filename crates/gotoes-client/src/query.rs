//! The request of a query: the JSON object of `PROTOCOL.md` section 6,
//! `{"filters": [...], "options": {...}}`, which the historical route takes
//! as its body and the live route as its `query` parameter (section 7).
//!
//! The client writes the request with types of its own, beside
//! `gotoes-protocol`'s `QueryRequest`, which the server reads; encoding
//! `QueryRequest` here is a later slice's change (`TIDY.md`, "2026-12-05,
//! factoring review 810a76f", entry 1).

use std::fmt::Write as _;
use std::time::Duration;

use bytes::Bytes;
use gotoes::{Delivery, Filter, Owners, QueryOptions, Seq, Start};
use serde::Serialize;
use serde::ser::Error as _;
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};

use crate::{EncodeError, Error, UnsupportedQuery, UnsupportedReason};

#[cfg(test)]
mod tests;

/// The route a query is sent to, and what is sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Route {
    /// `POST /v1/events/query` with this body.
    Historical(Bytes),
    /// `GET` of this path, `/v1/events/stream` with the `query` parameter.
    Live(String),
}

/// The request of section 6.
#[derive(Serialize)]
struct Request<'a> {
    filters: Vec<WireFilter<'a>>,
    options: WireOptions,
}

/// A filter as section 6 writes it: a field that matches everything is
/// left out.
#[derive(Serialize)]
struct WireFilter<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    owners: Option<&'a [String]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    namespace: Option<&'a str>,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    schema_types: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    aggregate_type: Option<&'a str>,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    aggregate_ids: &'a [String],
}

/// The options of section 6: only those that are set are written.
#[derive(Serialize, Default)]
struct WireOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    since_sequence: Option<Seq>,
    #[serde(skip_serializing_if = "Option::is_none")]
    from_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    from_interval_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    from_now: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    from_latest_schema_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    latest_n: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    to_sequence: Option<Seq>,
    #[serde(skip_serializing_if = "Option::is_none")]
    from_primary: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    at_least_sequence: Option<Seq>,
    #[serde(skip_serializing_if = "Option::is_none")]
    limit: Option<u32>,
}

/// The route and the request of a query of `filters` with `options`.
///
/// # Errors
///
/// An [`UnsupportedQuery`] for what the protocol cannot carry: a filter
/// that lists no owners or whose namespace is `Some("")`, which the wire
/// would read as every owner or namespace, and a start or delivery this
/// crate does not know; an [`EncodeError`] for a start time whose year
/// RFC 3339 cannot write.
pub(crate) fn route(filters: &[Filter], options: &QueryOptions) -> Result<Route, Error> {
    let filters = filters
        .iter()
        .enumerate()
        .map(|(position, filter)| wire_filter(position, filter))
        .collect::<Result<_, _>>()?;
    let mut wire = start(&options.start)?;
    wire.to_sequence = options.to_seq;
    wire.limit = options.limit.map(std::num::NonZeroU32::get);
    let live = match options.delivery {
        Delivery::Historical(read) => {
            wire.from_primary = read.from_primary.then_some(true);
            wire.at_least_sequence = read.at_least;
            false
        }
        Delivery::Live => true,
        _ => return Err(unsupported(UnsupportedReason::UnknownDelivery)),
    };
    let request = Request {
        filters,
        options: wire,
    };
    let body = serde_json::to_vec(&request).map_err(EncodeError::new)?;
    Ok(if live {
        Route::Live(format!("/v1/events/stream?query={}", percent_encode(&body)))
    } else {
        Route::Historical(Bytes::from(body))
    })
}

/// The filter at `position` as section 6 writes it.
fn wire_filter(position: usize, filter: &Filter) -> Result<WireFilter<'_>, Error> {
    let owners = match &filter.owners {
        Owners::Any => None,
        Owners::Only(owners) if owners.is_empty() => {
            return Err(unsupported(UnsupportedReason::NoOwners {
                filter: position,
            }));
        }
        Owners::Only(owners) => Some(owners.as_slice()),
    };
    if filter.namespace.as_deref() == Some("") {
        return Err(unsupported(UnsupportedReason::EmptyNamespace {
            filter: position,
        }));
    }
    Ok(WireFilter {
        owners,
        namespace: filter.namespace.as_deref(),
        schema_types: &filter.schema_types,
        aggregate_type: filter.aggregate_type.as_deref(),
        aggregate_ids: &filter.aggregate_ids,
    })
}

/// The options that write `start`.
fn start(start: &Start) -> Result<WireOptions, Error> {
    let mut wire = WireOptions::default();
    match start {
        Start::Beginning => {}
        Start::AfterSeq(seq) => wire.since_sequence = Some(*seq),
        Start::Time(time) => wire.from_time = Some(utc_text(*time)?),
        Start::Interval(interval) => wire.from_interval_ms = Some(whole_milliseconds(*interval)),
        Start::Now => wire.from_now = Some(true),
        Start::LatestOfSchemaType(schema_type) => {
            wire.from_latest_schema_type = Some(schema_type.clone());
        }
        Start::LatestN(count) => wire.latest_n = Some(count.get()),
        _ => return Err(unsupported(UnsupportedReason::UnknownStart)),
    }
    Ok(wire)
}

/// `time` in UTC as RFC 3339 writes it.
///
/// # Errors
///
/// An [`EncodeError`] when the time in UTC is outside the years the `time`
/// crate holds, or outside the years 0 to 9999 that RFC 3339 writes.
fn utc_text(time: OffsetDateTime) -> Result<String, Error> {
    let utc = time
        .checked_to_offset(UtcOffset::UTC)
        .ok_or_else(|| refused(format!("from_time: {time} has no time in UTC that is held")))?;
    utc.format(&Rfc3339)
        .map_err(|error| refused(format!("from_time: {error}")))
}

/// `interval` in whole milliseconds, a fraction rounded up so that the
/// read starts no later than asked, and at most `i64::MAX`.
fn whole_milliseconds(interval: Duration) -> i64 {
    let rounded = interval.as_nanos().div_ceil(1_000_000);
    i64::try_from(rounded).unwrap_or(i64::MAX)
}

/// `bytes` with every byte but the unreserved characters of RFC 3986
/// written as `%` and two hexadecimal digits.
fn percent_encode(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 3);
    for &byte in bytes {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            text.push(char::from(byte));
        } else {
            // Writing to a `String` does not fail.
            let _ = write!(text, "%{byte:02X}");
        }
    }
    text
}

/// The refusal of a start time RFC 3339 cannot write.
fn refused(problem: impl std::fmt::Display) -> Error {
    EncodeError::new(serde_json::Error::custom(problem)).into()
}

/// The refusal of a query the protocol cannot carry, for `reason`.
fn unsupported(reason: UnsupportedReason) -> Error {
    UnsupportedQuery::new(reason).into()
}
