//! The live cases of Go's stream ordering contract that hold an append in
//! flight, which the test kit cannot (`TIDY.md`, "2026-12-05, slice TK1",
//! item 7): Go's `runLiveOrderingCases` and `runFilteredOrderingCases`
//! (`internal/testutil/stream_ordering_live_cases.go`). Go runs each with
//! notifications and polling only; Rust has no option that turns
//! notifications off (`PLAN.md` section 2, `DisableNotifications`), so
//! each runs once.

use gotoes::{Filter, Start};

use super::{LiveTable, next, quiet, quote};
use crate::database_tests::read_tests::hold;
use crate::fixture_tests::seq;

// Go: "Given an append in flight below a committed event, ..., when a live
// stream reads, then it waits and delivers both in sequence order once the
// earlier one commits"
#[tokio::test]
async fn given_an_append_in_flight_below_a_committed_event_then_the_stream_waits_and_delivers_both_in_order()
 {
    let table = LiveTable::started().await;
    table.append("first").await;
    let mut stream = table.stream(Vec::new(), Start::Beginning).await;
    assert_eq!(
        next(&mut stream).await.expect("first").event.metadata.id,
        "first"
    );
    let held = hold(&table.table, "held", "delivery-1").await;
    let held_seq = seq(held.seq);
    table.append("later").await;
    assert!(
        quiet(&mut stream).await,
        "sequence {held_seq} is still in flight"
    );
    held.commit().await;
    let delivered = next(&mut stream).await.expect("held");
    assert_eq!(
        (
            delivered.event.metadata.id.as_str(),
            delivered.event.metadata.seq
        ),
        ("held", held_seq)
    );
    assert_eq!(
        next(&mut stream).await.expect("later").event.metadata.id,
        "later"
    );
}

// Go: "Given an append in flight below a committed event, ..., when the
// earlier one rolls back, then the stream delivers the later event and
// never a gap marker"
#[tokio::test]
async fn given_an_append_in_flight_that_rolls_back_then_the_stream_delivers_the_later_event_and_no_marker()
 {
    let table = LiveTable::started().await;
    table.append("first").await;
    let mut stream = table.stream(Vec::new(), Start::Beginning).await;
    next(&mut stream).await.expect("first");
    let held = hold(&table.table, "rolled-back", "delivery-1").await;
    table.append("later").await;
    assert!(quiet(&mut stream).await, "the sequence is still in flight");
    held.rollback().await;
    assert_eq!(
        next(&mut stream).await.expect("later").event.metadata.id,
        "later"
    );
    table.append("after").await;
    assert_eq!(
        next(&mut stream).await.expect("after").event.metadata.id,
        "after"
    );
}

// Go: "Given a FromNow stream without notifications, when an earlier append
// commits after a later one, then the stream delivers the earlier one first"
#[tokio::test]
async fn given_a_stream_from_now_when_an_earlier_append_commits_after_a_later_one_then_the_earlier_comes_first()
 {
    let table = LiveTable::started().await;
    let mut stream = table.stream(Vec::new(), Start::Now).await;
    let held = hold(&table.table, "pending", "delivery-1").await;
    table.append("committed-first").await;
    assert!(
        quiet(&mut stream).await,
        "the earlier sequence is still in flight"
    );
    held.commit().await;
    assert_eq!(
        next(&mut stream).await.expect("pending").event.metadata.id,
        "pending"
    );
    assert_eq!(
        next(&mut stream).await.expect("later").event.metadata.id,
        "committed-first"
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
    table
        .store
        .add_event(quote("wanted"))
        .await
        .expect("append");
    assert!(
        quiet(&mut stream).await,
        "the non-matching sequence is still in flight"
    );
    held.commit().await;
    assert_eq!(
        next(&mut stream).await.expect("wanted").event.metadata.id,
        "wanted"
    );
}
