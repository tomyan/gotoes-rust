//! The start a query's stream reports (`gotoes::QueryStart`, founder decision
//! 77): Go's cursor, which Go's memory store keeps to itself
//! (`liveStartCursor`, `cursorBeforeLatestN`, `createFromNowLiveStream`,
//! `createLatestSchemaLiveStream`). No Go test reads it; each case below
//! is new, and the comment above it says so.
//! The cases that are the same on every store (`Now` on an empty store,
//! `AfterSeq`, the starts that report no start, a store not started, a
//! historical read) are the kit's `assert_query_start`, which this store's
//! run of `assert_all_stores` runs (slice T21).

use gotoes::{Delivery, EventParams, EventStore, Filter, QueryOptions, QueryStart, Seq, Start};
use gotoes_testkit::ready_now;

use crate::fixture_tests::Store;
use crate::fixture_tests::{live_from, next_ids, quote_received, started};
use crate::{Error, QueryStream};

fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence")
}

/// Appends quotes from `carrier` with the ids `ids`, each on the
/// delivery named for the carrier.
fn append(store: &Store, carrier: &str, ids: &[&str]) {
    for id in ids {
        let params = EventParams::new("delivery", carrier, quote_received(carrier, "12.50"))
            .with_namespace("quotes")
            .with_id(*id);
        ready_now(store.add_event(params)).expect("appended");
    }
}

/// The start `stream` reports, which the store gives the first time the
/// future is polled.
fn start_of(stream: &mut QueryStream) -> Result<Option<Seq>, Error> {
    ready_now(stream.start_after())
}

/// A filter of the quotes from `carrier`.
fn carrier(carrier: &str) -> Filter {
    Filter::default().with_aggregate_ids([carrier])
}

// New: a stream from now starts after the highest sequence, and still says so once it has delivered.
#[tokio::test]
async fn given_a_stream_from_now_then_it_reports_the_highest_sequence_before_and_after_delivering()
{
    let store = started();
    append(&store, "acme", &["first", "second", "third"]);
    let mut stream = live_from(&store, Vec::new(), Start::Now);
    assert_eq!(start_of(&mut stream), Ok(Some(seq(3))));

    append(&store, "acme", &["fourth"]);
    assert_eq!(next_ids(&mut stream, 1).await, ["fourth"]);

    assert_eq!(start_of(&mut stream), Ok(Some(seq(3))));
}

// New: the start is the store's highest sequence, not the newest event the filters match.
#[tokio::test]
async fn given_a_stream_from_now_whose_filter_matches_older_events_then_it_reports_the_store_highest()
 {
    let store = started();
    append(&store, "acme", &["first"]);
    append(&store, "parcel_co", &["second"]);
    let mut stream = live_from(&store, vec![carrier("acme")], Start::Now);
    assert_eq!(start_of(&mut stream), Ok(Some(seq(2))));
}

// Changed (founder decision 94): a stream of the latest n reports one below the first of them,
// in place of Go's cursorBeforeLatestN; none when that is below the first sequence; and the
// highest sequence, as `Now` does, when none are selected.
#[tokio::test]
async fn given_a_stream_of_the_latest_n_then_it_reports_one_below_the_first_of_them() {
    let store = started();
    append(&store, "acme", &["first"]);
    append(&store, "parcel_co", &["second"]);
    append(&store, "acme", &["third", "fourth"]);
    let cases = [
        (Vec::new(), 1, Some(seq(3))),
        (Vec::new(), 3, Some(seq(1))),
        (Vec::new(), 4, None),
        (Vec::new(), 5, None),
        (vec![carrier("acme")], 2, Some(seq(2))),
        (vec![carrier("acme")], 3, None),
        (vec![carrier("parcel_co")], 1, Some(seq(1))),
        (vec![carrier("acme")], 4, None),
        (vec![carrier("dpd")], 1, Some(seq(4))),
    ];
    for (filters, latest, want) in cases {
        let start = Start::LatestN(latest.try_into().expect("not zero"));
        let mut stream = live_from(&store, filters, start);
        assert_eq!(start_of(&mut stream), Ok(want), "latest {latest}");
    }
}

// Changed (founder decision 94): after an erasure leaves a gap below the first of the latest n,
// the start is still one below the first, in place of Go's stored event before it.
#[tokio::test]
async fn given_a_gap_left_by_an_erasure_then_a_stream_of_the_latest_n_reports_one_below_the_first()
{
    let store = started();
    append(&store, "acme", &["first"]);
    append(&store, "parcel_co", &["erased"]);
    append(&store, "acme", &["third"]);
    let scope =
        gotoes::EraseScope::new("default", "quotes", "delivery", "parcel_co").expect("a scope");
    let erased = ready_now(gotoes::EraserStore::erase_aggregate_events(&store, &scope));
    assert_eq!(erased, Ok(1));
    let mut stream = live_from(&store, Vec::new(), Start::LatestN(1.try_into().expect("1")));
    assert_eq!(start_of(&mut stream), Ok(Some(seq(2))));
}

// New: a closed stream gives StreamClosed, as its polls do.
#[tokio::test]
async fn given_a_closed_store_then_the_stream_gives_stream_closed() {
    let store = started();
    append(&store, "acme", &["first"]);
    let mut stream = live_from(&store, Vec::new(), Start::Now);
    store.close();
    assert_eq!(start_of(&mut stream), Err(Error::StreamClosed));
}

// New (slice Q2): a historical read reports its start by the live read's
// rule, Go's cursor, also once it has ended; a historical `Now` reports
// the highest sequence assigned, though it yields nothing.
#[tokio::test]
async fn given_a_historical_read_then_it_reports_the_live_reads_start() {
    let store = started();
    append(&store, "acme", &["a1"]);
    append(&store, "zippy", &["z1"]);
    append(&store, "acme", &["a2", "a3"]);
    let historical = |start: Start| {
        QueryOptions::default()
            .with_delivery(Delivery::Historical(gotoes::HistoricalRead::default()))
            .with_start(start)
    };
    let latest = Start::LatestN(std::num::NonZeroU32::new(2).expect("not 0"));
    let mut stream = ready_now(store.query_events(vec![carrier("acme")], historical(latest)));
    assert_eq!(start_of(&mut stream), Ok(Some(seq(2))), "Go's cursor");
    assert_eq!(next_ids(&mut stream, 2).await, ["a2", "a3"]);
    assert_eq!(start_of(&mut stream), Ok(Some(seq(2))), "once ended");
    let mut stream = ready_now(store.query_events(Vec::new(), historical(Start::Now)));
    assert_eq!(start_of(&mut stream), Ok(Some(seq(4))), "the highest");
    let after = Start::AfterSeq(seq(3));
    let mut stream = ready_now(store.query_events(Vec::new(), historical(after)));
    assert_eq!(start_of(&mut stream), Ok(Some(seq(3))));
    let mut stream = ready_now(store.query_events(Vec::new(), historical(Start::Beginning)));
    assert_eq!(start_of(&mut stream), Ok(None));
}

// New (slice Q2): a snapshot's stream is not a query's, and reports no
// start or window.
#[tokio::test]
async fn given_a_snapshot_then_its_stream_gives_not_supported() {
    let store = started();
    append(&store, "acme", &["first"]);
    let refusals = std::sync::Mutex::new(Vec::new());
    let built = ready_now(gotoes::ConsistentSnapshotStore::append_event_from_snapshot(
        &store,
        Vec::new(),
        |mut stream: QueryStream| {
            let start = start_of(&mut stream).map(|_| ()).map_err(|e| e.to_string());
            let window = ready_now(stream.window())
                .map(|_| ())
                .map_err(|e| e.to_string());
            refusals
                .lock()
                .expect("not poisoned")
                .extend([start, window]);
            let params = EventParams::new("delivery", "acme", quote_received("acme", "1.00"));
            std::future::ready(Ok::<_, Error>(params))
        },
    ));
    assert!(built.is_ok(), "{built:?}");
    let text = "the start of a snapshot's stream is not supported".to_owned();
    assert_eq!(
        refusals.into_inner().expect("not poisoned"),
        [Err(text.clone()), Err(text)]
    );
}

// New (slice SR1, `reviews/SR1/adversary.md` round 1, m22 and m23b): once the newest event is
// erased, a `Now` stream and a `LatestN` stream that selects nothing, live or historical, report
// the highest sequence assigned, not the highest sequence still stored.
#[tokio::test]
async fn given_the_newest_event_erased_then_a_stream_reports_the_highest_sequence_assigned() {
    let store = started();
    append(&store, "acme", &["first"]);
    append(&store, "parcel_co", &["erased"]);
    let scope =
        gotoes::EraseScope::new("default", "quotes", "delivery", "parcel_co").expect("a scope");
    let erased = ready_now(gotoes::EraserStore::erase_aggregate_events(&store, &scope));
    assert_eq!(erased, Ok(1));
    let historical = |start: Start| {
        QueryOptions::default()
            .with_delivery(Delivery::Historical(gotoes::HistoricalRead::default()))
            .with_start(start)
    };
    let none_selected = || Start::LatestN(1.try_into().expect("1"));
    let mut now = live_from(&store, Vec::new(), Start::Now);
    let mut live = live_from(&store, vec![carrier("dpd")], none_selected());
    let mut past = ready_now(store.query_events(vec![carrier("dpd")], historical(none_selected())));
    assert_eq!(start_of(&mut now), Ok(Some(seq(2))), "now");
    assert_eq!(start_of(&mut live), Ok(Some(seq(2))), "live latest");
    assert_eq!(start_of(&mut past), Ok(Some(seq(2))), "historical latest");
}
