//! Where a read starts and the window of its `latest_n` query, as the read
//! routes write them (`PROTOCOL.md` sections 6 and 7; `MAPPING.md`, slice
//! Q2): the store's, or, with a read scope's filter/map, the window of the
//! events the filter/map passes.

use std::num::NonZeroU32;
use std::sync::Arc;

use futures_core::Stream;
use gotoes::{
    ErasureConfig, Filter, QueryStart, Seq, Start, StartWindow, StoreError, StreamEvent, WindowEnd,
};
use gotoes_protocol::{ErrorBody, ErrorKind};
use serde::Serialize;
use serde_json::Value;
use time::{OffsetDateTime, UtcOffset};

use super::error_body::{Request, may_issue, sequence_too_large, store_error_body};
use super::visible::Visible;
use crate::authorisation::FilterMap;

#[cfg(test)]
mod tests;

/// A read the route has opened: where it starts, its window as JSON when
/// its query has `latest_n`, the time it starts from as JSON when it
/// starts at a time, and its events as the caller may see them.
pub(super) struct Opened<St> {
    pub(super) after: Option<Seq>,
    pub(super) window: Option<WindowJson>,
    pub(super) from_time: Option<String>,
    pub(super) events: Visible<St>,
}

/// Asks `events` where it starts, then for its window, then for the time
/// it starts from (founder decision 92), then, with a
/// filter/map, reads the events the window counts through it (they are
/// held and yielded first) and counts the window of those it passes,
/// within `limit`. The store's error, the filter/map's, and a sequence
/// above the protocol's highest are refused with the error body that
/// answers them.
pub(super) async fn open_read<St, E>(
    mut events: St,
    filter_map: Option<Arc<dyn FilterMap>>,
    limit: Option<NonZeroU32>,
) -> Result<Opened<St>, ErrorBody>
where
    St: QueryStart<Error = E> + Stream<Item = Result<StreamEvent, E>>,
    E: StoreError + 'static,
{
    let after = events.start_after().await.map_err(refused)?;
    if let Some(seq) = after.filter(|seq| !may_issue(*seq)) {
        return Err(sequence_too_large(seq));
    }
    let window = events.window().await.map_err(refused)?;
    let from_time = events
        .start_time()
        .await
        .map_err(refused)?
        .map(time_json)
        .transpose()?;
    let filtered = filter_map.is_some();
    let mut events = Visible::new(events, filter_map).with_limit(limit);
    let window = match window {
        Some(window) if filtered => {
            events.read_held(window.count()).await.map_err(refused)?;
            Some(window_of(events.held()))
        }
        other => other,
    };
    let window = window.map(window_json).transpose()?;
    Ok(Opened {
        after,
        window,
        from_time,
        events,
    })
}

/// The error body that answers `error`, as the routes answer a stream's
/// first item.
#[expect(
    clippy::needless_pass_by_value,
    reason = "it is passed to `map_err`, which hands over the error by value"
)]
fn refused<E: StoreError>(error: E) -> ErrorBody {
    store_error_body(&error, Request::Single)
}

/// The window of `events`, in order: their count and the first and the
/// last of them.
fn window_of<'a>(events: impl Iterator<Item = &'a StreamEvent>) -> StartWindow {
    let ends = |held: &StreamEvent| WindowEnd {
        seq: held.event.metadata.seq,
        created: held.event.metadata.created,
    };
    events.fold(StartWindow::Empty, |window, held| match window {
        StartWindow::Empty => StartWindow::Events {
            count: NonZeroU32::MIN,
            first: ends(held),
            last: ends(held),
        },
        StartWindow::Events { count, first, .. } => StartWindow::Events {
            count: count.saturating_add(1),
            first,
            last: ends(held),
        },
    })
}

/// The window as section 6 writes it: `{"count":c}` when it is empty,
/// and `{"count":c,"first":E,"last":E}` otherwise, each end
/// `{"seq":s,"created":t}`, `created` written in UTC as an event's is. A
/// sequence above the protocol's highest is refused, as an event's is,
/// and a time that cannot be written is refused `internal`.
fn window_json(window: StartWindow) -> Result<WindowJson, ErrorBody> {
    Ok(WindowJson {
        count: window.count(),
        first: window.first().map(end_json).transpose()?,
        last: window.last().map(end_json).transpose()?,
    })
}

/// A window as section 6 writes it, its fields in the protocol's order.
#[derive(Debug, Serialize)]
pub(super) struct WindowJson {
    count: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    first: Option<EndJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last: Option<EndJson>,
}

#[derive(Debug, Serialize)]
struct EndJson {
    seq: i64,
    created: String,
}

/// One end of a window, refused when its sequence is above the
/// protocol's highest or its time cannot be written.
fn end_json(end: WindowEnd) -> Result<EndJson, ErrorBody> {
    if !may_issue(end.seq) {
        return Err(sequence_too_large(end.seq));
    }
    Ok(EndJson {
        seq: end.seq.get(),
        created: time_json(end.created)?,
    })
}

/// `time` as the `gotoes` crate writes a time (`MAPPING.md`, "times in
/// JSON"), in UTC, a time before 0000-01-01T00:00:00Z written as that
/// time: RFC 3339 cannot write an earlier year, and no event the protocol
/// carries was created before it, so a start from it selects the same
/// events (`TIDY.md` "2026-12-23, slice R1" item 5). That crate's
/// encoding is private to it; its one public type that writes a single
/// time is [`ErasureConfig`], so the time is written through one, as
/// `gotoes-protocol` writes its times.
fn time_json(time: OffsetDateTime) -> Result<String, ErrorBody> {
    let not_written = || internal("a time cannot be written as RFC 3339 in UTC");
    let year_zero = OffsetDateTime::from_unix_timestamp(YEAR_ZERO).map_err(|_| not_written())?;
    let utc = time
        .max(year_zero)
        .checked_to_offset(UtcOffset::UTC)
        .ok_or_else(not_written)?;
    let mut written = serde_json::to_value(ErasureConfig::at(utc))
        .map_err(|error| internal(&error.to_string()))?;
    match written.get_mut("expires_at").map(Value::take) {
        Some(Value::String(text)) => Ok(text),
        _ => Err(not_written()),
    }
}

/// 0000-01-01T00:00:00Z, in seconds from the Unix epoch: the earliest time
/// RFC 3339 writes.
const YEAR_ZERO: i64 = -62_167_219_200;

/// The `internal` error body with `message`.
fn internal(message: &str) -> ErrorBody {
    ErrorBody::new(
        ErrorKind::Internal,
        format!("the start could not be written: {message}"),
    )
}

/// Whether a stream of `filters` from `start` starts at a sequence. A
/// stream from a time or an interval starts before the first sequence and
/// skips to the events its start selects, so its start frame has no
/// sequence (founder decision 78; `PROTOCOL.md` section 7). A stream from
/// the newest event of a schema type starts at a sequence when it has at
/// most one filter and that filter's schema types are empty or hold the
/// type, so that a query after the store's start selects what it selects
/// (founder decision 92), and otherwise has none (`TIDY.md` "2026-12-23,
/// slice R1" item 1). A resume is a start after a sequence.
pub(super) fn starts_at_sequence(filters: &[Filter], start: &Start) -> bool {
    match start {
        Start::Time(_) | Start::Interval(_) => false,
        Start::LatestOfSchemaType(schema_type) => match filters {
            [] => true,
            [only] => {
                only.schema_types.is_empty()
                    || only.schema_types.iter().any(|held| held == schema_type)
            }
            _ => false,
        },
        _ => true,
    }
}
