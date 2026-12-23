//! The stream of a [`FaultyStore`](super::faulty_tests::FaultyStore): the
//! memory store's, changed by the store's fault, and the change a fault
//! makes to the data read.

use std::future::Future as _;
use std::pin::Pin;
use std::sync::atomic::Ordering;
use std::task::{Context, Poll};

use futures_core::Stream;
use gotoes::{StoreError, StoreErrorKind, StreamEvent};
use gotoes_memorystore::QueryStream;
use serde_json::Value;
use serde_json::value::RawValue;

use super::faulty_store_tests::FaultyError;
use super::faulty_tests::{Dropped, Fault, Field, NoSequenceStart};
use crate::ManualClock;

/// How long [`Fault::SlowDelivery`] holds each event: five times the 10 ms
/// between the appends of Go's `TestStreaming` writer.
const SLOW_DELIVERY: std::time::Duration = std::time::Duration::from_millis(50);

/// The memory store's stream under a [`Fault`].
pub(in crate::contract) struct FaultyStream {
    inner: QueryStream<ManualClock>,
    fault: Fault,
    /// Whether the stream is still to yield its first event twice, as a
    /// stream from below the buffer does under [`Fault::BelowBufferTwice`].
    twice: bool,
    /// The events to yield before the next one of the memory store.
    waiting: Vec<StreamEvent>,
    /// The first event, held back under [`Fault::SwapFirstTwo`].
    held: Option<StreamEvent>,
    /// The last event yielded, for [`Fault::DuplicateLast`].
    last: Option<StreamEvent>,
    delivered: usize,
    ended: bool,
    dropped: Dropped,
    /// Whether the error of [`Fault::ErrorAfterFirst`] has been yielded.
    errored: bool,
    /// The event [`Fault::SlowDelivery`] holds until its sleep ends.
    slow: Option<(StreamEvent, Pin<Box<tokio::time::Sleep>>)>,
    /// The query's start, for [`Fault::StartAtOne`].
    start: Option<gotoes::Start>,
    /// The newest sequence when the factory's `caught_up` last ran, for
    /// [`Fault::StartAtCaughtUp`].
    caught_up: Option<gotoes::Seq>,
}

impl FaultyStream {
    pub(super) const fn new(
        inner: QueryStream<ManualClock>,
        fault: Fault,
        twice: bool,
        dropped: Dropped,
    ) -> Self {
        Self {
            inner,
            fault,
            twice,
            waiting: Vec::new(),
            held: None,
            last: None,
            delivered: 0,
            ended: false,
            dropped,
            errored: false,
            slow: None,
            start: None,
            caught_up: None,
        }
    }

    /// This stream, given the store's newest sequence when the factory's
    /// `caught_up` last ran.
    pub(super) const fn caught_up_at(mut self, caught_up: Option<gotoes::Seq>) -> Self {
        self.caught_up = caught_up;
        self
    }

    /// This stream, its query's start `start`.
    pub(super) fn starting_at(mut self, start: gotoes::Start) -> Self {
        self.start = Some(start);
        self
    }

    /// Whether the query starts as `start` names.
    const fn starts_as(&self, start: NoSequenceStart) -> bool {
        matches!(
            (start, &self.start),
            (NoSequenceStart::Beginning, Some(gotoes::Start::Beginning))
                | (NoSequenceStart::Time, Some(gotoes::Start::Time(_)))
                | (NoSequenceStart::Interval, Some(gotoes::Start::Interval(_)))
                | (
                    NoSequenceStart::LatestOfSchemaType,
                    Some(gotoes::Start::LatestOfSchemaType(_))
                )
        )
    }

    /// This stream, ended before it yields anything.
    pub(super) const fn ended_at_once(mut self) -> Self {
        self.ended = true;
        self
    }

    /// `item` as the fault yields it; `None` when it is held back.
    fn changed(&mut self, mut item: StreamEvent) -> Option<StreamEvent> {
        item.event.data = changed_data(item.event.data, self.fault);
        match self.fault {
            Fault::NamespaceReplaced => item.event.metadata.namespace = "other".to_owned(),
            Fault::AggregateTypeReplaced => {
                item.event.metadata.aggregate_type = "other".to_owned();
            }
            _ => {}
        }
        let first = self.delivered == 0;
        if self.fault == Fault::SwapFirstTwo && first && self.held.is_none() {
            self.held = Some(item);
            return None;
        }
        let again = match self.fault {
            Fault::DuplicateFirst => first,
            Fault::DuplicateSecond => self.delivered == 1,
            Fault::RacingTwice => item.event.metadata.id.starts_with("racing"),
            _ => first && std::mem::take(&mut self.twice),
        };
        if again {
            self.waiting.push(item.clone());
        }
        if let Some(held) = self.held.take() {
            self.waiting.push(held);
        }
        self.delivered += 1;
        self.last = Some(item.clone());
        Some(item)
    }

    fn ended(&mut self) -> Poll<Option<Result<StreamEvent, FaultyError>>> {
        if self.fault == Fault::ErrorAtEnd {
            self.ended = true;
            let closed = gotoes_memorystore::Error::StoreClosed;
            return Poll::Ready(Some(Err(FaultyError::new(closed, self.fault))));
        }
        self.ended = true;
        let last = self
            .last
            .take()
            .filter(|_| self.fault == Fault::DuplicateLast);
        Poll::Ready(last.map(Ok))
    }
}

/// What a [`FaultyStream`] gives at a poll.
type Polled = Poll<Option<Result<StreamEvent, FaultyError>>>;

impl FaultyStream {
    /// What the stream gives before the memory store's is polled: the error
    /// of [`Fault::ErrorAfterFirst`], an event [`Fault::SlowDelivery`]
    /// holds, an event waiting, or its end; `None` when the memory store's
    /// is to be polled.
    fn before_inner(&mut self, context: &mut Context<'_>) -> Option<Polled> {
        if self.fault == Fault::ErrorAfterFirst && self.delivered == 1 && !self.errored {
            self.errored = true;
            let failed = gotoes_memorystore::Error::StoreClosed;
            return Some(Poll::Ready(Some(Err(FaultyError::new(failed, self.fault)))));
        }
        if self.slow.is_some() {
            return Some(self.poll_slow(context));
        }
        if !self.waiting.is_empty() {
            return Some(Poll::Ready(Some(Ok(self.waiting.remove(0)))));
        }
        let stopped = matches!(self.fault, Fault::StopAfter(count) if self.delivered >= count);
        (self.ended || stopped).then_some(Poll::Ready(None))
    }

    /// The event [`Fault::SlowDelivery`] holds, once its sleep has ended.
    fn poll_slow(&mut self, context: &mut Context<'_>) -> Polled {
        let Some((_, sleep)) = self.slow.as_mut() else {
            return Poll::Pending;
        };
        std::task::ready!(sleep.as_mut().poll(context));
        Poll::Ready(self.slow.take().map(|(item, _)| Ok(item)))
    }
}

impl FaultyStream {
    /// The memory store's `start`, altered by the faults of the start.
    fn altered_start(
        &self,
        start: Result<Option<gotoes::Seq>, gotoes_memorystore::Error>,
    ) -> Result<Option<gotoes::Seq>, FaultyError> {
        let fault = self.fault;
        let at = |value: i64| Ok(Some(gotoes::Seq::try_from(value).expect("a sequence")));
        match (fault, start) {
            (Fault::StartAboveByOne, Ok(start)) => at(start.map_or(1, |seq| seq.get() + 1)),
            (Fault::StartAtMostTwo, Ok(Some(seq))) if seq.get() > 2 => at(2),
            (Fault::StartAtOne(start), Ok(None)) if self.starts_as(start) => at(1),
            (Fault::StartAtCaughtUp, Ok(None)) => Ok(self.caught_up),
            (Fault::StartAlwaysNone, _) | (Fault::StartNeverRefused, Err(_)) => Ok(None),
            (Fault::LatestNStartNone, Ok(_))
                if matches!(self.start, Some(gotoes::Start::LatestN(_))) =>
            {
                Ok(None)
            }
            (Fault::NotStartedRetold, Err(error))
                if error.kind() == StoreErrorKind::StoreNotStarted =>
            {
                Err(FaultyError::new(error, fault).retold())
            }
            (_, start) => start.map_err(|error| FaultyError::new(error, fault)),
        }
    }
}

/// The memory store's start, altered only by the faults of the start.
impl gotoes::QueryStart for FaultyStream {
    type Error = FaultyError;

    async fn start_after(&mut self) -> Result<Option<gotoes::Seq>, FaultyError> {
        let fault = self.fault;
        match fault {
            Fault::StartNeverReturns => std::future::pending().await,
            Fault::StartAlwaysRefused => {
                let refused = gotoes_memorystore::Error::StoreClosed;
                return Err(FaultyError::new(refused, fault));
            }
            _ => {}
        }
        let start = gotoes::QueryStart::start_after(&mut self.inner).await;
        self.altered_start(start)
    }

    async fn window(&mut self) -> Result<Option<gotoes::StartWindow>, FaultyError> {
        let fault = self.fault;
        let window = gotoes::QueryStart::window(&mut self.inner)
            .await
            .map_err(|error| FaultyError::new(error, fault))?;
        Ok(match fault {
            Fault::WindowAlwaysNone => None,
            Fault::WindowAlwaysEmpty => Some(gotoes::StartWindow::Empty),
            _ => window,
        })
    }

    async fn start_time(&mut self) -> Result<Option<time::OffsetDateTime>, FaultyError> {
        let fault = self.fault;
        let time = gotoes::QueryStart::start_time(&mut self.inner)
            .await
            .map_err(|error| FaultyError::new(error, fault))?;
        Ok(match fault {
            Fault::StartTimeAlwaysNone => None,
            Fault::StartTimeNeverNone => time.or(Some(crate::ManualClock::DEFAULT_START)),
            _ => time,
        })
    }
}

impl Stream for FaultyStream {
    type Item = Result<StreamEvent, FaultyError>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Polled {
        let this = &mut *self;
        if let Some(polled) = this.before_inner(context) {
            return polled;
        }
        loop {
            let polled = Pin::new(&mut this.inner).poll_next(context);
            return match polled {
                Poll::Ready(Some(Ok(item))) if this.fault == Fault::SlowDelivery => {
                    let sleep = Box::pin(tokio::time::sleep(SLOW_DELIVERY));
                    this.slow = Some((item, sleep));
                    this.poll_slow(context)
                }
                Poll::Ready(Some(Ok(item))) => match this.changed(item) {
                    Some(item) => Poll::Ready(Some(Ok(item))),
                    None => continue,
                },
                Poll::Ready(Some(Err(error)))
                    if this.fault == Fault::RefusalEndsStream
                        && error.kind() == StoreErrorKind::StoreNotStarted =>
                {
                    this.ended = true;
                    Poll::Ready(None)
                }
                Poll::Ready(Some(Err(error)))
                    if this.fault == Fault::StreamsOutliveClose
                        && error.kind() == StoreErrorKind::StreamClosed =>
                {
                    Poll::Pending
                }
                Poll::Ready(Some(Err(error))) => {
                    this.ended = this.fault == Fault::EndAfterError;
                    Poll::Ready(Some(Err(FaultyError::new(error, this.fault))))
                }
                Poll::Ready(None) => this.ended(),
                Poll::Pending => Poll::Pending,
            };
        }
    }
}

impl Drop for FaultyStream {
    fn drop(&mut self) {
        self.dropped.store(true, Ordering::SeqCst);
    }
}

/// `data` as a store under `fault` gives it back.
pub(super) fn changed_data(data: Box<RawValue>, fault: Fault) -> Box<RawValue> {
    let changed = match fault {
        Fault::DataReplaced => Some("{}".to_owned()),
        Fault::RefsAsFirstSeq => serde_json::from_str(data.get())
            .ok()
            .map(|value| first_seq_refs(value).to_string()),
        Fault::Changed(field) => changed_field(data.get(), field),
        _ => None,
    };
    changed.map_or(data, |text| RawValue::from_string(text).expect("JSON"))
}

/// `value` with every `batch_index` set to 1.
fn first_seq_refs(mut value: Value) -> Value {
    match &mut value {
        Value::Object(object) => {
            for (key, inner) in object.iter_mut() {
                let taken = std::mem::take(inner);
                *inner = if key == "batch_index" {
                    Value::from(1)
                } else {
                    first_seq_refs(taken)
                };
            }
        }
        Value::Array(items) => {
            let taken = std::mem::take(items);
            *items = taken.into_iter().map(first_seq_refs).collect();
        }
        _ => {}
    }
    value
}

/// The text of a random payload, `text`, with the first entry of `field`
/// changed and every other byte as stored; `None` when `field` holds
/// nothing.
fn changed_field(text: &str, field: Field) -> Option<String> {
    let (marker, change): (&str, fn(&str) -> String) = match field {
        Field::Refs => (r#""refs":[{"batch_index":"#, one_more),
        Field::Nested => (r#""Nested":{"ref":{"batch_index":"#, one_more),
        Field::Ints => (r#""ints":["#, one_more),
        Field::Floats => (r#""floats":["#, |number| format!("9{number}")),
        Field::Strings => (r#""strings":[""#, |_| "x".to_owned()),
    };
    let start = text.find(marker)? + marker.len();
    let rest = &text[start..];
    let end = if field == Field::Strings {
        0
    } else {
        rest.find([',', ']', '}']).unwrap_or(rest.len())
    };
    Some(format!(
        "{}{}{}",
        &text[..start],
        change(&rest[..end]),
        &rest[end..]
    ))
}

/// The integer `number` plus one, as text.
fn one_more(number: &str) -> String {
    number
        .parse::<i64>()
        .map_or_else(|_| format!("1{number}"), |n| n.wrapping_add(1).to_string())
}
