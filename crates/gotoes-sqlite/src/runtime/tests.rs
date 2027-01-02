//! The store's calls on a Tokio runtime with worker threads, while another
//! connection holds the file's write lock: an append waits for it up to
//! the busy timeout of 1 s (founder decision 115), and neither that wait
//! nor a call waiting behind it for the store's lock holds up the
//! runtime's other tasks and timers (slice SQ5). Not in Go, which has no
//! `SQLite` store.
//!
//! Each runtime has one worker thread, so that a worker held by a call
//! holds up the runtime's timer every time: the test's own sleep, in the
//! runtime's `block_on`, is ended by that timer.

use std::time::{Duration, Instant};

use futures_util::StreamExt;
use gotoes::{
    ConsistentSnapshotStore, Delivery, EraserStore, EventBatch, EventStore, Filter, QueryOptions,
    QueryStart,
};
use gotoes_localstore::EraseExpired;
use rusqlite::Connection;

use crate::fixture_tests::{Blocking, DEADLINE, quote, scope, seq};
use crate::open::tests::temp_path::TempPath;
use crate::{Error, SqliteStore};

/// The sleep the test measures on the runtime's timer.
const TICK: Duration = Duration::from_millis(100);

/// The longest [`TICK`], or another task's start, may take: half the
/// store's busy timeout of 1 s (`BUSY_TIMEOUT` in `open.rs`). A runtime
/// held by the store's wait ends the sleep, and starts the task, only once
/// that wait has ended, after at least [`SHORTEST_WAIT`].
const TICK_BOUND: Duration = Duration::from_millis(500);

/// The shortest wait a busy timeout of 1 s gives: `SQLite`'s busy handler
/// sleeps in steps of up to 100 ms, so it may give up one step early (as
/// `open/tests/lock_tests.rs` has it).
const SHORTEST_WAIT: Duration = Duration::from_millis(900);

/// rusqlite's own busy timeout, which the store's wait is shorter than
/// (as `open/tests/lock_tests.rs` has it).
const RUSQLITE_TIMEOUT: Duration = Duration::from_secs(5);

/// A Tokio runtime with one worker thread and a timer.
fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_time()
        .build()
        .expect("a runtime")
}

/// Another connection to the file at `path`, holding its write lock until
/// it rolls back.
fn locked(path: &TempPath) -> Connection {
    let other = Connection::open(&path.0).expect("another connection");
    other
        .execute_batch("BEGIN IMMEDIATE")
        .expect("the write lock");
    other
}

/// How long the test thread waits, without the runtime, before it spawns
/// another task: the task just spawned has begun its call by then, as it
/// starts within microseconds on a worker that is free, and 50 ms is a
/// twentieth of the busy timeout it then waits in.
const SETTLE: Duration = Duration::from_millis(50);

/// How long a task spawned on the runtime waits before it runs, after the
/// test thread has waited [`SETTLE`] off the runtime: a worker held by a
/// call runs it only once that call's wait has ended. No timer is
/// involved, so this sees the worker held, not the timer.
async fn task_delay() -> Duration {
    std::thread::sleep(SETTLE);
    let spawned = Instant::now();
    tokio::spawn(async move { spawned.elapsed() })
        .await
        .expect("the other task")
}

/// How long a sleep of [`TICK`] on the runtime's timer takes.
async fn tick() -> Duration {
    let started = Instant::now();
    tokio::time::sleep(TICK).await;
    started.elapsed()
}

/// An append of `id` on its own task: its answer, and how long it took.
fn appending(
    store: &SqliteStore,
    id: &'static str,
) -> tokio::task::JoinHandle<(Result<gotoes::Seq, Error>, Duration)> {
    let store = store.clone();
    tokio::spawn(async move {
        let started = Instant::now();
        let added = store.add_event(quote(id, "acme")).await;
        (added, started.elapsed())
    })
}

#[test]
fn given_another_connections_write_lock_when_appended_then_the_runtime_runs_on_and_the_append_stores_once_released()
 {
    let path = TempPath::new("runtime-released");
    let store = SqliteStore::open(&path.0).expect("a new file");
    runtime().block_on(async {
        let other = locked(&path);
        let append = appending(&store, "quote-1");

        let delayed = task_delay().await;
        let ticked = tick().await;

        assert!(delayed < TICK_BOUND, "another task waited {delayed:?}");
        assert!(ticked < TICK_BOUND, "the sleep took {ticked:?}");
        assert!(!append.is_finished(), "the append did not wait");
        other.execute_batch("ROLLBACK").expect("released");
        let (added, waited) = append.await.expect("the append's task");
        assert_eq!(added, Ok(seq(1)));
        assert!(waited >= TICK, "the append waited {waited:?}");
    });
}

#[test]
fn given_another_connections_write_lock_held_when_appended_then_storage_after_the_timeout_and_the_runtime_runs_on()
 {
    let path = TempPath::new("runtime-held");
    let store = SqliteStore::open(&path.0).expect("a new file");
    runtime().block_on(async {
        let other = locked(&path);
        let append = appending(&store, "quote-1");

        let delayed = task_delay().await;
        let ticked = tick().await;
        let (added, waited) = append.await.expect("the append's task");

        assert!(delayed < TICK_BOUND, "another task waited {delayed:?}");
        assert!(ticked < TICK_BOUND, "the sleep took {ticked:?}");
        assert!(matches!(added, Err(Error::Storage { .. })), "{added:?}");
        assert!(waited >= SHORTEST_WAIT, "the append waited {waited:?}");
        assert!(waited < RUSQLITE_TIMEOUT, "the append waited {waited:?}");
        other.execute_batch("ROLLBACK").expect("released");
    });
}

/// A call of the store's that takes its lock.
#[derive(Debug, Clone, Copy)]
enum Call {
    Write(Write),
    Read(Read),
    Stream(Stream),
}

/// A call that writes.
#[derive(Debug, Clone, Copy)]
enum Write {
    Batch,
    Snapshot,
    Erase,
    Erasure,
}

/// A call that reads.
#[derive(Debug, Clone, Copy)]
enum Read {
    Query,
    EventBySeq,
    WaitForSequence,
}

/// A call on a stream.
#[derive(Debug, Clone, Copy)]
enum Stream {
    LivePoll,
    StartAfter,
    Window,
    StartTime,
}

const CALLS: [Call; 11] = [
    Call::Write(Write::Batch),
    Call::Write(Write::Snapshot),
    Call::Write(Write::Erase),
    Call::Write(Write::Erasure),
    Call::Read(Read::Query),
    Call::Read(Read::EventBySeq),
    Call::Read(Read::WaitForSequence),
    Call::Stream(Stream::LivePoll),
    Call::Stream(Stream::StartAfter),
    Call::Stream(Stream::Window),
    Call::Stream(Stream::StartTime),
];

/// `call` made on `store`, which holds quote-1 at sequence 1 and is given
/// sequence 2 by the append the call waits behind; `live` is a live stream
/// of the store that has delivered nothing, and `unresolved` a historical
/// stream whose query is held unresolved.
async fn make(
    call: Call,
    store: SqliteStore,
    live: crate::QueryStream,
    unresolved: crate::QueryStream,
) {
    match call {
        Call::Write(write) => make_write(write, &store).await,
        Call::Read(read) => make_read(read, &store).await,
        Call::Stream(stream) => make_on_stream(stream, live, unresolved).await,
    }
}

/// `write` made on `store`, whose next sequence is 3.
async fn make_write(write: Write, store: &SqliteStore) {
    match write {
        Write::Batch => {
            let batch = EventBatch::from(quote("quote-3", "swift"));
            same(&store.add_event_batch(batch).await, &Ok(vec![seq(3)]));
        }
        Write::Snapshot => {
            let build = |_| async { Ok::<_, ()>(quote("quote-3", "west")) };
            let appended = store.append_event_from_snapshot(Vec::new(), build).await;
            same(&appended.ok(), &Some(seq(3)));
        }
        Write::Erase => {
            let scope = scope("default", "quotes", "delivery", "delivery-9");
            same(&store.erase_aggregate_events(&scope).await, &Ok(0));
        }
        Write::Erasure => {
            let now = time::OffsetDateTime::now_utc();
            store.shared().erase_expired(now);
        }
    }
}

/// `read` made on `store`, which holds sequences 1 and 2.
async fn make_read(read: Read, store: &SqliteStore) {
    match read {
        Read::Query => {
            let every = vec![Filter::default()];
            let stream = store.query_events(every, QueryOptions::default()).await;
            let seqs: Vec<i64> = stream
                .map(|item| item.expect("an event").event.metadata.seq.get())
                .collect()
                .await;
            same(&seqs, &vec![1, 2]);
        }
        Read::EventBySeq => {
            let event = store.event_by_seq(seq(1)).await.expect("quote-1");
            same(&event.metadata.id.as_str(), &"quote-1");
        }
        Read::WaitForSequence => same(&store.wait_for_sequence(seq(2)).await, &Ok(())),
    }
}

/// `stream` made on `live` or `unresolved`.
async fn make_on_stream(
    stream: Stream,
    mut live: crate::QueryStream,
    mut unresolved: crate::QueryStream,
) {
    match stream {
        Stream::LivePoll => {
            let next = live.next().await.expect("an item").expect("an event");
            same(&next.event.metadata.seq, &seq(1));
        }
        Stream::StartAfter => same(&unresolved.start_after().await, &Ok(None)),
        Stream::Window => same(&unresolved.window().await, &Ok(None)),
        Stream::StartTime => same(&unresolved.start_time().await, &Ok(None)),
    }
}

/// Fails the test unless `answer` is `expected`: a function, where
/// `assert_eq!` would add to each match's complexity.
#[track_caller]
fn same<T: PartialEq + std::fmt::Debug>(answer: &T, expected: &T) {
    assert_eq!(answer, expected);
}

/// A started store on a new file at `path` holding quote-1, a live stream
/// of it from its start that has delivered nothing, and a historical
/// stream held unresolved, made while the counter was one the store did
/// not write and mended after.
async fn with_streams(path: &TempPath) -> (SqliteStore, crate::QueryStream, crate::QueryStream) {
    let store = SqliteStore::open(&path.0).expect("a new file");
    store.start().expect("started");
    store
        .add_event(quote("quote-1", "acme"))
        .await
        .expect("appended");
    let live = QueryOptions::default().with_delivery(Delivery::Live);
    let live = store.query_events(vec![Filter::default()], live).await;
    let spoil = "UPDATE sequence_counter SET last_seq = 'spoiled' WHERE only = 1";
    store.database().execute(spoil, []).expect("spoiled");
    let unresolved = store
        .query_events(vec![Filter::default()], QueryOptions::default())
        .await;
    let mend = "UPDATE sequence_counter SET last_seq = 1 WHERE only = 1";
    store.database().execute(mend, []).expect("mended");
    (store, live, unresolved)
}

// Each call, made while an append holds the store's lock waiting for
// another connection's write lock, waits for the store's lock without
// holding up the runtime, and completes once the lock is released.
#[test]
fn given_an_append_waiting_for_another_connections_lock_when_another_call_waits_for_the_store_then_the_runtime_runs_on()
 {
    for call in CALLS {
        let path = TempPath::new("runtime-behind");
        runtime().block_on(async {
            let (store, live, unresolved) = with_streams(&path).await;
            let other = locked(&path);
            let append = appending(&store, "quote-4");
            let first = task_delay().await;
            let behind = tokio::spawn(make(call, store.clone(), live, unresolved));

            let delayed = task_delay().await;
            let ticked = tick().await;

            assert!(
                first < TICK_BOUND,
                "{call:?}: the first other task waited {first:?}"
            );
            assert!(
                delayed < TICK_BOUND,
                "{call:?}: another task waited {delayed:?}"
            );
            assert!(ticked < TICK_BOUND, "{call:?}: the sleep took {ticked:?}");
            assert!(!behind.is_finished(), "{call:?}: the call did not wait");
            other.execute_batch("ROLLBACK").expect("released");
            let (added, _) = append.await.expect("the append's task");
            assert_eq!(added, Ok(seq(2)), "{call:?}");
            tokio::time::timeout(DEADLINE, behind)
                .await
                .expect("the call completes")
                .expect("the call's task");
            store.close();
        });
    }
}

/// A call of the store's that takes its lifecycle lock.
#[derive(Debug, Clone, Copy)]
enum LifecycleCall {
    Start,
    Close,
}

/// `call` made on `store`, which has not been started.
fn make_lifecycle_call(call: LifecycleCall, store: &SqliteStore) {
    match call {
        LifecycleCall::Start => same(&store.start(), &Ok(())),
        LifecycleCall::Close => store.close(),
    }
}

/// A run of the erasure of expired events on its own task, made under the
/// store's lifecycle lock as `gotoes-localstore`'s erasure loop makes each
/// run (`run_if_started`).
fn erasing(store: &SqliteStore) -> tokio::task::JoinHandle<()> {
    let store = store.clone();
    tokio::spawn(async move {
        let _lifecycle = store.shared().lifecycle();
        store
            .shared()
            .erase_expired(time::OffsetDateTime::now_utc());
    })
}

// `start` and `close`, made while an erasure run holds the lifecycle lock
// waiting for another connection's write lock, wait for the run without
// holding up the runtime (slice SQ5's cold review, finding 2).
#[test]
fn given_an_erasure_run_waiting_for_another_connections_lock_when_started_or_closed_then_the_runtime_runs_on()
 {
    for call in [LifecycleCall::Start, LifecycleCall::Close] {
        let path = TempPath::new("runtime-lifecycle");
        let store = SqliteStore::open(&path.0).expect("a new file");
        runtime().block_on(async {
            let other = locked(&path);
            let run = erasing(&store);
            let first = task_delay().await;
            let caller = store.clone();
            let behind = tokio::spawn(async move { make_lifecycle_call(call, &caller) });

            let delayed = task_delay().await;

            assert!(
                first < TICK_BOUND,
                "{call:?}: the first other task waited {first:?}"
            );
            assert!(
                delayed < TICK_BOUND,
                "{call:?}: another task waited {delayed:?}"
            );
            assert!(!behind.is_finished(), "{call:?}: the call did not wait");
            other.execute_batch("ROLLBACK").expect("released");
            run.await.expect("the run's task");
            tokio::time::timeout(DEADLINE, behind)
                .await
                .expect("the call completes")
                .expect("the call's task");
            store.close();
        });
    }
}

// On a runtime with one thread, where no other thread could take the
// runtime's tasks, and outside a runtime, the store's calls run on the
// caller's thread: they complete, and do not panic.
#[test]
fn given_a_current_thread_runtime_or_none_when_called_then_the_calls_complete() {
    let store = SqliteStore::open_in_memory().expect("a store");
    let current = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a runtime");

    let added = current.block_on(store.add_event(quote("quote-1", "acme")));
    let outside = store.add_event_now(quote("quote-2", "swift"));

    assert_eq!(added, Ok(seq(1)));
    assert_eq!(outside, Ok(seq(2)));
}

// On a thread of a runtime's blocking pool, `block_in_place` runs its
// work as it is, and the store's calls complete there.
#[test]
fn given_a_thread_of_the_blocking_pool_when_called_then_the_call_completes() {
    let store = SqliteStore::open_in_memory().expect("a store");

    let added = runtime().block_on(async move {
        tokio::task::spawn_blocking(move || store.add_event_now(quote("quote-1", "acme")))
            .await
            .expect("the blocking task")
    });

    assert_eq!(added, Ok(seq(1)));
}
