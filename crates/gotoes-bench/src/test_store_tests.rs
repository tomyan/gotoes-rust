//! A store for the tests: a started memory store whose appends can wait
//! before or after the append is made, whose streams or appends can be
//! made to misbehave, and which records each append call, so that a test
//! can tell what the harness timed and what it called.

use std::future::poll_fn;
use std::pin::{Pin, pin};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use futures_core::Stream;
use gotoes::{
    Event, EventBatch, EventParams, EventStore, Filter, Health, HealthReporter, Payload,
    QueryOptions, Seq, StreamEvent,
};
use gotoes_memorystore::{Error, MemoryStore};

use crate::error::BenchError;
use crate::targets::Shut;

/// How the store misbehaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    /// It does not.
    None,
    /// Its streams yield each event twice.
    Twice,
    /// Its streams yield an error after their first event.
    StreamError,
    /// Its appends fail from the append with this index, counting from 0.
    AppendsFailFrom(usize),
}

/// One append call: the number of events of a batch (`None` for
/// `add_event`), and for `add_event` whether the event had an id, which
/// the client gives each event it sends and the harness never gives (a
/// batch does not show its events' ids, so for a batch it is `None`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Call {
    pub(crate) batch: Option<usize>,
    pub(crate) id_given: Option<bool>,
}

/// The test store.
pub(crate) struct TestStore {
    pub(crate) inner: MemoryStore,
    before: Duration,
    after: Duration,
    slow_calls: usize,
    fault: Fault,
    made: AtomicUsize,
    pub(crate) calls: Arc<Mutex<Vec<Call>>>,
}

impl TestStore {
    /// A new started store that waits for nothing and does not misbehave.
    pub(crate) fn new() -> Self {
        let inner = MemoryStore::new();
        inner.start().expect("a new memory store starts");
        Self {
            inner,
            before: Duration::ZERO,
            after: Duration::ZERO,
            slow_calls: usize::MAX,
            fault: Fault::None,
            made: AtomicUsize::new(0),
            calls: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// This store, whose appends wait `before` and `after` the append is
    /// made.
    pub(crate) fn delayed(mut self, before: Duration, after: Duration) -> Self {
        self.before = before;
        self.after = after;
        self
    }

    /// This store, whose waits apply only to its first `calls` appends.
    pub(crate) fn slow_first(mut self, calls: usize) -> Self {
        self.slow_calls = calls;
        self
    }

    /// This store, misbehaving as `fault` says.
    pub(crate) fn faulty(mut self, fault: Fault) -> Self {
        self.fault = fault;
        self
    }

    /// Records a call and makes the append `append`, waiting as the store
    /// waits; fails when the store's appends fail from this one.
    async fn append<T>(
        &self,
        call: Call,
        append: impl Future<Output = Result<T, Error>>,
    ) -> Result<T, Error> {
        self.calls.lock().expect("not poisoned").push(call);
        let index = self.made.fetch_add(1, Ordering::SeqCst);
        if let Fault::AppendsFailFrom(first) = self.fault
            && index >= first
        {
            return Err(Error::StoreNotStarted);
        }
        let slow = index < self.slow_calls;
        if slow {
            tokio::time::sleep(self.before).await;
        }
        let appended = append.await;
        if slow {
            tokio::time::sleep(self.after).await;
        }
        appended
    }
}

/// A memory store's stream, altered by a fault.
pub(crate) struct Faulty {
    inner: Pin<Box<<MemoryStore as EventStore>::EventStream>>,
    fault: Fault,
    again: Option<StreamEvent>,
    yielded: usize,
}

/// The memory store's start, unaltered by every fault.
impl gotoes::QueryStart for Faulty {
    type Error = Error;

    async fn start_after(&mut self) -> Result<Option<gotoes::Seq>, Error> {
        gotoes::QueryStart::start_after(self.inner.as_mut().get_mut()).await
    }

    async fn window(&mut self) -> Result<Option<gotoes::StartWindow>, Error> {
        gotoes::QueryStart::window(self.inner.as_mut().get_mut()).await
    }

    async fn start_time(&mut self) -> Result<Option<time::OffsetDateTime>, Error> {
        gotoes::QueryStart::start_time(self.inner.as_mut().get_mut()).await
    }
}

impl Stream for Faulty {
    type Item = Result<StreamEvent, Error>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if let Some(event) = self.again.take() {
            return Poll::Ready(Some(Ok(event)));
        }
        if self.fault == Fault::StreamError && self.yielded == 1 {
            self.yielded += 1;
            return Poll::Ready(Some(Err(Error::StoreNotStarted)));
        }
        let polled = self.inner.as_mut().poll_next(context);
        if let Poll::Ready(Some(Ok(event))) = &polled {
            self.yielded += 1;
            if self.fault == Fault::Twice {
                self.again = Some(event.clone());
            }
        }
        polled
    }
}

impl EventStore for TestStore {
    type Error = Error;
    type EventStream = Faulty;

    async fn add_event<P>(&self, params: EventParams<P>) -> Result<Seq, Self::Error>
    where
        P: Payload + Send + 'static,
    {
        let call = Call {
            batch: None,
            id_given: Some(params.id.is_some()),
        };
        self.append(call, self.inner.add_event(params)).await
    }

    async fn add_event_batch(&self, batch: EventBatch) -> Result<Vec<Seq>, Self::Error> {
        let call = Call {
            batch: Some(batch.len()),
            id_given: None,
        };
        self.append(call, self.inner.add_event_batch(batch)).await
    }

    async fn query_events(&self, filters: Vec<Filter>, options: QueryOptions) -> Self::EventStream {
        Faulty {
            inner: Box::pin(self.inner.query_events(filters, options).await),
            fault: self.fault,
            again: None,
            yielded: 0,
        }
    }

    async fn event_by_seq(&self, seq: Seq) -> Result<Event, Self::Error> {
        self.inner.event_by_seq(seq).await
    }

    async fn wait_for_sequence(&self, seq: Seq) -> Result<(), Self::Error> {
        self.inner.wait_for_sequence(seq).await
    }
}

impl HealthReporter for TestStore {
    fn health(&self) -> Health {
        self.inner.health()
    }
}

impl Shut for TestStore {
    async fn shut(&self) -> Result<(), BenchError> {
        self.inner.close();
        Ok(())
    }
}

/// The ids of the deliveries `store` holds, in order: what each event
/// appended to it was for.
pub(crate) async fn deliveries(store: &impl EventStore) -> Vec<String> {
    let mut events = pin!(
        store
            .query_events(Vec::new(), QueryOptions::default())
            .await
    );
    let mut ids = Vec::new();
    while let Some(item) = poll_fn(|context| events.as_mut().poll_next(context)).await {
        let event = item.expect("a historical read");
        ids.push(event.event.metadata.aggregate_id);
    }
    ids
}
