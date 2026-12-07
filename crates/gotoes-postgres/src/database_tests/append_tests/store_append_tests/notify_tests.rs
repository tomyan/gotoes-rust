//! The notification after a committed append, through the store: one per
//! append on the table's channel, and the warning when it fails.

use gotoes::{EventBatch, EventParams, Seq};

use super::{AppendTable, TestEvent, Warnings, batch_params, pool_from, store_on};
use crate::database_tests::append_tests::{listen_to, notifications_until};
use crate::database_tests::{cluster_config, fresh_table_name};
use crate::driver_error::cause_text;
use crate::{PostgresStore, Warning};

/// Go's `tenEventBatch`: ten events of one aggregate.
fn ten_event_batch(prefix: &str) -> EventBatch {
    (0..10)
        .map(|i| batch_params(&format!("{prefix}-{i}"), "allowed"))
        .collect()
}

/// Go's `ownedEvent(id, owner)`, as `notify_failure_test.go` appends it.
fn owned_event(id: &str) -> EventParams<TestEvent> {
    batch_params(id, "allowed").with_owner("allowed")
}

// Go: TestAddEvent_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified
// (notification_channel_test.go). A second append's notification marks
// the end, so the test also sees that the first sent exactly one.
#[tokio::test]
async fn given_a_store_on_its_own_table_when_an_event_is_appended_then_the_tables_channel_is_notified()
 {
    // Given
    let table = AppendTable::new("store_notify_one_").await;
    let (store, _) = store_on(&table);
    let (_listener, mut notifications) = listen_to(table.table.as_str()).await;

    // When
    let seq = store.add_event(owned_event("one")).await.expect("appended");
    let sentinel = store
        .add_event(owned_event("sentinel"))
        .await
        .expect("appended");

    // Then
    assert_eq!(
        notifications_until(&mut notifications, &sentinel.to_string()).await,
        [seq.to_string()]
    );
}

// Go: TestAddEventBatch_GivenAListenerOnTheTablesChannel_WhenTenEventsAreAppended_ThenOneNotificationCarriesTheHighestSequence
// (notification_channel_test.go).
#[tokio::test]
async fn given_a_listener_when_ten_events_are_appended_then_one_notification_carries_the_highest_sequence()
 {
    // Given
    let table = AppendTable::new("store_notify_ten_").await;
    let (store, _) = store_on(&table);
    let (_listener, mut notifications) = listen_to(table.table.as_str()).await;

    // When
    let seqs = store
        .add_event_batch(ten_event_batch("batch"))
        .await
        .expect("appended");
    let sentinel = store
        .add_event(owned_event("sentinel"))
        .await
        .expect("appended");

    // Then
    assert_eq!(seqs.len(), 10);
    let highest = seqs.iter().max().expect("ten sequences");
    assert_eq!(
        notifications_until(&mut notifications, &sentinel.to_string()).await,
        [highest.to_string()]
    );
}

/// A table, and the configuration of connections that find a
/// `pg_notify(text, text)` that raises before the built-in one: a schema
/// of its own holds it, and the connections put that schema first on
/// their search path. The table is made in `public`, where the store finds
/// it. Go: `storeWhosePgNotifyFails` (`notify_failure_test.go`), whose
/// table is named `events`; the table name here is fresh, as every table
/// of the run's cluster is.
async fn table_whose_pg_notify_fails() -> (AppendTable, tokio_postgres::Config) {
    let table = AppendTable::new("store_notify_fails_").await;
    let schema = fresh_table_name("notify_fails_");
    table
        .client
        .batch_execute(&format!(
            "CREATE SCHEMA {schema};
             CREATE FUNCTION {schema}.pg_notify(channel text, payload text) RETURNS void
                 LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'simulated pg_notify failure'; END $$"
        ))
        .await
        .expect("shadow pg_notify");
    let mut config = cluster_config();
    config.options(format!("-c search_path={schema},public,pg_catalog"));
    (table, config)
}

/// A store on `table` whose connections are made from `config`, and the
/// warnings its handler is given.
fn store_with_warnings(
    table: &AppendTable,
    config: tokio_postgres::Config,
) -> (PostgresStore, Warnings) {
    let warnings = Warnings::default();
    let store = PostgresStore::from_source(
        pool_from(config, 1),
        cluster_config(),
        tokio_postgres::NoTls,
        table.table.clone(),
    )
    .with_warning_handler(warnings.handler());
    (store, warnings)
}

/// The one failed notification among `warnings`, checked against what Go's
/// `requireNotifyWarning` reads from its log line: the table, its channel,
/// the sequence and the error's text.
fn the_notify_failure(warnings: &[Warning], table: &AppendTable, seq: Seq, batch_size: usize) {
    let [Warning::NotifyFailed(failure)] = warnings else {
        panic!("want one failed notification, got {warnings:?}");
    };
    assert_eq!(failure.table, table.table);
    assert_eq!(failure.channel, table.table.as_str());
    assert_eq!(failure.seq, seq);
    assert_eq!(failure.batch_size, batch_size);
    assert_eq!(cause_text(&failure.error), "simulated pg_notify failure");
    let text = warnings[0].to_string();
    assert!(
        text.starts_with("append committed but its notification failed"),
        "{text}"
    );
    assert!(text.contains(&format!("sequence {seq}")), "{text}");
}

// Go: TestAddEvent_GivenPgNotifyFails_WhenAppending_ThenTheAppendCommitsAndAWarningNamesIt
// (notify_failure_test.go).
#[tokio::test]
async fn given_pg_notify_fails_when_appending_then_the_append_commits_and_a_warning_names_it() {
    // Given
    let (table, config) = table_whose_pg_notify_fails().await;
    let (store, warnings) = store_with_warnings(&table, config);

    // When
    let seq = store.add_event(owned_event("one")).await;

    // Then the append stands, and the failed notification is reported
    let seq = seq.expect("the append stands");
    assert_eq!(table.rows().await.len(), 1);
    the_notify_failure(&warnings.taken(), &table, seq, 1);
}

// Go: TestAddEventBatch_GivenPgNotifyFails_WhenTenEventsAreAppended_ThenTheAppendCommitsAndOneWarningNamesTheHighestSequenceAndTheBatchSize
// (notify_failure_test.go).
#[tokio::test]
async fn given_pg_notify_fails_when_ten_events_are_appended_then_one_warning_names_the_highest_sequence_and_the_batch_size()
 {
    // Given
    let (table, config) = table_whose_pg_notify_fails().await;
    let (store, warnings) = store_with_warnings(&table, config);

    // When
    let seqs = store.add_event_batch(ten_event_batch("batch")).await;

    // Then the append stands, and the one failed notification is reported
    let seqs = seqs.expect("the append stands");
    assert_eq!(table.rows().await.len(), 10);
    let highest = *seqs.iter().max().expect("ten sequences");
    the_notify_failure(&warnings.taken(), &table, highest, 10);
}

// No Go test: Go always logs; here a store with no handler drops the
// warning (founder decision 3), and the append stands.
#[tokio::test]
async fn given_pg_notify_fails_and_no_handler_when_appending_then_the_append_stands() {
    // Given
    let (table, config) = table_whose_pg_notify_fails().await;
    let store = PostgresStore::from_source(
        pool_from(config, 1),
        cluster_config(),
        tokio_postgres::NoTls,
        table.table.clone(),
    );

    // When
    let seq = store.add_event(owned_event("one")).await;

    // Then
    assert!(seq.is_ok(), "{seq:?}");
    assert_eq!(table.rows().await.len(), 1);
}

/// Appends `id` through the snapshot append, its builder reading nothing.
async fn snapshot_append(store: &PostgresStore, id: &str) -> Result<Seq, crate::Error> {
    use gotoes::ConsistentSnapshotStore as _;
    let id = id.to_owned();
    let appended = store.append_event_from_snapshot(Vec::new(), move |_| {
        let params = owned_event(&id);
        async move { Ok::<_, std::convert::Infallible>(params) }
    });
    tokio::time::timeout(super::WAIT, appended)
        .await
        .expect("in time")
        .map_err(|error| match error {
            gotoes::SnapshotError::Store(error) => error,
            gotoes::SnapshotError::Build(never) => match never {},
        })
}

// Go: TestAppendEventFromSnapshot_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified
// (notification_channel_test.go).
#[tokio::test]
async fn given_a_store_on_its_own_table_when_a_snapshot_append_stores_then_the_tables_channel_is_notified()
 {
    let table = AppendTable::new("snapshot_notify_one_").await;
    let (store, _) = store_on(&table);
    let (_listener, mut notifications) = listen_to(table.table.as_str()).await;
    let seq = snapshot_append(&store, "one").await.expect("appended");
    let sentinel = store
        .add_event(owned_event("sentinel"))
        .await
        .expect("appended");
    assert_eq!(
        notifications_until(&mut notifications, &sentinel.to_string()).await,
        [seq.to_string()]
    );
}

// Go: TestAppendEventFromSnapshot_GivenPgNotifyFails_WhenAppending_ThenTheAppendCommitsAndAWarningNamesIt
// (notify_failure_test.go).
#[tokio::test]
async fn given_pg_notify_fails_when_a_snapshot_append_stores_then_it_commits_and_a_warning_names_it()
 {
    let (table, config) = table_whose_pg_notify_fails().await;
    let (store, warnings) = store_with_warnings(&table, config);
    let seq = snapshot_append(&store, "one")
        .await
        .expect("the append stands");
    assert_eq!(table.rows().await.len(), 1);
    the_notify_failure(&warnings.taken(), &table, seq, 1);
}
