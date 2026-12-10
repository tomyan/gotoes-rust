//! The public store and stream, on the pool `new` builds: what each passes
//! through from the store core that no other test reads through them.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_core::FusedStream;
use gotoes::{
    Clock, ConsistentSnapshotStore, EventParams, EventStore, Filter, Payload, QueryOptions, Seq,
};
use serde::Serialize;
use tokio_postgres::NoTls;

use super::read_tests::hold;
use super::{WINDOW, applied_table, cluster_config, connect, nothing_within};
use crate::database_tests::stream_ids;
use crate::fixture_tests::SteppingClock;
use crate::{PostgresStore, TableName, Warning};

/// How long a read or an append that must end may take: each ends in
/// milliseconds here, and one that never ends fails at 2 s, well within
/// the run's 30 s.
const DEADLINE: Duration = Duration::from_secs(2);

/// A public store on a new table of the run's cluster, on the clock.
async fn store_with<C: Clock>(clock: C) -> PostgresStore<C> {
    let mut client = connect().await;
    let table = applied_table(&mut client, "test_public_").await;
    PostgresStore::new(cluster_config(), NoTls, table).with_clock(clock)
}

// Go: WaitForSequence's deadline (wait_for_sequence.go), through the
// public store: a sequence never appended is an error once the deadline
// has passed.
#[tokio::test]
async fn given_a_sequence_never_appended_when_waited_for_through_the_public_store_then_it_fails() {
    let store = store_with(SteppingClock::instant_step(Duration::from_secs(5))).await;
    let waited = tokio::time::timeout(
        DEADLINE,
        store.wait_for_sequence(Seq::try_from(99).expect("99")),
    )
    .await
    .expect("the wait ends");
    assert_eq!(
        waited.expect_err("never appended").to_string(),
        "timeout waiting for sequence 99 to become visible on primary"
    );
}

// No Go test: the public stream is terminated once a historical read has
// ended, as the stream core is (`FusedStream`).
#[tokio::test]
async fn given_a_historical_read_of_an_empty_table_through_the_public_store_then_its_stream_ends_terminated()
 {
    let store = store_with(gotoes::SystemClock).await;
    let mut events = store
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    assert!(format!("{store:?}").starts_with("PostgresStore { parts: StoreParts {"));
    assert!(!events.is_terminated());
    assert_eq!(format!("{events:?}"), "QueryStream { state: \"reading\" }");
    let item = gotoes_testkit::next_within(&mut events, DEADLINE).await;
    assert!(item.is_none(), "an empty table has no events");
    assert!(events.is_terminated());
}

/// A carrier's quote.
#[derive(Serialize)]
struct Quote {}

impl Payload for Quote {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

fn quote(id: &str, delivery: &str) -> EventParams<Quote> {
    EventParams::new("delivery", delivery, Quote {})
        .with_namespace("quotes")
        .with_id(id)
}

/// A new table holding `below-hole`, a sequence rolled back, and
/// `above-hole`.
async fn table_with_a_hole() -> TableName {
    let mut client = connect().await;
    let table: TableName = applied_table(&mut client, "test_public_").await;
    let insert = |id: &str| {
        format!(
            "INSERT INTO {table} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
             VALUES ('{id}', 'default', now(), 'quote_received_v1', 'delivery', 'delivery-1', 'quotes', '{{}}')"
        )
    };
    client
        .batch_execute(&insert("below-hole"))
        .await
        .expect("insert");
    hold(&table, "rolled-back", "delivery-1")
        .await
        .rollback()
        .await;
    client
        .batch_execute(&insert("above-hole"))
        .await
        .expect("insert");
    table
}

// Go: warnFillRefusedOnce (historical_refused_fill_test.go), through the
// public store: the handler `with_warning_handler` set is given the
// warning of a fill the read-only connection refused.
#[tokio::test]
async fn given_a_warning_handler_on_the_public_store_then_it_is_given_a_refused_fill() {
    let table = table_with_a_hole().await;
    let mut read_only = cluster_config();
    read_only.options("-c default_transaction_read_only=on");
    let warned = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&warned);
    let store = PostgresStore::new(read_only, NoTls, table)
        .with_warning_handler(move |warning| kept.lock().expect("lock").push(warning));
    let mut events = store
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    let first = gotoes_testkit::next_within(&mut events, DEADLINE)
        .await
        .expect("an item");
    assert_eq!(first.expect("an event").event.metadata.id, "below-hole");
    assert!(
        nothing_within(&mut events, WINDOW).await,
        "the read waits at the hole"
    );
    let warnings = warned.lock().expect("lock");
    assert!(
        matches!(warnings.as_slice(), [Warning::FillRefused(_)]),
        "{warnings:?}"
    );
}

// Go: readSnapshot's QueryEvents with the append's filters, through the
// public store: the builder is given, in the public stream, only the
// events the filters match.
#[tokio::test]
async fn given_filters_on_the_public_store_then_the_snapshot_holds_only_the_events_they_match() {
    let store = store_with(gotoes::SystemClock).await;
    for (id, delivery) in [("out-of-scope", "delivery-9"), ("in-scope", "delivery-1")] {
        store.add_event(quote(id, delivery)).await.expect("append");
    }
    let scope = vec![Filter::default().with_aggregate_ids(["delivery-1"])];
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&seen);
    let built = store.append_event_from_snapshot(scope, move |events| {
        let kept = Arc::clone(&kept);
        async move {
            let ids = stream_ids(events, DEADLINE).await;
            kept.lock().expect("lock").extend(ids);
            Ok::<_, std::convert::Infallible>(quote("rollup", "delivery-rollups"))
        }
    });
    tokio::time::timeout(DEADLINE, built)
        .await
        .expect("the append ends")
        .expect("appended");
    assert_eq!(*seen.lock().expect("lock"), ["in-scope"]);
}
