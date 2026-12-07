//! The live cases of Go's stream ordering contract that hold an append in
//! flight, which the test kit cannot (`TIDY.md`, "2026-12-05, slice TK1",
//! item 7): Go's `runLiveOrderingCases` and `runFilteredOrderingCases`
//! (`internal/testutil/stream_ordering_live_cases.go`). Go runs each with
//! notifications and polling only; Rust has no option that turns
//! notifications off (`PLAN.md` section 2, `DisableNotifications`), so
//! each runs once.

use gotoes::{EventStore, Filter, Seq, Start};

use super::{LiveTable, next, quiet, quote};
use crate::database_tests::read_tests::hold;
use crate::fixture_tests::seq;

/// The id and the sequence of the next event of `stream`. Go:
/// `requireNext`.
async fn id_and_seq(stream: &mut crate::QueryStream) -> (String, Seq) {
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
