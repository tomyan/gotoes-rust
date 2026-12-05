//! A checkpoint the server refuses as a write: on a read-only connection
//! (SQLSTATE 25006) and as a role without INSERT (42501). Go's tests of
//! this (`checkpoint_refusal_test.go`, `shared_reader_checkpoint_test.go`)
//! also check the Warn log of a historical read, `OnReaderError` and
//! `Health`, which are slices E3, E5 and E6; here is their checkpoint half:
//! the refusal is returned with its SQLSTATE, nothing is stored, the cache
//! is not raised, and the next call tries again.

use std::error::Error as _;

use tokio_postgres::error::SqlState;

use super::{WatermarkTable, real_now};
use crate::database_tests::{cluster_config, fresh_table_name};
use crate::fixture_tests::seq;
use crate::persisted_watermark::CheckpointError;
use crate::{PostgresStore, TableName};

/// The SQLSTATE of the driver's error a refused checkpoint holds.
fn refused_with(error: &CheckpointError) -> SqlState {
    assert!(
        matches!(error, CheckpointError::Insert { classify: None, .. }),
        "{error:?}"
    );
    error
        .source()
        .and_then(|source| source.downcast_ref::<tokio_postgres::Error>())
        .and_then(tokio_postgres::Error::code)
        .cloned()
        .expect("the driver's error with its SQLSTATE")
}

// Go: the checkpoint halves of
// TestWatermark_GivenAReadOnlyConnection_WhenAReadWouldRecordACheckpoint_ThenTheReadSucceedsAndAWarningNamesTheTable
// and TestWatermark_GivenAReadOnlyConnection_WhenReadsPassSeveralCheckpointIntervals_ThenTheStoreWarnsOnceAndEachReadTriesAgain
// (checkpoint_refusal_test.go).
#[tokio::test]
async fn given_a_read_only_connection_when_a_checkpoint_is_due_then_each_call_is_refused_and_tries_again()
 {
    let table = WatermarkTable::new().await;
    let mut config = cluster_config();
    config.options("-c default_transaction_read_only=on");
    let store = table.store_with(config);

    let first = store
        .record_watermark_if_due(seq(5000), &real_now)
        .await
        .expect_err("read only");
    let second = store
        .record_watermark_if_due(seq(6000), &real_now)
        .await
        .expect_err("tries again");

    assert_eq!(refused_with(&first), SqlState::READ_ONLY_SQL_TRANSACTION);
    assert_eq!(refused_with(&second), SqlState::READ_ONLY_SQL_TRANSACTION);
    assert!(
        first
            .to_string()
            .starts_with("record watermark checkpoint 5000: "),
        "{first}"
    );
    assert!(table.checkpoint_watermarks().await.is_empty());
    assert_eq!(store.cached_persisted_watermark(), None);
}

// Go: the checkpoint halves of
// TestWatermark_GivenARoleWithoutInsert_WhenAHistoricalReadPassesACheckpointInterval_ThenItReturnsEveryEventAndAWarningNamesTheTable
// (checkpoint_refusal_test.go) and of
// TestSharedReader_GivenARoleWithoutInsert_WhenACheckpointIsDue_ThenItsFailuresAccumulateOnTheirOwnBackOffWhileStreamsDeliverAtThePoll
// and TestSharedReader_GivenACheckpointWriteFailedThenSucceeded_WhenALaterOneFails_ThenItIsANewProblem
// (shared_reader_checkpoint_test.go): refused while the role has SELECT
// only, stored once INSERT is granted, refused again once it is revoked.
#[tokio::test]
async fn given_a_role_without_insert_when_a_checkpoint_is_due_then_it_is_refused_until_insert_is_granted()
 {
    let table = WatermarkTable::new().await;
    let (store, role) = store_as_select_only_role(&table).await;
    let grant = format!("GRANT INSERT ON {} TO {role}", table.table);
    let revoke = format!("REVOKE INSERT ON {} FROM {role}", table.table);

    let refused = store
        .record_watermark_if_due(seq(1000), &real_now)
        .await
        .expect_err("no INSERT");
    let cached_after_refusal = store.cached_persisted_watermark();
    let stored_after_refusal = table.checkpoint_watermarks().await;
    table
        .client
        .batch_execute(&grant)
        .await
        .expect("grant INSERT");
    store
        .record_watermark_if_due(seq(1000), &real_now)
        .await
        .expect("granted");
    table
        .client
        .batch_execute(&revoke)
        .await
        .expect("revoke INSERT");
    let later = store
        .record_watermark_if_due(seq(2000), &real_now)
        .await
        .expect_err("revoked");

    assert_eq!(refused_with(&refused), SqlState::INSUFFICIENT_PRIVILEGE);
    assert_eq!(cached_after_refusal, None);
    assert!(stored_after_refusal.is_empty(), "{stored_after_refusal:?}");
    assert_eq!(refused_with(&later), SqlState::INSUFFICIENT_PRIVILEGE);
    assert_eq!(table.checkpoint_watermarks().await, [1000]);
    assert_eq!(store.cached_persisted_watermark(), Some(seq(1000)));
}

/// A store on `table` as a new role with SELECT only on it, and the role's
/// name.
async fn store_as_select_only_role(table: &WatermarkTable) -> (PostgresStore, TableName) {
    let role = fresh_table_name("role_");
    table
        .client
        .batch_execute(&format!(
            "CREATE ROLE {role} LOGIN; GRANT SELECT ON {table} TO {role}",
            table = table.table
        ))
        .await
        .expect("a role with SELECT only");
    let mut config = cluster_config();
    config.user(role.as_str());
    (table.store_with(config), role)
}
