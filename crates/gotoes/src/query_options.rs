//! Query options: where a query starts and ends, and how it is served.

use std::num::NonZeroU32;
use std::time::Duration;

use time::{OffsetDateTime, PrimitiveDateTime};

use crate::Seq;

#[cfg(test)]
mod go_form_tests;
#[cfg(test)]
mod resolve_tests;
#[cfg(test)]
mod table_tests;
#[cfg(test)]
mod tests;

/// The earliest and latest times the `time` crate holds, in UTC.
const EARLIEST: OffsetDateTime = PrimitiveDateTime::MIN.assume_utc();
const LATEST: OffsetDateTime = PrimitiveDateTime::MAX.assume_utc();

/// The time in UTC that is `nanoseconds` after the Unix epoch. An instant
/// outside the years the `time` crate holds becomes the nearest one it does
/// hold.
fn utc_at(nanoseconds: i128) -> OffsetDateTime {
    let out_of_range = if nanoseconds.is_negative() {
        EARLIEST
    } else {
        LATEST
    };
    OffsetDateTime::from_unix_timestamp_nanos(nanoseconds).unwrap_or(out_of_range)
}

/// The length of `interval` in nanoseconds. A `Duration` holds at most
/// about 1.8e28 of them, which an `i128` holds; the fallback is never used.
fn nanoseconds(interval: Duration) -> i128 {
    i128::try_from(interval.as_nanos()).unwrap_or(i128::MAX)
}

/// Where a query starts. A query has one start, so two cannot be asked for
/// together.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Start {
    /// From the first event the store holds.
    #[default]
    Beginning,
    /// After this sequence (exclusive).
    AfterSeq(Seq),
    /// From this time (inclusive).
    Time(OffsetDateTime),
    /// From this long before the query begins.
    Interval(Duration),
    /// After the store's contiguous reader position when the query begins.
    Now,
    /// From the newest event of this schema type that a filter accepts
    /// with its schema types left out (any event of the type with no
    /// filters): that event if the filters accept it, then the matching
    /// events after it; every matching event when there is none. A rewind
    /// boundary, not a delivery filter.
    LatestOfSchemaType(String),
    /// From the N most recent matching events.
    LatestN(NonZeroU32),
}

/// How a query is served: as a read of what is stored, or as a stream that
/// goes on with each event appended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Delivery {
    /// A read of what is stored when the query runs.
    Historical(HistoricalRead),
    /// The events stored, then each event appended after: a live query.
    Live,
}

impl Default for Delivery {
    /// A historical read with the default [`HistoricalRead`].
    fn default() -> Self {
        Self::Historical(HistoricalRead::default())
    }
}

/// The options of a historical read, which a live query does not take.
///
/// The default is a read from wherever the store chooses, with no sequence
/// it must include.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct HistoricalRead {
    /// Serve the read from the primary, so that it includes every event
    /// committed before it began.
    pub from_primary: bool,
    /// The read includes every matching event at or below this sequence.
    pub at_least: Option<Seq>,
}

impl HistoricalRead {
    /// This read with `from_primary` set as given.
    #[must_use]
    pub const fn with_from_primary(mut self, from_primary: bool) -> Self {
        self.from_primary = from_primary;
        self
    }

    /// This read including every matching event at or below `at_least`.
    #[must_use]
    pub const fn with_at_least(mut self, at_least: Seq) -> Self {
        self.at_least = Some(at_least);
        self
    }
}

/// Configures a query: where it starts, how it is served, the highest
/// sequence it reads, and the most events it yields.
///
/// # Examples
///
/// ```
/// use gotoes::{Delivery, HistoricalRead, QueryOptions, Seq, Start};
///
/// // Every quote received after sequence 41, up to and including 90, read
/// // from the primary.
/// let from_primary = HistoricalRead::default().with_from_primary(true);
/// let options = QueryOptions::default()
///     .with_start(Start::AfterSeq(Seq::try_from(41)?))
///     .with_delivery(Delivery::Historical(from_primary))
///     .with_to_seq(Seq::try_from(90)?);
/// assert_eq!(options.to_seq.map(Seq::get), Some(90));
///
/// // A live stream of the next ten quotes received from now on.
/// let ten = std::num::NonZeroU32::new(10).ok_or("ten is not zero")?;
/// let live = QueryOptions::default()
///     .with_start(Start::Now)
///     .with_delivery(Delivery::Live)
///     .with_limit(ten);
/// assert_eq!(live.at_least_target(), None);
/// assert_eq!(live.limit.map(std::num::NonZeroU32::get), Some(10));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct QueryOptions {
    /// Where the query starts.
    pub start: Start,
    /// How the query is served.
    pub delivery: Delivery,
    /// The upper bound of the read, historical or live: events up to and
    /// including this sequence. `None` reads with no upper bound.
    pub to_seq: Option<Seq>,
    /// The most events the query yields: the first `limit` of the events
    /// its start, filters and `to_seq` select, in sequence order, after
    /// which the stream ends, live or historical. With
    /// [`Start::LatestN`], the oldest `limit` of the latest N. `None`
    /// yields every event selected.
    pub limit: Option<NonZeroU32>,
}

impl QueryOptions {
    /// These options with `start` in place of their start.
    #[must_use]
    pub fn with_start(mut self, start: Start) -> Self {
        self.start = start;
        self
    }

    /// These options with `delivery` in place of their delivery.
    #[must_use]
    pub const fn with_delivery(mut self, delivery: Delivery) -> Self {
        self.delivery = delivery;
        self
    }

    /// These options with `to_seq` as their upper bound.
    #[must_use]
    pub const fn with_to_seq(mut self, to_seq: Seq) -> Self {
        self.to_seq = Some(to_seq);
        self
    }

    /// These options yielding at most `limit` events.
    #[must_use]
    pub const fn with_limit(mut self, limit: NonZeroU32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Converts a start by time to one fixed instant in UTC: a
    /// [`Start::Interval`] becomes the [`Start::Time`] that long before
    /// `query_started_at`, so that it cannot slide during a stream, and a
    /// [`Start::Time`] is converted to UTC. Every other start, and every
    /// other field, is kept. A start outside the years this crate's time
    /// type holds becomes the nearest time it holds.
    #[must_use]
    pub fn resolve_time_start(mut self, query_started_at: OffsetDateTime) -> Self {
        let instant = match self.start {
            Start::Interval(interval) => {
                query_started_at.unix_timestamp_nanos() - nanoseconds(interval)
            }
            Start::Time(time) => time.unix_timestamp_nanos(),
            _ => return self,
        };
        self.start = Start::Time(utc_at(instant));
        self
    }

    /// The sequence a historical read with `at_least` waits for and checks:
    /// `at_least`, or `to_seq` when that is lower, since the read returns
    /// nothing above it. `None` for a live query and for a historical one
    /// without `at_least`.
    #[must_use]
    pub fn at_least_target(&self) -> Option<Seq> {
        let Delivery::Historical(HistoricalRead {
            at_least: Some(at_least),
            ..
        }) = self.delivery
        else {
            return None;
        };
        Some(self.to_seq.map_or(at_least, |to| to.min(at_least)))
    }
}
