//! What the end-to-end tests share: a store that records its live
//! queries, a server on a loopback port, and reading a stream under a
//! deadline.

use std::future::poll_fn;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_core::Stream;
use gotoes::{
    Delivery, Event, EventBatch, EventParams, EventStore, Filter, Payload, QueryOptions, Seq,
    StreamEvent,
};
use gotoes_client::Client;
use gotoes_memorystore::{Error, MemoryStore, QueryStream};
use gotoes_server::{NonZeroDuration, Server, StreamSettings};
use serde::Serialize;

/// How long a test waits for one item of a stream before it fails. The
/// store is in memory and the longest timer here is 300 ms, so this is
/// far above the time taken and below the 5 s at which nextest reports a
/// test as slow.
pub(crate) const ITEM_DEADLINE: Duration = Duration::from_secs(3);

#[derive(Serialize)]
pub(crate) struct Quote {
    pub(crate) carrier: &'static str,
}

impl Payload for Quote {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

/// A memory store that records the options of each live query.
#[derive(Default)]
pub(crate) struct Recorder {
    pub(crate) store: MemoryStore,
    live: Mutex<Vec<QueryOptions>>,
}

impl Recorder {
    pub(crate) fn live_queries(&self) -> Vec<QueryOptions> {
        self.live.lock().expect("not poisoned").clone()
    }

    pub(crate) async fn quote(&self, carrier: &'static str) -> Seq {
        let params = EventParams::new("delivery", "delivery-1", Quote { carrier });
        self.store.add_event(params).await.expect("appended")
    }
}

impl EventStore for Recorder {
    type Error = Error;
    type EventStream = QueryStream;

    async fn add_event<P: Payload + Send + 'static>(
        &self,
        params: EventParams<P>,
    ) -> Result<Seq, Error> {
        self.store.add_event(params).await
    }

    async fn add_event_batch(&self, batch: EventBatch) -> Result<Vec<Seq>, Error> {
        self.store.add_event_batch(batch).await
    }

    async fn query_events(&self, filters: Vec<Filter>, options: QueryOptions) -> QueryStream {
        if options.delivery == Delivery::Live {
            self.live
                .lock()
                .expect("not poisoned")
                .push(options.clone());
        }
        self.store.query_events(filters, options).await
    }

    async fn event_by_seq(&self, seq: Seq) -> Result<Event, Error> {
        self.store.event_by_seq(seq).await
    }

    async fn wait_for_sequence(&self, seq: Seq) -> Result<(), Error> {
        self.store.wait_for_sequence(seq).await
    }
}

pub(crate) fn millis(value: u64) -> NonZeroDuration {
    NonZeroDuration::new(Duration::from_millis(value)).expect("not zero")
}

impl gotoes::HealthReporter for Recorder {
    /// The memory store's health.
    fn health(&self) -> gotoes::Health {
        gotoes::HealthReporter::health(&self.store)
    }
}

/// Serves the routes over `store` on a loopback port, and returns a
/// client of them.
pub(crate) async fn serve<S: EventStore + gotoes::HealthReporter + 'static>(
    store: &Arc<S>,
    settings: StreamSettings,
) -> Client {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a port");
    let address = listener.local_addr().expect("an address");
    let router = Server::new(Arc::clone(store))
        .with_stream_settings(settings)
        .into_router();
    tokio::spawn(async move { axum::serve(listener, router).await });
    let base = format!("http://{address}").parse().expect("a URI");
    Client::new(base).expect("a base URL")
}

/// A live query from the first event, up to `to_seq` when given.
pub(crate) fn live(to_seq: Option<i64>) -> QueryOptions {
    let options = QueryOptions::default().with_delivery(Delivery::Live);
    match to_seq {
        Some(to_seq) => options.with_to_seq(Seq::try_from(to_seq).expect("a sequence")),
        None => options,
    }
}

/// The next item of `stream`, within the deadline.
pub(crate) async fn next<St: Stream + Unpin>(stream: &mut St) -> Option<St::Item> {
    let item = poll_fn(|context| Pin::new(&mut *stream).poll_next(context));
    tokio::time::timeout(ITEM_DEADLINE, item)
        .await
        .expect("an item within its deadline")
}

/// The sequence of the next item, which must be an event.
pub(crate) async fn next_seq<St>(stream: &mut St) -> i64
where
    St: Stream<Item = Result<StreamEvent, gotoes_client::Error>> + Unpin,
{
    let item = next(stream).await.expect("an item").expect("an event");
    item.event.metadata.seq.get()
}
