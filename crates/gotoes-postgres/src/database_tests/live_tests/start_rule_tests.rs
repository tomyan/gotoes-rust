//! A live stream never misses an event appended after it opened, whatever
//! its start: the bound is fixed when the stream opens, at the reader's
//! watermark. Go: `live_start_rule_test.go` (`LEDGER.md`, the first
//! `d9c89c7` entry, for a ready reader).

use std::time::Duration;

use gotoes::{EventParams, Payload, Start};
use serde::Serialize;

use super::{DELIVERY, LiveTable, next};
use crate::database_tests::read_tests::hold;
use crate::fixture_tests::seq;

/// A quote withdrawn, a schema type of its own.
#[derive(Serialize)]
struct Withdrawn {}

impl Payload for Withdrawn {
    const SCHEMA_TYPE: &'static str = "quote_withdrawn_v1";
}

impl LiveTable {
    /// Waits until the reader's watermark reaches `at`. Go:
    /// `requireWatermarkAt`.
    pub(super) async fn reader_at(&self, at: i64) {
        let reached = tokio::time::timeout(DELIVERY, async {
            while self.store.buffer_stats().and_then(|stats| stats.watermark) < Some(seq(at)) {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await;
        assert!(reached.is_ok(), "the reader did not reach {at}");
    }

    /// "before" appended and read by the reader, then an append held at the
    /// next sequence.
    async fn before_and_held(&self) -> crate::database_tests::read_tests::Held {
        self.append("before").await;
        self.reader_at(1).await;
        hold(&self.table, "held", "delivery-1").await
    }
}

/// The ids of the next three events of `stream`.
async fn next_three(stream: &mut crate::StoreStream) -> Vec<String> {
    let mut ids = Vec::new();
    for _ in 0..3 {
        ids.push(next(stream).await.expect("an event").event.metadata.id);
    }
    ids
}

// Go: TestLiveStart_GivenAHeldSequenceBelowTheLatestRow_WhenALatestNStreamOpens_ThenItDeliversTheHeldEventOnceItCommits
#[tokio::test]
async fn given_a_held_sequence_below_the_latest_row_when_a_latest_n_stream_opens_then_it_delivers_the_held_event()
 {
    let table = LiveTable::started().await;
    let held = table.before_and_held().await;
    table.append("later").await;
    let mut stream = table
        .stream(Vec::new(), Start::LatestN(1.try_into().expect("1")))
        .await;
    held.commit().await;
    assert_eq!(next_three(&mut stream).await, ["before", "held", "later"]);
}

// Go: TestLiveStart_GivenAHeldSequenceBelowTheLatestRowOfASchemaType_WhenAFromLatestSchemaTypeStreamOpens_ThenItDeliversTheHeldEventOnceItCommits
#[tokio::test]
async fn given_a_held_sequence_below_the_latest_row_of_a_type_when_a_latest_of_type_stream_opens_then_it_delivers_the_held_event()
 {
    let table = LiveTable::started().await;
    let held = table.before_and_held().await;
    table.append("later").await;
    let start = Start::LatestOfSchemaType("quote_received_v1".to_owned());
    let mut stream = table.stream(Vec::new(), start).await;
    held.commit().await;
    assert_eq!(next_three(&mut stream).await, ["before", "held", "later"]);
}

// Go: TestLiveStart_GivenAFromLatestSchemaTypeWhoseOnlyEventIsAboveTheWatermark_WhenTheStreamOpens_ThenItsBranchStartsFromTheBeginning
#[tokio::test]
async fn given_a_type_whose_only_event_is_above_the_watermark_when_a_latest_of_type_stream_opens_then_it_starts_from_the_beginning()
 {
    let table = LiveTable::started().await;
    let held = table.before_and_held().await;
    let alternative = EventParams::new("delivery", "delivery-1", Withdrawn {})
        .with_namespace("quotes")
        .with_id("alternative");
    table.store.add_event(alternative).await.expect("append");
    let start = Start::LatestOfSchemaType(Withdrawn::SCHEMA_TYPE.to_owned());
    let mut stream = table.stream(Vec::new(), start).await;
    held.commit().await;
    assert_eq!(
        next_three(&mut stream).await,
        ["before", "held", "alternative"]
    );
}
