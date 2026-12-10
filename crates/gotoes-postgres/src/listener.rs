//! The store's one `LISTEN` connection, which wakes the shared reader when
//! an append's notification arrives. Go: `notificationListener`
//! (`notification_listener.go`), the dialer and deadlines of
//! `listener_dialer.go`, `listener_deadline_conn.go` and
//! `listener_socket_linux.go`, and the reconnect of lib/pq v1.10.9's
//! `Listener` (`notify.go`, `listenerMain`) at commit d9c89c7.
//!
//! A notification is a wake-up: its payload is not read, because
//! delivering the notified row could pass a lower sequence that is still
//! open (Go's `docs/design/event-storage.md`, "Stream ordering
//! invariant").
//!
//! The listener waits on the store's clock, as the reader's back-off does:
//! an attempt's deadline, the reconnect interval and the wait after a
//! failed attempt. Go waits on the system clock, which is a store's default
//! clock. The TCP connect's deadline and the keepalive's
//! `TCP_USER_TIMEOUT` are the driver's and the operating system's, on real
//! time.

use std::error::Error as StdError;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use gotoes::Clock;
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tokio_postgres::{AsyncMessage, Client};

use crate::TableName;
use crate::connector::{Connector, Messages};
use crate::notification::{listen_statement, notification_channel};

mod keep;
#[cfg(test)]
mod tests;

use keep::keep;

/// The deadline of each wait for a reply: the TCP connect, and the
/// keepalive's `TCP_USER_TIMEOUT`. Go: `listenerRequestDeadline`, 10 s,
/// chosen, not measured (a live server replies in milliseconds).
pub(crate) const REQUEST_DEADLINE: Duration = Duration::from_secs(10);

/// The deadline of a whole connection attempt: the TCP connect, the
/// handshake and the reply to `LISTEN`. Go bounds the TCP connect with
/// [`REQUEST_DEADLINE`] and then the handshake and the reply with another;
/// `tokio-postgres` gives no point between the two, so the attempt has
/// both windows together.
const ATTEMPT_DEADLINE: Duration = Duration::from_secs(20);

/// After a lost connection, the next attempt comes this long after the
/// previous connect, or at once when the connection lasted longer; after a
/// failed attempt, the wait before the next starts here and doubles. Go:
/// `listenerMinReconnect`, lib/pq's timing, chosen, not measured.
const MIN_RECONNECT: Duration = Duration::from_secs(10);

/// The longest wait between two failed attempts. Go:
/// `listenerMaxReconnect`, chosen, not measured.
const MAX_RECONNECT: Duration = Duration::from_mins(1);

/// The keepalive of the idle connection: a probe after 30 s, then every
/// 10 s, three of them. Go: `listenerKeepAlive`, chosen, not measured.
const KEEPALIVE_IDLE: Duration = Duration::from_secs(30);
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(10);
const KEEPALIVE_RETRIES: u32 = 3;

/// Why an attempt or an open connection failed.
pub(crate) type Failure = Arc<dyn StdError + Send + Sync>;

/// What the listener reports once it is open: Go's two `slog.Warn` calls
/// of `notificationListener`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lapse {
    /// The connection was lost. Go: `disconnected`.
    Lost,
    /// An attempt to connect again failed. Go: `connectionAttemptFailed`.
    Reconnecting,
}

/// Where the listener reports a lapse.
pub(crate) type Report = Arc<dyn Fn(Lapse, Failure) + Send + Sync>;

/// No reply came within the attempt's deadline.
#[derive(Debug)]
struct NoReply;

impl fmt::Display for NoReply {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "no reply within {}s", ATTEMPT_DEADLINE.as_secs())
    }
}

impl StdError for NoReply {}

/// The server ended the connection with no error.
#[derive(Debug)]
struct Ended;

impl fmt::Display for Ended {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the server ended the connection")
    }
}

impl StdError for Ended {}

/// An open `LISTEN` connection, kept by a task of its own, which
/// reconnects it when it is lost. Dropping it stops the task, which closes
/// the connection at its next `await`. Go: `notificationListener` and its
/// `Close`.
#[derive(Debug)]
pub(crate) struct Listener {
    /// The task, until an owner takes it to stop it and wait for it to
    /// end, after which dropping the listener stops nothing.
    pub(crate) task: Option<JoinHandle<()>>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

/// What the listener needs: where it connects, the table whose channel it
/// listens on, what it wakes, where it reports and the clock it waits on.
#[derive(Clone)]
pub(crate) struct Target<C> {
    pub(crate) connector: Connector,
    pub(crate) table_name: TableName,
    pub(crate) wake: Arc<Notify>,
    pub(crate) report: Report,
    pub(crate) clock: C,
}

impl Listener {
    /// Connects and listens on the table's channel, and returns once the
    /// server has replied to `LISTEN`; the connection is then kept by a
    /// task spawned on the current runtime. A failed attempt is returned,
    /// and nothing is left running. Go: `notificationListener.Listen`.
    pub(crate) async fn open<C>(target: Target<C>) -> Result<Self, Failure>
    where
        C: Clock + Clone + 'static,
    {
        let (client, messages) = attempt(&target).await?;
        let connected_at = target.clock.instant();
        let task =
            tokio::spawn(
                async move { match keep(target, client, messages, connected_at).await {} },
            );
        Ok(Self { task: Some(task) })
    }

    /// [`open`](Self::open) that keeps the connection on the calling task,
    /// so that stopping that task closes it: a failed attempt is returned,
    /// and an attempt that succeeded never returns.
    pub(crate) async fn listen<C: Clock>(target: Target<C>) -> Failure {
        match attempt(&target).await {
            Ok((client, messages)) => {
                let connected_at = target.clock.instant();
                match keep(target, client, messages, connected_at).await {}
            }
            Err(failure) => failure,
        }
    }
}

/// The store's settings for the listener's connection: the keepalive, the
/// `TCP_USER_TIMEOUT` and the TCP connect's deadline. Go:
/// `newListenerDialer`.
fn listener_config(connector: &Connector) -> tokio_postgres::Config {
    let mut config = connector.config().clone();
    config
        .connect_timeout(REQUEST_DEADLINE)
        .tcp_user_timeout(REQUEST_DEADLINE)
        .keepalives(true)
        .keepalives_idle(KEEPALIVE_IDLE)
        .keepalives_interval(KEEPALIVE_INTERVAL)
        .keepalives_retries(KEEPALIVE_RETRIES);
    config
}

/// One connection attempt: connect, send `LISTEN` and wait for its reply,
/// within [`ATTEMPT_DEADLINE`] on the target's clock. A notification that
/// arrives meanwhile wakes the reader.
async fn attempt<C: Clock>(target: &Target<C>) -> Result<(Client, Messages), Failure> {
    let connecting = async {
        let (client, mut messages) = target
            .connector
            .connect(listener_config(&target.connector))
            .await
            .map_err(|error| Arc::new(error) as Failure)?;
        let statement = listen_statement(notification_channel(&target.table_name));
        {
            let listen = client.batch_execute(&statement);
            tokio::pin!(listen);
            loop {
                tokio::select! {
                    replied = &mut listen => {
                        replied.map_err(|error| Arc::new(error) as Failure)?;
                        break;
                    }
                    message = next_message(&mut messages) => wake_or_fail(message, &target.wake)?,
                }
            }
        }
        Ok((client, messages))
    };
    // The attempt first, as `tokio::time::timeout` polls it: a reply ready
    // when the deadline ends is taken.
    tokio::select! {
        biased;
        connected = connecting => connected,
        () = target.clock.sleep(ATTEMPT_DEADLINE) => Err(Arc::new(NoReply)),
    }
}

/// The next message the server sends; `None` when the connection has
/// ended.
async fn next_message(
    messages: &mut Messages,
) -> Option<Result<AsyncMessage, tokio_postgres::Error>> {
    std::future::poll_fn(|context| futures_core::Stream::poll_next(messages.as_mut(), context))
        .await
}

/// Wakes the reader for a notification and ignores a notice; the end of
/// the connection, or its error, is the failure.
fn wake_or_fail(
    message: Option<Result<AsyncMessage, tokio_postgres::Error>>,
    wake: &Notify,
) -> Result<(), Failure> {
    match message {
        Some(Ok(AsyncMessage::Notification(_))) => {
            wake.notify_one();
            Ok(())
        }
        Some(Ok(_)) => Ok(()),
        Some(Err(error)) => Err(Arc::new(error)),
        None => Err(Arc::new(Ended)),
    }
}

impl<C> fmt::Debug for Target<C> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Target")
            .field("table_name", &self.table_name)
            .finish_non_exhaustive()
    }
}
