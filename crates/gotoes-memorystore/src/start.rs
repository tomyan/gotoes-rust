//! Where a query's stream starts, live or historical: the start it reports
//! and the position a live stream reads on from. Go: `liveStartCursor`,
//! `cursorBeforeLatestN`, and the cursors of `createFromNowLiveStream` and
//! `createLatestSchemaLiveStream` (`memorystore/store.go`, `from_now.go`,
//! `latest_schema.go`).

use gotoes::{Event, Seq, Start};
use time::OffsetDateTime;

use crate::selection::Selection;
use crate::store::State;
use crate::window::latest;

/// The start a stream of `start` reports. For `AfterSeq`, its sequence;
/// for `Now`, the highest sequence assigned; for `LatestN(n)`, one below
/// the first of the last `n` selected, or, when none is selected, the
/// highest sequence assigned, as `Now` reports it (founder decision 94;
/// Go's `cursorBeforeLatestN` gives the stored event before the first, and
/// 0 when `n` or fewer are selected); for `LatestOfSchemaType`, one below
/// the boundary of a read with one filter that does not leave the type out
/// (founder decision 92); for any other start, none.
pub(crate) fn reported_start(
    state: &State,
    selection: &Selection,
    start: &Start,
    now: OffsetDateTime,
) -> Option<Seq> {
    match start {
        Start::AfterSeq(seq) => Some(*seq),
        Start::Now => state.highest,
        Start::LatestN(_) => {
            let selected: Vec<&Event> = selection.select(&state.events, now).collect();
            match latest(selected, start).next() {
                Some(first) => Seq::try_from(first.metadata.seq.get() - 1).ok(),
                None => state.highest,
            }
        }
        Start::LatestOfSchemaType(_) => selection.boundary_start(),
        _ => None,
    }
}

/// Where a live stream of `start` that reports `reported` starts: the
/// sequence before its first event. For `Now` and `LatestN`, `reported`:
/// no event at or below it is delivered. For any other start, none: an
/// `AfterSeq` or `LatestOfSchemaType` stream reads from the first event,
/// and its selection refuses every event up to its start. Go:
/// `liveStartCursor`, and the cursors of `createFromNowLiveStream` and
/// `createLatestSchemaLiveStream`.
pub(crate) const fn start_position(start: &Start, reported: Option<Seq>) -> Option<Seq> {
    match start {
        Start::Now | Start::LatestN(_) => reported,
        _ => None,
    }
}
