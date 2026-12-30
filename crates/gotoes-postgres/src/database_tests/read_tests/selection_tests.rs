//! What a historical read selects and gives: its starts with filters and
//! bounds, the at-least check, the time start's rounding, the event it
//! reads and the end of its stream. Go: `ordered_reader.go`,
//! `latest_schema.go`, `at_least_sequence.go`, `query_match.go` and
//! `event_scan.go` at d9c89c7; no Go test of the PostgreSQL store covers
//! these cases beyond the contracts the test kit will port.

use std::num::NonZeroU32;

use futures_core::FusedStream;
use gotoes::{
    Delivery, ErasureConfig, EventParams, EventStore, Filter, HistoricalRead, Origin, QueryOptions,
    Start,
};
use time::OffsetDateTime;
use time::macros::datetime;

use super::{Quote, ReadTable, WAIT, Withdrawn, ids_of, seq};
use crate::Store;
use crate::database_tests::{cluster_config, core_store, poll_next, pool};
use crate::fixture_tests::HeldClock;

/// Three quotes, a withdrawal and a quote: sequences 1 to 5.
async fn five_events(table: &ReadTable) {
    for id in ["q1", "q2", "q3"] {
        table.append(id).await;
    }
    withdraw(table, "w4").await;
    table.append("q5").await;
}

async fn withdraw(table: &ReadTable, id: &str) {
    let withdrawn = Withdrawn {
        carrier: "parcel_co".to_owned(),
    };
    let params = EventParams::new("delivery", "delivery-1", withdrawn)
        .with_namespace("quotes")
        .with_id(id);
    table.store.add_event(params).await.expect("append");
}

fn quotes_only() -> Vec<Filter> {
    vec![Filter::default().with_schema_types(["quote_received_v1"])]
}

fn latest_of(schema_type: &str) -> QueryOptions {
    QueryOptions::default().with_start(Start::LatestOfSchemaType(schema_type.to_owned()))
}

fn at_least(value: i64) -> QueryOptions {
    let read = HistoricalRead::default().with_at_least(seq(value));
    QueryOptions::default().with_delivery(Delivery::Historical(read))
}

// Go: startBeforeLatestN with the read's filters.
#[tokio::test]
async fn given_a_filter_then_the_latest_n_are_the_latest_that_match_it() {
    let table = ReadTable::new().await;
    five_events(&table).await;
    let latest_two =
        QueryOptions::default().with_start(Start::LatestN(NonZeroU32::new(2).expect("2")));
    assert_eq!(table.ids(quotes_only(), latest_two).await, ["q3", "q5"]);
}

// Go: resolveLatestSchemaBoundaries with ToSequence.
#[tokio::test]
async fn given_an_upper_bound_then_the_boundary_is_the_latest_of_its_type_at_or_below_it() {
    let table = ReadTable::new().await;
    five_events(&table).await;
    let bounded = latest_of("quote_received_v1").with_to_seq(seq(3));
    assert_eq!(table.ids(Vec::new(), bounded).await, ["q3"]);
}

// Go: waitsBeforeStart and resolveDeferredBoundaries: a read with
// AtLeastSequence resolves its boundaries at its first Next.
#[tokio::test]
async fn given_at_least_then_the_boundary_is_read_at_the_first_poll_not_when_the_query_is_made() {
    let table = ReadTable::new().await;
    five_events(&table).await;
    let read = HistoricalRead::default().with_at_least(seq(5));
    let options = latest_of("quote_withdrawn_v1").with_delivery(Delivery::Historical(read));
    let mut stream = table.store.query_events(Vec::new(), options).await;
    withdraw(&table, "w6").await;
    let first = gotoes_testkit::next_within(&mut stream, WAIT).await;
    assert_eq!(
        first.expect("an item").expect("an event").event.metadata.id,
        "w6"
    );
}

// Go: QueryEvents resolves the boundary of a read without AtLeastSequence
// when the query is made (`resolveLatestSchemaBoundary` at 8fb72a1), so an
// event of the type appended before the first poll is not the boundary.
// New in slice LB1 (`reviews/LB1/adversary.md`, round 1, the survivor).
#[tokio::test]
async fn given_no_at_least_then_the_boundary_is_read_when_the_query_is_made_not_at_the_first_poll()
{
    let table = ReadTable::new().await;
    five_events(&table).await;
    let options = latest_of("quote_withdrawn_v1");
    let mut stream = table.store.query_events(Vec::new(), options).await;
    withdraw(&table, "w6").await;
    let mut read = Vec::new();
    while let Some(item) = gotoes_testkit::next_within(&mut stream, WAIT).await {
        read.push(item.expect("an event").event.metadata.id);
    }
    assert_eq!(read, ["w4", "q5", "w6"]);
}

// Go: resolveLatestSchemaBoundaries' failure, the stream's error
// (stream.NewErrorStream in QueryEvents).
#[tokio::test]
async fn given_no_table_when_a_boundary_is_read_then_the_stream_is_refused_with_its_error() {
    let table = ReadTable::new().await;
    table.execute("DROP TABLE {table}").await;
    let mut stream = table
        .store
        .query_events(Vec::new(), latest_of("quote_received_v1"))
        .await;
    for _ in 0..2 {
        let refused = poll_next(&mut stream)
            .await
            .expect("an item")
            .expect_err("refused");
        assert!(
            refused
                .to_string()
                .starts_with("resolve latest schema boundary for branch 0: "),
            "{refused}"
        );
    }
}

// Go: readSequenceBounds' `assigned`, the identity sequence's last value
// when above the highest row.
#[tokio::test]
async fn given_at_least_a_rolled_back_sequence_then_the_read_is_not_refused() {
    let table = ReadTable::new().await;
    table.append("q1").await;
    table.hold("rolled-back").await.rollback().await;
    assert_eq!(table.ids(Vec::new(), at_least(2)).await, ["q1"]);
}

// Go: roundFromTime, half up, where PostgreSQL would round a finer time
// half to even.
#[tokio::test]
async fn given_a_time_start_half_a_microsecond_after_an_event_then_it_is_rounded_up_past_it() {
    let table = ReadTable::new().await;
    let created = datetime!(2026-12-05 09:00:00.000_002 UTC);
    let store = core_store(
        pool(cluster_config(), 2),
        cluster_config(),
        table.table.clone(),
    )
    .with_clock(HeldClock::wall_at(created));
    store
        .add_event(super::quote("at-two", "delivery-1"))
        .await
        .expect("append");
    let half = QueryOptions::default()
        .with_start(Start::Time(datetime!(2026-12-05 09:00:00.000_002_5 UTC)));
    assert!(ids_of_on(&store, half).await.is_empty());
    let below = QueryOptions::default()
        .with_start(Start::Time(datetime!(2026-12-05 09:00:00.000_001_5 UTC)));
    assert_eq!(ids_of_on(&store, below).await, ["at-two"]);
}

async fn ids_of_on(
    store: &Store<deadpool_postgres::Pool, HeldClock>,
    options: QueryOptions,
) -> Vec<String> {
    let mut stream = store.query_events(Vec::new(), options).await;
    let mut ids = Vec::new();
    while let Some(item) = gotoes_testkit::next_within(&mut stream, WAIT).await {
        ids.push(item.expect("an event").event.metadata.id);
    }
    ids
}

/// Appends an event with every field set; its sequence and expiry.
async fn append_with_every_field(table: &ReadTable) -> (gotoes::Seq, OffsetDateTime) {
    let expires = datetime!(2099-01-02 03:04:05.000_006 UTC);
    let quote = Quote {
        carrier: "parcel_co".to_owned(),
    };
    let params = EventParams::new("shipment", "shipment-9", quote)
        .with_owner("carrier-owner")
        .with_namespace("carrier-quotes")
        .with_id("quote-9")
        .with_erasure(ErasureConfig::at(expires))
        .with_origin(Origin::new("user:dispatcher").with_agent("agent:pricing"));
    (
        table.store.add_event(params).await.expect("append"),
        expires,
    )
}

// Go: scanStored (event_scan.go): every column of the row.
#[tokio::test]
async fn given_an_event_with_every_field_then_the_read_gives_each_as_appended() {
    let table = ReadTable::new().await;
    let (stored, expires) = append_with_every_field(&table).await;
    let read = ids_and_events(&table).await;
    let metadata = &read[0].metadata;
    let got = (
        metadata.seq,
        metadata.id.as_str(),
        metadata.owner.as_str(),
        metadata.namespace.as_str(),
        metadata.aggregate_type.as_str(),
        metadata.aggregate_id.as_str(),
        metadata.schema_type.as_str(),
    );
    assert_eq!(
        got,
        (
            stored,
            "quote-9",
            "carrier-owner",
            "carrier-quotes",
            "shipment",
            "shipment-9",
            "quote_received_v1"
        )
    );
    assert_eq!(
        metadata
            .erasure
            .as_ref()
            .and_then(|erasure| erasure.expires_at),
        Some(expires)
    );
    assert_eq!(
        metadata.origin,
        Origin::new("user:dispatcher").with_agent("agent:pricing")
    );
    let by_seq = table.store.event_by_seq(stored).await.expect("found");
    assert_eq!(by_seq.metadata, read[0].metadata);
}

async fn ids_and_events(table: &ReadTable) -> Vec<gotoes::Event> {
    let read = super::read_all(&table.store, Vec::new(), QueryOptions::default())
        .await
        .expect("read");
    read.into_iter().map(|read| read.event).collect()
}

// Go: postgresHistoricalStream's done (historical_stream.go): once a read
// has ended, every later Next is the end.
#[tokio::test]
async fn given_a_read_to_its_end_then_the_stream_is_terminated_and_stays_ended() {
    let table = ReadTable::new().await;
    table.append("q1").await;
    let mut stream = table
        .store
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    assert!(poll_next(&mut stream).await.expect("an item").is_ok());
    assert!(!stream.is_terminated());
    assert!(poll_next(&mut stream).await.is_none());
    assert!(stream.is_terminated());
    table.append("q2").await;
    assert!(poll_next(&mut stream).await.is_none());
    assert_eq!(
        ids_of(&table.store, Vec::new(), QueryOptions::default()).await,
        ["q1", "q2"]
    );
}
