//! Fixtures of the query rules' tests: stored events by sequence, the time
//! of a read, and an iterator that counts the events a rule reads.

use std::cell::Cell;

use serde_json::value::RawValue;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

use super::Selection;
use crate::fixture_tests::{quote_event, seq};
use crate::{ErasureConfig, Event, Filter, NotSupported};

/// The time of a read: after every fixture event's creation.
pub(super) const NOW: OffsetDateTime = datetime!(2026-12-26 12:00 UTC);

/// The time the fixture event with sequence `value` was created: one
/// second per sequence after the start of 2026-12-26.
pub(super) fn created(value: i64) -> OffsetDateTime {
    datetime!(2026-12-26 0:00 UTC) + Duration::seconds(value)
}

/// A quote for the delivery `delivery`, stored at `value`, of
/// `schema_type`.
pub(super) fn quote(value: i64, delivery: &str, schema_type: &str) -> Event {
    let mut metadata = quote_event();
    metadata.seq = seq(value);
    metadata.id = format!("quote-{value}");
    metadata.aggregate_id = delivery.to_owned();
    metadata.schema_type = schema_type.to_owned();
    metadata.created = created(value);
    Event {
        metadata,
        data: RawValue::from_string("{}".to_owned()).expect("an object"),
    }
}

/// A `quote_received_v1` for `delivery`, stored at `value`.
pub(super) fn received(value: i64, delivery: &str) -> Event {
    quote(value, delivery, "quote_received_v1")
}

/// `event`, expiring at `at`.
pub(super) fn expiring(mut event: Event, at: OffsetDateTime) -> Event {
    event.metadata.erasure = Some(ErasureConfig::at(at));
    event
}

/// The filter of one delivery's events.
pub(super) fn delivery(id: &str) -> Filter {
    Filter::default().with_aggregate_ids([id])
}

/// The sequences of `events`, in their order.
pub(super) fn seqs<'a>(events: impl IntoIterator<Item = &'a Event>) -> Vec<i64> {
    events
        .into_iter()
        .map(|event| event.metadata.seq.get())
        .collect()
}

/// `events` newest first, as a read that cannot fail.
pub(super) fn newest_first(
    events: &[Event],
) -> impl Iterator<Item = Result<&Event, NotSupported>> + '_ {
    events.iter().rev().map(Ok)
}

/// No events, as a read that cannot fail.
pub(super) fn no_events() -> impl Iterator<Item = Result<&'static Event, NotSupported>> {
    std::iter::empty()
}

/// `events` newest first, adding one to `read` for each event read.
pub(super) fn counted<'a>(
    events: &'a [Event],
    read: &'a Cell<usize>,
) -> impl Iterator<Item = Result<&'a Event, NotSupported>> + 'a {
    newest_first(events).inspect(|_| read.set(read.get() + 1))
}

/// Whether `selection` accepts a whole event.
pub(super) trait AcceptsEvent {
    /// Whether the selection accepts `event`'s metadata at `now`.
    fn accepts_event(&self, event: &Event, now: OffsetDateTime) -> bool;
}

impl AcceptsEvent for Selection {
    fn accepts_event(&self, event: &Event, now: OffsetDateTime) -> bool {
        self.accepts(&event.metadata, now)
    }
}
