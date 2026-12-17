//! What the end-to-end tests share: a store that records its live
//! queries (the kit's forwarding store), a server on a loopback port, and
//! reading a stream under a deadline.

use std::sync::Arc;
use std::time::Duration;

use futures_core::Stream;
use gotoes::{Delivery, EventParams, EventStore, Payload, QueryOptions, Seq, StreamEvent};
use gotoes_client::Client;

use gotoes_memorystore::MemoryStore;
use gotoes_server::{NonZeroDuration, Server, StreamSettings};
use gotoes_testkit::{Call, ForwardingStore};
use serde::Serialize;
use serve::serve_router;

#[path = "../support/serve.rs"]
mod serve;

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

/// A memory store that records its calls: the kit's forwarding store.
pub(crate) type Recorder = ForwardingStore<MemoryStore>;

/// What the tests read from a [`Recorder`], and the quotes they append.
pub(crate) trait Recorded {
    /// The options of each live query, in order.
    fn live_queries(&self) -> Vec<QueryOptions>;

    /// Appends a quote of `carrier` to the store, and returns its sequence.
    fn quote(&self, carrier: &'static str) -> impl Future<Output = Seq>;
}

impl Recorded for Recorder {
    fn live_queries(&self) -> Vec<QueryOptions> {
        self.calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::QueryEvents { options, .. } if options.delivery == Delivery::Live => {
                    Some(options)
                }
                _ => None,
            })
            .collect()
    }

    async fn quote(&self, carrier: &'static str) -> Seq {
        let params = EventParams::new("delivery", "delivery-1", Quote { carrier });
        self.store().add_event(params).await.expect("appended")
    }
}

pub(crate) fn millis(value: u64) -> NonZeroDuration {
    NonZeroDuration::new(Duration::from_millis(value)).expect("not zero")
}

/// Serves the routes over `store` on a loopback port, and returns a
/// client of them.
pub(crate) async fn serve<S: EventStore + gotoes::HealthReporter + 'static>(
    store: &Arc<S>,
    settings: StreamSettings,
) -> Client {
    let router = Server::new(Arc::clone(store))
        .with_stream_settings(settings)
        .into_router();
    serve_router(router).await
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
    gotoes_testkit::next_within(stream, ITEM_DEADLINE).await
}

/// The sequence of the next item, which must be an event.
pub(crate) async fn next_seq<St>(stream: &mut St) -> i64
where
    St: Stream<Item = Result<StreamEvent, gotoes_client::Error>> + Unpin,
{
    let item = next(stream).await.expect("an item").expect("an event");
    item.event.metadata.seq.get()
}
