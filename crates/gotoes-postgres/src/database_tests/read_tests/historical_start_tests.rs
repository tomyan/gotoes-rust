//! Where a historical read starts and the window of its `latest_n` query
//! (`gotoes::QueryStart`; `MAPPING.md`, slice Q2). No Go test: no Go stream
//! reports its start or window (`GO-FINDINGS.md` 31). Each case is new.

use std::num::NonZeroU32;

use gotoes::{
    ConsistentSnapshotStore, EventParams, EventStore, Filter, QueryOptions, QueryStart, Start,
    StartWindow, StoreError, StoreErrorKind,
};

use super::{Quote, ReadTable, quote, seq};
use crate::Error;
use crate::database_tests::poll_next;

fn latest(n: u32) -> QueryOptions {
    QueryOptions::default().with_start(Start::LatestN(NonZeroU32::new(n).expect("not zero")))
}

/// The events `stream` yields to its end, by sequence.
async fn seqs_of<St>(stream: &mut St) -> Vec<i64>
where
    St: futures_core::Stream<Item = Result<gotoes::StreamEvent, Error>> + Unpin,
{
    let mut seqs = Vec::new();
    while let Some(item) = poll_next(stream).await {
        seqs.push(item.expect("an event").event.metadata.seq.get());
    }
    seqs
}

async fn five_quotes() -> ReadTable {
    let table = ReadTable::new().await;
    for id in ["q1", "q2", "q3", "q4", "q5"] {
        table.append(id).await;
    }
    table
}

#[tokio::test]
async fn given_each_start_then_a_historical_read_reports_where_it_starts() {
    let table = five_quotes().await;
    let table_of = [
        (QueryOptions::default(), None),
        (
            QueryOptions::default().with_start(Start::AfterSeq(seq(3))),
            Some(seq(3)),
        ),
        (latest(2), Some(seq(3))),
        (latest(9), None),
        (QueryOptions::default().with_start(Start::Now), Some(seq(5))),
    ];
    for (options, expected) in table_of {
        let mut stream = table.store.query_events(Vec::new(), options.clone()).await;
        let start = stream.start_after().await.expect("a start");
        assert_eq!(start, expected, "{options:?}");
        assert_eq!(stream.start_after().await.expect("a start"), expected);
    }
}

#[tokio::test]
async fn given_latest_n_then_a_historical_read_reports_the_window_it_delivers() {
    let table = five_quotes().await;
    let mut stream = table.store.query_events(Vec::new(), latest(2)).await;
    let window = stream.window().await.expect("a window").expect("latest_n");
    assert_eq!(
        (window.count(), window.first().map(|end| end.seq)),
        (2, Some(seq(4)))
    );
    assert_eq!(window.last().map(|end| end.seq), Some(seq(5)));
    let seqs = seqs_of(&mut stream).await;
    assert_eq!(seqs, [4, 5]);
    assert_eq!(stream.window().await.expect("a window"), Some(window));

    let limited = latest(3).with_limit(NonZeroU32::MIN);
    let mut stream = table.store.query_events(Vec::new(), limited).await;
    let window = stream.window().await.expect("a window").expect("latest_n");
    assert_eq!(window.count(), 1);
    assert_eq!(window.first(), window.last());
    assert_eq!(window.first().map(|end| end.seq), Some(seq(3)));
    assert_eq!(seqs_of(&mut stream).await, [3]);

    let mut stream = table
        .store
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    assert_eq!(stream.window().await.expect("no window"), None);
}

// A departure from Go (`TIDY.md`, "2026-12-18, slice Q2" item 3): the read
// of a historical `latest_n` query delivers exactly its window, not the
// events appended after the window was selected.
#[tokio::test]
async fn given_fewer_than_n_stored_when_more_are_appended_after_the_window_then_the_read_delivers_the_window()
 {
    let table = ReadTable::new().await;
    table.append("q1").await;
    table.append("q2").await;
    let mut stream = table.store.query_events(Vec::new(), latest(5)).await;
    let window = stream.window().await.expect("a window").expect("latest_n");
    assert_eq!(window.count(), 2);
    table.append("q3").await;
    assert_eq!(seqs_of(&mut stream).await, [1, 2]);
}

#[tokio::test]
async fn given_an_empty_window_when_events_are_appended_after_it_then_the_read_delivers_nothing() {
    let table = ReadTable::new().await;
    table.append("q1").await;
    let other = vec![Filter::default().with_aggregate_ids(["delivery-2"])];
    let mut stream = table.store.query_events(other, latest(3)).await;
    assert_eq!(
        stream.window().await.expect("a window"),
        Some(StartWindow::Empty)
    );
    table
        .store
        .add_event(quote("q2", "delivery-2"))
        .await
        .expect("append");
    assert!(seqs_of(&mut stream).await.is_empty());
}

#[tokio::test]
async fn given_a_snapshot_then_its_stream_reports_no_start() {
    let table = ReadTable::new().await;
    table.append("q1").await;
    let built = table
        .store
        .append_event_from_snapshot(Vec::new(), |mut snapshot| async move {
            let start = snapshot.start_after().await;
            let window = snapshot.window().await;
            assert_snapshot_start(&start.expect_err("no start"));
            assert_snapshot_start(&window.expect_err("no window"));
            let summary = Quote {
                carrier: "north".to_owned(),
            };
            Ok::<_, std::convert::Infallible>(EventParams::new("delivery", "delivery-1", summary))
        })
        .await;
    assert!(built.is_ok(), "{built:?}");
}

/// Asserts that `error` refuses a snapshot's start.
fn assert_snapshot_start(error: &Error) {
    assert!(matches!(error, Error::NotSupported(_)), "{error:?}");
    assert_eq!(error.kind(), StoreErrorKind::NotSupported);
    assert_eq!(
        error.to_string(),
        "the start of a snapshot's stream is not supported"
    );
}

#[tokio::test]
async fn given_an_append_held_below_the_newest_then_the_window_waits_for_it_and_holds_what_is_delivered()
 {
    let table = ReadTable::new().await;
    table.append("q1").await;
    let held = super::hold(&table.table, "q2", "delivery-1").await;
    table.append("q3").await;
    let mut stream = table.store.query_events(Vec::new(), latest(2)).await;
    let commit = async {
        // Long enough for the read to reach the held sequence and wait.
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        held.commit().await;
    };
    let (window, ()) = tokio::join!(stream.window(), commit);
    let window = window.expect("a window").expect("the window of latest(2)");
    assert_eq!(window.count(), 2);
    assert_eq!(window.first().map(|end| end.seq), Some(seq(2)));
    assert_eq!(window.last().map(|end| end.seq), Some(seq(3)));
    assert_eq!(stream.start_after().await.expect("a start"), Some(seq(1)));
    assert_eq!(seqs_of(&mut stream).await, [2, 3]);
}

#[tokio::test]
async fn given_an_append_held_above_the_to_seq_then_the_window_does_not_wait_for_it() {
    let table = ReadTable::new().await;
    table.append("q1").await;
    table.append("q2").await;
    let held = super::hold(&table.table, "q3", "delivery-1").await;
    table.append("q4").await;
    let options = latest(2).with_to_seq(seq(2));
    let mut stream = table.store.query_events(Vec::new(), options).await;
    let window = super::in_time(stream.window()).await;
    let window = window.expect("a window").expect("the window of latest(2)");
    assert_eq!(window.first().map(|end| end.seq), Some(seq(1)));
    assert_eq!(window.last().map(|end| end.seq), Some(seq(2)));
    assert_eq!(seqs_of(&mut stream).await, [1, 2]);
    held.rollback().await;
}

// New (founder decision 94; `reviews/R1/adversary.md` P2): a historical `LatestN` read that
// selects nothing reports the highest sequence the table has assigned, as a historical `Now`
// read does, also when it is above the reader's watermark: here an append held at the top.
#[tokio::test]
async fn given_latest_n_selecting_nothing_then_a_historical_read_reports_the_highest_sequence_assigned()
 {
    let table = five_quotes().await;
    let held = table.hold("q6").await;
    let other = vec![Filter::default().with_aggregate_ids(["delivery-2"])];
    let mut stream = table.store.query_events(other, latest(2)).await;
    assert_eq!(
        stream.window().await.expect("a window"),
        Some(StartWindow::Empty)
    );
    let start = stream.start_after().await.expect("a start");
    let now = QueryOptions::default().with_start(Start::Now);
    let mut now = table.store.query_events(Vec::new(), now).await;
    assert_eq!(start, now.start_after().await.expect("a start"));
    assert_eq!(start, gotoes::Seq::try_from(held.seq).ok());
    held.commit().await;
}
