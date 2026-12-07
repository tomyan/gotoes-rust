//! A store call whose caller gives up while its statement is blocked on a
//! lock (founder decision 7). Go:
//! `TestStoreCall_GivenAStatementBlockedOnALock_WhenTheContextEnds_ReturnsTheContextError`
//! (`context_error_test.go`), its `AddEvent` and `AddEventBatch` cases. A Go
//! call whose context ends returns the context's error, and lib/pq's
//! cancel request stops the statement. A Rust call is given up by dropping
//! its future, which returns nothing (`cancel`), or by
//! `tokio::time::timeout`, which returns `Elapsed` (`deadline`). Each test
//! then checks what Go's error stands for: the statement was cancelled,
//! so once the lock goes nothing is stored; and, as lib/pq closes the
//! connection, the pool's connection is discarded and the store appends
//! again on a new one.

use std::time::{Duration, Instant};

use deadpool_postgres::Pool;
use gotoes::EventBatch;
use tokio_postgres::Client;

use super::{AppendTable, WAIT, batch_params, pool_from, store_on};
use crate::database_tests::append_tests::drop_tests::await_lock_wait;
use crate::database_tests::{cluster_config, connect};
use crate::{Error, PostgresStore};

/// The two calls Go's test cases name.
#[derive(Debug, Clone, Copy)]
enum Call {
    AddEvent,
    AddEventBatch,
}

impl Call {
    /// The call on `store`, appending one event under `id`.
    async fn run(self, store: &PostgresStore, id: &str) -> Result<(), Error> {
        let params = batch_params(id, "blocked");
        match self {
            Self::AddEvent => store.add_event(params).await.map(drop),
            Self::AddEventBatch => store
                .add_event_batch(EventBatch::from(params))
                .await
                .map(drop),
        }
    }
}

/// A table with one event stored through a store on a pool of one
/// connection, so the store has read the catalogue names and prepared the
/// append statement, and another session holding the table in `ACCESS
/// EXCLUSIVE` mode: the store's next append statement waits on it. Go:
/// `lockedStore`.
async fn locked_store(prefix: &str) -> (AppendTable, PostgresStore, Pool, Client) {
    locked_store_through(prefix, cluster_config()).await
}

/// As [`locked_store`], with the store's connections made from `config`.
async fn locked_store_through(
    prefix: &str,
    config: tokio_postgres::Config,
) -> (AppendTable, PostgresStore, Pool, Client) {
    let table = AppendTable::new(prefix).await;
    let pool = pool_from(config, 1);
    let store = PostgresStore::from_source(
        pool.clone(),
        cluster_config(),
        tokio_postgres::NoTls,
        table.table.clone(),
    );
    store
        .add_event(batch_params("before", "stored"))
        .await
        .expect("the first append");
    let holder = connect().await;
    holder
        .batch_execute(&format!(
            "BEGIN; LOCK TABLE {} IN ACCESS EXCLUSIVE MODE",
            table.table
        ))
        .await
        .expect("lock the table");
    (table, store, pool, holder)
}

/// Waits, at most [`WAIT`], until the pool has discarded its one
/// connection, which the cancel task does once its request is sent. The
/// lock is still held.
async fn await_connection_discarded(pool: &Pool) {
    let started = Instant::now();
    while pool.status().size > 0 {
        assert!(
            started.elapsed() < WAIT,
            "the connection was not discarded within {WAIT:?}"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// Waits, at most [`WAIT`], until no backend runs a statement that
/// mentions `table`: a statement that was not cancelled would finish, and
/// store its event, once the lock goes.
async fn await_no_statement_on(table: &str) {
    let observer = connect().await;
    let started = Instant::now();
    loop {
        let running: i64 = observer
            .query_one(
                "SELECT count(*) FROM pg_stat_activity
                 WHERE state = 'active' AND backend_type = 'client backend'
                 AND pid <> pg_backend_pid() AND position($1 IN query) > 0",
                &[&table],
            )
            .await
            .expect("read pg_stat_activity")
            .get(0);
        if running == 0 {
            return;
        }
        assert!(
            started.elapsed() < WAIT,
            "a statement on {table} still ran after {WAIT:?}"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// Waits until the dropped call's statement has stopped while the lock is
/// still held, which only a cancel makes it do; then lets the lock go,
/// checks that only the first event is stored, and that the store
/// appends again.
async fn after_the_lock(table: &AppendTable, store: &PostgresStore, holder: &Client, call: Call) {
    await_no_statement_on(table.table.as_str()).await;
    holder
        .batch_execute("ROLLBACK")
        .await
        .expect("let the lock go");
    await_no_statement_on(table.table.as_str()).await;
    let ids: Vec<String> = table.rows().await.into_iter().map(|row| row.id).collect();
    assert_eq!(
        ids,
        ["before"],
        "{call:?}: the cancelled statement stored nothing"
    );
    store
        .add_event(batch_params("after", "stored"))
        .await
        .unwrap_or_else(|error| panic!("{call:?}: the store appends again: {error}"));
}

// Go: the `cancel` cases of
// TestStoreCall_GivenAStatementBlockedOnALock_WhenTheContextEnds_ReturnsTheContextError.
#[tokio::test]
async fn given_a_call_blocked_on_a_lock_when_its_future_is_dropped_then_the_statement_is_cancelled()
{
    for call in [Call::AddEvent, Call::AddEventBatch] {
        // Given
        let (table, store, pool, holder) = locked_store("store_cancel_").await;
        let mut running = Box::pin(call.run(&store, "dropped"));

        // When the future is dropped while its statement waits on the lock
        tokio::select! {
            result = &mut running => panic!("{call:?} returned while the table was locked: {result:?}"),
            _ = await_lock_wait(table.table.as_str()) => {}
        }
        drop(running);

        // Then
        await_connection_discarded(&pool).await;
        after_the_lock(&table, &store, &holder, call).await;
    }
}

// Go: the `deadline` cases of
// TestStoreCall_GivenAStatementBlockedOnALock_WhenTheContextEnds_ReturnsTheContextError.
// The deadline is 1 s: the statement reaches the lock wait in
// milliseconds, and the join fails the test if it never does.
#[tokio::test]
async fn given_a_call_blocked_on_a_lock_when_its_deadline_passes_then_it_returns_elapsed_and_the_statement_is_cancelled()
 {
    for call in [Call::AddEvent, Call::AddEventBatch] {
        // Given
        let (table, store, pool, holder) = locked_store("store_deadline_").await;

        // When the deadline passes while the statement waits on the lock
        let (result, _) = tokio::join!(
            tokio::time::timeout(Duration::from_secs(1), call.run(&store, "late")),
            await_lock_wait(table.table.as_str()),
        );

        // Then
        assert!(
            result.is_err(),
            "{call:?} returned before its deadline: {result:?}"
        );
        await_connection_discarded(&pool).await;
        after_the_lock(&table, &store, &holder, call).await;
    }
}

// No Go test: lib/pq closes a connection only when a call's context ended
// while it ran. An append that returns, stored or refused, gives its
// connection back to the pool, which hands the same connection out again:
// on a pool of one, two appends and a third taking of the connection
// recycle one connection twice.
#[tokio::test]
async fn given_appends_that_return_when_the_pool_is_used_again_then_their_connection_is_reused() {
    // Given
    let table = AppendTable::new("store_reuse_").await;
    let (store, pool) = store_on(&table);
    store
        .add_event(batch_params("first", "stored"))
        .await
        .expect("the first append");
    let refused = store.add_event(batch_params("first", "changed")).await;

    // When
    let connection = tokio::time::timeout(WAIT, pool.get())
        .await
        .expect("a connection within the deadline")
        .expect("the pool's connection");

    // Then
    assert!(
        matches!(refused, Err(Error::IdempotencyConflict { .. })),
        "{refused:?}"
    );
    assert_eq!(
        deadpool_postgres::Object::metrics(&connection).recycle_count,
        2
    );
}

// No Go test: a Go call's cancel runs on a goroutine of its own, which
// nothing stops. Here the cancel task can be dropped before it runs, with
// the runtime that holds it. The connection must still not go back to the
// pool, where another append could be given it while its backend still
// runs the dropped append's statement.
#[test]
fn given_a_call_dropped_on_a_lock_when_the_runtime_stops_before_the_cancel_task_runs_then_the_connection_is_discarded()
 {
    // Given: a runtime that runs only while a future is blocked on
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime");
    let pool = runtime.block_on(async {
        let (table, store, pool, holder) = locked_store("store_shutdown_").await;
        let mut running = Box::pin(Call::AddEvent.run(&store, "dropped"));

        // When the future is dropped while its statement waits on the lock,
        // and the runtime stops before its spawned task is polled
        tokio::select! {
            result = &mut running => panic!("returned while the table was locked: {result:?}"),
            _ = await_lock_wait(table.table.as_str()) => {}
        }
        drop(running);
        drop((store, holder));
        pool
    });
    drop(runtime);

    // Then
    assert_eq!(
        pool.status().size,
        0,
        "the connection went back to the pool"
    );
}

/// A TCP port on the loopback interface that relays each connection to
/// the run's cluster, which listens only on a Unix socket, opening the
/// way to the server only after `delay`: each new connection, the cancel
/// request's among them, takes that long to reach the server, as it can
/// on a network.
async fn delaying_relay(delay: Duration) -> u16 {
    let config = cluster_config();
    let socket = match (config.get_hosts(), config.get_ports()) {
        ([tokio_postgres::config::Host::Unix(directory), ..], [port, ..]) => {
            directory.join(format!(".s.PGSQL.{port}"))
        }
        other => panic!("the run's cluster is on a Unix socket, not {other:?}"),
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a loopback port");
    let port = listener.local_addr().expect("its address").port();
    tokio::spawn(async move {
        while let Ok((inbound, _)) = listener.accept().await {
            tokio::spawn(relay(inbound, socket.clone(), delay));
        }
    });
    port
}

/// Relays `inbound` to the Unix socket `socket` after `delay`.
async fn relay(mut inbound: tokio::net::TcpStream, socket: std::path::PathBuf, delay: Duration) {
    tokio::time::sleep(delay).await;
    if let Ok(mut outbound) = tokio::net::UnixStream::connect(&socket).await {
        let _ = tokio::io::copy_bidirectional(&mut inbound, &mut outbound).await;
    }
}

// No Go test: the store's connections, and so its cancel request, go to
// a server over TCP through a relay that takes 200 ms to open each
// connection to the server, where the other tests use a Unix socket. The
// request still reaches the server, and the statement is cancelled. The
// request is written as soon as the TCP connection is open, which the
// relay does not delay, so this does not measure the request's deadline
// (`TIDY.md`, "2026-12-05, slice E2c").
#[tokio::test]
async fn given_connections_through_a_slow_tcp_relay_when_a_call_is_dropped_on_a_lock_then_the_cancel_reaches_the_server()
 {
    // Given
    let port = delaying_relay(Duration::from_millis(200)).await;
    let mut config = cluster_config();
    config.host("127.0.0.1").port(port);
    let (table, store, pool, holder) = locked_store_through("store_slow_cancel_", config).await;
    let mut running = Box::pin(Call::AddEvent.run(&store, "dropped"));

    // When
    tokio::select! {
        result = &mut running => panic!("returned while the table was locked: {result:?}"),
        _ = await_lock_wait(table.table.as_str()) => {}
    }
    drop(running);

    // Then
    await_connection_discarded(&pool).await;
    after_the_lock(&table, &store, &holder, Call::AddEvent).await;
}

// No Go test: a future dropped where no Tokio runtime runs has no task to
// send the cancel request from; the connection is discarded at once, so
// the pool never gives it out again.
#[tokio::test]
async fn given_a_call_dropped_on_a_lock_outside_a_runtime_then_its_connection_is_discarded_at_once()
{
    // Given
    let (table, store, pool, holder) = locked_store("store_no_runtime_").await;
    let mut running = Box::pin(Call::AddEvent.run(&store, "dropped"));
    tokio::select! {
        result = &mut running => panic!("returned while the table was locked: {result:?}"),
        _ = await_lock_wait(table.table.as_str()) => {}
    }

    // When the future is dropped on a thread with no runtime
    std::thread::scope(|scope| {
        scope
            .spawn(move || drop(running))
            .join()
            .expect("the drop does not panic");
    });

    // Then
    assert_eq!(
        pool.status().size,
        0,
        "the connection went back to the pool"
    );
    holder
        .batch_execute("ROLLBACK")
        .await
        .expect("let the lock go");
}
