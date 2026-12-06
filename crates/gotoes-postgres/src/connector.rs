//! The store's connection settings and its one TLS choice, from which it
//! makes the connections that are not its source's: the `LISTEN`
//! connection and each cancel request (founder decision 57). Go's lib/pq
//! reads both from one connection string, `sslmode` included.
//!
//! The connector's type is not a parameter of the store: it is kept behind
//! a trait object, so each connection it makes is driven as a stream of
//! the server's messages that names no TLS type.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use futures_core::Stream;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio_postgres::tls::{MakeTlsConnect, TlsConnect};
use tokio_postgres::{AsyncMessage, CancelToken, Client, Config, Connection, Socket};

/// A future the connector returns: owned, so that a task can hold it.
pub(crate) type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send + 'static>>;

/// The messages the server sends on a connection, which drive it: polling
/// them sends the client's requests and reads the replies. It ends, or
/// gives an error, when the connection ends; nothing comes after either.
pub(crate) type Messages =
    Pin<Box<dyn Stream<Item = Result<AsyncMessage, tokio_postgres::Error>> + Send>>;

/// What the store asks of its TLS choice.
trait Connect: Send + Sync {
    /// Opens a connection to the server `config` names.
    fn connect(
        &self,
        config: Config,
    ) -> BoxFuture<Result<(Client, Messages), tokio_postgres::Error>>;

    /// Asks the server to cancel the statement running on the connection
    /// `token` names, on a connection of its own.
    fn cancel(&self, token: CancelToken) -> BoxFuture<Result<(), tokio_postgres::Error>>;
}

/// A TLS choice: `NoTls`, or a connector of a TLS crate.
struct WithTls<T>(T);

impl<T> Connect for WithTls<T>
where
    T: MakeTlsConnect<Socket> + Clone + Send + Sync + 'static,
    T::Stream: Send + Sync,
    T::TlsConnect: Send + Sync,
    <T::TlsConnect as TlsConnect<Socket>>::Future: Send,
{
    fn connect(
        &self,
        config: Config,
    ) -> BoxFuture<Result<(Client, Messages), tokio_postgres::Error>> {
        let tls = self.0.clone();
        Box::pin(async move {
            let (client, connection) = config.connect(tls).await?;
            let messages: Messages = Box::pin(ServerMessages(connection));
            Ok((client, messages))
        })
    }

    fn cancel(&self, token: CancelToken) -> BoxFuture<Result<(), tokio_postgres::Error>> {
        let tls = self.0.clone();
        Box::pin(async move { token.cancel_query(tls).await })
    }
}

/// A connection read as the stream of its server's messages.
struct ServerMessages<S, T>(Connection<S, T>);

impl<S, T> Stream for ServerMessages<S, T>
where
    S: AsyncRead + AsyncWrite + Unpin,
    T: AsyncRead + AsyncWrite + Unpin,
{
    type Item = Result<AsyncMessage, tokio_postgres::Error>;

    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.get_mut().0.poll_message(context)
    }
}

/// The store's connection settings and TLS choice.
#[derive(Clone)]
pub(crate) struct Connector {
    config: Config,
    tls: Arc<dyn Connect>,
}

impl Connector {
    /// The settings `config` with the TLS choice `tls`.
    pub(crate) fn new<T>(config: Config, tls: T) -> Self
    where
        T: MakeTlsConnect<Socket> + Clone + Send + Sync + 'static,
        T::Stream: Send + Sync,
        T::TlsConnect: Send + Sync,
        <T::TlsConnect as TlsConnect<Socket>>::Future: Send,
    {
        Self {
            config,
            tls: Arc::new(WithTls(tls)),
        }
    }

    /// The connection settings.
    pub(crate) const fn config(&self) -> &Config {
        &self.config
    }

    /// Opens a connection with `config`, a copy of the store's settings
    /// changed for the connection's use, and the store's TLS choice.
    pub(crate) fn connect(
        &self,
        config: Config,
    ) -> BoxFuture<Result<(Client, Messages), tokio_postgres::Error>> {
        self.tls.connect(config)
    }

    /// Sends the cancel request for the connection `token` names, with the
    /// store's TLS choice.
    pub(crate) fn cancel(
        &self,
        token: CancelToken,
    ) -> BoxFuture<Result<(), tokio_postgres::Error>> {
        self.tls.cancel(token)
    }
}

impl fmt::Debug for Connector {
    /// The settings, which `tokio_postgres::Config` writes with its
    /// password hidden; the TLS choice has no `Debug`.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Connector")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}
