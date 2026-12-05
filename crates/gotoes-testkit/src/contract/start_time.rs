//! The time cases of the start-selector contract. Go: `runTimeStartContract`
//! (`internal/testutil/start_position_contract.go`), on a clock the case
//! moves where Go sleeps.

use std::time::Duration;

use gotoes::{EventStore, Seq, Start};
use time::{OffsetDateTime, UtcOffset};

use super::start_position::{from, live};
use super::support::{START_DEADLINE, append, named, next_ids, open, read_ids, same_ids, tail};
use crate::{ManualClock, StoreFactory};

/// How far a case moves the clock between two appends, where Go sleeps
/// 2 ms, so that the two are created at different times.
const BETWEEN_APPENDS: Duration = Duration::from_millis(2);

/// The interval cases' window and how far they move the clock to put an
/// event outside it: Go's `intervalCaseWindow` and `intervalCaseSleep`.
const INTERVAL_WINDOW: Duration = Duration::from_millis(100);
const INTERVAL_WAIT: Duration = Duration::from_millis(150);

/// The offsets the time cases write their boundary at: Go's +09:00 and
/// -07:00.
const EAST_OF_UTC: i8 = 9;
const WEST_OF_UTC: i8 = -7;

pub(crate) async fn time_cases<F: StoreFactory>(factory: &F) {
    from_a_time(factory).await;
    live_from_a_time(factory).await;
    within_an_interval(factory).await;
    live_within_an_interval(factory).await;
}

/// A store with an event `earlier`, then, 2 ms later on its clock, an
/// event `boundary`, whose creation time is returned at `offset`.
async fn earlier_and_boundary<F: StoreFactory>(
    factory: &F,
    offset: UtcOffset,
) -> (F::Store, OffsetDateTime) {
    let clock = ManualClock::default();
    let store = factory.store(clock.clone()).await;
    append(&store, tail("earlier")).await;
    clock.advance(BETWEEN_APPENDS);
    let boundary = append(&store, tail("boundary")).await;
    let created = created(&store, boundary).await;
    (store, created.to_offset(offset))
}

async fn created<S: EventStore>(store: &S, seq: Seq) -> OffsetDateTime {
    match store.event_by_seq(seq).await {
        Ok(event) => event.metadata.created,
        Err(error) => panic!("reading the event at {seq}: {error}"),
    }
}

fn offset(hours: i8) -> UtcOffset {
    UtcOffset::from_hms(hours, 0, 0).expect("an offset")
}

pub(super) async fn from_a_time<F: StoreFactory>(factory: &F) {
    let name = "Given events around a time boundary when queried FromTime then the boundary is inclusive and earlier events are excluded";
    named(name, async {
        let (store, boundary) = earlier_and_boundary(factory, offset(EAST_OF_UTC)).await;
        append(&store, tail("later")).await;

        let read = read_ids(&store, Vec::new(), from(Start::Time(boundary))).await;

        same_ids(&read, &["boundary", "later"], "the events read");
    })
    .await;
}

pub(super) async fn live_from_a_time<F: StoreFactory>(factory: &F) {
    let name = "Given a time boundary when a live query catches up then it hands off from matching history to later events";
    named(name, async {
        let (store, boundary) = earlier_and_boundary(factory, offset(WEST_OF_UTC)).await;
        let mut events = open(&store, Vec::new(), live(Start::Time(boundary))).await;

        same_ids(
            &next_ids::<F::Store>(&mut events, 1, START_DEADLINE).await,
            &["boundary"],
            "the event read from history",
        );
        append(&store, tail("live")).await;
        same_ids(
            &next_ids::<F::Store>(&mut events, 1, START_DEADLINE).await,
            &["live"],
            "the event read live",
        );
    })
    .await;
}

pub(super) async fn within_an_interval<F: StoreFactory>(factory: &F) {
    let name = "Given events outside and inside an interval when queried FromInterval then only the current window is returned";
    named(name, async {
        let clock = ManualClock::default();
        let store = factory.store(clock.clone()).await;
        append(&store, tail("outside")).await;
        clock.advance(INTERVAL_WAIT);
        append(&store, tail("inside")).await;

        let read = read_ids(&store, Vec::new(), from(Start::Interval(INTERVAL_WINDOW))).await;

        same_ids(&read, &["inside"], "the events read");
    })
    .await;
}

pub(super) async fn live_within_an_interval<F: StoreFactory>(factory: &F) {
    let name = "Given an event in the interval when reading a live stream later then the query-start cut-off does not slide";
    named(name, async {
        let clock = ManualClock::default();
        let store = factory.store(clock.clone()).await;
        append(&store, tail("in-window-at-query-start")).await;
        let mut events = open(&store, Vec::new(), live(Start::Interval(INTERVAL_WINDOW))).await;
        clock.advance(INTERVAL_WAIT);

        let first = next_ids::<F::Store>(&mut events, 1, START_DEADLINE).await;
        same_ids(
            &first,
            &["in-window-at-query-start"],
            "the event in the window at the query's start",
        );
        append(&store, tail("live-after-cut-off")).await;
        same_ids(
            &next_ids::<F::Store>(&mut events, 1, START_DEADLINE).await,
            &["live-after-cut-off"],
            "the event read live",
        );
    })
    .await;
}
