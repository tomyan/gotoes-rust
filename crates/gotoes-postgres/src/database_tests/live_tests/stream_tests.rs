//! Live streams: what they deliver, in what order, with what state.

use gotoes::{EventBatch, EventStore, Filter, Start};
use time::OffsetDateTime;

use super::{LiveTable, live, next, quiet, quote};
use crate::database_tests::core_store;
use crate::fixture_tests::seq;
use crate::pq_text::pq_timestamp;
use crate::query_match::tests::to_microsecond;

// Go: TestAddEventBatch_GivenALiveStream_WhenTenEventsAreAppended_ThenTheStreamDeliversAllTenInOrder
#[tokio::test]
async fn given_a_live_stream_when_ten_events_are_appended_in_one_batch_then_it_delivers_all_ten_in_order()
 {
    let table = LiveTable::started().await;
    let mut stream = table.stream(Vec::new(), Start::Beginning).await;
    let batch: EventBatch = (0..10)
        .map(|index| quote(&format!("live-{index}")))
        .collect();
    let seqs = table
        .store
        .add_event_batch(batch)
        .await
        .expect("append the batch");
    let mut delivered = Vec::new();
    for _ in 0..10 {
        delivered.push(
            next(&mut stream)
                .await
                .expect("an event")
                .event
                .metadata
                .seq,
        );
    }
    assert_eq!(delivered, seqs);
    assert!(quiet(&mut stream).await, "nothing more");
}

// Go: TestBufferPrefill_GivenFiveRowsOfOneMegabyte_WhenStarted_ThenTheBufferHoldsFour
// (the stream's half; the buffer's is in `reader_step_tests.rs`), and
// TestBufferBound_GivenAStreamBelowTheBuffer_ThenItReportsOfflineUntilItReachesTheBufferAndOnlineAfter
#[tokio::test]
async fn given_a_row_below_the_buffer_when_streamed_from_the_beginning_then_it_is_read_offline_and_the_rest_online()
 {
    let table = LiveTable::new().await;
    table.append_rows(5, 1 << 20).await;
    super::start(&table.store).await.expect("the store starts");
    assert_eq!(
        table.store.buffer_stats().expect("started").held,
        Some(seq(2)..=seq(5))
    );
    let mut stream = table.stream(Vec::new(), Start::Beginning).await;
    for expected in 1..=5 {
        let event = next(&mut stream).await.expect("an event");
        assert_eq!(event.event.metadata.seq, seq(expected));
        assert_eq!(event.state.online, expected >= 2, "online at {expected}");
        assert_eq!(event.state.position.seq, Some(seq(expected)));
        // The row read from the table counts the buffer's four entries
        // above it, as each buffered one counts those above it.
        let above = usize::try_from(5 - expected).expect("not negative");
        assert_eq!(event.state.queued, above, "queued at {expected}");
    }
}

// Go: TestQueuedCount_GivenFiveEventsCommittedTogether_WhenALiveStreamReadsThem_ThenEachReportsTheEntriesAboveIt
#[tokio::test]
async fn given_five_events_committed_together_when_read_live_then_each_reports_the_entries_above_it()
 {
    let table = LiveTable::started().await;
    let mut stream = table.stream(Vec::new(), Start::Beginning).await;
    let batch: EventBatch = (0..5)
        .map(|index| quote(&format!("queued-{index}")))
        .collect();
    let seqs = table
        .store
        .add_event_batch(batch)
        .await
        .expect("append the batch");
    // Go waits until the buffer holds all five before the first read.
    table.reader_at(seqs[4].get()).await;
    assert_eq!(table.store.buffer_stats().expect("started").entries, 5);
    let mut delivered = Vec::new();
    for _ in 0..5 {
        let event = next(&mut stream).await.expect("an event");
        delivered.push((event.event.metadata.seq, event.state.queued));
    }
    let want: Vec<_> = seqs.iter().copied().zip([4, 3, 2, 1, 0]).collect();
    assert_eq!(delivered, want);
}

// Go: TestQueuedCount_GivenAFilteredStream_WhenItDeliversAMatchingEvent_ThenNonMatchingEntriesAboveItAreCounted,
// and a filter applied to buffered rows.
#[tokio::test]
async fn given_a_filtered_stream_then_it_delivers_the_matching_event_and_counts_the_entries_above_it()
 {
    let table = LiveTable::started().await;
    let filter = Filter::default().with_aggregate_ids(vec!["delivery-2".to_owned()]);
    let mut stream = table.stream(vec![filter], Start::Beginning).await;
    let batch: EventBatch = [
        gotoes::EventParams::new(
            "delivery",
            "delivery-2",
            super::Quote {
                carrier: "acme".to_owned(),
            },
        )
        .with_namespace("quotes")
        .with_id("match"),
        quote("other-1"),
        quote("other-2"),
        quote("other-3"),
    ]
    .into_iter()
    .collect();
    let seqs = table
        .store
        .add_event_batch(batch)
        .await
        .expect("append the batch");
    table.reader_at(seqs[3].get()).await;
    assert_eq!(table.store.buffer_stats().expect("started").entries, 4);
    let event = next(&mut stream).await.expect("the matching event");
    assert_eq!(event.event.metadata.id, "match");
    assert_eq!(event.state.queued, 3);
    assert!(quiet(&mut stream).await, "no other event matches");
}

// Go: TestQueryMatch_GivenAFromTimeWithASubMicrosecondPart_WhenReadLiveAndHistorically_ThenBothDeliverTheRowAtItsMicrosecond
#[tokio::test]
async fn given_a_time_start_400_ns_after_a_row_when_read_live_and_historically_then_both_deliver_the_row()
 {
    let table = LiveTable::new().await;
    let created = to_microsecond(OffsetDateTime::now_utc() - time::Duration::minutes(1));
    table
        .client
        .execute(
            &format!(
                "INSERT INTO {} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
                 VALUES ('row-1', 'default', $1::text::timestamptz, 'quote_received_v1', 'delivery', 'd1', 'quotes', '{{}}')",
                table.table
            ),
            &[&pq_timestamp(created)],
        )
        .await
        .expect("insert the row");
    super::start(&table.store).await.expect("the store starts");
    assert_eq!(table.store.buffer_stats().expect("started").entries, 1);
    let from = Start::Time(created + time::Duration::nanoseconds(400));
    let mut live_read = table
        .store
        .query_events(Vec::new(), live(from.clone()))
        .await;
    let historical = gotoes::QueryOptions::default().with_start(from);
    let mut historical_read = table.store.query_events(Vec::new(), historical).await;
    for read in [&mut live_read, &mut historical_read] {
        assert_eq!(
            next(read).await.expect("the row").event.metadata.id,
            "row-1"
        );
    }
}

// Go: the live `LatestN` start of `RunStartPositionContract` with an event
// appended after the open: the start is resolved at the bound fixed at the
// open, and the later event is delivered.
#[tokio::test]
async fn given_a_live_latest_n_stream_when_an_event_comes_after_the_open_then_it_delivers_the_last_n_and_the_new_one()
 {
    let table = LiveTable::started().await;
    for id in ["q1", "q2", "q3"] {
        table.append(id).await;
    }
    let mut caught_up = table.stream(Vec::new(), Start::Beginning).await;
    for _ in 0..3 {
        next(&mut caught_up).await.expect("an event");
    }
    let mut stream = table
        .stream(Vec::new(), Start::LatestN(2.try_into().expect("2")))
        .await;
    table.append("q4").await;
    let mut ids = Vec::new();
    for _ in 0..3 {
        ids.push(next(&mut stream).await.expect("an event").event.metadata.id);
    }
    assert_eq!(ids, ["q2", "q3", "q4"]);
}

// Go: TestBufferBound_GivenMoreThanTheBoundAppended_ThenBytesStayAtOrBelowItAndTheOldestEntryMoved
#[tokio::test]
async fn given_more_than_the_bound_appended_then_the_bytes_stay_at_or_below_it_and_the_oldest_entry_moves()
 {
    let table = LiveTable::new().await;
    let bound = std::num::NonZeroUsize::new(16 << 10).expect("not zero");
    let store = core_store(
        super::pool(super::cluster_config(), 4),
        super::cluster_config(),
        table.table.clone(),
    )
    .with_buffer_bytes(bound);
    super::start(&store).await.expect("the store starts");
    let mut stream = store.query_events(Vec::new(), live(Start::Beginning)).await;
    table.append_rows(48, 1 << 10).await;
    // Go waits until the buffer holds the last append before the first
    // read, so that the floor no longer moves while the stream reads.
    let reached = tokio::time::timeout(super::DELIVERY, async {
        while store.buffer_stats().and_then(|stats| stats.watermark) < Some(seq(48)) {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await;
    assert!(reached.is_ok(), "the reader did not reach 48");
    let stats = store.buffer_stats().expect("started");
    assert!(stats.bytes <= bound.get(), "{} bytes", stats.bytes);
    let held = stats.held.clone().expect("the buffer holds rows");
    assert!(*held.start() > seq(1), "the first rows were evicted");
    // Go: TestBufferBound_GivenAStreamBelowTheBuffer_ThenItReportsOfflineUntilItReachesTheBufferAndOnlineAfter.
    // The stream opened on an empty buffer, and eviction moved the floor
    // past it: each event in order, offline below the oldest buffered
    // entry and online from it.
    for expected in 1..=48 {
        let event = next(&mut stream).await.expect("an event");
        assert_eq!(event.event.metadata.seq, seq(expected));
        assert_eq!(
            event.state.online,
            seq(expected) >= *held.start(),
            "online at {expected}, oldest {:?}",
            held.start()
        );
    }
    assert_eq!(*held.end(), seq(48));
    assert_eq!(stats.watermark, Some(seq(48)));
    assert!(stats.entries >= 8, "{} entries", stats.entries);
}

// Go: `startLive` with `openBound` 0 (`live_start.go`): a `LatestN` or
// `LatestOfSchemaType` stream opened before the reader covered any
// sequence resolves its start at or below nothing, so it delivers every
// event appended after the open, whatever N or the type's latest event.
#[tokio::test]
async fn given_a_reader_that_covers_no_sequence_when_latest_streams_open_then_they_deliver_every_later_event()
 {
    let table = LiveTable::started().await;
    let mut latest_n = table
        .stream(Vec::new(), Start::LatestN(1.try_into().expect("1")))
        .await;
    let start = Start::LatestOfSchemaType("quote_received_v1".to_owned());
    let mut latest_of_type = table.stream(Vec::new(), start).await;
    for id in ["after-1", "after-2", "after-3"] {
        table.append(id).await;
    }
    for stream in [&mut latest_n, &mut latest_of_type] {
        let mut ids = Vec::new();
        for _ in 0..3 {
            ids.push(next(stream).await.expect("an event").event.metadata.id);
        }
        assert_eq!(ids, ["after-1", "after-2", "after-3"]);
    }
}

// Go: `upperBound` of the floor with `ToSequence` (`live_stream.go`): a
// stream whose `to_seq` is below the buffer's floor (here 1, below a floor
// of 2) reads the table up to `to_seq` and then waits, reading nothing
// more, where a read of an empty page at each turn would never wait.
#[tokio::test]
async fn given_a_to_seq_below_the_floor_then_the_stream_reads_the_table_up_to_it_and_then_waits() {
    let table = LiveTable::new().await;
    table.append_rows(6, 1 << 20).await;
    super::start(&table.store).await.expect("the store starts");
    assert_eq!(
        table.store.buffer_stats().expect("started").held,
        Some(seq(3)..=seq(6))
    );
    let options = live(Start::Beginning).with_to_seq(seq(1));
    let mut stream = table.store.query_events(Vec::new(), options).await;
    let first = next(&mut stream).await.expect("the row below the floor");
    assert_eq!(
        (first.event.metadata.seq, first.state.online),
        (seq(1), false)
    );
    assert!(quiet(&mut stream).await, "nothing above to_seq");
}
