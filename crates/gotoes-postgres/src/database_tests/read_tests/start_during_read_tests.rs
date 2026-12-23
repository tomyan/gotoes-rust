//! A historical read's start asked for while a batch is being read
//! (`gotoes::QueryStart`; `MAPPING.md`, slice Q2): the batch is kept, and
//! its failure is given once the start is known. No Go test: no Go stream
//! reports its start (`GO-FINDINGS.md` 31). Each case is new.

use std::num::NonZeroU32;
use std::pin::Pin;
use std::task::{Context, Waker};

use futures_core::Stream;
use gotoes::{EventStore, QueryOptions, QueryStart, Start};

use super::{ReadTable, seq};
use crate::StoreStream;
use crate::database_tests::poll_next;

fn latest(n: u32) -> QueryOptions {
    QueryOptions::default().with_start(Start::LatestN(NonZeroU32::new(n).expect("not zero")))
}

/// Polls `stream` once, with a waker that does nothing: the read's batch
/// is then in progress, since it waits for the database.
fn begin_batch(stream: &mut StoreStream) {
    let polled = Pin::new(stream).poll_next(&mut Context::from_waker(Waker::noop()));
    assert!(polled.is_pending(), "the batch waits for the database");
}

#[tokio::test]
async fn given_a_batch_in_progress_when_the_start_is_refused_then_the_start_gives_the_failure() {
    let table = ReadTable::new().await;
    for id in ["q1", "q2", "q3", "q4", "q5"] {
        table.append(id).await;
    }
    let (store, grant) = table.select_only_store().await;
    let role = grant.rsplit(' ').next().expect("the role").to_owned();
    let mut stream = store.query_events(Vec::new(), latest(2)).await;
    table
        .execute(&format!("REVOKE SELECT ON {{table}} FROM {role}"))
        .await;
    begin_batch(&mut stream);
    let refused = stream.start_after().await.expect_err("refused");
    assert!(
        refused.to_string().contains("permission denied"),
        "{refused}"
    );
    table
        .execute(&format!("GRANT SELECT ON {{table}} TO {role}"))
        .await;
    assert_eq!(stream.start_after().await.expect("a start"), Some(seq(3)));
    let mut seqs = Vec::new();
    while let Some(item) = poll_next(&mut stream).await {
        seqs.push(item.expect("an event").event.metadata.seq.get());
    }
    assert_eq!(seqs, [4, 5]);
}

#[tokio::test]
async fn given_a_batch_in_progress_that_fails_after_the_start_then_the_start_comes_and_the_failure_next()
 {
    let table = ReadTable::new().await;
    table.append("before").await;
    // One batch of the read is 100 rows (`READ_BATCH_SIZE`), so the row
    // that does not read is the first of the second batch.
    table.append_batch("quote", 100).await;
    table
        .execute(
            "INSERT INTO {table} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
             VALUES ('unreadable', 'ordering', 'infinity', 'quote_received_v1', 'delivery', 'delivery-1', 'quotes', '{}')",
        )
        .await;
    table.append("after").await;
    let mut stream = table.store.query_events(Vec::new(), latest(102)).await;
    for index in 0..100 {
        let item = poll_next(&mut stream).await.expect("an event");
        let id = item.expect("an event").event.metadata.id;
        assert_eq!(id, format!("quote-{index}"));
    }
    begin_batch(&mut stream);
    assert_eq!(stream.start_after().await.expect("a start"), Some(seq(1)));
    let failed = poll_next(&mut stream)
        .await
        .expect("an item")
        .expect_err("the row");
    assert!(failed.to_string().contains("is not a time"), "{failed}");
}
