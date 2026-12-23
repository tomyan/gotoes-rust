//! The shared reader's checkpoint refused as a write, and a start the
//! reader goes on from after a recoverable failure: each attempt is handed
//! to the reader failure handler, the checkpoint on a back-off of its own
//! while streams deliver; and a historical read's refused checkpoint on a
//! started store, which its health reports. Go:
//! `shared_reader_checkpoint_test.go`, `shared_reader_start_test.go` and
//! `checkpoint_refusal_test.go`.

use std::time::Duration;

use gotoes::{EventStore, HealthCondition, Start};
use tokio_postgres::error::SqlState;

use super::{
    LiveTable, Reporting, await_conditions, live, next, reporting, select_only_role, start,
};
use crate::database_tests::read_tests::hold;
use crate::fixture_tests::seq;
use crate::{Next, ReaderFailure, ReaderStep, StartError, Warning};

const ONE_S: Duration = Duration::from_secs(1);

/// A started store on `table` logged in as a role that may only read it.
async fn select_only(table: &LiveTable) -> (Reporting, crate::TableName) {
    let role = select_only_role(table).await;
    let reporting = reporting(table, None, Some(role.as_str()));
    start(&reporting.store).await.expect("the store starts");
    (reporting, role)
}

/// Whether `failure` is a refused checkpoint with `code`, at `attempt`.
fn is_checkpoint_refusal(failure: &ReaderFailure, code: &SqlState, attempt: u32) -> bool {
    failure.step == ReaderStep::Checkpoint
        && failure.attempt.get() == attempt
        && failure.cause.sqlstate() == Some(code)
}

// Go: TestSharedReader_GivenARoleWithoutInsert_WhenACheckpointIsDue_ThenItsFailuresAccumulateOnTheirOwnBackOffWhileStreamsDeliverAtThePoll
#[tokio::test]
async fn given_a_role_without_insert_when_a_checkpoint_is_due_then_its_failures_accumulate_on_their_own_back_off_while_streams_deliver()
 {
    let table = LiveTable::new().await;
    let (reporting, _) = select_only(&table).await;
    let mut stream = reporting
        .store
        .query_events(Vec::new(), live(Start::Now))
        .await;
    table.append_rows(PAST_THE_INTERVAL, 8).await;
    let first = reporting.failures.at_least(1).await[0].clone();
    table.append("after-the-refusal").await;
    for row in 1..=PAST_THE_INTERVAL {
        let event = next(&mut stream).await.expect("a row").event;
        assert_eq!(event.metadata.id, format!("row-{row}"));
    }
    let last = next(&mut stream)
        .await
        .expect("delivered before the back-off ends");
    assert_eq!(last.event.metadata.id, "after-the-refusal");
    let insufficient = SqlState::INSUFFICIENT_PRIVILEGE;
    assert!(is_checkpoint_refusal(&first, &insufficient, 1), "{first:?}");
    assert_eq!(first.next, Next::RetryIn(ONE_S));
    reporting.clock.advance(ONE_S);
    let second = reporting.failures.at_least(2).await[1].clone();
    assert!(
        is_checkpoint_refusal(&second, &insufficient, 2),
        "{second:?}"
    );
    let fields = (second.since, second.next, second.at - first.at);
    assert_eq!(
        fields,
        (
            first.since,
            Next::RetryIn(2 * ONE_S),
            time::Duration::SECOND
        )
    );
}

// Go: TestSharedReader_GivenACheckpointWriteFailedThenSucceeded_WhenALaterOneFails_ThenItIsANewProblem
#[tokio::test]
async fn given_a_checkpoint_write_failed_then_succeeded_when_a_later_one_fails_then_it_is_a_new_problem()
 {
    let table = LiveTable::new().await;
    let (reporting, role) = select_only(&table).await;
    table.append_rows(PAST_THE_INTERVAL, 8).await;
    let first = reporting.failures.at_least(1).await[0].clone();
    grant_insert(&table, &role).await;
    reporting.clock.advance(ONE_S);
    let recorded = tokio::time::timeout(super::BACK_OFF_ASKED, async {
        while checkpoint_rows(&table).await != 1 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });
    recorded.await.expect("the retried checkpoint is written");
    table
        .execute(&format!("REVOKE INSERT ON {{table}} FROM {role}"))
        .await;
    table
        .execute(&format!(
            "INSERT INTO {{table}} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
             SELECT 'second-' || n, 'default', now(), 'quote_received_v1', 'delivery', 'd1', 'quotes', '{{}}'
             FROM generate_series(1, {PAST_THE_INTERVAL}) AS n"
        ))
        .await;
    let later = reporting.failures.at_least(2).await[1].clone();
    let fields = (later.step, later.attempt.get());
    assert_eq!(fields, (ReaderStep::Checkpoint, 1));
    assert!(
        later.since > first.at,
        "the new problem started at {}",
        later.since
    );
}

// Go: TestSharedReader_GivenAReadOnlyConnection_WhenACheckpointIsDue_ThenTheRefusalReachesOnReaderError
// and ..._ThenTheRefusalIsRetriedAfterTheBackOff
#[tokio::test]
async fn given_a_read_only_connection_when_a_checkpoint_is_due_then_the_refusal_is_reported_and_retried_after_the_back_off()
 {
    let table = LiveTable::new().await;
    let reporting = reporting(&table, Some("-c default_transaction_read_only=on"), None);
    start(&reporting.store).await.expect("the store starts");
    table.append_rows(PAST_THE_INTERVAL, 8).await;
    let first = reporting.failures.at_least(1).await[0].clone();
    let read_only = SqlState::READ_ONLY_SQL_TRANSACTION;
    assert!(is_checkpoint_refusal(&first, &read_only, 1), "{first:?}");
    assert_eq!(first.next, Next::RetryIn(ONE_S));
    reporting.clock.advance(ONE_S);
    let second = reporting.failures.at_least(2).await[1].clone();
    assert!(is_checkpoint_refusal(&second, &read_only, 2), "{second:?}");
    let fields = (second.since, second.at - first.at);
    assert_eq!(
        fields,
        (first.since, time::Duration::SECOND),
        "the same problem, a back-off later"
    );
}

// Go: TestStart_GivenARoleWithoutInsertAndACheckpointDue_ThenStartSucceedsAndTheReaderRetriesTheCheckpoint
#[tokio::test]
async fn given_a_role_without_insert_and_a_checkpoint_due_then_start_succeeds_and_the_reader_retries_the_checkpoint()
 {
    let table = LiveTable::new().await;
    table.append_rows(PAST_THE_INTERVAL, 8).await;
    let (reporting, _) = select_only(&table).await;
    let stats = reporting.store.buffer_stats().expect("started");
    assert_eq!(stats.watermark, Some(seq(PAST_THE_INTERVAL)));
    reporting.failures.at_least(1).await;
    reporting.clock.advance(ONE_S);
    let got = reporting.failures.at_least(2).await;
    let insufficient = SqlState::INSUFFICIENT_PRIVILEGE;
    assert!(
        is_checkpoint_refusal(&got[0], &insufficient, 1),
        "{:?}",
        got[0]
    );
    assert!(
        is_checkpoint_refusal(&got[1], &insufficient, 2),
        "{:?}",
        got[1]
    );
    // And the reader delivers what comes after the start.
    let mut stream = reporting
        .store
        .query_events(Vec::new(), live(Start::Now))
        .await;
    table.append("after-start").await;
    let event = next(&mut stream).await.expect("delivered").event;
    assert_eq!(event.metadata.id, "after-start");
}

// Go: TestStart_GivenAReadOnlyConnectionAndAnAppendInFlightBelowACommittedOne_ThenStartSucceedsAndTheStreamDeliversOnceItCommits
#[tokio::test]
async fn given_a_read_only_connection_and_an_append_in_flight_below_a_committed_one_then_start_succeeds_and_the_stream_delivers_once_it_commits()
 {
    let table = LiveTable::new().await;
    let held = hold(&table.table, "in-flight", "delivery-1").await;
    table.append("committed").await;
    let reporting = reporting(&table, Some("-c default_transaction_read_only=on"), None);
    start(&reporting.store)
        .await
        .expect("a refused fill does not fail the start");
    let first = reporting.failures.at_least(1).await[0].clone();
    let fields = (first.step, first.watermark, first.next, first.attempt.get());
    assert_eq!(fields, (ReaderStep::Fill, None, Next::RetryIn(ONE_S), 1));
    let named = format!("fill gap at sequence {}", held.seq);
    assert!(first.cause.to_string().contains(&named), "{}", first.cause);
    let mut stream = reporting
        .store
        .query_events(Vec::new(), live(Start::Beginning))
        .await;
    held.commit().await;
    super::advance_back_off(&reporting.clock, 1).await;
    for id in ["in-flight", "committed"] {
        assert_eq!(
            next(&mut stream)
                .await
                .expect("delivered")
                .event
                .metadata
                .id,
            id
        );
    }
}

// Go: TestStart_GivenARecoverableProofFailure_WhenCloseRacesStart_ThenAFailedStartReportsNothing
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_recoverable_proof_failure_when_close_races_start_then_a_failed_start_reports_nothing()
 {
    let table = LiveTable::new().await;
    let _held = hold(&table.table, "in-flight", "delivery-1").await;
    table.append("committed").await;
    // Each failed start's store and what its handler was given, kept to
    // the end of the test. A closed store may still hold a session: 21
    // failed starts were seen to leave 22 open, so at most 40 here, within
    // PostgreSQL's default limit of 100 for the run's cluster.
    let mut failed = Vec::new();
    for round in 0..40_u64 {
        let reporting = reporting(&table, Some("-c default_transaction_read_only=on"), None);
        let store = std::sync::Arc::new(reporting.store);
        let starting = std::sync::Arc::clone(&store);
        let started = tokio::spawn(async move { starting.start().await });
        tokio::time::sleep(Duration::from_millis(round % 20)).await;
        store.close().await;
        if started.await.expect("the start ends").is_ok() {
            continue;
        }
        failed.push((store, reporting.failures));
    }
    // Go waits 50 ms after each failed start, within which a report handed
    // over would arrive. One wait of 50 ms after the last gives every
    // failed start at least that long, its store still held.
    tokio::time::sleep(Duration::from_millis(50)).await;
    let failed_starts = failed.len();
    let reported = failed
        .iter()
        .filter(|(_, failures)| !failures.all().is_empty())
        .count();
    assert_ne!(failed_starts, 0, "no start failed, so this run cannot tell");
    assert_eq!(
        reported, 0,
        "{reported} of {failed_starts} failed starts reported"
    );
}

/// Checks that the health change handler was given `Degraded` and then
/// `ok`, its last call. Go: `requireOneAnswer` and the states it checks.
async fn handed_on_degraded_then(changes: &super::Kept<gotoes::Health>, ok: &gotoes::Health) {
    let agreed = super::polled(|| (changes.all().last() == Some(ok)).then_some(()));
    assert!(
        agreed.await.is_some(),
        "the handler's last call is the Health"
    );
    let states: Vec<_> = changes.all().iter().map(|health| health.state).collect();
    assert_eq!(
        states,
        [gotoes::HealthState::Degraded, gotoes::HealthState::Ok]
    );
}

// Go: TestWatermark_GivenAStartedStoreOnARoleWithoutInsert_WhenAHistoricalReadsCheckpointIsRefused_ThenHealthReportsItUntilAHistoricalReadRecordsOne
#[tokio::test]
async fn given_a_started_store_on_a_role_without_insert_when_a_historical_reads_checkpoint_is_refused_then_health_reports_it_until_one_is_recorded()
 {
    let table = LiveTable::new().await;
    table.append_rows(PAST_THE_INTERVAL, 8).await;
    let role = select_only_role(&table).await;
    let reporting = reporting(&table, None, Some(role.as_str()));
    let warnings = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let kept = std::sync::Arc::clone(&warnings);
    let store = reporting
        .store
        .with_warning_handler(move |warning| kept.lock().expect("lock").push(warning));
    start(&store).await.expect("the store starts");
    let read = read_all(&store).await;
    assert_eq!(read, usize::try_from(PAST_THE_INTERVAL).expect("small"));
    let refused = await_conditions(&store, &[HealthCondition::WritesRefused]).await;
    let agreed = super::polled(|| (reporting.changes.all().last() == Some(&refused)).then_some(()));
    assert!(
        agreed.await.is_some(),
        "the handler's last call is the Health"
    );
    assert_eq!(
        refused.reasons[0].detail,
        "refused at: checkpoint (SQLSTATE 42501)"
    );
    let warned: Vec<Warning> = warnings.lock().expect("lock").clone();
    assert!(
        !warned
            .iter()
            .any(|w| matches!(w, Warning::CheckpointRefused(_))),
        "{warned:?}"
    );
    grant_insert(&table, &role).await;
    read_all(&store).await;
    assert!(checkpoint_rows(&table).await > 0);
    // The reader's next attempt waits for the clock, which has not moved:
    // the historical read's checkpoint cleared the refusal.
    let ok = await_conditions(&store, &[]).await;
    handed_on_degraded_then(&reporting.changes, &ok).await;
}

// Go: `readServerRole`'s error fails `Start` (server_role.go,
// endpoint_checks.go). Here the role query fails once the schema check has
// passed: the connections search a schema of the test's first, whose
// `pg_is_in_recovery` raises an error.
#[tokio::test]
async fn given_a_server_role_query_that_fails_then_start_fails_naming_it() {
    let table = LiveTable::new().await;
    let trap = crate::database_tests::fresh_table_name("trap_");
    table
        .execute(&format!(
            "CREATE SCHEMA {trap};
             CREATE FUNCTION {trap}.pg_is_in_recovery() RETURNS boolean LANGUAGE plpgsql
             AS $$ BEGIN RAISE EXCEPTION 'no role for this test'; END $$"
        ))
        .await;
    let options = format!("-c search_path={trap},pg_catalog,public");
    let reporting = reporting(&table, Some(&options), None);
    let failed = start(&reporting.store)
        .await
        .expect_err("the role query fails");
    let StartError::ServerRole { table_name, source } = &failed else {
        panic!("not the role's failure: {failed:?}");
    };
    assert_eq!(table_name, &table.table);
    let text = failed.to_string();
    let prefix = format!(
        "postgresstore: ask whether the server of {} on endpoint primary is in recovery or read-only: ",
        table.table
    );
    assert!(
        text.starts_with(&prefix) && text.contains("no role for this test"),
        "{text}"
    );
    let held = std::error::Error::source(&failed).map(ToString::to_string);
    assert_eq!(held, Some(source.to_string()));
    let health = reporting.store.current_health();
    assert_eq!(health.reasons[0].condition, HealthCondition::NotStarted);
}

// Go: `installSharedReader` starts the health before it begins the reader
// (lifecycle.go), so the reader's first report, a recoverable failure of
// the proof at start, finds it started. Run on several worker threads and
// repeated, since the reader's task runs at once on another thread.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_a_fill_refused_at_start_then_the_first_health_handed_on_already_names_it() {
    for _ in 0..5 {
        let table = LiveTable::new().await;
        table.append("first").await;
        table
            .execute("BEGIN; SELECT nextval(pg_get_serial_sequence('{table}', 'seq')); ROLLBACK")
            .await;
        table.append("after-the-hole").await;
        let (reporting, _) = select_only(&table).await;
        let [first] = reporting
            .changes
            .at_least(1)
            .await
            .try_into()
            .expect("one call");
        let detail = &first.reasons[0].detail;
        assert_eq!(detail, "refused at: fill (SQLSTATE 42501)");
    }
}

// The same Go test, its check that the report is the start's own
// (`refused.At.Before(returned)`): the proof's refused fill is reported
// before the running reader takes any connection of its own, which a
// failure the start dropped, met again by the reader's first advance,
// would need.
#[tokio::test]
async fn given_a_fill_refused_at_start_then_its_report_is_the_starts_own() {
    let table = LiveTable::new().await;
    let held = hold(&table.table, "in-flight", "delivery-1").await;
    table.append("committed").await;
    let read_only = Some("-c default_transaction_read_only=on");
    let (store, taken) = super::reader_tests::counted_store(
        &table,
        read_only,
        None,
        crate::database_tests::cluster_config(),
    );
    let seen = super::Kept::new();
    let mut record = seen.handler();
    let counting = std::sync::Arc::clone(&taken);
    let store = store.with_reader_failure_handler(move |failure: ReaderFailure| {
        record((
            failure.attempt.get(),
            counting.load(std::sync::atomic::Ordering::SeqCst),
        ));
    });
    start(&store)
        .await
        .expect("a refused fill does not fail the start");
    let at_start = taken.load(std::sync::atomic::Ordering::SeqCst);
    let first = seen.at_least(1).await[0];
    assert_eq!(
        first,
        (1, at_start),
        "reported before the reader took a connection"
    );
    held.rollback().await;
}

/// More rows than a checkpoint interval, so that the checkpoint is due.
pub(super) const PAST_THE_INTERVAL: i64 = 1001;

/// Lets `role` insert into `table`, its identity sequence included.
pub(super) async fn grant_insert(table: &LiveTable, role: &crate::TableName) {
    table
        .execute(&format!(
            "GRANT INSERT ON {{table}} TO {role};
             DO $$ BEGIN EXECUTE format('GRANT USAGE ON SEQUENCE %s TO {role}', pg_get_serial_sequence('{{table}}', 'seq')); END $$"
        ))
        .await;
}

/// The checkpoint rows in `table`.
pub(super) async fn checkpoint_rows(table: &LiveTable) -> i64 {
    let sql = format!(
        "SELECT COUNT(*) FROM {} WHERE aggregate_type = 'watermark'",
        table.table
    );
    table
        .client
        .query_one(&sql, &[])
        .await
        .expect("count")
        .get(0)
}

/// The events of a historical query of `store` read to its end.
pub(super) async fn read_all<S, C>(store: &crate::Store<S, C>) -> usize
where
    S: crate::ConnectionSource + Clone + 'static,
    C: gotoes::Clock + Clone + 'static,
{
    let mut stream = store
        .query_events(Vec::new(), gotoes::QueryOptions::default())
        .await;
    let mut read = 0;
    while let Some(item) = super::poll_next(&mut stream).await {
        item.expect("an event");
        read += 1;
    }
    read
}
