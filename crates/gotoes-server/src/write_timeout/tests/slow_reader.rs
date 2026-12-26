//! A stream served on a socket whose client stops reading: the write
//! timeout closes the connection and the store's stream is dropped. Go:
//! `TestHandler_GivenSlowReader_WhenWriteTimeoutElapses_ThenReadAheadRemainsBoundedAndConnectionCloses`
//! (`sse/handler_hardening_test.go`), whose bound of 2 reads of the
//! store's stream is "not read to its end" here, because `hyper` buffers
//! frames before it stops polling the body (`TIDY.md`, "2026-12-07, slice
//! C3", item 10).

use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use futures_core::Stream;
use gotoes::{
    Event, EventBatch, EventParams, EventStore, Filter, Health, HealthReporter, Payload,
    QueryOptions, Seq, StreamEvent, StreamState,
};
use gotoes_memorystore::Error;
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};

use crate::{CloseReason, NonZeroDuration, Observation, Server, StreamSettings};

/// The events of the store's stream: far more than a loopback socket's
/// buffers and `hyper`'s hold (about 6 MB at most on Linux, and 400 KB).
const EVENTS: usize = 400;

/// The size of each event's data.
const DATA_BYTES: usize = 64 * 1024;

/// How long the test waits for the connection to be closed: the write
/// timeout is 20 ms, and filling the buffers takes milliseconds.
const CLOSE_DEADLINE: Duration = Duration::from_secs(2);

/// A store whose live query yields [`EVENTS`] large events, counting the
/// reads of its stream and its drop.
#[derive(Default)]
struct Pulled {
    pulled: Arc<AtomicUsize>,
    dropped: Arc<AtomicUsize>,
}

struct PulledStream {
    next: usize,
    pulled: Arc<AtomicUsize>,
    dropped: Arc<AtomicUsize>,
}

/// A live stream from the first event.
impl gotoes::QueryStart for PulledStream {
    type Error = Error;

    async fn start_after(&mut self) -> Result<Option<gotoes::Seq>, Error> {
        Ok(None)
    }

    async fn window(&mut self) -> Result<Option<gotoes::StartWindow>, Error> {
        Ok(None)
    }

    async fn start_time(&mut self) -> Result<Option<time::OffsetDateTime>, Error> {
        Ok(None)
    }
}

impl Stream for PulledStream {
    type Item = Result<StreamEvent, Error>;

    fn poll_next(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        if this.next == EVENTS {
            return Poll::Pending;
        }
        this.next += 1;
        this.pulled.fetch_add(1, Ordering::SeqCst);
        let text = format!(
            r#"{{"metadata": {{"seq": {}, "id": "q", "owner": "north", "created": "2026-12-07T09:00:00Z",
                "schema_type": "quote_received_v1", "aggregate_type": "delivery", "aggregate_id": "d",
                "namespace": "quotes", "origin": {{"actor": ""}}}}, "data": {{"notes": "{}"}}}}"#,
            this.next,
            "q".repeat(DATA_BYTES)
        );
        let event: Event = serde_json::from_str(&text).expect("an event");
        Poll::Ready(Some(Ok(StreamEvent {
            event,
            state: StreamState::default(),
        })))
    }
}

impl Drop for PulledStream {
    fn drop(&mut self) {
        self.dropped.fetch_add(1, Ordering::SeqCst);
    }
}

impl EventStore for Pulled {
    type Error = Error;
    type EventStream = PulledStream;

    async fn add_event<P: Payload + Send + 'static>(
        &self,
        _: EventParams<P>,
    ) -> Result<Seq, Error> {
        Err(Error::StoreNotStarted)
    }

    async fn add_event_batch(&self, _: EventBatch) -> Result<Vec<Seq>, Error> {
        Err(Error::StoreNotStarted)
    }

    async fn query_events(&self, _: Vec<Filter>, _: QueryOptions) -> PulledStream {
        PulledStream {
            next: 0,
            pulled: Arc::clone(&self.pulled),
            dropped: Arc::clone(&self.dropped),
        }
    }

    async fn event_by_seq(&self, _: Seq) -> Result<Event, Error> {
        Err(Error::StoreNotStarted)
    }

    async fn wait_for_sequence(&self, _: Seq) -> Result<(), Error> {
        Err(Error::StoreNotStarted)
    }
}

impl HealthReporter for Pulled {
    fn health(&self) -> Health {
        Health::new(
            gotoes::HealthState::Ok,
            Vec::new(),
            time::OffsetDateTime::UNIX_EPOCH,
        )
    }
}

fn millis(millis: u64) -> NonZeroDuration {
    NonZeroDuration::new(Duration::from_millis(millis)).expect("not zero")
}

#[tokio::test]
async fn given_a_client_that_stops_reading_when_the_write_timeout_passes_then_the_connection_and_the_stores_stream_close()
 {
    let store = Arc::new(Pulled::default());
    let observed: Arc<Mutex<Vec<Observation>>> = Arc::default();
    let seen = Arc::clone(&observed);
    let settings = StreamSettings::default()
        .with_heartbeat(millis(3_600_000))
        .with_write_timeout(millis(20));
    let server = Server::new(Arc::clone(&store))
        .with_stream_settings(settings)
        .with_observer(move |_, observation| seen.lock().expect("not poisoned").push(observation));
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a loopback port");
    let address = listener.local_addr().expect("an address");
    let listener = server.write_timeout_listener(listener);
    let serving = tokio::spawn(async move { axum::serve(listener, server.into_router()).await });

    let mut client = TcpStream::connect(address).await.expect("connected");
    let request = "GET /v1/events/stream?query=%7B%7D HTTP/1.1\r\nhost: quotes\r\n\r\n";
    client.write_all(request.as_bytes()).await.expect("sent");

    let closed = async {
        while store.dropped.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(CLOSE_DEADLINE, closed)
        .await
        .expect("the store's stream is dropped once the write timeout passes");
    let pulled = store.pulled.load(Ordering::SeqCst);
    assert!(
        pulled < EVENTS,
        "the store's stream was read {pulled} times, to its end"
    );
    let observed = observed.lock().expect("not poisoned").clone();
    let reason = observed.last().and_then(|seen| seen.close_reason);
    assert_eq!(reason, Some(CloseReason::WriteTimeout), "{observed:?}");
    drop(client);
    serving.abort();
}
