//! The historical cases of Go's stream ordering contract
//! (`internal/testutil/stream_ordering_contract.go` and its case files at
//! d9c89c7), on the store. The live cases are slice E5's. Each test names
//! its Go case.

use gotoes::{EventStore, QueryOptions, Start, StoreError, StoreErrorKind};

use super::{ReadTable, WAIT, WINDOW, ids_of, ids_or_error, seq, snapshot_ids};
use crate::database_tests::poll_next;

// Go: runHistoricalOrderingCases, "Given more events than one page, when
// queried historically, then every event is returned once in sequence
// order"
#[tokio::test]
async fn given_more_events_than_one_page_when_read_then_each_is_returned_once_in_order() {
    let table = ReadTable::new().await;
    let want = table.append_many("page", 250).await;
    assert_eq!(table.ids(Vec::new(), QueryOptions::default()).await, want);
}

// Go: runHistoricalOrderingCases, "Given an append in flight at a page
// boundary, when queried historically, then the query waits for it and
// returns it in sequence order"
#[tokio::test]
async fn given_an_append_in_flight_at_a_page_boundary_then_the_read_waits_for_it() {
    let table = ReadTable::new().await;
    let mut want = table.append_many("before", 100).await;
    let held = table.hold("held").await;
    want.push("held".to_owned());
    want.extend(table.append_many("after", 20).await);
    let store = table.store.handle();
    let read =
        tokio::spawn(async move { ids_of(&store, Vec::new(), QueryOptions::default()).await });
    tokio::time::sleep(WINDOW).await;
    assert!(
        !read.is_finished(),
        "the read did not wait for the held append"
    );
    held.commit().await;
    let got = tokio::time::timeout(WAIT, read)
        .await
        .expect("in time")
        .expect("the read");
    assert_eq!(got, want);
}

// Go: runHistoricalOrderingCases, "Given a rolled-back sequence at a page
// boundary, when queried historically, then every committed event is
// returned and no gap marker"
#[tokio::test]
async fn given_a_rolled_back_sequence_at_a_page_boundary_then_every_committed_event_is_read() {
    let table = ReadTable::new().await;
    let mut want = table.append_many("before", 100).await;
    table.hold("rolled-back").await.rollback().await;
    want.extend(table.append_many("after", 20).await);
    assert_eq!(table.ids(Vec::new(), QueryOptions::default()).await, want);
    assert_eq!(
        table
            .count("schema_type = 'gap_marker_v1' AND seq = 101")
            .await,
        1
    );
}

// Go: runGapMarkerCases, "Given a gap marker at a rolled-back sequence,
// when the store is read every way, then the marker is never returned",
// but for its live stream (slice E5)
#[tokio::test]
async fn given_a_gap_marker_when_read_every_way_but_live_then_it_is_never_returned() {
    let table = ReadTable::new().await;
    table.append("first").await;
    let gap = table.hold("rolled-back").await;
    let gap_seq = gap.seq;
    gap.rollback().await;
    table.append("last").await;
    table.insert_gap_marker(gap_seq).await;
    assert_eq!(
        table.ids(Vec::new(), QueryOptions::default()).await,
        ["first", "last"]
    );
    let latest_marker =
        QueryOptions::default().with_start(Start::LatestOfSchemaType("gap_marker_v1".to_owned()));
    assert_eq!(
        table.ids(Vec::new(), latest_marker).await,
        ["first", "last"]
    );
    let at_marker = table
        .store
        .event_by_seq(seq(gap_seq))
        .await
        .expect_err("not found");
    assert_eq!(at_marker.kind(), StoreErrorKind::EventNotFound);
    let snapshot = snapshot_ids(&table.store).await;
    assert_eq!(snapshot, ["first", "last"]);
}

// Go: runPartialProgressCases, "Given committed events below a held
// sequence, when a historical reader starts, then it delivers them before
// waiting for the held one"
#[tokio::test]
async fn given_events_below_a_held_sequence_then_the_read_gives_them_before_it_waits() {
    let table = ReadTable::new().await;
    let first = table.append("first").await.get();
    let second = table.append("second").await.get();
    let held = table.hold("held").await;
    let held_seq = held.seq;
    let later = table.append("later").await.get();
    let mut stream = table
        .store
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    for want in [("first", first), ("second", second)] {
        let read = tokio::time::timeout(WINDOW, poll_next(&mut stream))
            .await
            .expect("in time");
        let metadata = read.expect("an item").expect("an event").event.metadata;
        assert_eq!((metadata.id.as_str(), metadata.seq.get()), want);
    }
    assert!(
        tokio::time::timeout(WINDOW, poll_next(&mut stream))
            .await
            .is_err(),
        "read past a held sequence"
    );
    held.commit().await;
    for want in [("held", held_seq), ("later", later)] {
        let read = tokio::time::timeout(WAIT, poll_next(&mut stream))
            .await
            .expect("in time");
        let metadata = read.expect("an item").expect("an event").event.metadata;
        assert_eq!((metadata.id.as_str(), metadata.seq.get()), want);
    }
    assert!(
        tokio::time::timeout(WAIT, poll_next(&mut stream))
            .await
            .expect("in time")
            .is_none()
    );
}

// Go: runConcurrentOrderingCases, "Given several historical readers
// waiting on the same in-flight sequence, when it rolls back, then every
// reader fills or skips it and delivers the later event"
#[tokio::test]
async fn given_four_readers_waiting_on_one_sequence_when_it_rolls_back_then_each_reads_the_rest() {
    let table = ReadTable::new().await;
    table.append("first").await;
    let held = table.hold("rolled-back").await;
    table.append("later").await;
    let readers: Vec<_> = (0..4)
        .map(|_| {
            let store = table.store.handle();
            tokio::spawn(ids_or_error(store, QueryOptions::default()))
        })
        .collect();
    tokio::time::sleep(WINDOW).await;
    held.rollback().await;
    for reader in readers {
        let got = reader.await.expect("the reader");
        assert_eq!(got, Ok(vec!["first".to_owned(), "later".to_owned()]));
    }
}
