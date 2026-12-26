//! Where a query starts, resolved over a store's events, and the window
//! of a `LatestN` query. Go: `liveStartCursor`, `cursorBeforeLatestN`,
//! the cursors of `createFromNowLiveStream` and
//! `createLatestSchemaLiveStream`, and the `LatestN` cut of `QueryEvents`
//! (`memorystore/store.go`, `from_now.go`, `latest_schema.go`), with
//! founder decisions 92 and 94, which change the start a `LatestN` and a
//! `LatestOfSchemaType` stream reports. The window is founder decision
//! 90's; Go has none (`GO-FINDINGS.md` 31).

use std::num::NonZeroU32;

use time::OffsetDateTime;

use super::Selection;
use crate::{EventMetadata, Seq, Start, StartWindow, WindowEnd};

/// Where a query of a [`Selection`] starts, resolved over the store's
/// events when the query is made: where a live stream reads from, the
/// start a stream reports, and, for a `LatestN` start, its window and,
/// for a historical query, its events.
#[derive(Debug, Clone)]
pub struct ResolvedStart<E> {
    position: Option<Seq>,
    start_after: Option<Seq>,
    window: Option<StartWindow>,
    latest: Option<Vec<E>>,
}

impl<E: AsRef<EventMetadata>> ResolvedStart<E> {
    /// The start of a query of `selection`, when the highest sequence the
    /// store has assigned, erased events included, is `highest`. For a
    /// `LatestN(n)` start it reads `newest_first`, the store's events in
    /// descending sequence order, until it has read `n` events
    /// `selection` accepts at `now` or the events end; for any other
    /// start it does not read it.
    ///
    /// # Errors
    ///
    /// The first `Err` that `newest_first` yields.
    pub fn new<X>(
        selection: &Selection,
        highest: Option<Seq>,
        now: OffsetDateTime,
        newest_first: impl IntoIterator<Item = Result<E, X>>,
    ) -> Result<Self, X> {
        Ok(match &selection.start {
            Start::Now => Self::at(highest, highest),
            Start::AfterSeq(after) => Self::at(None, Some(*after)),
            Start::LatestN(latest) => Self::latest(selection, *latest, highest, now, newest_first)?,
            Start::LatestOfSchemaType(_) => Self::at(None, selection.boundary_start()),
            Start::Beginning | Start::Time(_) | Start::Interval(_) => Self::at(None, None),
        })
    }

    /// A start with no window.
    const fn at(position: Option<Seq>, start_after: Option<Seq>) -> Self {
        Self {
            position,
            start_after,
            window: None,
            latest: None,
        }
    }

    /// The start of a `LatestN(latest)` query: one below the first of the
    /// window's events, read from and reported, or `highest` when none is
    /// selected (founder decision 94). Go: `cursorBeforeLatestN`, and the
    /// cut of `QueryEvents`.
    fn latest<X>(
        selection: &Selection,
        latest: NonZeroU32,
        highest: Option<Seq>,
        now: OffsetDateTime,
        newest_first: impl IntoIterator<Item = Result<E, X>>,
    ) -> Result<Self, X> {
        let wanted = usize::try_from(latest.get()).unwrap_or(usize::MAX);
        let mut older = newest_first.into_iter();
        let mut ends: Vec<WindowEnd> = Vec::new();
        let mut events: Vec<E> = Vec::new();
        while ends.len() < wanted {
            let Some(event) = older.next() else {
                break;
            };
            let event = event?;
            if !selection.accepts(event.as_ref(), now) {
                continue;
            }
            ends.push(end(event.as_ref()));
            if selection.historical {
                events.push(event);
            }
        }
        let start = ends
            .last()
            .map_or(highest, |first| Seq::try_from(first.seq.get() - 1).ok());
        ends.reverse();
        events.reverse();
        if let Some(limit) = selection.limit {
            let limit = usize::try_from(limit.get()).unwrap_or(usize::MAX);
            ends.truncate(limit);
            events.truncate(limit);
        }
        Ok(Self {
            position: start,
            start_after: start,
            window: Some(window_of(&ends)),
            latest: selection.historical.then_some(events),
        })
    }

    /// Where a live stream reads from: the sequence after which it looks
    /// for its first event, `None` to look from the first stored event.
    /// For `Now` and `LatestN`, the start it reports
    /// ([`start_after`](Self::start_after)), so that it delivers no event
    /// at or below it, even one that had expired when the stream opened
    /// and is visible again because the clock went back; otherwise `None`:
    /// an `AfterSeq` or `LatestOfSchemaType` stream reads from the first
    /// event, and its selection refuses every event up to its start.
    #[must_use]
    pub const fn position(&self) -> Option<Seq> {
        self.position
    }

    /// The start a stream reports, as [`QueryStart::start_after`] gives
    /// it: for `Now`, the highest sequence assigned; for `AfterSeq(s)`,
    /// `s`; for `LatestN(n)`, one below the first of the last `n` selected
    /// (`None` when that is sequence 1), or the highest sequence assigned
    /// when none is selected (founder decision 94; Go's
    /// `cursorBeforeLatestN` gives the stored event before the first, and
    /// 0 when `n` or fewer are selected); for `LatestOfSchemaType`, one
    /// below the boundary of a read with one filter whose schema types are
    /// empty or hold the type, `None` when it has none or for any other
    /// read (founder decision 92); for any other start, `None`.
    ///
    /// [`QueryStart::start_after`]: crate::QueryStart::start_after
    #[must_use]
    pub const fn start_after(&self) -> Option<Seq> {
        self.start_after
    }

    /// For a `LatestN(n)` start, the window of the last `n` selected
    /// events, then of the oldest `limit` of them when the query has a
    /// limit; `None` for any other start.
    #[must_use]
    pub const fn window(&self) -> Option<StartWindow> {
        self.window
    }

    /// For a historical `LatestN(n)` query, the events of
    /// [`window`](Self::window): the last `n` selected, then the oldest
    /// `limit` of them, in ascending sequence order; what the historical
    /// read returns. `None` for a live query, which keeps no event, only
    /// the sequence and creation time of each event in the window, and
    /// for any other start.
    #[must_use]
    pub fn into_latest(self) -> Option<Vec<E>> {
        self.latest
    }
}

/// The window of `ends`, the ends of the window's events in sequence
/// order.
fn window_of(ends: &[WindowEnd]) -> StartWindow {
    match (ends.first(), ends.last()) {
        (Some(first), Some(last)) => StartWindow::Events {
            count: NonZeroU32::try_from(u32::try_from(ends.len()).unwrap_or(u32::MAX))
                .unwrap_or(NonZeroU32::MIN),
            first: *first,
            last: *last,
        },
        _ => StartWindow::Empty,
    }
}

/// The first or last of a window: the event's sequence and creation time.
const fn end(metadata: &EventMetadata) -> WindowEnd {
    WindowEnd {
        seq: metadata.seq,
        created: metadata.created,
    }
}
