//! The client: one server's address, its pooled connections, the
//! identity it sends and its deadlines.

use std::fmt;

use bytes::Bytes;
use http::{HeaderValue, Uri};
use http_body_util::Full;
use hyper_util::client::legacy::Client as HttpClient;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;

use crate::base_url::path_prefix;
use gotoes::{Filter, QueryOptions};

use crate::{BaseUrlError, QueryStream, RetryStrategy, Settings};

/// A client of one GoToES server, speaking `PROTOCOL.md` version 1 over
/// HTTP/1.1.
///
/// Each method sends one request, again after a failure when that is
/// safe (below), and returns the server's answer or an
/// [`Error`](crate::Error). Dropping a method's future cancels the call.
/// A clone shares the connection pool.
///
/// # Retries
///
/// `PROTOCOL.md` specifies no retry for requests other than a live
/// stream's; this one is the client's (`TIDY.md`, "2026-12-05, slice K1").
/// Only an attempt that got no response is made again; a response, of any
/// status, never is, except in opening and reconnecting a live stream,
/// which [`QueryStream`](crate::QueryStream) describes. A `GET`, a
/// historical query and a single append are made again after any such
/// failure: every
/// append carries an event ID, and an append whose key already holds the
/// same event writes nothing and is answered with its sequence (sections
/// 4 and 5). A batch is made again only when no connection was made, so
/// that the request was not sent. Between attempts the client waits
/// 100 ms, doubling to at most 5 s, the waits of section 7; no attempt
/// starts once [`Settings::retry_deadline`] has passed since the first;
/// that deadline also bounds the opening of a live stream, but not its
/// reconnects, which section 7 makes without end.
///
/// # Examples
///
/// Recording a carrier's quote on a quote store at `127.0.0.1:8080`:
///
/// ```no_run
/// use gotoes::{EventParams, EventStore, Payload};
/// use gotoes_client::Client;
/// use http::{HeaderValue, Uri};
/// use serde::Serialize;
///
/// #[derive(Serialize)]
/// struct QuoteReceived {
///     carrier: String,
///     price: String,
/// }
///
/// impl Payload for QuoteReceived {
///     const SCHEMA_TYPE: &'static str = "quote_received_v1";
/// }
///
/// # #[tokio::main(flavor = "current_thread")]
/// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let client = Client::new(Uri::from_static("http://127.0.0.1:8080"))?
///     .with_authorization(HeaderValue::from_static("Bearer quote-service"));
/// let quote = QuoteReceived { carrier: "acme".to_owned(), price: "12.50".to_owned() };
/// let seq = client
///     .add_event(EventParams::new("delivery", "delivery-1", quote).with_namespace("quotes"))
///     .await?;
/// client.wait_for_sequence(seq).await?;
/// let stored = client.event_by_seq(seq).await?;
/// assert_eq!(stored.metadata.schema_type, "quote_received_v1");
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Client {
    pub(crate) http: HttpClient<HttpConnector, Full<Bytes>>,
    base_url: Uri,
    /// The scheme and authority of `base_url`: `http://host:port`.
    pub(crate) origin: String,
    /// The path of `base_url` without a trailing `/`.
    pub(crate) prefix: String,
    pub(crate) authorization: Option<HeaderValue>,
    pub(crate) settings: Settings,
}

impl Client {
    /// A client of the server at `base_url`, with no `Authorization`
    /// header and the default settings. Each route's path (`/v1/...`) is
    /// appended to the path of `base_url`, so a server behind a path
    /// prefix (`http://gateway/quote-store`) is reached under it.
    ///
    /// # Errors
    ///
    /// A [`BaseUrlError`], whose [`reason`](BaseUrlError::reason) names
    /// the rule: the scheme is not `http` (the client has no TLS), there is
    /// no host, the URL holds user information, or it has a query.
    pub fn new(base_url: Uri) -> Result<Self, BaseUrlError> {
        let prefix = path_prefix(&base_url)?;
        let origin = format!(
            "http://{}",
            base_url
                .authority()
                .map_or("", |authority| authority.as_str())
        );
        Ok(Self {
            http: HttpClient::builder(TokioExecutor::new()).build_http(),
            base_url,
            origin,
            prefix,
            authorization: None,
            settings: Settings::default(),
        })
    }

    /// This client, sending `value` as the `Authorization` header of every
    /// request (`PROTOCOL.md` section 3). The value is marked sensitive.
    #[must_use]
    pub fn with_authorization(mut self, mut value: HeaderValue) -> Self {
        value.set_sensitive(true);
        self.authorization = Some(value);
        self
    }

    /// This client, with `settings`.
    #[must_use]
    pub const fn with_settings(mut self, settings: Settings) -> Self {
        self.settings = settings;
        self
    }

    /// The server's address, as given to [`Client::new`].
    #[must_use]
    pub const fn base_url(&self) -> &Uri {
        &self.base_url
    }

    /// The client's settings.
    #[must_use]
    pub const fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The events matching any of `filters`, as `options` asks, as
    /// [`query_events`](gotoes::EventStore::query_events) gives them, with
    /// a historical query that is cut off resumed as `retry` says.
    /// `query_events` is this with [`RetryStrategy::default`].
    ///
    /// # Examples
    ///
    /// The latest three quotes for a delivery, topped up after a cut-off
    /// with quotes received since the query started:
    ///
    /// ```no_run
    /// use std::num::NonZeroU32;
    ///
    /// use gotoes::{Filter, QueryOptions, Start};
    /// use gotoes_client::{Client, QueryStream, RetryStrategy};
    ///
    /// async fn latest_quotes(client: &Client) -> QueryStream {
    ///     let filter = Filter::default()
    ///         .with_aggregate_type("delivery")
    ///         .with_aggregate_ids(["delivery-1"]);
    ///     let latest = Start::LatestN(NonZeroU32::new(3).expect("not zero"));
    ///     let options = QueryOptions::default().with_start(latest);
    ///     let retry = RetryStrategy::default().with_top_up_to_n(true);
    ///     client.query_events_with(vec![filter], options, retry).await
    /// }
    /// # let _ = latest_quotes;
    /// ```
    pub async fn query_events_with(
        &self,
        filters: Vec<Filter>,
        options: QueryOptions,
        retry: RetryStrategy,
    ) -> QueryStream {
        QueryStream::open(self, &filters, &options, retry).await
    }
}

impl fmt::Debug for Client {
    /// The base URL, the settings, and whether an `Authorization` value is
    /// set; never the value.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Client")
            .field("base_url", &self.base_url)
            .field("authorization", &self.authorization.is_some())
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}
