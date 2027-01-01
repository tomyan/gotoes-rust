//! Go's failure fixtures: a loopback relay to the run's cluster that can
//! refuse connections, stop forwarding the server's replies, hold them
//! back and release them, forward again, drop its connections, and answer
//! as a server that is starting up. Go: `freezingProxy` (`freezing_proxy_test.go`) and
//! `startingUpServer` (`unreachable_starting_test.go`) at commit d9c89c7.
//! Test code only: the store under test knows nothing of it.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UnixStream};
use tokio::sync::{oneshot, watch};
use tokio::task::AbortHandle;

use super::{cluster_socket, relayed_config};

/// What the proxy does with a connection it accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    /// Relays it to the cluster.
    Forward,
    /// Closes it at once. Go: `refuseConnections`.
    Refuse,
    /// Answers its startup message with `FATAL 57P03 the database system
    /// is starting up` and closes it. Go: `startingUpServer`'s mode 1.
    StartingUp,
}

/// Whether a client's request, by its type byte and body, arms the freeze.
type Predicate = Box<dyn Fn(u8, &[u8]) -> bool + Send>;

#[derive(Default)]
struct Inner {
    refusing: Option<Mode>,
    frozen: bool,
    freeze_after: Option<(Predicate, oneshot::Sender<()>)>,
    connections: Vec<AbortHandle>,
    accepted: usize,
    forwarded: usize,
}

/// A loopback port relaying to the run's cluster. Go: `freezingProxy`.
#[derive(Clone)]
pub(super) struct FreezingProxy {
    pub(super) port: u16,
    inner: Arc<Mutex<Inner>>,
    /// Whether the server's replies are held back, to be forwarded once
    /// released. Not in Go's proxy (`TIDY.md`, "2027-01-01, slice T25",
    /// item 3).
    held: Arc<watch::Sender<bool>>,
}

impl FreezingProxy {
    /// A proxy that forwards every connection, until the test ends. Go:
    /// `startFreezingProxy`.
    pub(super) async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a loopback port");
        let port = listener.local_addr().expect("its address").port();
        let proxy = Self {
            port,
            inner: Arc::default(),
            held: Arc::new(watch::Sender::new(false)),
        };
        tokio::spawn(proxy.clone().accept(listener, cluster_socket()));
        proxy
    }

    /// Settings that reach the cluster through the proxy. Go:
    /// `proxiedConnStr`.
    pub(super) fn config(&self) -> tokio_postgres::Config {
        relayed_config(self.port)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sets what the proxy does with later connections. Go:
    /// `refuseConnections` and `startingUpServer.mode`.
    pub(super) fn set_mode(&self, mode: Mode) {
        self.lock().refusing = (mode != Mode::Forward).then_some(mode);
    }

    /// Makes every later reply from the server vanish. Go: `freezeReplies`.
    pub(super) fn freeze_replies(&self) {
        self.lock().frozen = true;
    }

    /// Freezes replies before the next request `accept` takes is
    /// forwarded; the receiver hears once it has been sent. Go:
    /// `freezeRepliesAfterRequest`.
    pub(super) fn freeze_after(
        &self,
        accept: impl Fn(u8, &[u8]) -> bool + Send + 'static,
    ) -> oneshot::Receiver<()> {
        let (sender, receiver) = oneshot::channel();
        self.lock().freeze_after = Some((Box::new(accept), sender));
        receiver
    }

    /// Holds back every later reply from the server, on every connection,
    /// until [`release_replies`](Self::release_replies): the bytes are kept,
    /// not discarded as [`freeze_replies`](Self::freeze_replies) discards
    /// them, so a handshake held here completes once released.
    pub(super) fn hold_replies(&self) {
        self.held.send_replace(true);
    }

    /// Forwards the replies held back, and every later one.
    pub(super) fn release_replies(&self) {
        self.held.send_replace(false);
    }

    /// Forwards later connections and every reply again. Go:
    /// `forwardAgain`.
    pub(super) fn forward_again(&self) {
        let mut inner = self.lock();
        inner.refusing = None;
        inner.frozen = false;
    }

    /// Closes both sides of every connection the proxy carries. Go:
    /// `dropConnections`.
    pub(super) fn drop_connections(&self) {
        for connection in std::mem::take(&mut self.lock().connections) {
            connection.abort();
        }
    }

    /// How many connections the proxy has accepted. Go:
    /// `acceptedConnections`.
    pub(super) fn accepted(&self) -> usize {
        self.lock().accepted
    }

    /// How many times the proxy has forwarded the server's bytes to a
    /// client. Go: `repliesForwardedCount`.
    pub(super) fn forwarded(&self) -> usize {
        self.lock().forwarded
    }

    async fn accept(self, listener: TcpListener, socket: PathBuf) {
        while let Ok((client, _)) = listener.accept().await {
            let refusing = {
                let mut inner = self.lock();
                inner.accepted += 1;
                inner.refusing
            };
            match refusing {
                Some(Mode::Refuse) => drop(client),
                Some(_) => {
                    tokio::spawn(answer_starting_up(client));
                }
                None => {
                    let relay = tokio::spawn(self.clone().relay(client, socket.clone()));
                    self.lock().connections.push(relay.abort_handle());
                }
            }
        }
    }

    async fn relay(self, client: TcpStream, socket: PathBuf) {
        let Ok(server) = UnixStream::connect(&socket).await else {
            return;
        };
        let (client_read, mut client_write) = client.into_split();
        let (mut server_read, server_write) = server.into_split();
        let requests = self.clone().copy_requests(client_read, server_write);
        let replies = self.copy_replies(&mut server_read, &mut client_write);
        tokio::select! {
            () = requests => {}
            () = replies => {}
        }
    }

    /// Forwards the server's bytes to the client until frozen; after that
    /// reads and discards them, so that both sockets stay open and the
    /// client never hears the reply. Go: `copyReplies`.
    async fn copy_replies(
        &self,
        server: &mut (impl AsyncRead + Unpin),
        client: &mut (impl tokio::io::AsyncWrite + Unpin),
    ) {
        let mut buffer = vec![0_u8; 32 * 1024];
        loop {
            let read = match server.read(&mut buffer).await {
                Ok(0) | Err(_) => return,
                Ok(read) => read,
            };
            // Ends when the test releases the replies, or with the relay,
            // which the test's runtime stops: the test bounds its own wait.
            let mut held = self.held.subscribe();
            if held.wait_for(|held| !held).await.is_err() {
                return;
            }
            let frozen = self.lock().frozen;
            if frozen {
                continue;
            }
            if client.write_all(&buffer[..read]).await.is_err() {
                return;
            }
            self.lock().forwarded += 1;
        }
    }

    /// Forwards the client's messages one at a time, freezing replies
    /// before a request the armed predicate takes. The startup message, and
    /// an SSL or GSS request before it, have no type byte.
    async fn copy_requests(
        self,
        mut client: impl AsyncRead + Unpin,
        mut server: impl tokio::io::AsyncWrite + Unpin,
    ) {
        let mut untyped = true;
        loop {
            let Some((kind, message)) = read_message(&mut client, untyped).await else {
                return;
            };
            if untyped {
                // An SSL or GSS encryption request is followed by the
                // startup message, also without a type byte.
                untyped = matches!(message.get(4..8), Some([4, 210, 22, 47 | 48]));
            }
            let sent = kind.and_then(|kind| self.arm(kind, &message[5..]));
            if server.write_all(&message).await.is_err() {
                return;
            }
            if let Some(sent) = sent {
                let _ = sent.send(());
            }
        }
    }

    fn arm(&self, kind: u8, body: &[u8]) -> Option<oneshot::Sender<()>> {
        let mut inner = self.lock();
        let matches = inner
            .freeze_after
            .as_ref()
            .is_some_and(|(accept, _)| accept(kind, body));
        if !matches {
            return None;
        }
        inner.frozen = true;
        inner.freeze_after.take().map(|(_, sent)| sent)
    }
}

/// One whole message, with its type byte when `untyped` is false; `None`
/// when the client closed.
async fn read_message(
    client: &mut (impl AsyncRead + Unpin),
    untyped: bool,
) -> Option<(Option<u8>, Vec<u8>)> {
    let header = if untyped { 4 } else { 5 };
    let mut message = vec![0_u8; header];
    client.read_exact(&mut message).await.ok()?;
    let length = u32::from_be_bytes(message[header - 4..].try_into().ok()?);
    let body = usize::try_from(length).ok()?.checked_sub(4)?;
    let start = message.len();
    message.resize(start + body, 0);
    client.read_exact(&mut message[start..]).await.ok()?;
    let kind = (!untyped).then(|| message[0]);
    Some((kind, message))
}

/// Answers a connection's startup message with `57P03` and closes it. Go:
/// `startingUpServer.serve` in mode 1.
async fn answer_starting_up(mut client: TcpStream) {
    if read_message(&mut client, true).await.is_none() {
        return;
    }
    let body = b"SFATAL\0VFATAL\0C57P03\0Mthe database system is starting up\0\0";
    let length = u32::try_from(body.len() + 4).expect("a short message");
    let mut reply = vec![b'E'];
    reply.extend_from_slice(&length.to_be_bytes());
    reply.extend_from_slice(body);
    let _ = client.write_all(&reply).await;
    let _ = client.shutdown().await;
}

/// Whether a request is a `Parse` whose statement holds `text`, as the
/// driver sends every statement: Go's `isStatementReachingTheServer`.
pub(super) fn parse_of(text: &'static str) -> impl Fn(u8, &[u8]) -> bool + Send + 'static {
    move |kind, body| kind == b'P' && body.windows(text.len()).any(|part| part == text.as_bytes())
}
