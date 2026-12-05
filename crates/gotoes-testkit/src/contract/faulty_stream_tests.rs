//! The stream of a [`FaultyStore`](super::faulty_tests::FaultyStore): the
//! memory store's, changed by the store's fault.

use std::pin::Pin;
use std::task::{Context, Poll};

use futures_core::Stream;
use gotoes::{StoreError, StoreErrorKind, StreamEvent};
use gotoes_memorystore::QueryStream;
use serde_json::value::RawValue;

use super::faulty_tests::{Fault, FaultyError};
use crate::ManualClock;

/// The memory store's stream under a [`Fault`].
pub(in crate::contract) struct FaultyStream {
    inner: QueryStream<ManualClock>,
    fault: Fault,
    /// Whether the stream is still to yield its first event twice, as a
    /// stream from below the buffer does under [`Fault::BelowBufferTwice`].
    twice: bool,
    /// The event to yield again, under [`Fault::DuplicateFirst`].
    again: Option<StreamEvent>,
    delivered: usize,
}

impl FaultyStream {
    pub(super) fn new(inner: QueryStream<ManualClock>, fault: Fault, twice: bool) -> Self {
        Self {
            inner,
            fault,
            twice,
            again: None,
            delivered: 0,
        }
    }

    fn changed(&mut self, mut item: StreamEvent) -> StreamEvent {
        let duplicate = self.fault == Fault::DuplicateFirst || std::mem::take(&mut self.twice);
        if duplicate && self.delivered == 0 {
            self.again = Some(item.clone());
        }
        if self.fault == Fault::DataReplaced {
            item.event.data = RawValue::from_string("{}".to_owned()).expect("JSON");
        }
        self.delivered += 1;
        item
    }
}

impl Stream for FaultyStream {
    type Item = Result<StreamEvent, FaultyError>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = &mut *self;
        if let Some(again) = this.again.take() {
            return Poll::Ready(Some(Ok(again)));
        }
        if let Fault::StopAfter(count) = this.fault
            && this.delivered >= count
        {
            return Poll::Ready(None);
        }
        let polled = Pin::new(&mut this.inner).poll_next(context);
        match polled {
            Poll::Ready(Some(Ok(item))) => Poll::Ready(Some(Ok(this.changed(item)))),
            Poll::Ready(Some(Err(error)))
                if this.fault == Fault::StreamsOutliveClose
                    && error.kind() == StoreErrorKind::StreamClosed =>
            {
                Poll::Pending
            }
            Poll::Ready(Some(Err(error))) => {
                Poll::Ready(Some(Err(FaultyError::new(error, this.fault))))
            }
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }
}
