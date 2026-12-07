//! `start`, `close` and `buffer_stats`.

use gotoes::{Start, StoreError, StoreErrorKind};

use super::{LiveTable, next, quote};
use crate::fixture_tests::seq;
use crate::{Error, ListenStage, StartError, StartStep, Warning};

// Go: TestBufferStats_GivenAnUnstartedStore_ThenEverythingIsZero, where
// Rust gives `None` (idiom finding E-5); and the lifecycle's refusals of a
// live query before `start` and after `close` (store_lifecycle_test.go).
#[tokio::test]
async fn given_an_unstarted_store_then_it_has_no_stats_and_refuses_live_queries() {
    let table = LiveTable::new().await;
    assert!(table.store.buffer_stats().is_none());
    let mut stream = table.stream(Vec::new(), Start::Beginning).await;
    assert!(matches!(
        next(&mut stream).await,
        Err(Error::StoreNotStarted)
    ));
}

// Go: TestBufferStats_GivenAStartedStoreWithAppends_ThenTheWatermarkReachesTheTipAndTheBufferHoldsEveryAppend
#[tokio::test]
async fn given_a_started_store_with_appends_then_the_watermark_reaches_the_tip_and_the_buffer_holds_them()
 {
    let table = LiveTable::started().await;
    let mut stream = table.stream(Vec::new(), Start::Beginning).await;
    for id in ["stats-a", "stats-b", "stats-c"] {
        table.append(id).await;
    }
    for _ in 0..3 {
        next(&mut stream).await.expect("an event");
    }
    let stats = table.store.buffer_stats().expect("started");
    assert_eq!(stats.watermark, Some(seq(3)));
    assert_eq!(stats.entries, 3);
    assert_eq!(stats.held, Some(seq(1)..=seq(3)));
    let stored: i64 = table
        .client
        .query_one(
            &format!(
                "SELECT sum(octet_length(data::text))::bigint FROM {}",
                table.table
            ),
            &[],
        )
        .await
        .expect("sum the payloads")
        .get(0);
    assert_eq!(i64::try_from(stats.bytes).expect("small"), stored);
}

// Go: the lifecycle's refusals of a second `Start` and of `Start` after
// `Close` (store_lifecycle_test.go, `store.Lifecycle.startRefusal`), and
// `Close` ending a live stream and refusing later live queries.
#[tokio::test]
async fn given_a_started_store_when_started_again_and_closed_then_each_is_refused_and_streams_end()
{
    let table = LiveTable::started().await;
    let again = super::start(&table.store)
        .await
        .expect_err("started already");
    assert!(matches!(again, StartError::AlreadyStarted));
    assert_eq!(again.to_string(), "postgresstore: store already started");
    let mut open = table.stream(Vec::new(), Start::Now).await;
    table.store.close().await;
    assert!(matches!(next(&mut open).await, Err(Error::StreamClosed)));
    assert!(matches!(next(&mut open).await, Err(Error::StreamClosed)));
    let mut later = table.stream(Vec::new(), Start::Beginning).await;
    let refused = next(&mut later).await.expect_err("closed");
    assert_eq!(refused.kind(), StoreErrorKind::StoreClosed);
    let after = super::start(&table.store).await.expect_err("closed");
    assert_eq!(
        after.to_string(),
        "postgresstore: store closed; a closed store cannot be started"
    );
    assert!(
        table.store.buffer_stats().is_some(),
        "the last state is kept"
    );
    table.store.close().await;
    let stored = table.append("after-close").await;
    assert_eq!(stored, seq(1), "appends still work");
}

// Go: TestStart_GivenATableThatDiffersFromApplySchema_* and the missing
// table of start_schema_check_test.go, through `start`, with Go's
// endpoint prefix; the store stays unstarted.
#[tokio::test]
async fn given_a_table_that_is_missing_or_differs_when_started_then_start_refuses_it_naming_the_table()
 {
    let table = LiveTable::new().await;
    table.execute("DROP INDEX idx_{table}_namespace").await;
    let differs = super::start(&table.store)
        .await
        .expect_err("the index is missing");
    let StartError::TableDiffers {
        table_name,
        differences,
    } = &differs
    else {
        panic!("{differs:?}");
    };
    assert_eq!(table_name, &table.table);
    assert!(!differences.is_empty());
    assert!(differs.to_string().starts_with(&format!(
        "postgresstore: on endpoint primary: table {} does not match the schema ApplySchema produces (run ApplySchema): ",
        table.table
    )));
    table.execute("DROP TABLE {table}").await;
    let missing = super::start(&table.store).await.expect_err("no table");
    assert!(
        matches!(&missing, StartError::TableMissing { table_name } if *table_name == table.table)
    );
    assert_eq!(
        missing.to_string(),
        format!(
            "postgresstore: on endpoint primary: table {} does not exist; run ApplySchema",
            table.table
        )
    );
    assert!(table.store.buffer_stats().is_none(), "not started");
}

// Go: TestStart_GivenAFailedStart_WhenTheSchemaIsFixed_ThenStartSucceeds,
// with an index dropped where Go drops `origin_agent`: `apply_schema` has
// no origin migration to add the column back (MAPPING.md, `migrateOrigin`).
#[tokio::test]
async fn given_a_refused_start_when_the_schema_is_fixed_then_live_reads_wait_for_a_start_that_succeeds()
 {
    let table = LiveTable::new().await;
    table.execute("DROP INDEX idx_{table}_namespace").await;
    super::start(&table.store)
        .await
        .expect_err("an index is missing");
    let mut refused = table.stream(Vec::new(), Start::Beginning).await;
    assert!(matches!(
        next(&mut refused).await,
        Err(Error::StoreNotStarted)
    ));
    let mut client = crate::database_tests::connect().await;
    crate::apply_schema(&mut client, &table.table)
        .await
        .expect("the schema applies");
    super::start(&table.store)
        .await
        .expect("the store starts once the schema is fixed");
    table.store.close().await;
}

// Go: TestStart_GivenAMalformedCheckpoint_ThenStartFailsNamingIt
#[tokio::test]
async fn given_a_malformed_checkpoint_when_started_then_start_fails_naming_the_step() {
    let table = LiveTable::new().await;
    table
        .execute(
            "INSERT INTO {table} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
             VALUES ('contiguous-bad', 'system', now(), 'gap_filled_checkpoint_v1', 'watermark', 'contiguous', 'system', '{\"checkpoint_seq\": \"x\"}')",
        )
        .await;
    let failed = table
        .store
        .start()
        .await
        .expect_err("a malformed checkpoint");
    assert!(
        matches!(
            &failed,
            StartError::Reader {
                step: StartStep::LoadWatermark,
                ..
            }
        ),
        "{failed:?}"
    );
    assert!(
        failed.to_string().starts_with(&format!(
            "postgresstore: start the shared reader on {}: ",
            table.table
        )),
        "{failed}"
    );
    assert!(std::error::Error::source(&failed).is_some());
    assert!(table.store.buffer_stats().is_none(), "not started");
}

// Go: TestStart_GivenTheListenerIsRefused_ThenStartReturnsNilAtOnceAndAWarningNamesTheTableAndTheError
// (a port nothing listens on, where Go's proxy closes the connection), and
// the reader's poll delivering meanwhile.
#[tokio::test]
async fn given_the_listener_is_refused_when_started_then_start_succeeds_warns_and_streams_deliver_by_polling()
 {
    let closed = std::net::TcpListener::bind("127.0.0.1:0").expect("bind a port");
    let port = closed.local_addr().expect("its address").port();
    drop(closed);
    let mut listen = tokio_postgres::Config::new();
    listen.host("127.0.0.1").port(port).user("quotes");
    let table = LiveTable::listening_with(listen).await;
    super::start(&table.store)
        .await
        .expect("start does not fail");
    let warned = table.warnings.lock().expect("lock").clone();
    let [Warning::ListenFailed(failure)] = warned.as_slice() else {
        panic!("one warning: {warned:?}");
    };
    assert_eq!(failure.stage, ListenStage::AtStart);
    assert_eq!(failure.table, table.table);
    assert!(
        table.warned()[0].starts_with(
            "postgresstore: the store's LISTEN connection could not be opened at Start;"
        ),
        "{:?}",
        table.warned()
    );
    let mut stream = table.stream(Vec::new(), Start::Now).await;
    table
        .store
        .add_event(quote("polled"))
        .await
        .expect("append");
    let event = next(&mut stream).await.expect("delivered by the poll");
    assert_eq!(event.event.metadata.id, "polled");
}

// Go: TestBufferPrefill_GivenARolledBackHoleAndNoCheckpoint_WhenStarted_ThenTheProofFillsTheHoleAndTheReaderRecordsACheckpoint
// (the reader's half; the proof's is in `reader_step_tests.rs`): with no
// checkpoint and 1,001 rows, the running reader records one, 1,000 past
// the persisted watermark of none.
#[tokio::test]
async fn given_a_thousand_rows_and_no_checkpoint_when_started_then_the_running_reader_records_one()
{
    let table = LiveTable::new().await;
    table.append_rows(1001, 8).await;
    super::start(&table.store).await.expect("the store starts");
    let count = || async {
        table
            .client
            .query_one(
                &format!(
                    "SELECT COUNT(*) FROM {} WHERE aggregate_type = 'watermark'",
                    table.table
                ),
                &[],
            )
            .await
            .expect("count the checkpoints")
            .get::<_, i64>(0)
    };
    let recorded = tokio::time::timeout(super::DELIVERY, async {
        while count().await == 0 {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(
        recorded.is_ok(),
        "no checkpoint 1,000 past the persisted value"
    );
    // Go's `require.Never` of a second checkpoint, over 300 ms at 50 ms.
    for _ in 0..6 {
        assert_eq!(count().await, 1, "a second checkpoint");
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let stats = table.store.buffer_stats().expect("started");
    assert!(stats.watermark >= Some(seq(1001)), "{stats:?}");
    assert_eq!(
        stats.entries, 1000,
        "the checkpoint is internal and not buffered"
    );
}
