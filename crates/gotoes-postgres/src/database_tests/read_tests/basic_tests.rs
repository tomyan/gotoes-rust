//! The store's reads on a table of committed events: filters, ranges,
//! starts, `event_by_seq` and `wait_for_sequence`.

use std::num::NonZeroU32;

use gotoes::{
    Delivery, ErasureConfig, EventBatch, EventStore, Filter, HistoricalRead, QueryOptions, Start,
    StoreError, StoreErrorKind, StreamPosition, StreamState,
};
use time::{Duration, OffsetDateTime};

use super::{Quote, ReadTable, Withdrawn, quote, read_all, seq};
use crate::Error;
use crate::database_tests::poll_next;

fn in_namespace(namespace: &str) -> Filter {
    Filter::default().with_namespace(namespace.to_owned())
}

fn after(value: i64) -> QueryOptions {
    QueryOptions::default().with_start(Start::AfterSeq(seq(value)))
}

/// 250 quotes on delivery-1, in one batch: sequences 1 to 250.
async fn two_hundred_and_fifty(table: &ReadTable) {
    let batch: EventBatch = (0..250)
        .map(|index| quote(&format!("quote-{index}"), "delivery-1"))
        .collect();
    table
        .store
        .add_event_batch(batch)
        .await
        .expect("append 250 quotes");
}

// Go: TestQueryBuilder_SingleFilter
#[tokio::test]
async fn given_three_aggregates_when_one_aggregate_id_is_asked_for_then_only_its_event_is_read() {
    let table = ReadTable::new().await;
    for delivery in ["a", "b", "c"] {
        table
            .store
            .add_event(quote(&format!("quote-{delivery}"), delivery))
            .await
            .expect("append");
    }
    let filter = Filter::default().with_aggregate_ids(vec!["a".to_owned()]);
    assert_eq!(
        table.ids(vec![filter], QueryOptions::default()).await,
        ["quote-a"]
    );
}

// Go: TestQueryBuilder_MultipleAggregateIDs
#[tokio::test]
async fn given_four_aggregates_when_two_aggregate_ids_are_asked_for_then_both_are_read() {
    let table = ReadTable::new().await;
    for delivery in ["id1", "id2", "id3", "id4"] {
        table
            .store
            .add_event(quote(delivery, delivery))
            .await
            .expect("append");
    }
    let filter = Filter::default().with_aggregate_ids(vec!["id1".to_owned(), "id3".to_owned()]);
    assert_eq!(
        table.ids(vec![filter], QueryOptions::default()).await,
        ["id1", "id3"]
    );
}

// Go: TestBatchedHistoricalQueries
#[tokio::test]
async fn given_250_events_when_read_in_batches_then_every_range_is_read_whole_and_in_order() {
    let table = ReadTable::new().await;
    two_hundred_and_fifty(&table).await;
    let quotes = || vec![in_namespace("quotes")];
    let all = read_all(&table.store, quotes(), QueryOptions::default())
        .await
        .expect("read");
    let seqs: Vec<i64> = all
        .iter()
        .map(|read| read.event.metadata.seq.get())
        .collect();
    assert_eq!(seqs, (1..=250).collect::<Vec<_>>());
    let bounded = QueryOptions::default().with_to_seq(seq(150));
    let read = read_all(&table.store, quotes(), bounded)
        .await
        .expect("read");
    assert_eq!(read.len(), 150);
    assert!(read.iter().all(|read| read.event.metadata.seq <= seq(150)));
    let none = in_namespace("quotes").with_aggregate_type("nonexistent".to_owned());
    assert!(
        table
            .ids(vec![none], QueryOptions::default())
            .await
            .is_empty()
    );
    let window = read_all(&table.store, quotes(), after(100).with_to_seq(seq(200)))
        .await
        .expect("read");
    let seqs: Vec<i64> = window
        .iter()
        .map(|read| read.event.metadata.seq.get())
        .collect();
    assert_eq!(seqs, (101..=200).collect::<Vec<_>>());
}

// Go: historical_stream.go's StreamState; no Go test.
#[tokio::test]
async fn given_a_historical_read_then_each_event_carries_its_sequence_and_time_as_its_position() {
    let table = ReadTable::new().await;
    table.append("quote-1").await;
    let read = read_all(&table.store, Vec::new(), QueryOptions::default())
        .await
        .expect("read");
    let metadata = &read[0].event.metadata;
    let position = StreamPosition::default()
        .with_seq(metadata.seq)
        .with_timestamp(metadata.created);
    assert_eq!(
        read[0].state,
        StreamState::default().with_position(position)
    );
}

// Go: the start selectors of ordered_reader.go's resolveStart and
// latest_schema.go; no Go test of the PostgreSQL store outside the
// contracts (TestStartPositionContract, TestFromLatestSchemaTypeContract).
/// Three quotes, a withdrawal and a quote: sequences 1 to 5.
async fn five_events() -> ReadTable {
    let table = ReadTable::new().await;
    for id in ["q1", "q2", "q3"] {
        table.append(id).await;
    }
    let withdrawn = Withdrawn {
        carrier: "parcel_co".to_owned(),
    };
    let params = gotoes::EventParams::new("delivery", "delivery-1", withdrawn)
        .with_namespace("quotes")
        .with_id("w4");
    table.store.add_event(params).await.expect("append");
    table.append("q5").await;
    table
}

#[tokio::test]
async fn given_a_start_after_a_sequence_or_at_the_latest_n_then_the_read_begins_where_go_begins_it()
{
    let table = five_events().await;
    let latest_two =
        QueryOptions::default().with_start(Start::LatestN(NonZeroU32::new(2).expect("2")));
    assert_eq!(
        table.ids(Vec::new(), latest_two.clone()).await,
        ["w4", "q5"]
    );
    assert_eq!(
        table.ids(Vec::new(), latest_two.with_to_seq(seq(3))).await,
        ["q2", "q3"]
    );
    assert_eq!(table.ids(Vec::new(), after(3)).await, ["w4", "q5"]);
}

// Go: the start selectors of ordered_reader.go's resolveStart and
// latest_schema.go, as above, with the boundary event delivered only if
// the filters accept it (Go 8fb72a1, founder decision 106): the
// withdrawal w4 is the boundary, and the filter of quotes refuses it.
#[tokio::test]
async fn given_a_start_at_a_schema_type_now_or_a_time_then_the_read_begins_where_go_begins_it() {
    let table = five_events().await;
    let latest_of = QueryOptions::default()
        .with_start(Start::LatestOfSchemaType("quote_withdrawn_v1".to_owned()));
    let quotes_only = Filter::default()
        .with_schema_types(vec![<Quote as gotoes::Payload>::SCHEMA_TYPE.to_owned()]);
    assert_eq!(
        table.ids(vec![quotes_only], latest_of.clone()).await,
        ["q5"]
    );
    let missing_type =
        QueryOptions::default().with_start(Start::LatestOfSchemaType("none_v1".to_owned()));
    assert_eq!(table.ids(Vec::new(), missing_type).await.len(), 5);
    assert!(
        table
            .ids(Vec::new(), QueryOptions::default().with_start(Start::Now))
            .await
            .is_empty()
    );
    let future = QueryOptions::default()
        .with_start(Start::Time(OffsetDateTime::now_utc() + Duration::hours(1)));
    assert!(table.ids(Vec::new(), future).await.is_empty());
    let past =
        QueryOptions::default().with_start(Start::Interval(std::time::Duration::from_hours(1)));
    assert_eq!(table.ids(Vec::new(), past).await.len(), 5);
}

// Go: refuseUncommitted (at_least_sequence.go) on the primary; no Go test
// of the PostgreSQL store's primary outside TestAtLeastSequence's replica
// cases.
#[tokio::test]
async fn given_at_least_a_sequence_never_assigned_then_the_read_is_refused_and_one_assigned_is_read()
 {
    let table = ReadTable::new().await;
    table.append("q1").await;
    table.append("q2").await;
    let at_least = |value| {
        let read = HistoricalRead::default().with_at_least(seq(value));
        QueryOptions::default().with_delivery(Delivery::Historical(read))
    };
    assert_eq!(table.ids(Vec::new(), at_least(2)).await, ["q1", "q2"]);
    let refused = read_all(&table.store, Vec::new(), at_least(3))
        .await
        .expect_err("refused");
    assert_eq!(refused.kind(), StoreErrorKind::SequenceNotCommitted);
    assert_eq!(
        refused.to_string(),
        "the read asked for at least sequence 3, and the highest sequence the store has assigned is 2"
    );
}

// Go: liveRefusal on a store not started (lifecycle.go); no Go test of a
// store with no Start beyond the live-stream lifecycle contract.
#[tokio::test]
async fn given_a_store_not_started_when_a_live_query_is_made_then_each_poll_is_refused() {
    let table = ReadTable::new().await;
    let live = QueryOptions::default().with_delivery(Delivery::Live);
    let mut stream = table.store.query_events(Vec::new(), live).await;
    for _ in 0..2 {
        let refused = poll_next(&mut stream)
            .await
            .expect("an item")
            .expect_err("refused");
        assert!(matches!(refused, Error::StoreNotStarted));
    }
}

// Go: TestPostgresGetEventBySeq_GivenAMissingSequence_WhenRead_ThenReturnsTypedNotFound
#[tokio::test]
async fn given_a_missing_sequence_when_read_by_sequence_then_it_is_not_found() {
    let table = ReadTable::new().await;
    let missing = table
        .store
        .event_by_seq(seq(42))
        .await
        .expect_err("not found");
    assert!(matches!(&missing, Error::EventNotFound(found) if found.seq == seq(42)));
    assert_eq!(missing.to_string(), "event with sequence 42 not found");
    assert_eq!(missing.kind(), StoreErrorKind::EventNotFound);
}

// Go: TestPostgresGetEventBySeq_GivenAnExpiredEvent_WhenRead_ThenReturnsTypedNotFound
#[tokio::test]
async fn given_an_expired_event_when_read_by_sequence_then_it_is_not_found() {
    let table = ReadTable::new().await;
    let expired = OffsetDateTime::now_utc() - Duration::minutes(1);
    let params = quote("expired-event", "delivery-1").with_erasure(ErasureConfig::at(expired));
    let stored = table.store.add_event(params).await.expect("append");
    let missing = table
        .store
        .event_by_seq(stored)
        .await
        .expect_err("not found");
    assert!(matches!(&missing, Error::EventNotFound(found) if found.seq == stored));
    let kept = table.append("kept").await;
    let event = table.store.event_by_seq(kept).await.expect("found");
    assert_eq!(event.metadata.id, "kept");
    assert_eq!(event.data.get(), r#"{"carrier": "parcel_co"}"#);
}

// Go: TestStore_WaitForSequence
#[tokio::test]
async fn given_an_appended_sequence_then_the_wait_returns_and_for_a_later_one_it_waits() {
    let table = ReadTable::new().await;
    let stored = table.append("q1").await;
    table
        .store
        .wait_for_sequence(stored)
        .await
        .expect("visible");
    let later = seq(stored.get() + 10);
    let waited = tokio::time::timeout(
        std::time::Duration::from_millis(100),
        table.store.wait_for_sequence(later),
    )
    .await;
    assert!(
        waited.is_err(),
        "the wait for a later sequence did not end before its deadline"
    );
}

// Go: nextBatch's return once the watermark has reached ToSequence
// (ordered_reader.go): a held sequence above the bound is not waited for.
#[tokio::test]
async fn given_a_held_sequence_above_the_upper_bound_then_the_read_ends_without_waiting() {
    let table = ReadTable::new().await;
    table.append("q1").await;
    let held = table.hold("held").await;
    table.append("q3").await;
    let bounded = QueryOptions::default().with_to_seq(seq(1));
    let read = tokio::time::timeout(
        std::time::Duration::from_millis(300),
        table.ids(Vec::new(), bounded),
    )
    .await;
    assert_eq!(read.expect("did not wait for the held sequence"), ["q1"]);
    held.rollback().await;
}

// Go: resolveDeferredBoundaries (ordered_reader.go), for a read with
// AtLeastSequence, which resolves its boundaries after its check.
#[tokio::test]
async fn given_at_least_and_a_start_at_a_schema_type_then_the_boundary_is_resolved_at_the_first_poll()
 {
    let table = five_events().await;
    let read = HistoricalRead::default().with_at_least(seq(5));
    let options = QueryOptions::default()
        .with_delivery(Delivery::Historical(read))
        .with_start(Start::LatestOfSchemaType("quote_withdrawn_v1".to_owned()));
    assert_eq!(table.ids(Vec::new(), options).await, ["w4", "q5"]);
}

// Go: AddEventBatch through gotoes.EventStore; no Go test of the trait's
// path alone.
#[tokio::test]
async fn given_a_batch_through_the_trait_then_its_sequences_are_returned() {
    let table = ReadTable::new().await;
    let batch: EventBatch = [quote("b1", "delivery-1"), quote("b2", "delivery-1")]
        .into_iter()
        .collect();
    let seqs = EventStore::add_event_batch(&table.store, batch)
        .await
        .expect("appended");
    assert_eq!(seqs, [seq(1), seq(2)]);
}

// Go: GetEventBySeq's failure, "get event by sequence: %w" (store.go).
#[tokio::test]
async fn given_no_table_when_read_by_sequence_then_the_error_names_the_read_and_holds_the_cause() {
    let table = ReadTable::new().await;
    table.execute("DROP TABLE {table}").await;
    let failed = table
        .store
        .event_by_seq(seq(1))
        .await
        .expect_err("no table");
    assert_eq!(
        failed.to_string(),
        format!(
            "get event by sequence: relation \"{}\" does not exist",
            table.table
        )
    );
    let code = std::error::Error::source(&failed)
        .and_then(|source| source.downcast_ref::<tokio_postgres::Error>())
        .and_then(tokio_postgres::Error::code);
    assert_eq!(
        code,
        Some(&tokio_postgres::error::SqlState::UNDEFINED_TABLE)
    );
    assert_eq!(failed.kind(), StoreErrorKind::Other);
}

// Go: GetEventBySeq's "get event by sequence: %w" (store.go), when
// database/sql cannot connect: the source's failure, its cause once.
#[tokio::test]
async fn given_a_source_that_cannot_connect_then_the_read_names_the_call_and_the_cause_once() {
    let table = ReadTable::new().await;
    let (_refusing, port) = crate::database_tests::refusing_port();
    let mut config = tokio_postgres::Config::new();
    config
        .host("127.0.0.1")
        .port(port)
        .user("quotes")
        .dbname("quotes");
    let store = table.store_with(config);
    let failed = store.event_by_seq(seq(1)).await.expect_err("no server");
    let text = failed.to_string();
    assert!(
        text.starts_with("get event by sequence: Error occurred while creating a new object: error connecting to server"),
        "{text}"
    );
    assert_eq!(
        text.matches("error connecting to server").count(),
        1,
        "{text}"
    );
}
