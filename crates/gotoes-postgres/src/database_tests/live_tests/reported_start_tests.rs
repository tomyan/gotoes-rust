//! The start a query's stream reports (`gotoes::QueryStart`, founder decision
//! 77, 92 and 94): the position Go's `startLive` resolves, which Go keeps
//! to itself (`postgresstore/live_start.go`, `ordered_reader.go`), but for
//! a `LatestOfSchemaType` stream, which reports its boundary start, and an
//! empty `LatestN` window, which reports the bound and reads on from it.
//! No Go test reads it; each case below is new, and the comment above it
//! says so.
//! The cases that are the same on every store (`Now` on an empty store,
//! `AfterSeq`, the starts that report no start, a store not started, a
//! historical read) are the kit's `assert_query_start`, which this store's
//! run of `assert_all_stores` runs (slice T21).

use std::pin::Pin;
use std::task::{Context, Waker};
use std::time::Duration;

use futures_core::Stream;
use gotoes::{EventStore, QueryStart, Seq, Start};

use super::super::proxy_tests::Mode;
use super::super::read_tests::hold;
use super::reconnect_tests::checkpoint_at;
use super::unreachable_tests::Proxied;
use super::{DELIVERY, LiveTable, live, next};
use crate::Error;
use crate::fixture_tests::seq;

/// The start `stream` reports, which must come within [`DELIVERY`].
async fn start_of<T: QueryStart<Error = Error>>(stream: &mut T) -> Result<Option<Seq>, Error> {
    tokio::time::timeout(DELIVERY, stream.start_after())
        .await
        .expect("the start within its deadline")
}

/// The event id of the next item of `stream`, which must be an event within
/// [`DELIVERY`].
async fn id_of<T>(stream: &mut T) -> String
where
    T: Stream<Item = Result<gotoes::StreamEvent, Error>> + Unpin,
{
    next(stream).await.expect("an event").event.metadata.id
}

/// `n` as the count of a `LatestN` start.
fn latest(n: u32) -> Start {
    Start::LatestN(n.try_into().expect("not zero"))
}

// New: a stream from now starts at the reader's watermark when it opened, below a held sequence
// and the newest row, and still says so once it has delivered both.
#[tokio::test]
async fn given_the_reader_held_below_the_newest_row_then_a_stream_from_now_reports_the_watermark() {
    let table = LiveTable::started().await;
    table.append("before").await;
    table.reader_at(1).await;
    let held = hold(&table.table, "held", "delivery-1").await;
    table.append("newest").await;
    let mut stream = table.stream(Vec::new(), Start::Now).await;
    assert_eq!(start_of(&mut stream).await.expect("a start"), Some(seq(1)));

    held.commit().await;
    assert_eq!(id_of(&mut stream).await, "held");
    assert_eq!(id_of(&mut stream).await, "newest");
    assert_eq!(start_of(&mut stream).await.expect("a start"), Some(seq(1)));
}

// New: a stream of the latest n starts one below the first of the at most n latest at or below
// the bound and the stream's to_seq, as Go's startBeforeLatestN.
#[tokio::test]
async fn given_a_stream_of_the_latest_n_then_it_reports_one_below_the_first_of_them() {
    let table = LiveTable::started().await;
    for id in ["first", "second", "third", "fourth"] {
        table.append(id).await;
    }
    table.reader_at(4).await;
    let cases = [
        (latest(1), None, Some(seq(3))),
        (latest(3), None, Some(seq(1))),
        (latest(4), None, None),
        (latest(9), None, None),
        (latest(1), Some(seq(2)), Some(seq(1))),
        (latest(2), Some(seq(3)), Some(seq(1))),
    ];
    for (start, to_seq, want) in cases {
        let mut options = live(start.clone());
        if let Some(to_seq) = to_seq {
            options = options.with_to_seq(to_seq);
        }
        let mut stream = table.store.query_events(Vec::new(), options).await;
        assert_eq!(
            start_of(&mut stream).await.expect("a start"),
            want,
            "{start:?} to {to_seq:?}"
        );
    }
}

// New: a stream that has delivered events still reports where it started, not where it is.
#[tokio::test]
async fn given_a_stream_that_has_delivered_then_it_still_reports_its_start() {
    let table = LiveTable::started().await;
    for id in ["first", "second", "third", "fourth"] {
        table.append(id).await;
    }
    table.reader_at(4).await;
    let cases: [(Start, Option<Seq>, &[&str]); 2] = [
        (latest(2), Some(seq(2)), &["third", "fourth"]),
        (Start::Beginning, None, &["first", "second"]),
    ];
    for (start, want, delivered) in cases {
        let mut stream = table.stream(Vec::new(), start.clone()).await;
        assert_eq!(start_of(&mut stream).await.expect("a start"), want);
        for id in delivered {
            assert_eq!(id_of(&mut stream).await, *id);
        }
        assert_eq!(
            start_of(&mut stream).await.expect("a start"),
            want,
            "{start:?}"
        );
    }
}

// New: a held sequence lowers the bound of a stream of the latest n: the latest at or below it.
#[tokio::test]
async fn given_the_reader_held_below_the_newest_row_then_a_stream_of_the_latest_n_counts_back_from_the_watermark()
 {
    let table = LiveTable::started().await;
    table.append("first").await;
    table.append("second").await;
    table.reader_at(2).await;
    let held = hold(&table.table, "held", "delivery-1").await;
    table.append("newest").await;
    let mut stream = table.stream(Vec::new(), latest(1)).await;
    assert_eq!(start_of(&mut stream).await.expect("a start"), Some(seq(1)));
    held.commit().await;
}

// New: a stream refused at its open gives its refusal; a stream the store closes gives
// StreamClosed, as its polls do.
#[tokio::test]
async fn given_a_store_not_started_or_closed_then_the_stream_gives_the_error_its_poll_gives() {
    let table = LiveTable::new().await;
    let mut refused = table.stream(Vec::new(), Start::Now).await;
    assert!(matches!(
        start_of(&mut refused).await,
        Err(Error::StoreNotStarted)
    ));

    super::start(&table.store).await.expect("the store starts");
    table.append("first").await;
    table.reader_at(1).await;
    let starts = [latest(1), Start::Now, Start::AfterSeq(seq(1))];
    let mut open = Vec::new();
    for start in starts {
        let mut stream = table.stream(Vec::new(), start).await;
        start_of(&mut stream).await.expect("a start while open");
        open.push(stream);
    }
    let mut unasked = table.stream(Vec::new(), Start::Now).await;
    table.store.close().await;
    for stream in open.iter_mut().chain([&mut unasked]) {
        let closed = start_of(stream).await;
        assert!(matches!(closed, Err(Error::StreamClosed)), "{closed:?}");
    }
    let mut after = table.stream(Vec::new(), Start::Now).await;
    assert!(matches!(
        start_of(&mut after).await,
        Err(Error::StoreClosed)
    ));
}

// New: a read in progress when the start is asked for is finished first, and its event kept for
// the next poll.
#[tokio::test]
async fn given_a_read_in_progress_then_the_start_finishes_it_and_its_event_is_the_next_item() {
    let table = LiveTable::started().await;
    table.append("first").await;
    table.reader_at(1).await;
    let mut stream = table.stream(Vec::new(), Start::Now).await;
    let polled = Pin::new(&mut stream).poll_next(&mut Context::from_waker(Waker::noop()));
    assert!(polled.is_pending(), "no event above the start yet");
    table.append("second").await;
    table.reader_at(2).await;

    assert_eq!(start_of(&mut stream).await.expect("a start"), Some(seq(1)));
    assert_eq!(id_of(&mut stream).await, "second");
    table.append("third").await;
    assert_eq!(id_of(&mut stream).await, "third");
}

// New: on a reader not ready, a stream from now or after a sequence reports its start at once,
// fixed at the open (from now: the persisted watermark the store's cache holds while the endpoint
// is down, none here, as Go's cached 0); a stream of the latest n waits for the reader, and a wait
// dropped loses nothing.
#[tokio::test]
async fn given_a_reader_not_ready_then_now_and_after_seq_report_at_once_and_latest_n_waits() {
    let table = LiveTable::new().await;
    table.append("e1").await;
    table.append("e2").await;
    checkpoint_at(&table, 2).await;
    let proxied = Proxied::started_on(table, Mode::Refuse).await;
    let store = &proxied.store;
    let mut now = store.query_events(Vec::new(), live(Start::Now)).await;
    assert_eq!(start_of(&mut now).await.expect("a start"), None);
    let mut after = store
        .query_events(Vec::new(), live(Start::AfterSeq(seq(7))))
        .await;
    assert_eq!(start_of(&mut after).await.expect("a start"), Some(seq(7)));

    let mut latest_one = store.query_events(Vec::new(), live(latest(1))).await;
    let waited = tokio::time::timeout(Duration::from_millis(200), latest_one.start_after()).await;
    assert!(waited.is_err(), "the start waits for the reader");
    proxied.proxy.forward_again();
    proxied.next_attempt(1).await;
    assert_eq!(start_of(&mut latest_one).await.expect("a start"), None);
    assert_eq!(id_of(&mut latest_one).await, "e1");
}

// New (slice Q2): a stream that has ended at its limit still reports its start and window,
// as the memory store's does.
#[tokio::test]
async fn given_a_stream_ended_at_its_limit_then_it_still_reports_its_start_and_window() {
    let table = LiveTable::started().await;
    for id in ["first", "second", "third", "fourth"] {
        table.append(id).await;
    }
    table.reader_at(4).await;
    let options = live(latest(2)).with_limit(1.try_into().expect("not zero"));
    let mut stream = table.store.query_events(Vec::new(), options).await;
    assert_eq!(id_of(&mut stream).await, "third");
    let ended = tokio::time::timeout(DELIVERY, crate::database_tests::poll_next(&mut stream)).await;
    assert!(matches!(ended, Ok(None)), "ended at its limit");
    assert_eq!(start_of(&mut stream).await.expect("a start"), Some(seq(2)));
    let window = tokio::time::timeout(DELIVERY, stream.window())
        .await
        .expect("the window within its deadline")
        .expect("a window")
        .expect("the window of a latest n stream");
    assert_eq!(window.count(), 1);
    assert_eq!(window.first().map(|end| end.seq), Some(seq(3)));
}

// New (founder decision 92; `reviews/R1/fidelity.md` point 4): a stream from a time reports the
// time rounded to the microsecond, as its read compares it (Go's roundFromTime), live and
// historical.
#[tokio::test]
async fn given_a_start_time_with_nanoseconds_then_the_stream_reports_it_rounded_to_the_microsecond()
{
    let table = LiveTable::started().await;
    table.append("first").await;
    table.reader_at(1).await;
    let asked = time::macros::datetime!(2026-12-23 09:20:00.000_001_500 UTC);
    let rounded = time::macros::datetime!(2026-12-23 09:20:00.000_002 UTC);
    let historical = gotoes::QueryOptions::default().with_start(Start::Time(asked));
    for options in [live(Start::Time(asked)), historical] {
        let mut stream = table.store.query_events(Vec::new(), options).await;
        let time = tokio::time::timeout(DELIVERY, stream.start_time())
            .await
            .expect("the time within its deadline");
        assert_eq!(time.expect("a time"), Some(rounded));
    }
}

// New (founder decision 94; `reviews/R1/adversary.md` N1): a live stream of the latest n that
// selects nothing reports the bound fixed when it opened, not the highest sequence assigned: an
// append held above the bound when it opened is delivered, so a stream opened again after the
// reported start must deliver it too.
#[tokio::test]
async fn given_an_append_held_above_the_bound_then_an_empty_latest_n_stream_reports_the_bound() {
    let table = LiveTable::started().await;
    table.append("first").await;
    table.reader_at(1).await;
    let held = hold(&table.table, "held", "delivery-2").await;
    let other = vec![gotoes::Filter::default().with_aggregate_ids(["delivery-2"])];
    let mut stream = table.stream(other, latest(1)).await;
    assert_eq!(start_of(&mut stream).await.expect("a start"), Some(seq(1)));
    held.commit().await;
    assert_eq!(id_of(&mut stream).await, "held");
}

// New (`reviews/R1/cold.md`, third and fourth rounds): a live stream of the latest n reads on
// from the start it reports. The store's clock, here behind the database's, judges expiry in
// the live read, and the database judges the window: an event expired in the database but not
// on the store's clock leaves the window empty, and is not delivered below the reported bound.
#[tokio::test]
async fn given_the_store_clock_behind_the_database_then_an_empty_latest_n_stream_delivers_nothing_at_or_below_its_start()
 {
    let table = LiveTable::new().await;
    let (store, clock) = super::clocked_store(&table, None, None);
    super::start(&store).await.expect("the store starts");
    let expires = gotoes::Clock::now(&clock) + Duration::from_mins(1);
    assert!(
        expires < time::OffsetDateTime::now_utc(),
        "the store's clock is behind"
    );
    let expiring = super::quote("expiring").with_erasure(gotoes::ErasureConfig::at(expires));
    store.add_event(expiring).await.expect("append a quote");
    let reached = tokio::time::timeout(DELIVERY, async {
        while store.buffer_stats().and_then(|stats| stats.watermark) < Some(seq(1)) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    });
    assert!(reached.await.is_ok(), "the reader did not reach 1");
    let mut stream = store.query_events(Vec::new(), live(latest(1))).await;
    assert_eq!(start_of(&mut stream).await.expect("a start"), Some(seq(1)));
    store
        .add_event(super::quote("later"))
        .await
        .expect("append a quote");
    assert_eq!(id_of(&mut stream).await, "later");
}
