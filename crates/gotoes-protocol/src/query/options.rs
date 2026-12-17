//! Go's `ValidateQueryOptions` (`internal/store/query_options.go` at
//! d9c89c7) as the conversion from the wire's flat options to
//! [`gotoes::QueryOptions`], and Go's stores' reading of the values that
//! the conversion accepts.

use std::fmt;
use std::num::NonZeroU32;

use gotoes::{Delivery, HistoricalRead, QueryOptions, Seq, Start, StoreError, StoreErrorKind};

use super::QueryRequestOptions;

/// Why a query's options are refused. A server answers with 400
/// `invalid_query_options` and this text as the message.
///
/// The first four are Go's `ValidateQueryOptions` refusals, with Go's
/// texts; the next three refuse values Go accepts and this port has no form
/// for (`TIDY.md`, "2026-12-03, slice I1", items 1 and 2, and "2026-12-05,
/// slice B1", item 3); the last two refuse a `limit` the port cannot hold,
/// an option Go does not have (founder decision 87).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum QueryOptionsError {
    /// More than one start selector, or one with `latest_n`.
    StartSelectorConflict,
    /// `from_primary` on a live query.
    FromPrimaryOnLiveQuery,
    /// `at_least_sequence` on a live query.
    AtLeastSequenceOnLiveQuery,
    /// A negative `at_least_sequence`; the value is carried.
    AtLeastSequenceNegative(i64),
    /// An `at_least_sequence` of 0.
    AtLeastSequenceZero,
    /// A `to_sequence` of 0 or below; the value is carried.
    ToSequenceBelowOne(i64),
    /// A `latest_n` above `u32::MAX`, which `gotoes::Start::LatestN` cannot
    /// hold; the value is carried.
    LatestNTooLarge(i64),
    /// A `limit` of 0 or below; the value is carried.
    LimitBelowOne(i64),
    /// A `limit` above `u32::MAX`, which `gotoes::QueryOptions::limit`
    /// cannot hold; the value is carried.
    LimitTooLarge(i64),
}

impl fmt::Display for QueryOptionsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StartSelectorConflict => {
                formatter.write_str("start selectors cannot be combined")
            }
            Self::FromPrimaryOnLiveQuery => formatter.write_str(
                "QueryOptions.FromPrimary applies to historical queries only; a live query (Stream) is served by the store's shared reader",
            ),
            Self::AtLeastSequenceOnLiveQuery => formatter.write_str(
                "QueryOptions.AtLeastSequence applies to historical queries only; a live query (Stream) with it is refused",
            ),
            Self::AtLeastSequenceNegative(value) => write!(
                formatter,
                "QueryOptions.AtLeastSequence must not be negative; it is {value}"
            ),
            Self::AtLeastSequenceZero => {
                formatter.write_str("QueryOptions.AtLeastSequence of 0 is not accepted")
            }
            Self::ToSequenceBelowOne(value) => write!(
                formatter,
                "QueryOptions.ToSequence must be 1 or above; it is {value}"
            ),
            Self::LatestNTooLarge(value) => write!(
                formatter,
                "QueryOptions.LatestN must be at most {}; it is {value}",
                u32::MAX
            ),
            Self::LimitBelowOne(value) => write!(
                formatter,
                "the query option limit must be 1 or above; it is {value}"
            ),
            Self::LimitTooLarge(value) => write!(
                formatter,
                "the query option limit must be at most {}; it is {value}",
                u32::MAX
            ),
        }
    }
}

impl std::error::Error for QueryOptionsError {}

impl StoreError for QueryOptionsError {
    /// [`StoreErrorKind::Other`]: Go's refusals are untyped errors.
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}

impl TryFrom<QueryRequestOptions> for QueryOptions {
    type Error = QueryOptionsError;

    /// The options of a historical query: Go's rules, in Go's order, then
    /// the refusal of the two values with no form here; the options
    /// accepted are read as Go's stores read them.
    fn try_from(wire: QueryRequestOptions) -> Result<Self, Self::Error> {
        convert(wire, false)
    }
}

impl QueryRequestOptions {
    /// The options of a live query, as Go's `Stream` makes them: Go's
    /// rules refuse `from_primary` and `at_least_sequence` on it.
    ///
    /// # Errors
    ///
    /// The first of Go's rules the options break, a `to_sequence` of 0 or
    /// below, a `latest_n` above `u32::MAX`, or a `limit` below 1 or above
    /// `u32::MAX`.
    pub fn into_live(self) -> Result<QueryOptions, QueryOptionsError> {
        convert(self, true)
    }
}

/// Go's `ValidateQueryOptions` with `Stream` set to `live`, then the
/// refusal of the values with no form here, then the conversion. `limit`
/// combines with every other option.
fn convert(wire: QueryRequestOptions, live: bool) -> Result<QueryOptions, QueryOptionsError> {
    validate(&wire, live)?;
    let to_seq = wire
        .to_sequence
        .map(|value| Seq::try_from(value).map_err(|_| QueryOptionsError::ToSequenceBelowOne(value)))
        .transpose()?;
    let delivery = delivery(&wire, live)?;
    if let Some(value) = wire.latest_n.filter(|value| *value > i64::from(u32::MAX)) {
        return Err(QueryOptionsError::LatestNTooLarge(value));
    }
    let limit = wire.limit.map(limit).transpose()?;
    let mut options = QueryOptions::default()
        .with_start(start(wire))
        .with_delivery(delivery);
    options.to_seq = to_seq;
    options.limit = limit;
    Ok(options)
}

/// The limit `value`, or its refusal when `QueryOptions::limit` cannot hold
/// it.
fn limit(value: i64) -> Result<NonZeroU32, QueryOptionsError> {
    if value < 1 {
        return Err(QueryOptionsError::LimitBelowOne(value));
    }
    u32::try_from(value)
        .ok()
        .and_then(NonZeroU32::new)
        .ok_or(QueryOptionsError::LimitTooLarge(value))
}

/// Go's `ValidateQueryOptions`, `live` standing for `Stream`.
fn validate(wire: &QueryRequestOptions, live: bool) -> Result<(), QueryOptionsError> {
    let selectors = [
        wire.since_sequence.is_some(),
        wire.from_time.is_some(),
        wire.from_interval.is_some(),
        wire.from_now,
        wire.from_latest_schema_type.is_some(),
    ];
    let explicit = selectors.into_iter().filter(|set| *set).count();
    if explicit > 1 || explicit == 1 && wire.latest_n.is_some() {
        return Err(QueryOptionsError::StartSelectorConflict);
    }
    if wire.from_primary && live {
        return Err(QueryOptionsError::FromPrimaryOnLiveQuery);
    }
    if wire.at_least_sequence.is_some() && live {
        return Err(QueryOptionsError::AtLeastSequenceOnLiveQuery);
    }
    match wire.at_least_sequence {
        Some(value) if value < 0 => Err(QueryOptionsError::AtLeastSequenceNegative(value)),
        _ => Ok(()),
    }
}

/// The one start Go's stores read; `validate` has refused more than one.
/// A `since_sequence` of 0 or below and a `latest_n` of 0 or below start
/// at the first event, as no selector does (`PROTOCOL.md` section 6: "0 or
/// below is unset"); `convert` has refused one above `u32::MAX`.
fn start(wire: QueryRequestOptions) -> Start {
    if let Some(since) = wire.since_sequence {
        return Seq::try_from(since).map_or(Start::Beginning, Start::AfterSeq);
    }
    if let Some(time) = wire.from_time {
        return Start::Time(time);
    }
    if let Some(interval) = wire.from_interval {
        return Start::Interval(interval);
    }
    if wire.from_now {
        return Start::Now;
    }
    if let Some(schema_type) = wire.from_latest_schema_type {
        return Start::LatestOfSchemaType(schema_type);
    }
    wire.latest_n
        .and_then(|value| u32::try_from(value).ok())
        .and_then(NonZeroU32::new)
        .map_or(Start::Beginning, Start::LatestN)
}

/// Live for a live query; otherwise historical, with `from_primary` and an
/// `at_least_sequence` that `validate` has kept from being negative.
fn delivery(wire: &QueryRequestOptions, live: bool) -> Result<Delivery, QueryOptionsError> {
    if live {
        return Ok(Delivery::Live);
    }
    let at_least = wire
        .at_least_sequence
        .map(|value| Seq::try_from(value).map_err(|_| QueryOptionsError::AtLeastSequenceZero))
        .transpose()?;
    let mut read = HistoricalRead::default().with_from_primary(wire.from_primary);
    if let Some(seq) = at_least {
        read = read.with_at_least(seq);
    }
    Ok(Delivery::Historical(read))
}
