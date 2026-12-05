//! What the stream gives after a failure, as Go's historical stream does:
//! a row that does not read is returned after the events before it, and
//! then from every later poll (`orderedReader.failure`,
//! `ordered_reader.go`); any other failure is returned once, and the next
//! poll reads again (Go's next `Next`).

use gotoes::{EventStore, QueryOptions};

use super::{ReadTable, WAIT, next};
use crate::QueryStream;

/// A row whose `created` is `infinity`, which no time holds, so that it
/// does not read as an event.
async fn unreadable_row(table: &ReadTable) {
    table
        .execute(
            "INSERT INTO {table} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
             VALUES ('unreadable', 'ordering', 'infinity', 'quote_received_v1', 'delivery', 'delivery-1', 'quotes', '{}')",
        )
        .await;
}

/// The next item: an event's id, or an error's text.
async fn next_item(stream: &mut QueryStream) -> Option<Result<String, String>> {
    let item = tokio::time::timeout(WAIT, next(stream))
        .await
        .expect("in time")?;
    Some(
        item.map(|read| read.event.metadata.id)
            .map_err(|error| error.to_string()),
    )
}

// Go: readMatching and nextBatchBelow (ordered_reader.go), a row that does
// not scan; no Go test of the PostgreSQL store's.
#[tokio::test]
async fn given_a_row_that_does_not_read_then_the_events_before_it_come_and_then_its_error_on_every_poll()
 {
    let table = ReadTable::new().await;
    table.append("before").await;
    unreadable_row(&table).await;
    table.append("after").await;
    let mut stream = table
        .store
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    assert_eq!(next_item(&mut stream).await, Some(Ok("before".to_owned())));
    for _ in 0..2 {
        let failed = next_item(&mut stream)
            .await
            .expect("an item")
            .expect_err("the row");
        assert!(failed.contains("is not a time"), "{failed}");
    }
}

// Go: nextBatchBelow (ordered_reader.go), whose loop returns the failure at
// once when no event came before the row; no Go test.
#[tokio::test]
async fn given_a_first_row_that_does_not_read_then_its_error_is_the_first_item() {
    let table = ReadTable::new().await;
    unreadable_row(&table).await;
    table.append("after").await;
    let mut stream = table
        .store
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    for _ in 0..2 {
        assert!(next_item(&mut stream).await.expect("an item").is_err());
    }
}

// Go: postgresHistoricalStream.next (historical_stream.go), whose next
// `Next` after a failed read reads again; no Go test.
#[tokio::test]
async fn given_a_read_that_fails_once_then_the_next_poll_reads_again() {
    let table = ReadTable::new().await;
    table.append("quote").await;
    let (store, grant) = table.select_only_store().await;
    let role = grant.rsplit(' ').next().expect("the role").to_owned();
    let mut stream = store
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    table
        .execute(&format!("REVOKE SELECT ON {{table}} FROM {role}"))
        .await;
    let failed = next_item(&mut stream)
        .await
        .expect("an item")
        .expect_err("refused");
    assert!(failed.contains("permission denied"), "{failed}");
    table
        .execute(&format!("GRANT SELECT ON {{table}} TO {role}"))
        .await;
    assert_eq!(next_item(&mut stream).await, Some(Ok("quote".to_owned())));
    assert_eq!(next_item(&mut stream).await, None);
}
