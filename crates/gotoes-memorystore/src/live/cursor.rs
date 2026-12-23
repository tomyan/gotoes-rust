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

/// The start a live stream reports, and a historical read too. For
/// `AfterSeq`, its sequence; for `LatestN(n)`, one below the first of the
/// last `n` selected, or, when none is selected, the highest sequence
/// assigned, as `Now` reports it (founder decision 94; Go's
/// `cursorBeforeLatestN` gives the stored event before the first, and 0
/// when `n` or fewer are selected); for `LatestOfSchemaType`, one below
/// the boundary of a read with one filter that does not leave the type out
/// (founder decision 92); for any other start, `position`.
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
            let selected: Vec<&Event> = selection.select(&state.events, now).collect();
            let latest = usize::try_from(latest.get()).unwrap_or(usize::MAX);
            let first = selected.len().saturating_sub(latest);
            match selected.get(first) {
                Some(first) => Seq::try_from(first.metadata.seq.get() - 1).ok(),
                None => state.highest,
            }
        }
        Start::LatestOfSchemaType(_) => selection.boundary_start(),
        _ => position,
    }
}
