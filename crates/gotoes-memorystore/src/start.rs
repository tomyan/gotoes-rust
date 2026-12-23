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

/// Where a stream of `start` starts: the start it reports, and the
/// position a live stream reads on from.
pub(crate) struct Starts {
    /// The start the stream reports. For `AfterSeq`, its sequence; for
    /// `Now`, the highest sequence assigned; for `LatestN(n)`, one below
    /// the first of the last `n` selected, or, when none is selected, the
    /// highest sequence assigned, as `Now` reports it (founder decision 94;
    /// Go's `cursorBeforeLatestN` gives the stored event before the first,
    /// and 0 when `n` or fewer are selected); for `LatestOfSchemaType`, one
    /// below the boundary of a read with one filter that does not leave the
    /// type out (founder decision 92); for any other start, none.
    pub(crate) reported: Option<Seq>,
    /// The sequence before a live stream's first event, as Go's cursor
    /// gives it: the highest sequence for `Now`; for `LatestN(n)`, one
    /// below the first of the last `n` selected when more than `n` are
    /// selected, and none when `n` or fewer are (Go's
    /// `cursorBeforeLatestN`); none for any other start: an `AfterSeq` or
    /// `LatestOfSchemaType` stream reads from the first event, and its
    /// selection refuses every event up to its start. Go:
    /// `liveStartCursor`, and the cursors of `createFromNowLiveStream` and
    /// `createLatestSchemaLiveStream`.
    pub(crate) position: Option<Seq>,
}

/// Where a stream of `start` over `selection` of `state` at `now` starts.
pub(crate) fn starts(
    state: &State,
    selection: &Selection,
    start: &Start,
    now: OffsetDateTime,
) -> Starts {
    let reported = |reported| Starts {
        reported,
        position: None,
    };
    match start {
        Start::AfterSeq(seq) => reported(Some(*seq)),
        Start::Now => Starts {
            reported: state.highest,
            position: state.highest,
        },
        Start::LatestN(n) => {
            let selected: Vec<&Event> = selection.select(&state.events, now).collect();
            let more = usize::try_from(n.get()).is_ok_and(|n| selected.len() > n);
            let Some(first) = latest(selected, start).next() else {
                return reported(state.highest);
            };
            let below = Seq::try_from(first.metadata.seq.get() - 1).ok();
            Starts {
                reported: below,
                position: below.filter(|_| more),
            }
        }
        Start::LatestOfSchemaType(_) => reported(selection.boundary_start()),
        _ => reported(None),
    }
}
