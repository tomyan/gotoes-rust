//! The expired erasure: `erase_expired_events` and the runs made of it,
//! and the query-time filter that hides an expired event until it is
//! erased. Go: `erasure_test.go`, `erasure_run_test.go`,
//! `erasure_filtering_test.go` and `erasure_integration_test.go`.

use std::time::Duration;

use gotoes::{Filter, Seq, Start};
use time::UtcOffset;

use super::super::{LiveTable, WINDOW, next_if_within, polled};
use super::{
    append_expired, append_expiring, checkpoint_at, count_matching, only_gap_markers_at,
    physical_ids, quote_of, read_events,
};

/// Ten minutes, as Go's tests put an expiry in the past or the future.
const TEN_MINUTES: Duration = Duration::from_mins(10);

// Go: TestEraseExpiredEvents, "erases only expired events below watermark"
#[tokio::test]
async fn given_expired_and_unexpired_events_about_a_watermark_then_only_the_expired_one_at_or_below_it_is_erased()
 {
    let table = LiveTable::new().await;
    let store = &table.store;
    let now = store.timestamp().wall;
    let first = append_expiring(store, "event-1", now - TEN_MINUTES).await;
    let second = append_expiring(store, "event-2", now - TEN_MINUTES).await;
    append_expiring(store, "event-3", now + TEN_MINUTES).await;
    store
        .add_event(quote_of("never", "event-4"))
        .await
        .expect("append");
    let watermark = Seq::try_from(second.get() - 1).expect("a sequence");

    let erased = store.erase_expired_events(Some(watermark), 10).await;

    assert_eq!(erased.expect("the erasure"), 1);
    assert_eq!(
        physical_ids(&table).await,
        ["event-2", "event-3", "event-4"]
    );
    only_gap_markers_at(&table, first).await;
}

// Go: TestEraseExpiredEvents, "respects batch size"
#[tokio::test]
async fn given_five_expired_events_when_erased_in_batches_of_two_then_each_call_erases_two() {
    let table = LiveTable::new().await;
    let mut tip = None;
    for n in 0..5 {
        tip = Some(append_expired(&table.store, &format!("expired-{n}")).await);
    }

    let first = table.store.erase_expired_events(tip, 2).await;
    let second = table.store.erase_expired_events(tip, 2).await;

    assert_eq!(first.expect("the first batch"), 2);
    assert_eq!(second.expect("the second batch"), 2);
    assert_eq!(physical_ids(&table).await, ["expired-4"]);
}

// Go: TestEraseExpiredEvents, "returns zero when no expired events"
#[tokio::test]
async fn given_only_an_unexpired_event_then_none_is_erased() {
    let table = LiveTable::new().await;
    let now = table.store.timestamp().wall;
    let seq = append_expiring(&table.store, "future", now + TEN_MINUTES).await;

    let erased = table.store.erase_expired_events(Some(seq), 10).await;

    assert_eq!(erased.expect("the erasure"), 0);
    assert_eq!(physical_ids(&table).await, ["future"]);
}

// Go: TestEraseExpiredEvents_GivenAnExpiredEventExpressedInANonUTCLocation_WhenReadAndErased_ThenBothUseTheSameInstant
#[tokio::test]
async fn given_an_expiry_written_nine_hours_from_utc_then_the_read_hides_it_and_the_erasure_deletes_it()
 {
    let table = LiveTable::new().await;
    let nine_hours = UtcOffset::from_hms(9, 0, 0).expect("an offset");
    let expires = (table.store.timestamp().wall - TEN_MINUTES).to_offset(nine_hours);
    let seq = append_expiring(&table.store, "expired-non-utc", expires).await;
    assert_eq!(count_matching(&table.store, Vec::new()).await, 0);

    let erased = table.store.erase_expired_events(Some(seq), 1).await;

    assert_eq!(erased.expect("the erasure"), 1);
    assert!(physical_ids(&table).await.is_empty());
    only_gap_markers_at(&table, seq).await;
}

// Go: TestErasureRun_GivenExpiredEventsBelowAndAboveThePersistedWatermark_ThenOnlyThoseBelowAreDeleted
#[tokio::test]
async fn given_expired_events_below_and_above_the_persisted_watermark_then_a_run_deletes_only_those_below()
 {
    let table = LiveTable::new().await;
    let below = append_expired(&table.store, "expired-below").await;
    checkpoint_at(&table.store, below).await;
    append_expired(&table.store, "expired-above").await;

    let erased = table.store.erase_expired_run().await;

    assert_eq!(erased.expect("the run"), 1);
    assert_eq!(physical_ids(&table).await, ["expired-above"]);
    only_gap_markers_at(&table, below).await;
}

// Go: TestErasureRun_GivenMoreExpiredEventsThanABatch_ThenItErasesBatchesUntilOneIsShort
#[tokio::test]
async fn given_five_expired_events_when_erased_in_batches_of_two_then_three_batches_delete_all_five()
 {
    let table = LiveTable::new().await;
    let mut tip = None;
    for n in 0..5 {
        tip = Some(append_expired(&table.store, &format!("expired-{n}")).await);
    }

    let erased = table.store.erase_expired_in_batches(tip, 2).await;

    assert_eq!(erased.expect("the batches"), 5);
    assert!(physical_ids(&table).await.is_empty());
}

// No Go test: a run reads the bound through the persisted watermark, and
// with none erases nothing (founder decision 36).
#[tokio::test]
async fn given_no_persisted_watermark_then_a_run_erases_nothing() {
    let table = LiveTable::new().await;
    append_expired(&table.store, "expired").await;

    let erased = table.store.erase_expired_run().await;

    assert_eq!(erased.expect("the run"), 0);
    assert_eq!(physical_ids(&table).await, ["expired"]);
}

// Go: TestEraseExpiredEvents_GivenAnExpiredEventInTheBuffer_ThenItIsDroppedFromTheBuffer
#[tokio::test]
async fn given_an_expired_event_in_the_buffer_when_it_is_erased_then_it_is_dropped_from_the_buffer()
{
    let table = LiveTable::started().await;
    let kept = table.append("kept").await;
    let expired = append_expired(&table.store, "expired").await;
    let buffered = polled(|| {
        table
            .store
            .buffer_stats()
            .filter(|stats| stats.entries == 2)
    });
    assert!(buffered.await.is_some(), "both are buffered");

    let erased = table.store.erase_expired_events(Some(expired), 10).await;

    assert_eq!(erased.expect("the erasure"), 1);
    let stats = table.store.buffer_stats().expect("started");
    assert_eq!(
        (stats.entries, stats.held.clone()),
        (1, Some(kept..=kept)),
        "{stats:?}"
    );
}

// Go: TestEraseExpiredEvents_GivenABatchSizeBelowOne_ThenItIsRefusedNamingIt
#[tokio::test]
async fn given_a_batch_size_below_one_then_the_erasure_is_refused_naming_it_and_nothing_is_erased()
{
    let table = LiveTable::new().await;
    let expired = append_expired(&table.store, "expired").await;
    for batch_size in [0, -1] {
        let refused = table
            .store
            .erase_expired_events(Some(expired), batch_size)
            .await;

        let text = refused.expect_err("refused").to_string();
        assert!(
            text.contains(&format!("batch size {batch_size} is below 1")),
            "{text}"
        );
        assert_eq!(physical_ids(&table).await, ["expired"]);
    }
}

// Go: TestQueryTimeErasureFiltering, "expired events are excluded from
// queries" and "count queries exclude expired events"
#[tokio::test]
async fn given_expired_unexpired_and_permanent_events_then_a_historical_read_returns_all_but_the_expired()
 {
    let table = LiveTable::new().await;
    let now = table.store.timestamp().wall;
    let hour = Duration::from_hours(1);
    append_expiring(&table.store, "expired", now - hour).await;
    append_expiring(&table.store, "active", now + hour).await;
    table
        .store
        .add_event(quote_of("permanent", "permanent"))
        .await
        .expect("append");
    let filters = vec![Filter::default().with_namespace("quotes")];

    let read = read_events(&table.store, filters).await;

    let ids: Vec<String> = read.into_iter().map(|event| event.metadata.id).collect();
    assert_eq!(ids, ["active", "permanent"]);
}

// Go: TestQueryTimeErasureFiltering, "live stream excludes expired events"
#[tokio::test]
async fn given_an_expired_event_then_a_live_stream_from_before_it_does_not_deliver_it() {
    let table = LiveTable::started().await;
    let expires = table.store.timestamp().wall - Duration::from_hours(1);
    let seq = append_expiring(&table.store, "already-expired", expires).await;
    let before = Seq::try_from(seq.get() - 1).ok();
    let start = before.map_or(Start::Beginning, Start::AfterSeq);
    let mut stream = table.stream(Vec::new(), start).await;

    let delivered = next_if_within(&mut stream, WINDOW).await;

    assert!(
        delivered.is_none(),
        "{:?}",
        delivered.map(|item| item.map(|read| read.map(|r| r.event.metadata.id)))
    );
}

// Go: TestPostgresStore_ErasureField, "event without erasure config"; its
// other case is skipped in Go.
#[tokio::test]
async fn given_an_event_without_an_erasure_then_it_reads_back_with_none() {
    let table = LiveTable::new().await;
    let seq = table.append("evt-1").await;

    let events = read_events(&table.store, Vec::new()).await;

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].metadata.seq, seq);
    assert_eq!(events[0].metadata.erasure, None);
}

// Go: TestQueryTimeErasureFiltering, "count queries exclude expired
// events": three expired and two unexpired events of one aggregate type,
// read through a filter on the namespace and the aggregate type.
#[tokio::test]
async fn given_expired_and_unexpired_events_of_an_aggregate_type_then_a_filtered_read_returns_the_unexpired_two()
 {
    let table = LiveTable::new().await;
    let now = table.store.timestamp().wall;
    let hour = Duration::from_hours(1);
    let ids = ["a", "b", "c", "x", "y"];
    for (n, id) in ids.into_iter().enumerate() {
        let expires = if n < 3 { now - hour } else { now + hour };
        let carrier = "parcel_co".to_owned();
        let params = gotoes::EventParams::new("count-test", id, super::Quote { carrier })
            .with_namespace("quotes")
            .with_id(id)
            .with_erasure(gotoes::ErasureConfig::at(expires));
        table.store.add_event(params).await.expect("append");
    }
    let filter = Filter::default()
        .with_namespace("quotes")
        .with_aggregate_type("count-test");

    let read = count_matching(&table.store, vec![filter]).await;

    assert_eq!(read, 2);
}
