//! Where a live stream starts reading, and the start it reports. Go:
//! `liveStartCursor`, `cursorBeforeLatestN`, and the cursors of
//! `createFromNowLiveStream` and `createLatestSchemaLiveStream`
//! (`memorystore/store.go`, `from_now.go`, `latest_schema.go`).

use gotoes::{Event, Seq, Start};
use time::OffsetDateTime;

use crate::selection::Selection;
use crate::store::State;

/// Where a live stream starts: the sequence before its first event. Go:
/// `liveStartCursor`, and the cursors of `createFromNowLiveStream` and
/// `createLatestSchemaLiveStream`. An `AfterSeq` start reads from the
/// first event, whose selection refuses every event up to the sequence.
pub(super) fn start_position(
    state: &State,
    selection: &Selection,
    start: &Start,
    now: OffsetDateTime,
) -> Option<Seq> {
    match start {
        Start::Now => state.highest,
        Start::LatestN(latest) => {
            let selected: Vec<&Event> = selection.select(&state.events, now).collect();
            let latest = usize::try_from(latest.get()).unwrap_or(usize::MAX);
            let first = selected.len().checked_sub(latest)?;
            let first = selected.get(first)?.metadata.seq;
            Seq::try_from(first.get() - 1).ok()
        }
        _ => None,
    }
}

/// The start a live stream reports, and a historical read too: Go's
/// cursor. For `AfterSeq`, its
/// sequence; for `LatestN(n)`, Go's `cursorBeforeLatestN`: the sequence
/// of the stored event just before the first of the last `n` selected,
/// `None` when `n` or fewer are selected or that first is the first
/// stored; for any other start, `position`.
pub(crate) fn reported_start(
    state: &State,
    selection: &Selection,
    start: &Start,
    now: OffsetDateTime,
    position: Option<Seq>,
) -> Option<Seq> {
    match start {
        Start::AfterSeq(seq) => Some(*seq),
        Start::LatestN(latest) => {
            let selected: Vec<usize> = state
                .events
                .iter()
                .enumerate()
                .filter(|(_, event)| selection.accepts(event, now))
                .map(|(index, _)| index)
                .collect();
            let latest = usize::try_from(latest.get()).unwrap_or(usize::MAX);
            let first = match selected.len().checked_sub(latest) {
                Some(first) if first > 0 => selected.get(first)?,
                _ => return None,
            };
            Some(state.events.get(first.checked_sub(1)?)?.metadata.seq)
        }
        _ => position,
    }
}
