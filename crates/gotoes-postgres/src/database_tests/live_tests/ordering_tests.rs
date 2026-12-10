//! The live cases of Go's stream ordering contract that hold an append in
//! flight, which the test kit cannot (`TIDY.md`, "2026-12-05, slice TK1",
//! item 7): Go's `runLiveOrderingCases` and `runFilteredOrderingCases`
//! (`internal/testutil/stream_ordering_live_cases.go`). Go runs each with
//! notifications and polling only; Rust has no option that turns
//! notifications off (`PLAN.md` section 2, `DisableNotifications`), so
//! each runs once. Also Go's `runResumeOrderingCases`, the live halves of
//! `runConcurrentOrderingCases` and `runPartialProgressCases`
//! (`stream_ordering_history_cases.go`, `stream_ordering_concurrent_cases.go`,
//! `stream_ordering_progress_cases.go`), whose historical halves are
//! `read_tests/contract_tests.rs`.

use gotoes::{EventStore, Filter, Seq, Start};

use super::{LiveTable, WINDOW, next, quiet, quote};
use crate::database_tests::read_tests::hold;
use crate::fixture_tests::seq;

/// The id and the sequence of the next event of `stream`. Go:
/// `requireNext`.
async fn id_and_seq(stream: &mut crate::StoreStream) -> (String, Seq) {
    let event = next(stream).await.expect("an event").event;
    (event.metadata.id, event.metadata.seq)
}

// Go: "Given an append in flight below a committed event, ..., when a live
// stream reads, then it waits and delivers both in sequence order once the
// earlier one commits"
#[tokio::test]
async fn given_an_append_in_flight_below_a_committed_event_then_the_stream_waits_and_delivers_both_in_order()
 {
    let table = LiveTable::started().await;
    let first = table.append("first").await;
    let mut stream = table.stream(Vec::new(), Start::Beginning).await;
    assert_eq!(id_and_seq(&mut stream).await, ("first".to_owned(), first));
    let held = hold(&table.table, "held", "delivery-1").await;
    let held_seq = seq(held.seq);
    let later = table.append("later").await;
    assert!(
        quiet(&mut stream).await,
        "sequence {held_seq} is still in flight"
    );
    // Go: TestBufferBound_GivenAnAppendHeldAtTheTip_..., its content rule:
    // nothing above the held sequence is buffered while it is held.
    let newest = table
        .store
        .buffer_stats()
        .and_then(|stats| stats.held)
        .map(|held| *held.end());
    assert!(newest < Some(held_seq), "buffered up to {newest:?}");
    held.commit().await;
    let delivered = next(&mut stream).await.expect("held");
    assert_eq!(
        (
            delivered.event.metadata.id.as_str(),
            delivered.event.metadata.seq
        ),
        ("held", held_seq)
    );
    assert_eq!(id_and_seq(&mut stream).await, ("later".to_owned(), later));
}

// Go: "Given an append in flight below a committed event, ..., when the
// earlier one rolls back, then the stream delivers the later event and
// never a gap marker"
#[tokio::test]
async fn given_an_append_in_flight_that_rolls_back_then_the_stream_delivers_the_later_event_and_no_marker()
 {
    let table = LiveTable::started().await;
    let first = table.append("first").await;
    let mut stream = table.stream(Vec::new(), Start::Beginning).await;
    assert_eq!(id_and_seq(&mut stream).await, ("first".to_owned(), first));
    let held = hold(&table.table, "rolled-back", "delivery-1").await;
    let later = table.append("later").await;
    assert!(quiet(&mut stream).await, "the sequence is still in flight");
    held.rollback().await;
    assert_eq!(id_and_seq(&mut stream).await, ("later".to_owned(), later));
    let after = table.append("after").await;
    assert_eq!(id_and_seq(&mut stream).await, ("after".to_owned(), after));
}

// Go: "Given a FromNow stream without notifications, when an earlier append
// commits after a later one, then the stream delivers the earlier one first"
#[tokio::test]
async fn given_a_stream_from_now_when_an_earlier_append_commits_after_a_later_one_then_the_earlier_comes_first()
 {
    let table = LiveTable::started().await;
    let mut stream = table.stream(Vec::new(), Start::Now).await;
    let held = hold(&table.table, "pending", "delivery-1").await;
    let pending = seq(held.seq);
    let committed = table.append("committed-first").await;
    assert!(
        quiet(&mut stream).await,
        "the earlier sequence is still in flight"
    );
    held.commit().await;
    let by_seq = table.store.event_by_seq(pending).await;
    assert_eq!(
        by_seq.expect("the held event, once committed").metadata.id,
        "pending"
    );
    assert_eq!(
        id_and_seq(&mut stream).await,
        ("pending".to_owned(), pending)
    );
    assert_eq!(
        id_and_seq(&mut stream).await,
        ("committed-first".to_owned(), committed)
    );
}

// Go: "Given a non-matching append in flight below a matching committed
// event, when a filtered live stream reads, then it waits for the
// non-matching sequence before delivering"
#[tokio::test]
async fn given_a_non_matching_append_in_flight_below_a_matching_event_then_a_filtered_stream_waits_for_it()
 {
    let table = LiveTable::started().await;
    let matching = Filter::default().with_aggregate_ids(vec!["delivery-1".to_owned()]);
    let mut stream = table.stream(vec![matching], Start::Beginning).await;
    assert!(quiet(&mut stream).await, "no matching event exists yet");
    let held = hold(&table.table, "other", "delivery-9").await;
    let wanted = table
        .store
        .add_event(quote("wanted"))
        .await
        .expect("append");
    assert!(
        quiet(&mut stream).await,
        "the non-matching sequence is still in flight"
    );
    held.commit().await;
    assert_eq!(id_and_seq(&mut stream).await, ("wanted".to_owned(), wanted));
}

// Go: TestQueuedCount_GivenARowCommittedAboveAHeldSequence_WhenTheEventBelowIsDelivered_ThenTheRowIsNotCountedAndIsDeliveredOnceTheHoldEnds
#[tokio::test]
async fn given_a_row_committed_above_a_held_sequence_then_the_event_below_is_online_with_none_queued_and_the_row_follows_the_hold()
 {
    let table = LiveTable::started().await;
    let mut stream = table.stream(Vec::new(), Start::Beginning).await;
    let first = table.append("first").await;
    table.reader_at(first.get()).await;
    let held = hold(&table.table, "held", "delivery-1").await;
    let second = table.append("second").await;
    assert!(second > seq(held.seq));
    let delivered = next(&mut stream).await.expect("first");
    assert_eq!(
        (
            delivered.event.metadata.seq,
            delivered.state.online,
            delivered.state.queued
        ),
        (first, true, 0)
    );
    held.rollback().await;
    let delivered = next(&mut stream).await.expect("second");
    assert_eq!(delivered.event.metadata.seq, second);
}

/// The ids of the next `count` events of `stream`, each of which must come
/// within the live tests' delivery deadline. Go: `readIDs`.
async fn ids(mut stream: crate::StoreStream, count: usize) -> Vec<String> {
    let mut ids = Vec::new();
    while ids.len() < count {
        ids.push(next(&mut stream).await.expect("an event").event.metadata.id);
    }
    ids
}

/// Go's `livePollWindow`: longer than the reader's 100 ms poll, so that a
/// reader started before it is inside its wait, and a notification sent
/// before it has arrived.
const LIVE_POLL_WINDOW: std::time::Duration = std::time::Duration::from_millis(150);

// Go: runResumeOrderingCases, "Given a consumer resumes with SinceSequence
// while an append below a committed event is in flight, when the earlier
// append commits, then the resumed stream delivers in sequence order", and
// the same when it "rolls back"
#[tokio::test]
async fn given_a_stream_resumed_after_a_sequence_while_an_append_below_a_committed_event_is_in_flight_then_it_delivers_in_order()
 {
    for commits in [true, false] {
        let table = LiveTable::started().await;
        let first = table.append("first").await;
        let mut before = table.stream(Vec::new(), Start::Beginning).await;
        assert_eq!(id_and_seq(&mut before).await, ("first".to_owned(), first));
        drop(before);
        let held = hold(&table.table, "held", "delivery-1").await;
        let held_seq = seq(held.seq);
        let later = table.append("later").await;
        let mut resumed = table.stream(Vec::new(), Start::AfterSeq(first)).await;
        assert!(
            quiet(&mut resumed).await,
            "sequence {held_seq} is still in flight"
        );
        if commits {
            held.commit().await;
            assert_eq!(
                id_and_seq(&mut resumed).await,
                ("held".to_owned(), held_seq)
            );
        } else {
            held.rollback().await;
        }
        assert_eq!(
            id_and_seq(&mut resumed).await,
            ("later".to_owned(), later),
            "commits: {commits}"
        );
    }
}

// Go: runConcurrentOrderingCases, "Given several live readers waiting on
// the same in-flight sequence, when it rolls back, then every reader fills
// or skips it and delivers the later event"
#[tokio::test]
async fn given_four_live_readers_waiting_on_one_sequence_when_it_rolls_back_then_each_delivers_the_later_event()
 {
    let table = LiveTable::started().await;
    table.append("first").await;
    let held = hold(&table.table, "rolled-back", "delivery-1").await;
    table.append("later").await;
    let mut readers = Vec::new();
    for _ in 0..4 {
        let stream = table.stream(Vec::new(), Start::Beginning).await;
        readers.push(tokio::spawn(ids(stream, 2)));
    }
    tokio::time::sleep(WINDOW).await;
    held.rollback().await;
    for (reader, read) in readers.into_iter().enumerate() {
        let got = read.await.expect("the reader");
        assert_eq!(got, ["first", "later"], "reader {reader}");
    }
}

// Go: runConcurrentOrderingCases, "Given a live reader already waiting
// inside Next, when a later event commits and notifies while an earlier one
// is in flight, then the reader delivers the earlier one first"
#[tokio::test]
async fn given_a_live_reader_waiting_when_a_later_event_notifies_while_an_earlier_one_is_in_flight_then_the_earlier_comes_first()
 {
    let table = LiveTable::started().await;
    let first = table.append("first").await;
    let mut stream = table.stream(Vec::new(), Start::Beginning).await;
    assert_eq!(id_and_seq(&mut stream).await, ("first".to_owned(), first));
    let pending = tokio::spawn(ids(stream, 2));
    tokio::time::sleep(LIVE_POLL_WINDOW).await;
    let held = hold(&table.table, "held", "delivery-1").await;
    table.append("later").await;
    tokio::time::sleep(LIVE_POLL_WINDOW).await;
    held.commit().await;
    assert_eq!(pending.await.expect("the reader"), ["held", "later"]);
}

// Go: runPartialProgressCases, "Given committed events below a held
// sequence, when a live reader starts, then it delivers them before waiting
// for the held one"
#[tokio::test]
async fn given_events_below_a_held_sequence_then_a_live_reader_delivers_them_before_it_waits() {
    let table = LiveTable::started().await;
    let first = table.append("first").await;
    let second = table.append("second").await;
    let held = hold(&table.table, "held", "delivery-1").await;
    let held_seq = seq(held.seq);
    let later = table.append("later").await;
    let mut stream = table.stream(Vec::new(), Start::Beginning).await;
    // Go: requireNextWithin(..., orderingWindow), 300 ms, as WINDOW is.
    for want in [("first", first), ("second", second)] {
        let read = gotoes_testkit::next_within(&mut stream, WINDOW).await;
        let metadata = read.expect("an item").expect("an event").event.metadata;
        assert_eq!((metadata.id.as_str(), metadata.seq), want);
    }
    assert!(
        quiet(&mut stream).await,
        "sequence {held_seq} is still in flight"
    );
    held.commit().await;
    assert_eq!(id_and_seq(&mut stream).await, ("held".to_owned(), held_seq));
    assert_eq!(id_and_seq(&mut stream).await, ("later".to_owned(), later));
}
