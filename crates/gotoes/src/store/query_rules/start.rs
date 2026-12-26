//! Where a query starts, resolved over a store's events, and the window
//! of a `LatestN` query. Go: `liveStartCursor`, `cursorBeforeLatestN`,
//! the cursors of `createFromNowLiveStream` and
//! `createLatestSchemaLiveStream`, and the `LatestN` cut of `QueryEvents`
//! (`memorystore/store.go`, `from_now.go`, `latest_schema.go`). The window
//! is founder decision 90's; Go has none (`GO-FINDINGS.md` 31).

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
    /// descending sequence order, until it has read `n + 1` events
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
            Start::LatestN(latest) => Self::latest(selection, *latest, now, newest_first)?,
            Start::Beginning
            | Start::Time(_)
            | Start::Interval(_)
            | Start::LatestOfSchemaType(_) => Self::at(None, None),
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

    /// The start of a `LatestN(latest)` query. Go: `cursorBeforeLatestN`,
    /// and the cut of `QueryEvents`.
    fn latest<X>(
        selection: &Selection,
        latest: NonZeroU32,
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
        let (position, start_after) = if ends.len() == wanted {
            let first = ends.last().map(|first| first.seq.get() - 1);
            let position = first.and_then(|first| Seq::try_from(first).ok());
            (position, stored_before(older, selection, now)?)
        } else {
            (None, None)
        };
        ends.reverse();
        events.reverse();
        if let Some(limit) = selection.limit {
            let limit = usize::try_from(limit.get()).unwrap_or(usize::MAX);
            ends.truncate(limit);
            events.truncate(limit);
        }
        Ok(Self {
            position,
            start_after,
            window: Some(window_of(&ends)),
            latest: selection.historical.then_some(events),
        })
    }

    /// Where a live stream reads from: the sequence after which it looks
    /// for its first event, `None` to look from the first stored event.
    /// For `Now`, the highest sequence assigned; for `LatestN(n)`, one
    /// below the first of the last `n` selected events when at least `n`
    /// are selected (`None` when that first is sequence 1), and `None`
    /// when fewer are, which delivers the same events; otherwise `None`.
    #[must_use]
    pub const fn position(&self) -> Option<Seq> {
        self.position
    }

    /// The start a stream reports, as [`QueryStart::start_after`] gives
    /// it (Go's cursor): for `Now`, the highest sequence assigned; for
    /// `AfterSeq(s)`, `s`; for `LatestN(n)`, the sequence of the stored
    /// event, selected or not, just before the first of the last `n`
    /// selected, `None` when `n` or fewer are selected (Go's
    /// `cursorBeforeLatestN`); otherwise `None`.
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
    /// read returns. `None` for a live query, which keeps only the
    /// window's ends, and for any other start.
    #[must_use]
    pub fn into_latest(self) -> Option<Vec<E>> {
        self.latest
    }
}

/// The sequence of the next event of `older`, the stored events before
/// the first of the last `n` selected, newest first, when it or an event
/// after it in `older` is selected at `now`; `None` otherwise. Reads up
/// to the first selected event, or the first `Err`, which it returns.
fn stored_before<E: AsRef<EventMetadata>, X>(
    mut older: impl Iterator<Item = Result<E, X>>,
    selection: &Selection,
    now: OffsetDateTime,
) -> Result<Option<Seq>, X> {
    let Some(before) = older.next() else {
        return Ok(None);
    };
    let before = before?;
    let before = before.as_ref();
    if selection.accepts(before, now) {
        return Ok(Some(before.seq));
    }
    for event in older {
        if selection.accepts(event?.as_ref(), now) {
            return Ok(Some(before.seq));
        }
    }
    Ok(None)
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
