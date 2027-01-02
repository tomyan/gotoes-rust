//! Where a read starts and the window of its `latest_n` query, as the read
//! routes write them (`PROTOCOL.md` sections 6 and 7; `MAPPING.md`, slices
//! Q2 and SQ4): the store's, or, with a read scope's filter/map, the window
//! of the events the filter/map passes, held as `gotoes_protocol`'s start
//! data.

use std::num::NonZeroU32;
use std::sync::Arc;

use futures_core::Stream;
use gotoes::{QueryStart, Seq, Start, StartWindow, StoreError, StreamEvent, WindowEnd};
use gotoes_protocol::{ErrorBody, ErrorKind, StartAt, StartData};
use time::OffsetDateTime;

use super::error_body::{Request, may_issue, sequence_too_large, store_error_body};
use super::visible::Visible;
use crate::authorisation::FilterMap;

#[cfg(test)]
mod tests;

/// A read the route has opened: where it starts, its start data (its
/// window when its query has `latest_n`, the time it starts from when it
/// starts at a time), that data written as JSON when it holds either, and
/// its events as the caller may see them.
pub(super) struct Opened<St> {
    pub(super) after: Option<Seq>,
    pub(super) data: StartData,
    pub(super) written: Option<String>,
    pub(super) events: Visible<St>,
}

impl<St> Opened<St> {
    /// Where the read starts, as its start line and its start frame write
    /// it: at no sequence unless `at_sequence` ([`starts_at_sequence`]).
    pub(super) fn start_at(&self, at_sequence: bool) -> StartAt {
        if at_sequence {
            StartAt::from(self.after)
        } else {
            StartAt::NoSequence
        }
    }
}

/// Asks `events` where it starts, then for its window, then for the time
/// it starts from (founder decision 92). With a filter/map, it then reads
/// the events the window counts through the filter/map (they are held and
/// yielded first) and counts the window of those it passes, within
/// `limit`. The store's error, the filter/map's, and a sequence above the
/// protocol's highest are refused with the error body that answers them,
/// and a time that cannot be written is refused `internal`, each when it is
/// reached: the time it starts from before the window, and each end of the
/// window's sequence before its time. The data is written here, before the
/// response starts, so that its writing in the start line cannot fail; the
/// start frame carries the text written here.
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
        .map(from_year_zero)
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
    let window = window.map(checked_window).transpose()?;
    let data = StartData::default();
    let data = window.map_or(data, |window| data.with_window(window));
    let data = from_time.map_or(data, |time| data.with_from_time(time));
    let written = (data.window.is_some() || data.from_time.is_some())
        .then(|| serde_json::to_string(&data))
        .transpose()
        .map_err(|_| not_written())?;
    Ok(Opened {
        after,
        data,
        written,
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

/// `window` as the routes write it: refused when an end's sequence is
/// above the protocol's highest, as an event's is, and each end's time
/// written from year 0 ([`from_year_zero`]).
fn checked_window(window: StartWindow) -> Result<StartWindow, ErrorBody> {
    let end = |end: WindowEnd| {
        if !may_issue(end.seq) {
            return Err(sequence_too_large(end.seq));
        }
        Ok(WindowEnd {
            seq: end.seq,
            created: from_year_zero(end.created)?,
        })
    };
    Ok(match window {
        StartWindow::Empty => StartWindow::Empty,
        StartWindow::Events { count, first, last } => StartWindow::Events {
            count,
            first: end(first)?,
            last: end(last)?,
        },
    })
}

/// `time`, or 0000-01-01T00:00:00Z for a time before it: RFC 3339 cannot
/// write an earlier year, and no event the protocol carries was created
/// before it, so a start from it selects the same events (`TIDY.md`
/// "2026-12-23, slice R1" item 5). It is refused `internal` when it cannot
/// be written in UTC through `gotoes_protocol`'s start data, as an event's
/// time is written: a date in UTC after 9999-12-31.
fn from_year_zero(time: OffsetDateTime) -> Result<OffsetDateTime, ErrorBody> {
    let year_zero = OffsetDateTime::from_unix_timestamp(YEAR_ZERO).map_err(|_| not_written())?;
    let time = time.max(year_zero);
    serde_json::to_string(&StartData::default().with_from_time(time)).map_err(|_| not_written())?;
    Ok(time)
}

/// The `internal` error body of start data whose time cannot be written.
fn not_written() -> ErrorBody {
    internal("a time cannot be written as RFC 3339 in UTC")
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

/// Whether a stream from `start` starts at a sequence. A stream from a
/// time or an interval starts before the first sequence and skips to the
/// events its start selects, so its start frame has no sequence (founder
/// decision 78; `PROTOCOL.md` section 7). A stream from the newest event
/// of a schema type starts at a sequence for every filter list: one below
/// its one boundary, so that a query after that sequence selects what it
/// selects (founder decisions 92 and 103). A resume is a start after a
/// sequence.
pub(super) fn starts_at_sequence(start: &Start) -> bool {
    !matches!(start, Start::Time(_) | Start::Interval(_))
}
