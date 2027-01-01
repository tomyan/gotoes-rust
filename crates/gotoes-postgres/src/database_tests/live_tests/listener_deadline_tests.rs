//! The listener's waits on the store's clock: an attempt's deadline, the
//! reconnect interval and the back-off after a failed attempt, with a
//! proxy between the `LISTEN` connection and the cluster that can stop the
//! server's replies with the sockets kept open, refuse connections or drop
//! them. Go: `listener_deadline_live_test.go` at commit d9c89c7, whose
//! tests wait out its 10 s deadlines on the system clock; here the store's
//! clock is a `ManualClock` the test moves, so each case takes no wait of
//! that length.
//!

use std::sync::{Arc, Mutex};
use std::time::Duration;

use deadpool_postgres::Pool;
use gotoes::expired_erasure::INTERVAL;
use gotoes::{EventStore, Start};
use gotoes_testkit::ManualClock;

use super::super::proxy_tests::{FreezingProxy, Mode};
use super::{
    BACK_OFF_ASKED, DELIVERY, LiveTable, REPORTED, WINDOW, listening_backends, live, next,
    no_listening_backend, polled, quote, start,
};
use crate::database_tests::{cluster_config, core_store, pool};
use crate::{Error, Store, Warning};

/// The listener's deadline for one connection attempt, on the store's
/// clock: `listener.rs`'s `ATTEMPT_DEADLINE`, Go's two 10 s
/// `listenerRequestDeadline` windows together.
pub(super) const ATTEMPT_DEADLINE: Duration = Duration::from_secs(20);

/// The reconnect interval after a lost connection, and the first back-off
/// after a failed attempt: `listener.rs`'s `MIN_RECONNECT`, Go's
/// `listenerMinReconnect`.
pub(super) const MIN_RECONNECT: Duration = Duration::from_secs(10);

/// A table and a store on it whose `LISTEN` connection, alone, goes
/// through `proxy`; its pool reaches the cluster directly. Go:
/// `listenerFixture`.
pub(super) struct Listening {
    pub(super) table: LiveTable,
    pub(super) proxy: FreezingProxy,
    pub(super) store: Store<Pool, ManualClock>,
    pub(super) clock: ManualClock,
    warnings: Arc<Mutex<Vec<Warning>>>,
}

impl Listening {
    /// Not started.
    async fn new() -> Self {
        let table = LiveTable::new().await;
        let proxy = FreezingProxy::start().await;
        let clock = ManualClock::default();
        let warnings = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&warnings);
        let store = core_store(
            pool(cluster_config(), 4),
            proxy.config(),
            table.table.clone(),
        )
        .with_clock(clock.clone())
        .with_warning_handler(move |warning| kept.lock().expect("lock").push(warning));
        Self {
            table,
            proxy,
            store,
            clock,
            warnings,
        }
    }

    /// Started, its `LISTEN` connection open through the proxy.
    pub(super) async fn started() -> Self {
        let listening = Self::new().await;
        start(&listening.store).await.expect("the store starts");
        assert_eq!(listening_backends(&listening.table).await, 1);
        listening
    }

    /// The store's pending sleeps while the listener is connected and
    /// waiting, once the erasure loop, a task `start` spawns, has asked
    /// for its first wait (`gotoes::expired_erasure::INTERVAL`, with the
    /// clock not yet moved), within [`REPORTED`]: the count
    /// [`connect_time_read`] waits for after a reconnect. Called after
    /// [`started`](Self::started), which returns once the listener has
    /// read its connect time.
    pub(super) async fn idle_sleeps(&self) -> usize {
        let erasing = tokio::time::timeout(REPORTED, async {
            while !self.clock.requested_sleeps().contains(&INTERVAL) {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await;
        assert!(erasing.is_ok(), "the erasure loop waits for its first run");
        self.clock.pending_sleeps()
    }

    /// The warnings handed on so far, as text.
    pub(super) fn warned(&self) -> Vec<String> {
        let warnings = self.warnings.lock().expect("lock");
        warnings.iter().map(ToString::to_string).collect()
    }

    /// How many sleeps the store has asked its clock for so far: the mark
    /// from which [`asked`](Self::asked) counts. The start's check asks for
    /// a 10 s sleep too (`START_CHECK_DEADLINE`), so a count from the
    /// beginning would take it for the listener's.
    pub(super) fn mark(&self) -> usize {
        self.clock.requested_sleeps().len()
    }

    /// Waits until the store has asked its clock for `count` sleeps of
    /// `length` since `mark`, within [`BACK_OFF_ASKED`].
    pub(super) async fn asked(&self, mark: usize, length: Duration, count: usize) {
        let asked = || {
            let sleeps = self.clock.requested_sleeps();
            let since = sleeps.get(mark..).unwrap_or_default();
            let asked = since.iter().filter(|sleep| **sleep == length).count();
            (asked >= count).then_some(())
        };
        let waited = tokio::time::timeout(BACK_OFF_ASKED, async {
            while asked().is_none() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await;
        assert!(
            waited.is_ok(),
            "{count} sleeps of {length:?} asked for since {mark}; got {:?}",
            self.clock.requested_sleeps()
        );
    }

    /// Moves the clock on by `length` once the store has asked it for
    /// `count` sleeps of that length since `mark`.
    pub(super) async fn pass(&self, mark: usize, length: Duration, count: usize) {
        self.asked(mark, length, count).await;
        self.clock.advance(length);
    }

    /// Waits, within [`DELIVERY`], until the proxy has accepted `count`
    /// connections.
    pub(super) async fn accepted(&self, count: usize) {
        let reached = polled(|| (self.proxy.accepted() >= count).then_some(())).await;
        assert!(
            reached.is_some(),
            "{count} connections expected; the proxy accepted {}",
            self.proxy.accepted()
        );
    }
}

/// Whether a request is a simple query that begins `LISTEN`, which the
/// listener sends once it has connected. Go:
/// `isSimpleQueryStartingWith("LISTEN")`.
fn is_listen(kind: u8, body: &[u8]) -> bool {
    kind == b'Q' && body.windows(b"LISTEN".len()).any(|part| part == b"LISTEN")
}

// Go: TestSharedReader_GivenNoReplyToListen_WhenStartedWithoutADeadline_ThenStartReturnsNilWithinTheDeadlineAndAWarningNamesIt.
#[tokio::test]
async fn given_no_reply_to_listen_then_start_returns_at_the_attempts_deadline_and_a_warning_names_it()
 {
    let listening = Listening::new().await;
    let frozen = listening.proxy.freeze_after(is_listen);
    let mark = listening.mark();

    let (started, ()) = tokio::join!(start(&listening.store), async {
        tokio::time::timeout(DELIVERY, frozen)
            .await
            .expect("the LISTEN reaches the proxy")
            .expect("the proxy says so");
        listening.pass(mark, ATTEMPT_DEADLINE, 1).await;
    });

    started.expect("a LISTEN connection that cannot be opened does not fail the start");
    let warned = listening.warned();
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(
        warned[0].contains("LISTEN connection could not be opened at Start"),
        "{warned:?}"
    );
    assert!(warned[0].contains("no reply within 20s"), "{warned:?}");
    assert!(
        warned[0].contains(&format!("table {}", listening.table.table)),
        "{warned:?}"
    );
    let mut stream = listening
        .store
        .query_events(Vec::new(), live(Start::Now))
        .await;
    listening
        .store
        .add_event(quote("polled"))
        .await
        .expect("an append");
    let polled = next(&mut stream).await.expect("an event");
    assert_eq!(polled.event.metadata.id, "polled");
    listening.store.close().await;
    no_listening_backend(&listening.table).await;
}

// Go: TestSharedReader_GivenNoReplyToTheReListenAfterAReconnect_WhenTheStoreIsClosed_ThenCloseReturnsWithinTheDeadline.
// Go's Close returns when the reconnect's deadline fires; here closing stops
// the listener's task, so it returns with the clock not moved at all.
#[tokio::test]
async fn given_no_reply_to_the_relisten_after_a_reconnect_when_the_store_is_closed_then_close_returns_at_once()
 {
    let listening = Listening::started().await;
    let mut stream = listening
        .store
        .query_events(Vec::new(), live(Start::Now))
        .await;
    let reading = tokio::spawn(async move { crate::database_tests::poll_next(&mut stream).await });
    let frozen = listening.proxy.freeze_after(is_listen);
    let mark = listening.mark();
    listening.proxy.drop_connections();
    listening.pass(mark, MIN_RECONNECT, 1).await;
    tokio::time::timeout(DELIVERY, frozen)
        .await
        .expect("the reconnect's LISTEN reaches the proxy")
        .expect("the proxy says so");
    listening.asked(mark, ATTEMPT_DEADLINE, 1).await;

    let closed = tokio::time::timeout(DELIVERY, listening.store.close()).await;

    assert!(closed.is_ok(), "close waited for the reconnect's deadline");
    let ended = tokio::time::timeout(DELIVERY, reading)
        .await
        .expect("the read ends when the store closes")
        .expect("the read does not panic");
    assert!(matches!(ended, Some(Err(Error::StreamClosed))), "{ended:?}");
}

// Go: TestSharedReader_GivenTheListenerInReconnectBackOff_WhenTheStoreIsClosed_ThenItsGoroutineEndsAtTheNextAttempt.
// Here closing stops the listener's task in its back-off: no attempt
// follows when the clock passes it.
#[tokio::test]
async fn given_the_listener_in_its_reconnect_back_off_when_the_store_is_closed_then_it_makes_no_further_attempt()
 {
    let listening = Listening::started().await;
    let accepted = listening.proxy.accepted();
    listening.proxy.set_mode(Mode::Refuse);
    let mark = listening.mark();
    listening.proxy.drop_connections();
    listening.pass(mark, MIN_RECONNECT, 1).await;
    listening.accepted(accepted + 1).await;
    listening.asked(mark, MIN_RECONNECT, 2).await;

    listening.store.close().await;
    listening.clock.advance(MIN_RECONNECT);

    tokio::time::sleep(WINDOW).await;
    assert_eq!(
        listening.proxy.accepted(),
        accepted + 1,
        "an attempt after close"
    );
}

// Go: TestSharedReader_GivenAFailedReconnectAttempt_ThenTheStreamStillDeliversAndTheListenerTriesAgain.
#[tokio::test]
async fn given_a_failed_reconnect_attempt_then_the_stream_still_delivers_and_the_listener_tries_again_after_its_back_off()
 {
    let listening = Listening::started().await;
    let mut stream = listening
        .store
        .query_events(Vec::new(), live(Start::Now))
        .await;
    let accepted = listening.proxy.accepted();
    listening.proxy.set_mode(Mode::Refuse);
    let mark = listening.mark();
    listening.proxy.drop_connections();
    listening.pass(mark, MIN_RECONNECT, 1).await;
    listening.accepted(accepted + 1).await;

    listening
        .store
        .add_event(quote("while-disconnected"))
        .await
        .expect("an append");

    let delivered = next(&mut stream).await.expect("an event");
    assert_eq!(delivered.event.metadata.id, "while-disconnected");
    assert_eq!(
        listening.proxy.accepted(),
        accepted + 1,
        "a second attempt before the back-off ended"
    );
    listening.pass(mark, MIN_RECONNECT, 2).await;
    listening.accepted(accepted + 2).await;
}

// Go: TestSharedReader_GivenAnIdleListenerPastTheDeadline_ThenItIsNotTornDownAndStillWakesOnAnAppend.
#[tokio::test]
async fn given_an_idle_listener_past_the_attempts_deadline_then_it_is_not_torn_down_and_still_wakes_on_an_append()
 {
    let listening = Listening::started().await;
    let mut stream = listening
        .store
        .query_events(Vec::new(), live(Start::Now))
        .await;
    let accepted = listening.proxy.accepted();

    listening
        .clock
        .advance(ATTEMPT_DEADLINE + Duration::from_secs(1));
    tokio::time::sleep(WINDOW).await;

    assert_eq!(
        listening.proxy.accepted(),
        accepted,
        "the listener reconnected"
    );
    assert_eq!(listening_backends(&listening.table).await, 1);
    assert!(listening.warned().is_empty(), "{:?}", listening.warned());
    let forwarded = listening.proxy.forwarded();
    listening
        .store
        .add_event(quote("after-idle"))
        .await
        .expect("an append");
    // The reader's 100 ms poll would deliver the event without the
    // listener: the notification crossing the proxy is what shows the
    // listener woke.
    let notified = polled(|| (listening.proxy.forwarded() > forwarded).then_some(())).await;
    assert!(
        notified.is_some(),
        "no notification reached the LISTEN connection"
    );
    let delivered = next(&mut stream).await.expect("an event");
    assert_eq!(delivered.event.metadata.id, "after-idle");
}

// No Go test: lib/pq connects again `listenerMinReconnect` after the
// previous connect, not after the loss. Here that is on the store's clock.
#[tokio::test]
async fn given_a_connection_that_lasted_4_s_when_it_is_lost_then_the_reconnect_comes_6_s_later_on_the_stores_clock()
 {
    let listening = Listening::started().await;
    let accepted = listening.proxy.accepted();
    listening.clock.advance(Duration::from_secs(4));

    let mark = listening.mark();
    listening.proxy.drop_connections();
    let rest = Duration::from_secs(6);
    listening.asked(mark, rest, 1).await;
    listening.clock.advance(Duration::from_millis(5999));
    tokio::time::sleep(WINDOW).await;
    assert_eq!(
        listening.proxy.accepted(),
        accepted,
        "a reconnect before {rest:?}"
    );
    listening.clock.advance(Duration::from_millis(1));

    listening.accepted(accepted + 1).await;
    listening_again(&listening).await;
}

/// Waits, within [`DELIVERY`], until the table has one listening backend
/// again: the reconnect has sent its `LISTEN`.
pub(super) async fn listening_again(listening: &Listening) {
    let reached = tokio::time::timeout(DELIVERY, async {
        while listening_backends(&listening.table).await != 1 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(reached.is_ok(), "the reconnect listens again");
}

/// Waits, within [`REPORTED`], until the store's clock has `idle` pending
/// sleeps again, `idle` being [`Listening::idle_sleeps`]: the reconnect
/// has read its connect time.
/// [`listening_again`] returns once the server runs the `LISTEN`, which can
/// be before the listener has read the reply; the attempt's deadline sleep
/// (`ATTEMPT_DEADLINE`) is dropped when the attempt returns, in the same
/// poll as `keep` reads `connected_at` (`listener/keep.rs`, no `await`
/// between), so once the count is back at `idle` the connect time has been
/// read and the clock can be moved (factoring finding 174). The reply is
/// read within a poll or two of the `LISTEN`, as [`REPORTED`] allows.
pub(super) async fn connect_time_read(listening: &Listening, idle: usize) {
    let read = tokio::time::timeout(REPORTED, async {
        while listening.clock.pending_sleeps() != idle {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(
        read.is_ok(),
        "{idle} pending sleeps expected once the reconnect has connected; {} pending",
        listening.clock.pending_sleeps()
    );
}

// Go: TestSharedReader_GivenAStalledHandshake_WhenStartsContextEnds_ThenStartReturnsAtOnceAndTheListenerGoroutineEndsAtTheDeadline.
// Go's start returns at once when its context ends, and the stalled
// listener ends at the deadline; here dropping the start drops the attempt,
// whose connection closes at once, with the clock not moved. The attempt
// stalls at its LISTEN rather than in the handshake, so that its backend
// can be told apart: it is the table's listening backend. E8's
// reconnect_tests.rs has the start's half for a stall in the handshake.
#[tokio::test]
async fn given_a_stalled_listen_when_the_start_is_dropped_then_the_attempts_connection_closes_at_once()
 {
    let listening = Listening::new().await;
    let frozen = listening.proxy.freeze_after(is_listen);
    let mut starting = Box::pin(start(&listening.store));
    tokio::select! {
        started = &mut starting => panic!("the start ended: {started:?}"),
        reached = frozen => reached.expect("the LISTEN reaches the proxy"),
    }
    let listened = tokio::time::timeout(DELIVERY, async {
        while listening_backends(&listening.table).await != 1 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(listened.is_ok(), "the LISTEN reached the server");

    drop(starting);

    no_listening_backend(&listening.table).await;
}
