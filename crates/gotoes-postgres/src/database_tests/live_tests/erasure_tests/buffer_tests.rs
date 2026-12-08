//! An erasure removes what it deleted from the store's buffer even when
//! the reader's read, or the prefill of `start`, had run on the server and
//! not yet taken the rows; and a dropped erasure whose commit had been
//! sent still removes them. Go: `buffer_erase_test.go`, whose pausing
//! proxy is [`PausingRelay`] here.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gotoes::{EventStore, Start};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{Notify, watch};

use super::super::{DELIVERY, LiveTable, live, next};
use super::{quote_of, scope_of};
use crate::database_tests::{cluster_config, cluster_socket, core_store, pool, relayed_config};
use crate::{Store, StoreStream};

/// The shared reader's read of a newly proven range: no other statement
/// has this text. Go: `takeRowsText`.
const TAKE_ROWS_TEXT: &str = "WHERE seq > $1 AND seq <= $2 AND NOT (";

/// The prefill's read at `start`. Go: `prefillText`.
const PREFILL_TEXT: &str = "WHERE seq <= $1 AND NOT (";

/// What the relay's connections share: the text whose statement's reply
/// is held next, a signal that such a reply has arrived from the server,
/// and the release.
struct Pause {
    text: Mutex<Option<String>>,
    arrived: Notify,
    released: watch::Sender<bool>,
}

/// A relay to the run's cluster that can hold the server's reply to one
/// statement after the server has run it, until released. Go:
/// `pausingProxy` and `pauseAfterExecuteOf`.
struct PausingRelay {
    port: u16,
    pause: Arc<Pause>,
}

impl PausingRelay {
    async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a loopback port");
        let port = listener.local_addr().expect("its address").port();
        let pause = Arc::new(Pause {
            text: Mutex::new(None),
            arrived: Notify::new(),
            released: watch::Sender::new(false),
        });
        let shared = Arc::clone(&pause);
        tokio::spawn(async move {
            while let Ok((inbound, _)) = listener.accept().await {
                tokio::spawn(relay_one(inbound, cluster_socket(), Arc::clone(&shared)));
            }
        });
        Self { port, pause }
    }

    /// Holds the reply to the next statement whose text holds `text`.
    fn pause_after(&self, text: &str) {
        self.pause.released.send_replace(false);
        *self.pause.text.lock().expect("lock") = Some(text.to_owned());
    }

    /// Returns once a held reply has arrived from the server, within
    /// [`DELIVERY`].
    async fn arrived(&self) {
        let arrived = tokio::time::timeout(DELIVERY, self.pause.arrived.notified()).await;
        assert!(arrived.is_ok(), "the paused statement never ran");
    }

    fn release(&self) {
        self.pause.released.send_replace(true);
    }

    /// A store on `table` whose pool goes through the relay; its `LISTEN`
    /// connection goes straight to the cluster.
    fn store(&self, table: &LiveTable) -> Store {
        core_store(
            pool(relayed_config(self.port), 4),
            cluster_config(),
            table.table.clone(),
        )
    }
}

/// Relays `inbound` to `socket`, holding the server's next reply once the
/// client has sent the paused text.
async fn relay_one(inbound: tokio::net::TcpStream, socket: PathBuf, pause: Arc<Pause>) {
    let Ok(outbound) = tokio::net::UnixStream::connect(&socket).await else {
        return;
    };
    let (mut client_read, mut client_write) = inbound.into_split();
    let (mut server_read, mut server_write) = outbound.into_split();
    let held = Arc::new(AtomicBool::new(false));
    let sent_paused = Arc::clone(&held);
    let watching = Arc::clone(&pause);
    tokio::spawn(async move {
        let mut buffer = vec![0_u8; 64 * 1024];
        while let Ok(read) = client_read.read(&mut buffer).await {
            if read == 0 {
                return;
            }
            if paused_text_sent(&watching, &buffer[..read]) {
                sent_paused.store(true, Ordering::SeqCst);
            }
            if server_write.write_all(&buffer[..read]).await.is_err() {
                return;
            }
        }
    });
    let mut buffer = vec![0_u8; 64 * 1024];
    while let Ok(read) = server_read.read(&mut buffer).await {
        if read == 0 {
            return;
        }
        if held.swap(false, Ordering::SeqCst) {
            pause.arrived.notify_one();
            let mut released = pause.released.subscribe();
            let _ = released.wait_for(|released| *released).await;
        }
        if client_write.write_all(&buffer[..read]).await.is_err() {
            return;
        }
    }
}

/// Whether `sent` holds the paused text, which it then clears: the reply
/// to one statement is held.
fn paused_text_sent(pause: &Pause, sent: &[u8]) -> bool {
    let sent = String::from_utf8_lossy(sent);
    let mut text = pause.text.lock().expect("lock");
    let found = text.as_deref().is_some_and(|text| sent.contains(text));
    if found {
        *text = None;
    }
    found
}

/// The next event of `stream`'s sequence.
async fn next_seq(stream: &mut StoreStream) -> gotoes::Seq {
    next(stream).await.expect("an event").event.metadata.seq
}

// Go: TestEraseAggregateEvents_GivenTheReadersReadOfTheRowsHasRun_WhenTheEraseCommitsBeforeTheReaderTakesThem_ThenNoStreamReceivesThem
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_readers_read_of_the_rows_has_run_when_the_erasure_commits_before_the_reader_takes_them_then_no_stream_receives_them()
 {
    let table = LiveTable::new().await;
    let relay = PausingRelay::start().await;
    let store = relay.store(&table);
    super::super::start(&store).await.expect("the store starts");
    let mut stream = store.query_events(Vec::new(), live(Start::Now)).await;
    relay.pause_after(TAKE_ROWS_TEXT);

    store
        .add_event(quote_of("erased", "op-1"))
        .await
        .expect("append");
    relay.arrived().await;
    let erased = store.erase_aggregate_events(&scope_of("erased")).await;
    assert_eq!(erased.expect("the erasure"), 1);
    relay.release();

    let kept = store
        .add_event(quote_of("kept", "op-2"))
        .await
        .expect("append");
    assert_eq!(next_seq(&mut stream).await, kept);
    assert_eq!(store.buffer_stats().expect("started").entries, 1);
}

// Go: TestEraseAggregateEvents_GivenStartsPrefillHasRun_WhenTheEraseCommitsBeforeStartTakesTheRows_ThenTheBufferNeverHoldsThem
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_prefill_has_run_when_the_erasure_commits_before_start_takes_the_rows_then_the_buffer_never_holds_them()
 {
    let table = LiveTable::new().await;
    let relay = PausingRelay::start().await;
    let store = Arc::new(relay.store(&table));
    store
        .add_event(quote_of("erased", "op-1"))
        .await
        .expect("append");
    let kept = store
        .add_event(quote_of("kept", "op-2"))
        .await
        .expect("append");
    relay.pause_after(PREFILL_TEXT);
    let starting = Arc::clone(&store);
    let started = tokio::spawn(async move { super::super::start(&starting).await });

    relay.arrived().await;
    let erased = store.erase_aggregate_events(&scope_of("erased")).await;
    assert_eq!(erased.expect("the erasure"), 1);
    relay.release();

    let started = tokio::time::timeout(DELIVERY, started).await;
    started
        .expect("start returns")
        .expect("its task")
        .expect("the store starts");
    let stats = store.buffer_stats().expect("started");
    assert_eq!(
        (stats.entries, stats.held.clone()),
        (1, Some(kept..=kept)),
        "{stats:?}"
    );
    let mut stream = store.query_events(Vec::new(), live(Start::Beginning)).await;
    assert_eq!(next_seq(&mut stream).await, kept);
}

// No Go test: Go's call cannot be dropped between its commit and its
// removal from the buffer. A future dropped once the commit has been sent
// leaves the commit and the removal to their task.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_an_erasure_whose_commit_was_sent_when_its_future_is_dropped_then_the_rows_go_and_the_buffer_drops_them()
 {
    let table = LiveTable::new().await;
    let relay = PausingRelay::start().await;
    let store = relay.store(&table);
    super::super::start(&store).await.expect("the store starts");
    let erased = store
        .add_event(quote_of("erased", "op-1"))
        .await
        .expect("append");
    let buffered = super::super::polled(|| {
        store
            .buffer_stats()
            .filter(|stats| stats.held == Some(erased..=erased))
    });
    assert!(buffered.await.is_some(), "buffered");
    relay.pause_after("COMMIT");
    let scope = scope_of("erased");
    let mut erasing = Box::pin(store.erase_aggregate_events(&scope));

    let committed = tokio::select! {
        _ = &mut erasing => false,
        () = relay.arrived() => true,
    };
    assert!(committed, "the commit's reply is held");
    drop(erasing);
    relay.release();

    let dropped = super::super::polled(|| store.buffer_stats().filter(|stats| stats.entries == 0));
    assert!(dropped.await.is_some(), "{:?}", store.buffer_stats());
    assert!(!super::is_stored(&table, "op-1").await);
}

// No Go test: Go's call cannot be dropped. A future dropped once the
// server has run the `DELETE`, before its reply arrives, has not
// committed: the connection is discarded, the transaction rolls back, and
// the row stays.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_an_erasure_whose_delete_has_run_when_its_future_is_dropped_before_the_reply_then_the_row_stays()
 {
    let table = LiveTable::new().await;
    let relay = PausingRelay::start().await;
    let store = relay.store(&table);
    store
        .add_event(quote_of("erased", "op-1"))
        .await
        .expect("append");
    relay.pause_after("DELETE FROM");
    let scope = scope_of("erased");
    let mut erasing = Box::pin(store.erase_aggregate_events(&scope));

    let ran = tokio::select! {
        _ = &mut erasing => false,
        () = relay.arrived() => true,
    };
    assert!(ran, "the DELETE's reply is held");
    drop(erasing);
    relay.release();

    tokio::time::sleep(super::super::WINDOW).await;
    assert!(super::is_stored(&table, "op-1").await, "rolled back");
}
