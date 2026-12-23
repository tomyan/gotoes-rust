//! The window of a `LatestN` query (founder decision 90): the events its
//! stream delivers from the set selected when the query is made. Go has
//! none (`GO-FINDINGS.md` 31).

use std::num::NonZeroU32;

use gotoes::{Event, QueryOptions, Start, StartWindow, WindowEnd};
use time::OffsetDateTime;

use crate::selection::Selection;
use crate::store::State;

/// The window of `events`, the events a stream will deliver from its
/// selected set, in sequence order.
pub(crate) fn window_of<'a>(events: impl IntoIterator<Item = &'a Event>) -> StartWindow {
    let mut events = events.into_iter();
    let Some(first) = events.next() else {
        return StartWindow::Empty;
    };
    let (count, last) = events.fold((NonZeroU32::MIN, first), |(count, _), event| {
        (count.saturating_add(1), event)
    });
    StartWindow::Events {
        count,
        first: end(first),
        last: end(last),
    }
}

/// The first or last of a window: `event`'s sequence and creation time.
fn end(event: &Event) -> WindowEnd {
    WindowEnd {
        seq: event.metadata.seq,
        created: event.metadata.created,
    }
}

/// The events a stream of `start` delivers from `selected`, in sequence
/// order: for `LatestN(n)`, the latest `n`; for any other start, all of
/// them.
pub(crate) fn latest<'a>(
    selected: Vec<&'a Event>,
    start: &Start,
) -> impl Iterator<Item = &'a Event> {
    let keep = match start {
        Start::LatestN(latest) => usize::try_from(latest.get()).unwrap_or(usize::MAX),
        _ => usize::MAX,
    };
    let skip = selected.len().saturating_sub(keep);
    selected.into_iter().skip(skip)
}

/// What a query of `options` delivers from `selected`: [`latest`], then
/// the oldest `limit` of them (founder decision 90).
pub(crate) fn delivered<'a>(
    selected: Vec<&'a Event>,
    options: &QueryOptions,
) -> impl Iterator<Item = &'a Event> {
    let limit = options.limit.map_or(usize::MAX, |limit| {
        usize::try_from(limit.get()).unwrap_or(usize::MAX)
    });
    latest(selected, &options.start).take(limit)
}

/// The window of a live `LatestN` query of `selection` over `state` at
/// `now`: what it delivers of the events selected; `None` for any other
/// start.
pub(crate) fn live_window(
    state: &State,
    selection: &Selection,
    options: &QueryOptions,
    now: OffsetDateTime,
) -> Option<StartWindow> {
    if !matches!(options.start, Start::LatestN(_)) {
        return None;
    }
    let selected: Vec<&Event> = selection.select(&state.events, now).collect();
    Some(window_of(delivered(selected, options)))
}
