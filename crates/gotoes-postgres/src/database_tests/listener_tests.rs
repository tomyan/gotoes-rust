//! Tests of the store's `LISTEN` connection on the run's cluster. The
//! comment above each names the Go test it was ported from, or says that
//! it has none.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use gotoes::SystemClock;
use tokio::sync::Notify;
use tokio_postgres::NoTls;

use super::{cluster_config, connect, fresh_table_name};
use crate::connector::Connector;
use crate::listener::{Failure, Lapse, Listener, Target};

/// How long a wake-up or a report may take. A local cluster delivers a
/// notification in milliseconds; 2 s leaves CI room and fails well
/// before nextest's 10 s.
const WAIT: Duration = Duration::from_secs(2);

/// The lapses a listener reported, each with its failure's text.
type Lapses = Arc<Mutex<Vec<(Lapse, String)>>>;

/// A listener's target on a fresh table's channel of the run's cluster,
/// on the system clock, and the lapses it reports.
fn target() -> (Target<SystemClock>, Lapses) {
    target_on(cluster_config(), SystemClock)
}

/// A listener's target on a fresh table's channel, connecting with
/// `config` and waiting on `clock`, and the lapses it reports.
fn target_on<C>(config: tokio_postgres::Config, clock: C) -> (Target<C>, Lapses) {
    let lapses = Arc::new(Mutex::new(Vec::new()));
    let reported = Arc::clone(&lapses);
    let target = Target {
        connector: Connector::new(config, NoTls),
        table_name: fresh_table_name("test_listen_"),
        wake: Arc::new(Notify::new()),
        report: Arc::new(move |lapse, failure: Failure| {
            reported
                .lock()
                .expect("lock")
                .push((lapse, failure.to_string()));
        }),
        clock,
    };
    (target, lapses)
}

// No Go test: the wake-up a notification on the table's channel gives.
// Go's `TestAddEvent_*Notified` listen with their own lib/pq listener.
#[tokio::test]
async fn given_an_open_listener_when_the_tables_channel_is_notified_then_the_reader_is_woken() {
    let (target, _) = target();
    let wake = Arc::clone(&target.wake);
    let channel = target.table_name.to_string();
    let _listener = Listener::open(target).await.expect("the listener opens");
    let client = connect().await;
    client
        .execute("SELECT pg_notify($1, '7')", &[&channel])
        .await
        .expect("notify");
    tokio::time::timeout(WAIT, wake.notified())
        .await
        .expect("the notification wakes the reader");
}

// Go: TestNotificationListener_GivenTheConnectionIsLostAfterListenReturned_ThenTheListenerStaysOpen
// The reconnect itself comes 10 s after the connect (lib/pq's timing),
// longer than a test may run; here the loss is reported and the listener
// is still running.
#[tokio::test]
async fn given_the_connection_is_lost_after_it_opened_then_the_loss_is_reported_and_the_listener_stays_open()
 {
    let (target, lapses) = target();
    let channel = target.table_name.to_string();
    let _listener = Listener::open(target).await.expect("the listener opens");
    let client = connect().await;
    let ended: bool = client
        .query_one(
            "SELECT bool_or(pg_terminate_backend(pid)) FROM pg_stat_activity
             WHERE backend_type = 'client backend' AND query = $1",
            &[&format!("LISTEN \"{channel}\"")],
        )
        .await
        .expect("end the listener's backend")
        .get(0);
    assert!(ended, "the listener's backend was found");
    tokio::time::timeout(WAIT, async {
        while lapses.lock().expect("lock").is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the loss is reported");
    let reported = lapses.lock().expect("lock").clone();
    assert_eq!(reported.len(), 1, "{reported:?}");
    assert_eq!(reported[0].0, Lapse::Lost);
    // It waits to connect again, 10 s after the connect: no new LISTEN
    // backend meanwhile, and no failed attempt reported.
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        listening(&client, &channel).await,
        0,
        "no reconnect before 10 s"
    );
    assert_eq!(lapses.lock().expect("lock").len(), 1);
}

/// The client backends listening on `channel`.
async fn listening(client: &tokio_postgres::Client, channel: &str) -> i64 {
    client
        .query_one(
            "SELECT COUNT(*) FROM pg_stat_activity WHERE backend_type = 'client backend' AND query = $1",
            &[&format!("LISTEN \"{channel}\"")],
        )
        .await
        .expect("count the listening backends")
        .get(0)
}

// Go: the listener's `Close` (`notification_listener.go`), which the
// store's `Close` calls: dropping the listener closes its connection.
#[tokio::test]
async fn given_an_open_listener_when_it_is_dropped_then_its_connection_closes() {
    let (target, _) = target();
    let channel = target.table_name.to_string();
    let listener = Listener::open(target).await.expect("the listener opens");
    let client = connect().await;
    assert_eq!(listening(&client, &channel).await, 1);
    drop(listener);
    tokio::time::timeout(WAIT, async {
        while listening(&client, &channel).await > 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the connection closes");
}

// No Go test: lib/pq's `Listen` reports the first attempt's failure, as
// Go's `connectionAttemptFailed` does while `Listen` is outstanding.
#[tokio::test]
async fn given_nothing_listens_on_the_port_when_opened_then_the_attempt_fails() {
    let (_refusing, port) = crate::database_tests::refusing_port();
    let (mut target, lapses) = target();
    let mut config = tokio_postgres::Config::new();
    config.host("127.0.0.1").port(port).user("quotes");
    target.connector = Connector::new(config, NoTls);
    let failure = Listener::open(target).await.expect_err("nothing listens");
    assert!(failure.to_string().contains("connect"), "{failure}");
    assert!(
        lapses.lock().expect("lock").is_empty(),
        "an open's failure is returned, not reported"
    );
}

// No Go test: lib/pq hands its listener a nil notification after each
// reconnect, which wakes Go's reader; here the reconnect wakes the reader
// once, so that what was appended while the connection was down is read
// without waiting for the reader's poll.
#[tokio::test]
async fn given_a_lost_connection_when_it_is_reconnected_then_the_reader_is_woken() {
    let proxy = super::proxy_tests::FreezingProxy::start().await;
    let clock = gotoes_testkit::ManualClock::default();
    let (target, _) = target_on(proxy.config(), clock.clone());
    let wake = Arc::clone(&target.wake);
    let _listener = Listener::open(target).await.expect("the listener opens");
    proxy.drop_connections();
    let reconnect = Duration::from_secs(10);
    let asked = tokio::time::timeout(WAIT, async {
        while !clock.requested_sleeps().contains(&reconnect) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(asked.is_ok(), "the reconnect's 10 s wait was asked for");

    clock.advance(reconnect);

    tokio::time::timeout(WAIT, wake.notified())
        .await
        .expect("the reconnect wakes the reader");
}

// No Go test: lib/pq sends its `nil` notification once `listenerConnLoop`
// has listened again. The wake comes only once the new `LISTEN` is in
// place: not at the loss, not when the 10 s interval ends, and not after
// a refused attempt (`reviews/T18/adversary.md`, M2 and M3b). A wake given
// early leaves its permit in the `Notify`, so each check that none has
// come waits on `notified()` for 100 ms and finds it not ready.
#[tokio::test]
async fn given_a_lost_connection_and_a_refused_attempt_then_the_reader_is_woken_once_listening_again()
 {
    let proxy = super::proxy_tests::FreezingProxy::start().await;
    let clock = gotoes_testkit::ManualClock::default();
    let (target, lapses) = target_on(proxy.config(), clock.clone());
    let wake = Arc::clone(&target.wake);
    let channel = target.table_name.to_string();
    let _listener = Listener::open(target).await.expect("the listener opens");
    let client = connect().await;
    let interval = Duration::from_secs(10);

    proxy.set_mode(super::proxy_tests::Mode::Refuse);
    proxy.drop_connections();
    asked_for(&clock, interval, 1).await;
    assert!(not_woken(&wake).await, "no wake at the loss");

    clock.advance(interval);
    asked_for(&clock, interval, 2).await;
    let reported: Vec<Lapse> = lapses.lock().expect("lock").iter().map(|l| l.0).collect();
    assert_eq!(reported, [Lapse::Lost, Lapse::Reconnecting]);
    assert!(not_woken(&wake).await, "no wake after a refused attempt");

    proxy.set_mode(super::proxy_tests::Mode::Forward);
    clock.advance(interval);
    // The reader is not waiting when the reconnect wakes it: the wake must
    // be kept for it, as lib/pq's buffered channel keeps its `nil`
    // (`reviews/T19/adversary.md`, X1: `notify_waiters` keeps none). Once
    // the new backend listens, 200 ms lets the listener's task take the
    // `LISTEN` reply and give the wake before anything waits on it; a
    // local cluster replies in milliseconds.
    let listened = tokio::time::timeout(WAIT, async {
        while listening(&client, &channel).await < 1 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(listened.is_ok(), "the reconnect's LISTEN is in place");
    tokio::time::sleep(Duration::from_millis(200)).await;
    tokio::time::timeout(WAIT, wake.notified())
        .await
        .expect("the reconnect wakes the reader, and the wake is kept");
}

/// Waits until `clock` has been asked `times` times for a sleep of
/// `wanted`.
async fn asked_for(clock: &gotoes_testkit::ManualClock, wanted: Duration, times: usize) {
    let asked = tokio::time::timeout(WAIT, async {
        let count = || {
            let requested = clock.requested_sleeps();
            requested.iter().filter(|&&slept| slept == wanted).count()
        };
        while count() < times {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(
        asked.is_ok(),
        "a wait of {wanted:?} was asked for {times} times"
    );
}

/// Whether `wake` holds no wake: its `notified()` is not ready within
/// 100 ms, which leaves a wake that races the check time to arrive.
async fn not_woken(wake: &Notify) -> bool {
    tokio::time::timeout(Duration::from_millis(100), wake.notified())
        .await
        .is_err()
}
