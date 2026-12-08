//! The reader failure handler: what it is given when the reader stops, when
//! it is called, and that it may close the store; and what a live stream
//! yields when the reader stops under it. Go: `shared_reader_callback_test.go`,
//! and the rest of `shared_reader_failure_test.go`.

use std::num::NonZeroUsize;
use std::sync::{Arc, OnceLock, Weak};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use futures_core::Stream;
use gotoes::{EventStore, Start};
use tokio_postgres::error::SqlState;

use super::{
    DELIVERY, Kept, LiveTable, WINDOW, back_offs, lock_table, next, quote, reporting, start,
};
use crate::database_tests::cluster_config;
use crate::{Error, LogLevel, Next, ReaderFailure, ReaderStep, Store, StoreStream};

/// Drops `table` under its started store's reader and returns the
/// reader's failure, read from a live stream that was waiting at the tip.
/// Go: `dropTableUnderTheReader`.
async fn drop_table_under_the_reader<S, C>(table: &LiveTable, store: &Store<S, C>) -> Error
where
    S: crate::ConnectionSource + Clone + 'static,
    C: gotoes::Clock + Clone + 'static,
{
    let mut waiting = store
        .query_events(Vec::new(), super::live(Start::Now))
        .await;
    table.execute("DROP TABLE {table}").await;
    next(&mut waiting).await.expect_err("the reader's failure")
}

/// The reader's failure on the dropped table, SQLSTATE 42P01, stopped at
/// `watermark`. Go: `requireReaderFailure`.
fn is_reader_failure(error: &Error, table: &LiveTable, watermark: i64) -> bool {
    let named = format!(
        "the shared reader on {} stopped at sequence {watermark}",
        table.table
    );
    matches!(error, Error::Read(_))
        && super::failure_tests::sqlstate(error) == Some(SqlState::UNDEFINED_TABLE)
        && error.to_string().contains(&named)
}

// Go: TestSharedReader_WhenItFailsUnrecoverably_ThenOnReaderErrorReceivesTheFailureMarkedUnrecoverable,
// and the log half of TestSharedReader_WhenItFails_ThenItLogsTheFailureAtErrorAndClosesItsListenerConnection:
// one report, marked stopped, which Go's default handler logs at Error.
#[tokio::test]
async fn given_the_reader_fails_unrecoverably_then_the_handler_receives_it_once_marked_stopped() {
    let table = LiveTable::new().await;
    let reporting = reporting(&table, None, None);
    start(&reporting.store).await.expect("the store starts");
    drop_table_under_the_reader(&table, &reporting.store).await;
    let got = reporting.failures.at_least(1).await;
    tokio::time::sleep(WINDOW).await;
    let [failure] = reporting
        .failures
        .all()
        .try_into()
        .unwrap_or_else(|all: Vec<ReaderFailure>| panic!("one report: {all:?}"));
    assert_eq!(got.len(), 1);
    let fields = (
        failure.next,
        failure.attempt.get(),
        failure.table.clone(),
        failure.step,
    );
    assert_eq!(
        fields,
        (Next::Stopped, 1, table.table.clone(), ReaderStep::Read)
    );
    assert_eq!(failure.cause.sqlstate(), Some(&SqlState::UNDEFINED_TABLE));
    assert_eq!(failure.log_level(), LogLevel::Error);
    assert_eq!(
        failure.log_message(),
        "shared reader stopped: retrying cannot fix the failure; live reads return it until Close"
    );
}

/// Polls `stream` once, with no waker to wake it again.
fn poll_once(stream: &mut StoreStream) -> Poll<Option<Result<gotoes::StreamEvent, Error>>> {
    let mut context = Context::from_waker(Waker::noop());
    std::pin::Pin::new(stream).poll_next(&mut context)
}

/// The store a handler reaches, filled once the store is in an `Arc`.
type Reached = Arc<OnceLock<Weak<Store>>>;

/// A started store on `table` whose reader failure handler runs `handle`
/// with the store. Go: `storeWithCallback`.
async fn store_with_handler(
    table: &LiveTable,
    mut handle: impl FnMut(&Store, &ReaderFailure) + Send + 'static,
) -> Arc<Store> {
    let reached: Reached = Arc::default();
    let reaching = Arc::clone(&reached);
    let store = Store::from_source(
        super::pool(),
        cluster_config(),
        tokio_postgres::NoTls,
        table.table.clone(),
    )
    .with_reader_failure_handler(move |failure| {
        if let Some(store) = reaching.get().and_then(Weak::upgrade) {
            handle(&store, &failure);
        }
    });
    let store = Arc::new(store);
    let _ = reached.set(Arc::downgrade(&store));
    start(&store).await.expect("the store starts");
    store
}

// Go: TestSharedReader_WhenItFailsUnrecoverably_ThenOnReaderErrorRunsAfterLiveQueriesReturnTheFailure
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_reader_fails_unrecoverably_then_the_handler_runs_after_live_queries_yield_the_failure()
 {
    let table = LiveTable::new().await;
    let seen = Kept::new();
    let mut record = seen.handler();
    let store = store_with_handler(&table, move |store, _| {
        let runtime = tokio::runtime::Handle::current();
        let mut live = runtime.block_on(store.query_events(Vec::new(), super::live(Start::Now)));
        let polled = match poll_once(&mut live) {
            Poll::Ready(Some(Err(error))) => Some((
                matches!(error, Error::Read(_)),
                super::failure_tests::sqlstate(&error),
                error.to_string(),
            )),
            _ => None,
        };
        record(polled);
    })
    .await;
    drop_table_under_the_reader(&table, &store).await;
    let [polled] = seen.at_least(1).await.try_into().expect("one call");
    let (read, code, text) = polled.expect("the live query was refused");
    let named = format!("the shared reader on {} stopped at sequence 0", table.table);
    let failure = (read, code, text.contains(&named));
    assert_eq!(
        failure,
        (true, Some(SqlState::UNDEFINED_TABLE), true),
        "{text}"
    );
}

// Go: TestSharedReader_WhenOnReaderErrorClosesTheStore_ThenCloseReturns
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_handler_that_closes_the_store_then_close_returns() {
    let table = LiveTable::new().await;
    let closed = Kept::new();
    let mut record = closed.handler();
    let store = store_with_handler(&table, move |store, failure| {
        if failure.next == Next::Stopped {
            tokio::runtime::Handle::current().block_on(store.close());
            record(());
        }
    })
    .await;
    drop_table_under_the_reader(&table, &store).await;
    closed.at_least(1).await;
    let mut later = store
        .query_events(Vec::new(), super::live(Start::Now))
        .await;
    assert!(matches!(next(&mut later).await, Err(Error::StoreClosed)));
}

// Go: TestSharedReader_GivenASlowOnReaderError_ThenTheReaderWaitsForEachCallBeforeItsBackOff:
// the reader asks its clock for the back-off only once the handler's call
// has returned.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_slow_handler_then_the_reader_waits_for_each_call_before_its_back_off() {
    let table = LiveTable::new().await;
    let (release, released) = std::sync::mpsc::channel::<()>();
    let calls = Kept::new();
    let mut record = calls.handler();
    let reporting = reporting(&table, Some("-c lock_timeout=50ms"), None);
    let store = reporting
        .store
        .with_reader_failure_handler(move |failure: ReaderFailure| {
            record(failure.attempt.get());
            let _ = released.recv_timeout(Duration::from_secs(5));
        });
    start(&store).await.expect("the store starts");
    let lock = lock_table(&table).await;
    calls.at_least(1).await;
    tokio::time::sleep(WINDOW).await;
    let one_s = Duration::from_secs(1);
    let asked = reporting.clock.requested_sleeps();
    assert!(
        !asked.contains(&one_s),
        "no back-off during the call: {asked:?}"
    );
    release.send(()).expect("the handler waits");
    assert_eq!(back_offs(&reporting.clock, 1).await, [one_s]);
    lock.batch_execute("ROLLBACK").await.expect("unlock");
}

// Go: TestSharedReader_GivenALatestNStreamNotYetRead_WhenTheReaderFails_ThenItsFirstNextReturnsTheReadersError
#[tokio::test]
async fn given_a_latest_n_stream_not_yet_read_when_the_reader_fails_then_its_first_poll_yields_the_readers_error()
 {
    let table = LiveTable::started().await;
    let seq = table.append("only").await;
    let reached = tokio::time::timeout(DELIVERY, async {
        while table.store.buffer_stats().and_then(|stats| stats.watermark) < Some(seq) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });
    reached.await.expect("the reader reaches the event");
    let latest = Start::LatestN(std::num::NonZeroU32::MIN);
    let mut stream = table.stream(Vec::new(), latest).await;
    drop_table_under_the_reader(&table, &table.store).await;
    let failure = next(&mut stream).await.expect_err("the reader's failure");
    assert!(is_reader_failure(&failure, &table, seq.get()), "{failure}");
}

// Go: TestSharedReader_GivenAStreamWithATablePageQueued_WhenTheReaderFails_ThenNextReturnsTheErrorBeforeThePagesNextEvent
#[tokio::test]
async fn given_a_stream_with_a_table_page_queued_when_the_reader_fails_then_it_yields_the_failure_before_the_pages_next_event()
 {
    let table = LiveTable::new().await;
    let store = Store::from_source(
        super::pool(),
        cluster_config(),
        tokio_postgres::NoTls,
        table.table.clone(),
    )
    .with_buffer_bytes(NonZeroUsize::MIN);
    start(&store).await.expect("the store starts");
    let mut last = None;
    for index in 0..40 {
        last = Some(
            store
                .add_event(quote(&format!("event-{index}")))
                .await
                .expect("append"),
        );
    }
    let reached = tokio::time::timeout(DELIVERY, async {
        while store.buffer_stats().and_then(|stats| stats.watermark) < last {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });
    reached.await.expect("the reader reaches the last event");
    let mut from_start = store
        .query_events(Vec::new(), super::live(Start::Beginning))
        .await;
    let first = next(&mut from_start).await.expect("the first event");
    assert_eq!(first.event.metadata.id, "event-0");
    drop_table_under_the_reader(&table, &store).await;
    let failure = next(&mut from_start)
        .await
        .expect_err("the failure before the next event");
    let watermark = last.expect("appended").get();
    assert!(is_reader_failure(&failure, &table, watermark), "{failure}");
}

// Go: handleReadFailure's `problemFailed` before `report`
// (shared_reader_failure.go): a refused fill is in the store's health by
// the time the handler is called, and while it runs.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_refused_fill_then_the_health_names_it_when_the_handler_is_called() {
    let table = LiveTable::new().await;
    let reached: Arc<OnceLock<Weak<ClockedStore>>> = Arc::default();
    let reaching = Arc::clone(&reached);
    let seen = Kept::new();
    let mut record = seen.handler();
    let reporting = reporting(&table, Some("-c default_transaction_read_only=on"), None);
    let store = reporting.store.with_reader_failure_handler(move |_| {
        if let Some(store) = reaching.get().and_then(Weak::upgrade) {
            record(store.current_health().reasons[0].detail.clone());
        }
    });
    let store = Arc::new(store);
    let _ = reached.set(Arc::downgrade(&store));
    start(&store).await.expect("the store starts");
    let _held =
        crate::database_tests::read_tests::hold(&table.table, "in-flight", "delivery-1").await;
    table.append("committed").await;
    let [detail] = seen.at_least(1).await.try_into().expect("one call");
    assert!(detail.contains("fill (SQLSTATE 25006)"), "{detail}");
}

/// The store these tests build on a manual clock.
type ClockedStore = Store<deadpool_postgres::Pool, gotoes_testkit::ManualClock>;
