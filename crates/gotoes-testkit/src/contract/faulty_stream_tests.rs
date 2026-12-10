//! The stream of a [`FaultyStore`](super::faulty_tests::FaultyStore): the
//! memory store's, changed by the store's fault, and the change a fault
//! makes to the data read.

use std::pin::Pin;
use std::sync::atomic::Ordering;
use std::task::{Context, Poll};

use futures_core::Stream;
use gotoes::{StoreError, StoreErrorKind, StreamEvent};
use gotoes_memorystore::QueryStream;
use serde_json::Value;
use serde_json::value::RawValue;

use super::faulty_store_tests::FaultyError;
use super::faulty_tests::{Dropped, Fault, Field};
use crate::ManualClock;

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
        }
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

impl Stream for FaultyStream {
    type Item = Result<StreamEvent, FaultyError>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = &mut *self;
        if !this.waiting.is_empty() {
            return Poll::Ready(Some(Ok(this.waiting.remove(0))));
        }
        let stopped = matches!(this.fault, Fault::StopAfter(count) if this.delivered >= count);
        if this.ended || stopped {
            return Poll::Ready(None);
        }
        loop {
            let polled = Pin::new(&mut this.inner).poll_next(context);
            return match polled {
                Poll::Ready(Some(Ok(item))) => match this.changed(item) {
                    Some(item) => Poll::Ready(Some(Ok(item))),
                    None => continue,
                },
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
