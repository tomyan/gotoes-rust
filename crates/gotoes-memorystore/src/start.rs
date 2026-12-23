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
    /// The sequence before a live stream's first event: the reported start
    /// for `Now` and `LatestN`, so that no event at or below it is
    /// delivered, even one that had expired when the stream opened and is
    /// visible again because the clock went back (`reviews/R1/cold.md`,
    /// third round); none for any other start: an `AfterSeq` or
    /// `LatestOfSchemaType` stream reads from the first event, and its
    /// selection refuses every event up to its start. For `LatestN` a
    /// departure from Go's `cursorBeforeLatestN`, which gives 0 when `n` or
    /// fewer match and the stored event before the first otherwise, and
    /// which no stream shows but for that clock. Go: `liveStartCursor`,
    /// and the cursors of `createFromNowLiveStream` and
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
    match start {
        Start::AfterSeq(seq) => unread(Some(*seq)),
        Start::Now => read_from(state.highest),
        Start::LatestN(_) => {
            let selected: Vec<&Event> = selection.select(&state.events, now).collect();
            read_from(
                latest(selected, start)
                    .next()
                    .map_or(state.highest, |first| {
                        Seq::try_from(first.metadata.seq.get() - 1).ok()
                    }),
            )
        }
        Start::LatestOfSchemaType(_) => unread(selection.boundary_start()),
        _ => unread(None),
    }
}

/// A start reported at `reported` that a live stream also reads on from.
const fn read_from(reported: Option<Seq>) -> Starts {
    Starts {
        reported,
        position: reported,
    }
}

/// A start reported at `reported` whose live stream reads from the first
/// event.
const fn unread(reported: Option<Seq>) -> Starts {
    Starts {
        reported,
        position: None,
    }
}
