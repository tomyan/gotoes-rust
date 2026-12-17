//! The query option `limit` (founder decision 87) on the PostgreSQL
//! store's live streams: the events below the buffer's floor, read from the
//! table, and those from the buffer count together, and the stream ends
//! after its `limit`-th event. Go has no such option, so no Go test is
//! ported here; the store-independent cases run from `kit_tests.rs`
//! through `gotoes-testkit`'s `assert_all_stores`.

use std::num::NonZeroU32;

use futures_core::FusedStream;
use gotoes::{EventStore, Start};

use super::{DELIVERY, LiveTable, live, next};
use crate::fixture_tests::seq;

fn count(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("a test's count is 1 or more")
}

/// Whether `stream` ends within [`DELIVERY`].
async fn ends<T: futures_core::Stream + Unpin>(stream: &mut T) -> bool {
    gotoes_testkit::next_within(stream, DELIVERY)
        .await
        .is_none()
}

#[tokio::test]
async fn given_rows_below_the_buffer_when_streamed_with_a_limit_then_table_and_buffer_count_together()
 {
    let table = LiveTable::new().await;
    table.append_rows(5, 1 << 20).await;
    super::start(&table.store).await.expect("the store starts");
    for limit in 1..=4 {
        let options = live(Start::Beginning).with_limit(count(limit));
        let mut stream = table.store.query_events(Vec::new(), options).await;
        for expected in 1..=i64::from(limit) {
            let event = next(&mut stream).await.expect("an event");
            assert_eq!(event.event.metadata.seq, seq(expected), "limit {limit}");
        }
        assert!(ends(&mut stream).await, "limit {limit} ends");
        assert!(stream.is_terminated());
    }
}

#[tokio::test]
async fn given_a_live_stream_from_now_with_a_limit_then_it_ends_after_that_many_appended() {
    // An empty table, so that the stream's start does not depend on how
    // far the shared reader has read.
    let table = LiveTable::started().await;
    let options = live(Start::Now).with_limit(count(2));
    let mut stream = table.store.query_events(Vec::new(), options).await;
    let first = table.append("first").await;
    let second = table.append("second").await;
    table.append("third").await;
    assert_eq!(
        next(&mut stream).await.expect("first").event.metadata.seq,
        first
    );
    assert_eq!(
        next(&mut stream).await.expect("second").event.metadata.seq,
        second
    );
    assert!(ends(&mut stream).await);
}

#[tokio::test]
async fn given_a_live_stream_of_latest_n_with_a_larger_limit_then_appended_events_make_up_the_count()
 {
    // Appended before the start, so that the reader's watermark, the
    // stream's bound, holds them when the stream opens.
    let table = LiveTable::new().await;
    for id in ["q1", "q2", "q3"] {
        table.append(id).await;
    }
    super::start(&table.store).await.expect("the store starts");
    let options = live(Start::LatestN(count(2))).with_limit(count(3));
    let mut stream = table.store.query_events(Vec::new(), options).await;
    assert_eq!(next(&mut stream).await.expect("q2").event.metadata.id, "q2");
    assert_eq!(next(&mut stream).await.expect("q3").event.metadata.id, "q3");
    table.append("q4").await;
    table.append("q5").await;
    assert_eq!(next(&mut stream).await.expect("q4").event.metadata.id, "q4");
    assert!(ends(&mut stream).await);
}

#[tokio::test]
async fn given_a_live_stream_that_ended_at_its_limit_when_the_store_closes_then_it_stays_ended() {
    let table = LiveTable::started().await;
    table.append("q1").await;
    let options = live(Start::Beginning).with_limit(count(1));
    let mut stream = table.store.query_events(Vec::new(), options).await;
    next(&mut stream).await.expect("q1");
    assert!(ends(&mut stream).await);
    table.store.close().await;
    assert!(ends(&mut stream).await);
}
