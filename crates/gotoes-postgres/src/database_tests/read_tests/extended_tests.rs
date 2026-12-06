//! Go's `store_extended_test.go` (d9c89c7): the read cases.

use std::num::NonZeroU32;

use gotoes::{Filter, QueryOptions, Start, StreamPosition, StreamState};

use super::{ReadTable, WAIT, quote, read_all, seq};

/// Appends five quotes, one for each of Go's (namespace, aggregate type,
/// aggregate id) rows, with ids `event1` to `event5`.
async fn five_quotes(table: &ReadTable) {
    let rows = [
        ("ns1", "type1", "id1"),
        ("ns1", "type1", "id2"),
        ("ns1", "type2", "id3"),
        ("ns2", "type1", "id4"),
        ("ns2", "type2", "id5"),
    ];
    for (index, (namespace, aggregate_type, aggregate_id)) in rows.into_iter().enumerate() {
        let params = gotoes::EventParams::new(
            aggregate_type,
            aggregate_id,
            super::Quote {
                carrier: "parcel_co".to_owned(),
            },
        )
        .with_namespace(namespace)
        .with_id(format!("event{}", index + 1));
        table.store.add_event(params).await.expect("append");
    }
}

// Go: TestStore_QueryEvents_ComplexFilters
#[tokio::test]
async fn given_five_events_when_read_with_each_filter_then_each_selects_gos_events() {
    let table = ReadTable::new().await;
    five_quotes(&table).await;
    let cases = [
        (
            Filter::default().with_schema_types(["quote_received_v1"]),
            vec!["event1", "event2", "event3", "event4", "event5"],
        ),
        (
            Filter::default()
                .with_namespace("ns1")
                .with_aggregate_type("type1"),
            vec!["event1", "event2"],
        ),
        (
            Filter::default().with_aggregate_ids(["id1", "id4"]),
            vec!["event1", "event4"],
        ),
        (
            Filter::default().with_aggregate_ids(["id1", "id3", "id5"]),
            vec!["event1", "event3", "event5"],
        ),
    ];
    for (filter, want) in cases {
        assert_eq!(table.ids(vec![filter], QueryOptions::default()).await, want);
    }
}

// Go: TestStore_QueryEvents_Pagination
#[tokio::test]
async fn given_ten_events_then_the_latest_three_and_those_after_five_are_read() {
    let table = ReadTable::new().await;
    for index in 0..10 {
        table
            .store
            .add_event(quote(&format!("event-{index}"), &format!("id-{index}")))
            .await
            .expect("append");
    }
    let latest = QueryOptions::default().with_start(Start::LatestN(NonZeroU32::new(3).expect("3")));
    assert_eq!(table.ids(Vec::new(), latest).await.len(), 3);
    let after = QueryOptions::default().with_start(Start::AfterSeq(seq(5)));
    let read = read_all(&table.store, Vec::new(), after)
        .await
        .expect("read");
    assert!(!read.is_empty() && read.iter().all(|read| read.event.metadata.seq > seq(5)));
}

// Go: TestStore_StreamPosition
#[tokio::test]
async fn given_five_events_then_each_carries_its_sequence_as_its_position() {
    let table = ReadTable::new().await;
    for index in 0..5 {
        table
            .store
            .add_event(quote(&format!("event-{index}"), &format!("id-{index}")))
            .await
            .expect("append");
    }
    let read = read_all(&table.store, Vec::new(), QueryOptions::default())
        .await
        .expect("read");
    let positions: Vec<i64> = read
        .iter()
        .filter_map(|read| read.state.position.seq)
        .map(gotoes::Seq::get)
        .collect();
    assert_eq!(positions, [1, 2, 3, 4, 5]);
    for read in &read {
        let metadata = &read.event.metadata;
        let position = StreamPosition::default()
            .with_seq(metadata.seq)
            .with_timestamp(metadata.created);
        assert_eq!(read.state, StreamState::default().with_position(position));
    }
}

/// Go's writer goroutine: ten appends.
async fn write_ten(store: crate::PostgresStore, writer: usize) -> Result<(), String> {
    for index in 0..10 {
        let params = quote(
            &format!("write-{writer}-{index}"),
            &format!("w{writer}-{index}"),
        );
        store
            .add_event(params)
            .await
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

// Go: TestStore_ConcurrentOperations
#[tokio::test]
async fn given_five_writers_and_three_readers_at_once_then_each_finishes_without_an_error() {
    let table = ReadTable::new().await;
    let mut tasks = Vec::new();
    for writer in 0..5 {
        let store = table.store.handle();
        tasks.push(tokio::spawn(write_ten(store, writer)));
    }
    for _ in 0..3 {
        let store = table.store.handle();
        tasks.push(tokio::spawn(async move {
            let latest = QueryOptions::default()
                .with_start(Start::LatestN(NonZeroU32::new(20).expect("20")));
            read_all(&store, Vec::new(), latest)
                .await
                .map(drop)
                .map_err(|error| error.to_string())
        }));
    }
    for task in tasks {
        let outcome = tokio::time::timeout(WAIT, task)
            .await
            .expect("in time")
            .expect("the task");
        assert_eq!(outcome, Ok(()));
    }
    assert_eq!(table.count("schema_type = 'quote_received_v1'").await, 50);
}
