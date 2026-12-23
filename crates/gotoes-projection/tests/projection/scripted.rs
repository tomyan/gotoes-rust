//! A stand-in store whose queries and snapshot append give what the test
//! scripts, for the failures `gotoes-memorystore` does not produce: a
//! failed query, a stream that ends, and a refusal of an existing event
//! that names no sequence.

use std::collections::VecDeque;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::Poll;

use futures_core::Stream;
use futures_util::stream;
use gotoes::{
    ConsistentSnapshotStore, Event, EventBatch, EventParams, EventStore, Filter, Payload,
    QueryOptions, QueryStart, Seq, SnapshotError, StoreError, StoreErrorKind, StreamEvent,
};

/// An error with the kind and sequence the test chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptedError {
    pub kind: StoreErrorKind,
    pub seq: Option<Seq>,
}

impl fmt::Display for ScriptedError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "scripted {}", self.kind)
    }
}

impl std::error::Error for ScriptedError {}

impl StoreError for ScriptedError {
    fn kind(&self) -> StoreErrorKind {
        self.kind
    }

    fn existing_seq(&self) -> Option<Seq> {
        self.seq
    }
}

pub type Item = Result<StreamEvent, ScriptedError>;

/// A scripted stream: the items of a historical read.
pub struct ScriptedStream(Pin<Box<dyn Stream<Item = Item> + Send>>);

impl Stream for ScriptedStream {
    type Item = Item;

    fn poll_next(
        mut self: Pin<&mut Self>,
        context: &mut std::task::Context<'_>,
    ) -> Poll<Option<Item>> {
        self.0.as_mut().poll_next(context)
    }
}

/// The projection reads no live stream: no start to report.
impl QueryStart for ScriptedStream {
    type Error = ScriptedError;

    async fn start_after(&mut self) -> Result<Option<Seq>, ScriptedError> {
        unused()
    }

    async fn window(&mut self) -> Result<Option<gotoes::StartWindow>, ScriptedError> {
        unused()
    }

    async fn start_time(&mut self) -> Result<Option<time::OffsetDateTime>, ScriptedError> {
        unused()
    }
}

/// A stream of `items` that then ends, and fails the test if it is polled
/// again after it has ended.
pub fn ending(items: Vec<Item>) -> ScriptedStream {
    let mut items = VecDeque::from(items);
    let ended = Arc::new(AtomicBool::new(false));
    ScriptedStream(Box::pin(stream::poll_fn(move |_| {
        assert!(!ended.load(Ordering::SeqCst), "polled after its end");
        let item = items.pop_front();
        if item.is_none() {
            ended.store(true, Ordering::SeqCst);
        }
        Poll::Ready(item)
    })))
}

/// The store: each query takes the next scripted stream, and the snapshot
/// append gives the builder the next scripted stream and then refuses with
/// `append`, or returns sequence 1 when `append` is `None`.
pub struct ScriptedStore {
    pub queries: Mutex<VecDeque<ScriptedStream>>,
    pub append: Option<ScriptedError>,
}

impl ScriptedStore {
    pub fn new(queries: Vec<ScriptedStream>, append: Option<ScriptedError>) -> Self {
        Self {
            queries: Mutex::new(queries.into()),
            append,
        }
    }

    fn next_query(&self) -> ScriptedStream {
        self.queries
            .lock()
            .expect("a lock")
            .pop_front()
            .expect("a scripted query")
    }
}

fn unused<T>() -> Result<T, ScriptedError> {
    Err(ScriptedError {
        kind: StoreErrorKind::NotSupported,
        seq: None,
    })
}

impl EventStore for ScriptedStore {
    type Error = ScriptedError;
    type EventStream = ScriptedStream;

    async fn add_event<P>(&self, _params: EventParams<P>) -> Result<Seq, ScriptedError>
    where
        P: Payload + Send + 'static,
    {
        unused()
    }

    async fn add_event_batch(&self, _batch: EventBatch) -> Result<Vec<Seq>, ScriptedError> {
        unused()
    }

    async fn query_events(&self, _filters: Vec<Filter>, _options: QueryOptions) -> ScriptedStream {
        self.next_query()
    }

    async fn event_by_seq(&self, _seq: Seq) -> Result<Event, ScriptedError> {
        unused()
    }

    async fn wait_for_sequence(&self, _seq: Seq) -> Result<(), ScriptedError> {
        unused()
    }
}

impl ConsistentSnapshotStore for ScriptedStore {
    async fn append_event_from_snapshot<B, F, P, E>(
        &self,
        _filters: Vec<Filter>,
        mut build: B,
    ) -> Result<Seq, SnapshotError<ScriptedError, E>>
    where
        B: FnMut(ScriptedStream) -> F + Send,
        F: Future<Output = Result<EventParams<P>, E>> + Send,
        P: Payload + Send + 'static,
        E: Send,
    {
        build(self.next_query())
            .await
            .map_err(SnapshotError::Build)?;
        match &self.append {
            Some(error) => Err(SnapshotError::Store(error.clone())),
            None => Ok(Seq::try_from(1).expect("a sequence")),
        }
    }
}
