//! Query options: where a query starts and ends, and how it is served.

use std::fmt;
use std::time::Duration;

use time::{OffsetDateTime, PrimitiveDateTime, UtcOffset};

#[cfg(test)]
mod resolve_tests;
#[cfg(test)]
mod tests;

/// The earliest and latest times the `time` crate holds, in UTC.
const EARLIEST: OffsetDateTime = PrimitiveDateTime::MIN.assume_utc();
const LATEST: OffsetDateTime = PrimitiveDateTime::MAX.assume_utc();

/// The same instant in UTC. An instant outside the years the `time` crate
/// holds becomes the nearest one it does hold: a time east of UTC can only
/// fall before the earliest, and one west of UTC only after the latest.
fn in_utc(time: OffsetDateTime) -> OffsetDateTime {
    let out_of_range = if time.offset().is_positive() {
        EARLIEST
    } else {
        LATEST
    };
    time.checked_to_offset(UtcOffset::UTC)
        .unwrap_or(out_of_range)
}

/// The time `interval` before `time`, or the earliest time when that is
/// before it.
fn earlier_by(time: OffsetDateTime, interval: Duration) -> OffsetDateTime {
    time::Duration::try_from(interval)
        .ok()
        .and_then(|interval| time.checked_sub(interval))
        .unwrap_or(EARLIEST)
}

/// Configures a query. At most one start selector may be set:
/// `since_sequence`, `from_time`, `from_interval`, `from_now` or
/// `from_latest_schema_type`; and none of them with `latest_n`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QueryOptions {
    /// Start after this sequence (exclusive).
    pub since_sequence: Option<i64>,
    /// Start from this long before the query begins.
    pub from_interval: Option<Duration>,
    /// Start from this time (inclusive).
    pub from_time: Option<OffsetDateTime>,
    /// Start after the store's contiguous reader position when the query
    /// begins.
    pub from_now: bool,
    /// Include the newest matching event of this schema type, then continue
    /// with the matching tail. A rewind boundary, not a delivery filter.
    pub from_latest_schema_type: Option<String>,
    /// Continue with new events as they are appended: a live query.
    pub stream: bool,
    /// Start with the N most recent matching events.
    pub latest_n: Option<u32>,
    /// The upper bound of the read, historical or live: events up to and
    /// including this sequence.
    pub to_sequence: Option<i64>,
    /// Serve the query from the primary, so that it includes every event
    /// committed before it began. For historical queries only.
    pub from_primary: bool,
    /// The read includes every matching event at or below this sequence.
    /// For historical queries only; must not be negative.
    pub at_least_sequence: Option<i64>,
}

/// Why [`QueryOptions::validate`] refused a set of options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryOptionsError {
    /// More than one start selector is set, or one is set with `latest_n`.
    StartSelectorConflict,
    /// `from_primary` is set on a live query.
    FromPrimaryOnLiveQuery,
    /// `at_least_sequence` is set on a live query.
    AtLeastSequenceOnLiveQuery,
    /// `at_least_sequence` is negative; the value is carried.
    NegativeAtLeastSequence(i64),
}

impl fmt::Display for QueryOptionsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StartSelectorConflict => formatter.write_str("start selectors cannot be combined"),
            Self::FromPrimaryOnLiveQuery => formatter.write_str(
                "QueryOptions.FromPrimary applies to historical queries only; a live query (Stream) is served by the store's shared reader",
            ),
            Self::AtLeastSequenceOnLiveQuery => formatter.write_str(
                "QueryOptions.AtLeastSequence applies to historical queries only; a live query (Stream) with it is refused",
            ),
            Self::NegativeAtLeastSequence(value) => write!(
                formatter,
                "QueryOptions.AtLeastSequence must not be negative; it is {value}"
            ),
        }
    }
}

impl std::error::Error for QueryOptionsError {}

impl QueryOptions {
    /// Refuses invalid combinations: conflicting start selectors,
    /// `from_primary` or `at_least_sequence` on a live query, and a negative
    /// `at_least_sequence`.
    ///
    /// # Errors
    ///
    /// Returns the first rule the options break, in the order above.
    pub fn validate(&self) -> Result<(), QueryOptionsError> {
        let starts = self.start_selector_count();
        if starts > 1 || (starts == 1 && self.latest_n.is_some()) {
            return Err(QueryOptionsError::StartSelectorConflict);
        }
        if self.from_primary && self.stream {
            return Err(QueryOptionsError::FromPrimaryOnLiveQuery);
        }
        match self.at_least_sequence {
            Some(_) if self.stream => Err(QueryOptionsError::AtLeastSequenceOnLiveQuery),
            Some(value) if value < 0 => Err(QueryOptionsError::NegativeAtLeastSequence(value)),
            _ => Ok(()),
        }
    }

    /// How many of the five start selectors are set.
    fn start_selector_count(&self) -> usize {
        [
            self.since_sequence.is_some(),
            self.from_time.is_some(),
            self.from_interval.is_some(),
            self.from_now,
            self.from_latest_schema_type.is_some(),
        ]
        .into_iter()
        .filter(|&set| set)
        .count()
    }

    /// Converts the time selectors to one fixed UTC instant in `from_time`.
    /// The caller supplies the time the query started, so that
    /// `from_interval` cannot slide during a stream. A start outside the
    /// years this crate's time type holds becomes the nearest time it holds.
    #[must_use]
    pub fn resolve_time_start(mut self, query_started_at: OffsetDateTime) -> Self {
        if let Some(interval) = self.from_interval.take() {
            let started = in_utc(query_started_at);
            self.from_time = Some(earlier_by(started, interval));
        } else if let Some(from_time) = self.from_time {
            self.from_time = Some(in_utc(from_time));
        }
        self
    }

    /// The sequence a read with `at_least_sequence` waits for and checks:
    /// `at_least_sequence`, or `to_sequence` when that is lower, since the
    /// read returns nothing above it. `None` for a read without the option.
    #[must_use]
    pub fn at_least_target(&self) -> Option<i64> {
        let at_least = self.at_least_sequence?;
        Some(self.to_sequence.map_or(at_least, |to| to.min(at_least)))
    }
}
