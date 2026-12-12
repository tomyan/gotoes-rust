//! The start a live stream reports (`gotoes::LiveStart`, founder decision
//! 77): Go's cursor, which Go's memory store keeps to itself
//! (`liveStartCursor`, `cursorBeforeLatestN`, `createFromNowLiveStream`,
//! `createLatestSchemaLiveStream`). No Go test reads it; each case below
//! is new, and the comment above it says so.

use gotoes::{
    Delivery, EventParams, EventStore, Filter, LiveStart, QueryOptions, Seq, Start, StoreError,
    StoreErrorKind,
};
use time::macros::datetime;

use crate::fixture_tests::{Now, live_from, next_ids, quote_received, started};
use crate::{Error, MemoryStore, QueryStream};

fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence")
}

/// Appends quotes from `carrier` with the ids `ids`, each on the
/// delivery named for the carrier.
fn append(store: &MemoryStore, carrier: &str, ids: &[&str]) {
    for id in ids {
        let params = EventParams::new("delivery", carrier, quote_received(carrier, "12.50"))
            .with_namespace("quotes")
            .with_id(*id);
        store.add_event(params).now().expect("appended");
    }
}

/// The start `stream` reports, which the store gives the first time the
/// future is polled.
fn start_of(stream: &mut QueryStream) -> Result<Option<Seq>, Error> {
    stream.start_after().now()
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

// New: a stream from now on an empty store starts before the first sequence.
#[tokio::test]
async fn given_an_empty_store_then_a_stream_from_now_reports_no_start() {
    let store = started();
    let mut stream = live_from(&store, Vec::new(), Start::Now);
    assert_eq!(start_of(&mut stream), Ok(None));
}

// New: a stream after a sequence starts after it, whether or not the store has reached it.
#[tokio::test]
async fn given_a_stream_after_a_sequence_then_it_reports_that_sequence() {
    let store = started();
    append(&store, "acme", &["first", "second"]);
    for after in [1, 2, 5] {
        let mut stream = live_from(&store, Vec::new(), Start::AfterSeq(seq(after)));
        assert_eq!(start_of(&mut stream), Ok(Some(seq(after))), "after {after}");
    }
}

// New: a stream of the latest n reports Go's cursorBeforeLatestN: the stored event before the
// first of them, unfiltered, and none when n or fewer are selected.
#[tokio::test]
async fn given_a_stream_of_the_latest_n_then_it_reports_the_stored_event_before_the_first_of_them()
{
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
        (vec![carrier("parcel_co")], 1, None),
        (vec![carrier("acme")], 4, None),
    ];
    for (filters, latest, want) in cases {
        let start = Start::LatestN(latest.try_into().expect("not zero"));
        let mut stream = live_from(&store, filters, start);
        assert_eq!(start_of(&mut stream), Ok(want), "latest {latest}");
    }
}

// New: after an erasure leaves a gap below the first of the latest n, the start is the stored
// event before it, as Go's cursorBeforeLatestN, not one below the first.
#[tokio::test]
async fn given_a_gap_left_by_an_erasure_then_a_stream_of_the_latest_n_reports_the_stored_event_before_them()
 {
    let store = started();
    append(&store, "acme", &["first"]);
    append(&store, "parcel_co", &["erased"]);
    append(&store, "acme", &["third"]);
    let scope =
        gotoes::EraseScope::new("default", "quotes", "delivery", "parcel_co").expect("a scope");
    let erased = gotoes::EraserStore::erase_aggregate_events(&store, &scope).now();
    assert_eq!(erased, Ok(1));
    let mut stream = live_from(&store, Vec::new(), Start::LatestN(1.try_into().expect("1")));
    assert_eq!(start_of(&mut stream), Ok(Some(seq(1))));
}

// New: the starts that select by time or schema type, and the first event, start before the first sequence.
#[tokio::test]
async fn given_a_start_by_time_by_schema_type_or_from_the_first_event_then_it_reports_no_start() {
    let store = started();
    append(&store, "acme", &["first", "second"]);
    let starts = [
        Start::Beginning,
        Start::Time(datetime!(2000-01-01 0:00 UTC)),
        Start::Interval(std::time::Duration::from_mins(1)),
        Start::LatestOfSchemaType("quote_received_v1".to_owned()),
    ];
    for start in starts {
        let mut stream = live_from(&store, Vec::new(), start.clone());
        assert_eq!(start_of(&mut stream), Ok(None), "{start:?}");
    }
}

// New: a refused live query gives its refusal.
#[tokio::test]
async fn given_a_store_not_started_then_the_stream_gives_its_refusal() {
    let store = MemoryStore::new();
    let mut stream = live_from(&store, Vec::new(), Start::Now);
    assert_eq!(start_of(&mut stream), Err(Error::StoreNotStarted));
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

// New: a historical read has no live start.
#[tokio::test]
async fn given_a_historical_read_then_it_gives_not_supported() {
    let store = started();
    append(&store, "acme", &["first"]);
    let options = QueryOptions::default()
        .with_delivery(Delivery::Historical(gotoes::HistoricalRead::default()));
    let mut stream = store.query_events(Vec::new(), options).now();
    let refused = start_of(&mut stream).expect_err("not live");
    assert_eq!(refused.kind(), StoreErrorKind::NotSupported);
    assert_eq!(
        refused.to_string(),
        "the start of a stream that is not live is not supported"
    );
    assert_eq!(next_ids(&mut stream, 1).await, ["first"]);
    assert!(
        start_of(&mut stream).is_err(),
        "an ended stream is not live"
    );
}
