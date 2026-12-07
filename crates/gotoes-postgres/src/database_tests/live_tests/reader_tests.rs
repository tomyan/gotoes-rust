//! The shared reader's task: its back-off after a failure, a close that
//! comes during a start, a store dropped while streams read it, and a
//! checkpoint the running reader cannot read.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use gotoes::{EventStore, Start};
use tokio_postgres::NoTls;

use gotoes_testkit::ManualClock;

use super::{DELIVERY, LiveTable, WINDOW, back_offs, next, pool, quote, start};
use crate::database_tests::read_tests::hold;
use crate::database_tests::read_tests::seam_tests::CountingSource;
use crate::database_tests::{cluster_config, fresh_table_name};
use crate::{Error, StartError, Store};

/// A store on `table` whose source counts the connections it gives, over
/// connections whose settings `options` and `user` change, and which
/// listens through `listen`.
fn counted_store(
    table: &LiveTable,
    options: Option<&str>,
    user: Option<&str>,
    listen: tokio_postgres::Config,
) -> (Store<CountingSource>, Arc<AtomicUsize>) {
    let mut config = cluster_config();
    if let Some(options) = options {
        config.options(options);
    }
    if let Some(user) = user {
        config.user(user);
    }
    let pool = deadpool_postgres::Pool::builder(deadpool_postgres::Manager::new(config, NoTls))
        .max_size(4)
        .runtime(deadpool_postgres::Runtime::Tokio1)
        .build()
        .expect("build a pool");
    let taken = Arc::new(AtomicUsize::new(0));
    let source = CountingSource {
        pool,
        taken: Arc::clone(&taken),
        refuse_from: usize::MAX,
    };
    let store = Store::from_source(source, listen, NoTls, table.table.clone());
    (store, taken)
}

// No Go test: Go's `startup` and `handleReadFailure`, as
// TestStart_GivenAReadOnlyConnectionAndAnAppendInFlightBelowACommittedOne_ThenStartSucceeds…
// (slice E6) sets them up, with a rolled-back hole in place of the held
// append and no check of the delivery that test makes: a fill refused as a
// write (25006) is recoverable, so `start` succeeds, and the running
// reader tries again only after Go's back-off of 1 s (`readerRetryDelay`),
// taking no connection before it.
#[tokio::test]
async fn given_a_read_only_connection_and_a_hole_when_started_then_start_succeeds_and_the_reader_backs_off()
 {
    let table = LiveTable::new().await;
    table.append("first").await;
    table
        .execute("BEGIN; SELECT nextval(pg_get_serial_sequence('{table}', 'seq')); ROLLBACK")
        .await;
    table.append("after-the-hole").await;
    let (store, taken) = counted_store(
        &table,
        Some("-c default_transaction_read_only=on"),
        None,
        cluster_config(),
    );
    start(&store)
        .await
        .expect("a refused fill does not fail the start");
    let at_start = taken.load(Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(
        taken.load(Ordering::SeqCst),
        at_start,
        "the reader waits out its back-off"
    );
    let stats = store.buffer_stats().expect("started");
    assert_eq!(
        stats.watermark,
        Some(crate::fixture_tests::seq(1)),
        "it stopped below the hole"
    );
}

/// The largest rise in `taken` between two looks 20 ms apart, over
/// `window`. A poll that finds nothing new takes one connection; one that
/// also tries a checkpoint takes three within a few milliseconds.
async fn largest_rise(taken: &AtomicUsize, window: Duration) -> usize {
    let mut largest = 0;
    let mut last = taken.load(Ordering::SeqCst);
    let ends = tokio::time::Instant::now() + window;
    while tokio::time::Instant::now() < ends {
        tokio::time::sleep(Duration::from_millis(20)).await;
        let now = taken.load(Ordering::SeqCst);
        largest = largest.max(now - last);
        last = now;
    }
    largest
}

// No Go test: Go's `checkpointIfDue` and its back-off, as
// TestSharedReader_GivenARoleWithoutInsert_WhenACheckpointIsDue_ThenItsFailuresAccumulateOnTheirOwnBackOff…
// (slice E6, which ports its reports) sets them up: a checkpoint refused
// (42501) is tried again once its back-off of 1 s has passed on the
// store's clock, at the first poll at or after it, and not before, while
// the reader goes on polling.
#[tokio::test]
async fn given_a_role_without_insert_when_a_checkpoint_is_due_then_it_is_tried_again_only_after_its_back_off()
 {
    let table = LiveTable::new().await;
    table.append_rows(1001, 8).await;
    let role = fresh_table_name("role_");
    table
        .execute(&format!(
            "CREATE ROLE {role} LOGIN; GRANT SELECT ON {{table}} TO {role}"
        ))
        .await;
    let clock = ManualClock::default();
    let (store, taken) = counted_store(&table, None, Some(role.as_str()), cluster_config());
    let store = store.with_clock(clock.clone());
    start(&store).await.expect("the store starts");
    tokio::time::sleep(WINDOW).await;
    clock.advance(Duration::from_millis(999));
    let before = largest_rise(&taken, 2 * WINDOW).await;
    assert_eq!(before, 1, "polls only, before the back-off has passed");
    clock.advance(Duration::from_millis(1));
    let at = largest_rise(&taken, 2 * WINDOW).await;
    assert!(at >= 2, "the checkpoint is tried at its back-off: {at}");
    let checkpoints: i64 = table
        .client
        .query_one(
            &format!(
                "SELECT COUNT(*) FROM {} WHERE aggregate_type = 'watermark'",
                table.table
            ),
            &[],
        )
        .await
        .expect("count")
        .get(0);
    assert_eq!(checkpoints, 0);
}

// Go: `installSharedReader` refuses a reader when `Close` came during the
// start (`lifecycle.go`), and the start leaves nothing running.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_close_during_the_start_when_the_start_ends_then_it_is_refused_as_closed() {
    let table = Arc::new(LiveTable::new().await);
    let held = hold(&table.table, "held", "delivery-1").await;
    table.append("committed-above").await;
    let starting = {
        let table = Arc::clone(&table);
        tokio::spawn(async move { table.store.start().await })
    };
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        !starting.is_finished(),
        "the proof waits for the held sequence"
    );
    table.store.close().await;
    held.commit().await;
    let started = tokio::time::timeout(DELIVERY, starting)
        .await
        .expect("the start ends")
        .expect("the start's task");
    assert!(matches!(started, Err(StartError::Closed)), "{started:?}");
    // Nothing the refused start began is left running: its `LISTEN`
    // connection closes.
    super::no_listening_backend(&table).await;
}

// No Go test: Go's store is closed by `Close` alone; dropping the Rust
// store closes it, so its reader's task does not outlive it, and a stream
// that outlives the store ends.
#[tokio::test]
async fn given_a_started_store_when_it_is_dropped_then_its_streams_end() {
    let table = LiveTable::new().await;
    let store = Store::from_source(pool(), cluster_config(), NoTls, table.table.clone());
    start(&store).await.expect("the store starts");
    let mut stream = store
        .query_events(Vec::new(), super::live(Start::Now))
        .await;
    drop(store);
    assert!(matches!(next(&mut stream).await, Err(Error::StreamClosed)));
}

// Go: TestSharedReader_GivenACheckpointRowThatDoesNotDecode_WhenTheReaderLoadsIt_ThenEveryLiveNextAndEveryLaterLiveQueryReturnItNamingTheRow
#[tokio::test]
async fn given_a_checkpoint_that_does_not_decode_when_the_reader_loads_it_then_every_live_read_yields_it()
 {
    let table = LiveTable::started().await;
    let mut stream = table.stream(Vec::new(), Start::Beginning).await;
    table
        .execute(
            "INSERT INTO {table} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
             VALUES ('contiguous-99999999999999999999', 'system', now(), 'gap_filled_checkpoint_v1', 'watermark', 'contiguous', 'system', '\"not a checkpoint\"')",
        )
        .await;
    let failure = tokio::time::timeout(
        Duration::from_secs(5),
        append_until_it_fails(&table, &mut stream),
    )
    .await
    .expect("the reader fails within 5 s");
    let mut later = table.stream(Vec::new(), Start::Beginning).await;
    let prefix = format!(
        "postgresstore: the shared reader on {} stopped at sequence ",
        table.table
    );
    for error in [
        failure,
        next(&mut stream).await.expect_err("again"),
        next(&mut later).await.expect_err("refused"),
    ] {
        let text = error.to_string();
        assert!(text.starts_with(&prefix), "{text}");
        assert!(text.contains("contiguous-99999999999999999999"), "{text}");
        assert!(text.contains("does not decode"), "{text}");
    }
}

/// Relays connections to `bound`'s port, which refused them until now, to
/// the run's cluster, from when it is called until the test ends.
fn relay_to_the_cluster(bound: tokio::net::TcpSocket) {
    let host = std::env::var("GOTOES_TEST_PGHOST").expect("the cluster's socket directory");
    let cluster_port = std::env::var("GOTOES_TEST_PGPORT").expect("the cluster's port");
    let socket = format!("{host}/.s.PGSQL.{cluster_port}");
    let listener = bound.listen(64).expect("listen on the held port");
    tokio::spawn(async move {
        while let Ok((inbound, _)) = listener.accept().await {
            tokio::spawn(relay(inbound, socket.clone()));
        }
    });
}

/// Copies `inbound` to and from a new connection to the cluster's
/// `socket`, until either side closes.
async fn relay(mut inbound: tokio::net::TcpStream, socket: String) {
    if let Ok(mut outbound) = tokio::net::UnixStream::connect(&socket).await {
        let _ = tokio::io::copy_bidirectional(&mut inbound, &mut outbound).await;
    }
}

/// Appends a quote and reads it, until the read yields the reader's
/// failure, which is returned. The reader loads the persisted watermark
/// at most once a second.
async fn append_until_it_fails(table: &LiveTable, stream: &mut crate::StoreStream) -> Error {
    for appended in 0.. {
        let id = format!("event-{appended}");
        table.store.add_event(quote(&id)).await.expect("append");
        if let Err(failure) = next(stream).await {
            return failure;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    unreachable!("the loop returns")
}

/// Returns once a backend listens on `table`'s channel.
async fn until_listening(table: &LiveTable) {
    while listening(table).await == 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// The client backends listening on `table`'s channel.
async fn listening(table: &LiveTable) -> i64 {
    table
        .client
        .query_one(
            "SELECT COUNT(*) FROM pg_stat_activity WHERE backend_type = 'client backend' AND query = $1",
            &[&format!("LISTEN \"{}\"", table.table)],
        )
        .await
        .expect("count the listening backends")
        .get(0)
}

/// Settings that reach the run's cluster through a relay on `port` of the
/// loopback address.
fn relayed_config(port: u16) -> tokio_postgres::Config {
    let user = std::env::var("GOTOES_TEST_PGUSER").expect("the cluster's user");
    let mut relayed = tokio_postgres::Config::new();
    relayed
        .host("127.0.0.1")
        .port(port)
        .user(&user)
        .dbname("postgres");
    relayed
}

// Go: `retryListen` on `readerRetryDelay` (`shared_reader.go`, review
// finding S1 of 2026-10-16): a `LISTEN` connection that could not be opened
// at start is tried again 1 s later, then 2 s after that; once open it is
// the reader's, which then waits for wake-ups as before.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_listener_refused_at_start_when_its_server_comes_up_then_it_opens_on_the_reader_back_off()
 {
    let (refusing, port) = crate::database_tests::refusing_port();
    let table = LiveTable::new().await;
    let relayed = relayed_config(port);
    let clock = ManualClock::default();
    let (store, taken) = counted_store(&table, None, None, relayed);
    let store = store.with_clock(clock.clone());
    start(&store)
        .await
        .expect("a refused listener does not fail the start");
    assert_eq!(back_offs(&clock, 1).await, [Duration::from_secs(1)]);
    clock.advance(Duration::from_secs(1));
    assert_eq!(
        back_offs(&clock, 2).await,
        [Duration::from_secs(1), Duration::from_secs(2)],
        "the second attempt comes 2 s after the first"
    );
    relay_to_the_cluster(refusing);
    tokio::time::sleep(WINDOW).await;
    assert_eq!(listening(&table).await, 0, "it waits for its 2 s");
    clock.advance(Duration::from_secs(2));
    let opened = tokio::time::timeout(DELIVERY, until_listening(&table)).await;
    assert!(opened.is_ok(), "the listener opens on the second attempt");
    let before = taken.load(Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(
        listening(&table).await,
        1,
        "the reader keeps the connection"
    );
    let polls = taken.load(Ordering::SeqCst) - before;
    assert!(
        polls <= 8,
        "the reader waits between advances: {polls} connections in 500 ms"
    );
}
