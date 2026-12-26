//! Where a query's stream starts (`gotoes::QueryStart`, founder decisions
//! 77 and 91), live and historical: the cases that are the same on every
//! store (founder decision 85; factoring finding 148), with the starts
//! of founder decisions 92 and 94 (`resolved_start`). No Go test reads a
//! stream's start; each case is new.

use std::time::Duration;

use gotoes::{
    Delivery, EventStore, Filter, HistoricalRead, QueryOptions, QueryStart, Seq, Start, StoreError,
    StoreErrorKind,
};
use time::macros::datetime;

use super::support::{DEADLINE, Tail, append, caught_up, named, next_event, tail};
use crate::{LifecycleFactory, ManualClock, seq};

/// Runs the cases of [`QueryStart`]'s contract that are the same on every
/// store, each on a new store from `factory`.
///
/// Each start must be reported within 5 s, the suites' deadline for a
/// read that must deliver: a store's start may wait on its reader.
///
/// # Panics
///
/// When a store breaks a case; the panic names the case.
pub async fn assert_query_start<F: LifecycleFactory>(factory: &F) {
    from_now_on_an_empty_store(factory).await;
    after_a_sequence(factory).await;
    starts_with_no_sequence(factory).await;
    not_started(factory).await;
    historical(factory).await;
    super::resolved_start::resolved_start(factory).await;
}

/// A live query with `start`.
fn live(start: Start) -> QueryOptions {
    QueryOptions::default()
        .with_delivery(Delivery::Live)
        .with_start(start)
}

/// The start `stream` reports, which must come within [`DEADLINE`].
async fn start_of<St: QueryStart>(stream: &mut St) -> Result<Option<Seq>, St::Error> {
    tokio::time::timeout(DEADLINE, stream.start_after())
        .await
        .unwrap_or_else(|_| panic!("no start reported within {DEADLINE:?}"))
}

/// A new store from `factory` holding two events, sequences 1 and 2,
/// whose reader has caught up with both: a start that reports no
/// sequence must not report the reader's position.
async fn with_two<F: LifecycleFactory>(factory: &F) -> F::Store {
    let store = factory.store(ManualClock::default()).await;
    for id in ["first", "second"] {
        append(&store, tail(id)).await;
    }
    caught_up(factory, &store).await;
    store
}

// New: a live stream from now on an empty store starts before the first
// sequence, and delivers an event appended after it opened. Whether it
// still reports no start once it has delivered is each store's to test:
// a stream read through `Pin` cannot be asked for its start here unless
// its type is `Unpin`, which `EventStore` does not require.
pub(super) async fn from_now_on_an_empty_store<F: LifecycleFactory>(factory: &F) {
    named("from now on an empty store reports no start", async {
        let store = factory.store(ManualClock::default()).await;
        let mut stream = store.query_events(Vec::new(), live(Start::Now)).await;
        match start_of(&mut stream).await {
            Ok(start) => assert_eq!(start, None, "the start"),
            Err(error) => panic!("{error}"),
        }
        let appended = append(&store, tail("first")).await;
        let mut stream = Box::pin(stream);
        let delivered = next_event::<F::Store>(&mut stream, DEADLINE).await;
        assert_eq!(delivered.metadata.seq, appended, "the event delivered");
    })
    .await;
}

// New: a live stream after a sequence starts after it, whether or not the
// store has reached it.
pub(super) async fn after_a_sequence<F: LifecycleFactory>(factory: &F) {
    named("after a sequence reports that sequence", async {
        let store = with_two(factory).await;
        for after in [1, 2, 5] {
            let options = live(Start::AfterSeq(seq(after)));
            let mut stream = store.query_events(Vec::new(), options).await;
            match start_of(&mut stream).await {
                Ok(start) => assert_eq!(start, Some(seq(after)), "after {after}"),
                Err(error) => panic!("after {after}: {error}"),
            }
        }
    })
    .await;
}

// New: the starts that select by time, and the first event, start before
// the first sequence. A start by schema type reports one when one filter
// keeps the type (founder decision 92), and none otherwise: two filters
// here.
pub(super) async fn starts_with_no_sequence<F: LifecycleFactory>(factory: &F) {
    named(
        "a start by time, by schema type or from the first event reports no start",
        async {
            let store = with_two(factory).await;
            let starts = [
                Start::Beginning,
                Start::Time(datetime!(2000-01-01 0:00 UTC)),
                Start::Interval(Duration::from_mins(1)),
                Start::LatestOfSchemaType(<Tail as gotoes::Payload>::SCHEMA_TYPE.to_owned()),
            ];
            let two = vec![
                Filter::default().with_owners(gotoes::Owners::Only(vec!["scope-a".to_owned()])),
                Filter::default().with_namespace("domain"),
            ];
            for start in starts {
                let filters = if matches!(start, Start::LatestOfSchemaType(_)) {
                    two.clone()
                } else {
                    Vec::new()
                };
                let mut stream = store.query_events(filters, live(start.clone())).await;
                match start_of(&mut stream).await {
                    Ok(reported) => assert_eq!(reported, None, "{start:?}"),
                    Err(error) => panic!("{start:?}: {error}"),
                }
            }
        },
    )
    .await;
}

// New: a live stream on a store not started reports the store's refusal,
// which is also the first item of a stream opened the same way.
pub(super) async fn not_started<F: LifecycleFactory>(factory: &F) {
    named("a store not started gives its refusal", async {
        let store = factory.unstarted(ManualClock::default()).await;
        let mut stream = store.query_events(Vec::new(), live(Start::Now)).await;
        let Err(reported) = start_of(&mut stream).await else {
            panic!("a start reported on a store not started")
        };
        assert_eq!(
            reported.kind(),
            StoreErrorKind::StoreNotStarted,
            "{reported}"
        );
        let mut again = Box::pin(store.query_events(Vec::new(), live(Start::Now)).await);
        let first = crate::next_within(&mut again, DEADLINE).await;
        let Some(Err(polled)) = first else {
            panic!("the first item of a refused stream is not an error")
        };
        assert_eq!(polled.kind(), reported.kind(), "{polled}");
        assert_eq!(
            polled.to_string(),
            reported.to_string(),
            "the refusal's text"
        );
    })
    .await;
}

// New: a historical stream reports its start too (founder decision 90:
// the start line of `PROTOCOL.md` section 6), by the rule of a live
// stream of the same store, and still delivers its event after being
// asked. `LatestN(1)` over two events at sequences 1 and 2 starts after 1,
// one below the first of the latest one (founder decision 94).
pub(super) async fn historical<F: LifecycleFactory>(factory: &F) {
    named("a historical stream reports its start", async {
        let store = with_two(factory).await;
        let latest = Start::LatestN(std::num::NonZeroU32::MIN);
        let options = QueryOptions::default()
            .with_delivery(Delivery::Historical(HistoricalRead::default()))
            .with_start(latest);
        let mut stream = store.query_events(Vec::new(), options).await;
        let reported = start_of(&mut stream).await;
        assert_eq!(
            reported.map_err(|error| error.to_string()),
            Ok(Some(seq(1))),
            "the start of the latest one of two"
        );
        let mut stream = Box::pin(stream);
        assert_eq!(
            next_event::<F::Store>(&mut stream, DEADLINE)
                .await
                .metadata
                .seq,
            seq(2)
        );
    })
    .await;
}
