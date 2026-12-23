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

/// The window of a live `LatestN` query of `selection` over `state` at
/// `now`: its latest `n` selected events, then the oldest `limit` of them;
/// `None` for any other start.
pub(crate) fn live_window(
    state: &State,
    selection: &Selection,
    options: &QueryOptions,
    now: OffsetDateTime,
) -> Option<StartWindow> {
    let Start::LatestN(latest) = options.start else {
        return None;
    };
    let selected: Vec<&Event> = selection.select(&state.events, now).collect();
    let latest = usize::try_from(latest.get()).unwrap_or(usize::MAX);
    let limit = options.limit.map_or(usize::MAX, |limit| {
        usize::try_from(limit.get()).unwrap_or(usize::MAX)
    });
    let skip = selected.len().saturating_sub(latest);
    Some(window_of(selected.into_iter().skip(skip).take(limit)))
}
