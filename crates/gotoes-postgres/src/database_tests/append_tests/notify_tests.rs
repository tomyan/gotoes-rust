//! The notification after a committed append: one for each append,
//! carrying its highest sequence, on the table's channel; and an append
//! that stands when the notification fails.

use super::{AppendTable, PreparedEvent, listen_to, notifications_until, test_event};
use crate::database_tests::fresh_table_name;
use crate::driver_error::cause_text;

/// Go's `tenEventBatch`: ten events of one aggregate.
fn ten_event_batch(prefix: &str) -> Vec<PreparedEvent> {
    (0..10)
        .map(|i| test_event(&format!("{prefix}-{i}"), "allowed"))
        .collect()
}

// Go: the database half of TestAddEvent_GivenAStoreOnItsOwnTable_WhenAnEventIsAppended_ThenTheTablesChannelIsNotified
// (notification_channel_test.go). A second append's notification marks
// the end, so the test also sees that the first sent exactly one.
#[tokio::test]
async fn given_a_listener_on_the_tables_channel_when_an_event_is_appended_then_it_is_notified_of_its_sequence()
 {
    // Given
    let table = AppendTable::new("notify_one_").await;
    let (_listener, mut notifications) = listen_to(table.table.as_str()).await;

    // When
    let seq = table.append_seqs(&[test_event("one", "allowed")]).await[0];
    let sentinel = table
        .append_seqs(&[test_event("sentinel", "allowed")])
        .await[0];

    // Then
    assert_eq!(
        notifications_until(&mut notifications, &sentinel.to_string()).await,
        vec![seq.to_string()]
    );
}

// Go: the database half of TestAddEventBatch_GivenAListenerOnTheTablesChannel_WhenTenEventsAreAppended_ThenOneNotificationCarriesTheHighestSequence
// (notification_channel_test.go).
#[tokio::test]
async fn given_a_listener_on_the_tables_channel_when_ten_events_are_appended_then_one_notification_carries_the_highest_sequence()
 {
    // Given
    let table = AppendTable::new("notify_ten_").await;
    let (_listener, mut notifications) = listen_to(table.table.as_str()).await;

    // When a batch of ten is appended, and then one event whose
    // notification marks the end of the batch's
    let seqs = table.append_seqs(&ten_event_batch("batch")).await;
    let sentinel = table
        .append_seqs(&[test_event("sentinel", "allowed")])
        .await[0];

    // Then
    assert_eq!(seqs.len(), 10);
    let highest = seqs.iter().max().expect("ten sequences");
    assert_eq!(
        notifications_until(&mut notifications, &sentinel.to_string()).await,
        vec![highest.to_string()]
    );
}

/// A table in a schema of its own, on a client whose search path puts that
/// schema before `pg_catalog`, where a `pg_notify(text, text)` that raises
/// shadows the built-in one. Go: `storeWhosePgNotifyFails`
/// (`notify_failure_test.go`), whose table is named `events`; the table
/// name here is fresh, as every table of the run's cluster is.
async fn table_whose_pg_notify_fails() -> AppendTable {
    let table = AppendTable::new("notify_fails_").await;
    let schema = fresh_table_name("notify_fails_");
    table
        .client
        .batch_execute(&format!(
            "CREATE SCHEMA {schema};
             CREATE FUNCTION {schema}.pg_notify(channel text, payload text) RETURNS void
                 LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'simulated pg_notify failure'; END $$;
             SET search_path TO {schema}, public, pg_catalog"
        ))
        .await
        .expect("shadow pg_notify");
    table
}

// Go: TestAddEvent_GivenPgNotifyFails_WhenAppending_ThenTheAppendCommitsAndAWarningNamesIt
// (notify_failure_test.go), but for the log. The append stands and returns
// what Go's warning names; writing the warning is slice E2c's.
#[tokio::test]
async fn given_pg_notify_fails_when_appending_then_the_append_commits_and_the_failure_names_it() {
    // Given
    let table = table_whose_pg_notify_fails().await;

    // When
    let appended = table
        .append(&[test_event("one", "allowed")])
        .await
        .expect("the append stands");

    // Then
    assert_eq!(table.rows().await.len(), 1);
    let failure = appended.notify_failure.expect("the notification failed");
    assert_eq!(failure.table_name, table.table);
    assert_eq!(failure.channel, table.table.as_str());
    assert_eq!(failure.sequence, appended.seqs[0]);
    assert_eq!(failure.batch_size, 1);
    assert_eq!(cause_text(&failure.error), "simulated pg_notify failure");
}

// Go: TestAddEventBatch_GivenPgNotifyFails_WhenTenEventsAreAppended_ThenTheAppendCommitsAndOneWarningNamesTheHighestSequenceAndTheBatchSize
// (notify_failure_test.go), but for the log.
#[tokio::test]
async fn given_pg_notify_fails_when_ten_events_are_appended_then_the_append_commits_and_the_failure_names_the_highest_sequence_and_the_batch_size()
 {
    // Given
    let table = table_whose_pg_notify_fails().await;

    // When
    let appended = table
        .append(&ten_event_batch("batch"))
        .await
        .expect("the append stands");

    // Then
    assert_eq!(table.rows().await.len(), 10);
    let failure = appended.notify_failure.expect("the notification failed");
    let highest = *appended.seqs.iter().max().expect("ten sequences");
    assert_eq!(failure.sequence, highest);
    assert_eq!(failure.batch_size, 10);
    assert_eq!(failure.table_name, table.table);
    assert_eq!(failure.channel, table.table.as_str());
    assert_eq!(cause_text(&failure.error), "simulated pg_notify failure");
}
