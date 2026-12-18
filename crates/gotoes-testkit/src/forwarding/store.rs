//! [`EventStore`] for [`ForwardingStore`]: each call recorded when its
//! method is called, then held, refused or forwarded.

use std::future::Future;
use std::sync::Arc;

use gotoes::{Event, EventBatch, EventParams, EventStore, Filter, Payload, QueryOptions, Seq};

use super::{Call, ForwardedStream, ForwardingStore};

impl<S> EventStore for ForwardingStore<S>
where
    S: EventStore,
    S::EventStream: Unpin,
{
    type Error = S::Error;
    type EventStream = ForwardedStream<S::EventStream, S::Error>;

    fn add_event<P>(
        &self,
        params: EventParams<P>,
    ) -> impl Future<Output = Result<Seq, S::Error>> + Send
    where
        P: Payload + Send + 'static,
    {
        let answer = self.call(Call::AddEvent);
        async move {
            answer.held().await;
            match answer.refusal {
                Some(error) => Err(error()),
                None => self.store.add_event(params).await,
            }
        }
    }

    fn add_event_batch(
        &self,
        batch: EventBatch,
    ) -> impl Future<Output = Result<Vec<Seq>, S::Error>> + Send {
        let answer = self.call(Call::AddEventBatch);
        async move {
            answer.held().await;
            match answer.refusal {
                Some(error) => Err(error()),
                None => self.store.add_event_batch(batch).await,
            }
        }
    }

    fn query_events(
        &self,
        filters: Vec<Filter>,
        options: QueryOptions,
    ) -> impl Future<Output = Self::EventStream> + Send {
        let answer = self.call(Call::QueryEvents {
            filters: filters.clone(),
            options: options.clone(),
        });
        async move {
            answer.held().await;
            let dropped = Arc::clone(&self.dropped);
            if let Some(error) = answer.refusal {
                return ForwardedStream::refused(error, dropped);
            }
            let stream = self.store.query_events(filters, options).await;
            ForwardedStream::forwarding(stream, dropped)
        }
    }

    fn event_by_seq(&self, seq: Seq) -> impl Future<Output = Result<Event, S::Error>> + Send {
        let answer = self.call(Call::EventBySeq(seq));
        async move {
            answer.held().await;
            match answer.refusal {
                Some(error) => Err(error()),
                None => self.store.event_by_seq(seq).await,
            }
        }
    }

    fn wait_for_sequence(&self, seq: Seq) -> impl Future<Output = Result<(), S::Error>> + Send {
        let answer = self.call(Call::WaitForSequence(seq));
        async move {
            answer.held().await;
            match answer.refusal {
                Some(error) => Err(error()),
                None => self.store.wait_for_sequence(seq).await,
            }
        }
    }
}
