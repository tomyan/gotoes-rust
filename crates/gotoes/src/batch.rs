//! A batch of events appended at once. Go: `WorkflowEventBatch`
//! (`internal/store/store.go`) and the loop over its events in which each
//! Go store calls `PrepareBatchEvent` (`memorystore/append.go:53`,
//! `postgresstore/append_statement.go:130`).

use std::error::Error as StdError;
use std::fmt;

use time::OffsetDateTime;

use crate::prepare::encode::{EncodePayload, ErasedPayload};
use crate::prepare::prepare_at;
use crate::{
    BatchContext, DrawMarkerError, EncodedPayload, EventParams, Payload, PrepareError,
    PreparedEvent,
};

#[cfg(test)]
mod tests;

/// Events to append atomically, in order. Their payloads may be of
/// different [`Payload`] types, and a payload may refer to an earlier event
/// of the batch with an [`EventSeqRef`](crate::EventSeqRef). Go:
/// `WorkflowEventBatch`.
///
/// # Examples
///
/// A quote request and the carrier's quote that answers it:
///
/// ```
/// use gotoes::{EventBatch, EventParams, EventSeqRef, Payload};
/// use serde::Serialize;
///
/// #[derive(Serialize)]
/// struct QuoteRequested {
///     weight_kg: u32,
/// }
///
/// impl Payload for QuoteRequested {
///     const SCHEMA_TYPE: &'static str = "quote_requested_v1";
/// }
///
/// #[derive(Serialize)]
/// struct QuoteReceived {
///     carrier: String,
///     price: String,
///     request: EventSeqRef,
/// }
///
/// impl Payload for QuoteReceived {
///     const SCHEMA_TYPE: &'static str = "quote_received_v1";
/// }
///
/// let mut batch = EventBatch::new();
/// batch.push(EventParams::new("delivery", "delivery-1", QuoteRequested { weight_kg: 12 }));
/// batch.push(EventParams::new(
///     "delivery",
///     "delivery-1",
///     QuoteReceived {
///         carrier: "acme".to_owned(),
///         price: "12.50".to_owned(),
///         request: EventSeqRef::new(0),
///     },
/// ));
/// assert_eq!(batch.len(), 2);
/// ```
#[derive(Default)]
pub struct EventBatch {
    events: Vec<EventParams<ErasedPayload>>,
}

impl EventBatch {
    /// An empty batch.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an event after those already in the batch.
    pub fn push<P: Payload + Send + 'static>(&mut self, params: EventParams<P>) {
        self.push_erased(params, ErasedPayload::new);
    }

    /// Adds an event whose payload is already encoded after those already
    /// in the batch. It is prepared as [`push`](Self::push)'s events are,
    /// except that its markers are the payload's own: none is drawn from
    /// the store's marker source.
    pub fn push_encoded(&mut self, params: EventParams<EncodedPayload>) {
        self.push_erased(params, ErasedPayload::Encoded);
    }

    /// Adds `params` with its payload erased by `erase`.
    fn push_erased<P>(&mut self, params: EventParams<P>, erase: impl FnOnce(P) -> ErasedPayload) {
        let EventParams {
            owner,
            namespace,
            aggregate_type,
            aggregate_id,
            payload,
            id,
            erasure,
            origin,
        } = params;
        self.events.push(EventParams {
            owner,
            namespace,
            aggregate_type,
            aggregate_id,
            payload: erase(payload),
            id,
            erasure,
            origin,
        });
    }

    /// How many events the batch holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.events.len()
    }

    /// Whether the batch holds no event.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// The earliest erasure time among the batch's events
    /// ([`ErasureConfig::expires_at`](crate::ErasureConfig)), or `None`
    /// when none has one, read before the batch is prepared: a store that
    /// arranges the erasure of expired events ahead of the append (the
    /// Durable Object store's alarm) reads it. Not in Go.
    #[must_use]
    pub fn earliest_expiry(&self) -> Option<OffsetDateTime> {
        self.events
            .iter()
            .filter_map(|params| params.erasure.as_ref()?.expires_at)
            .min()
    }

    /// Prepares each event as [`PreparedEvent::prepare`] does, at
    /// positions 0, 1, ... in order, one event each time the iterator is
    /// advanced, so that a store can check each prepared event (for an
    /// identical retry or a conflict) before the next is prepared, as Go's
    /// stores do in their loop over the batch (`memorystore/append.go:52-69`,
    /// `postgresstore/append_statement.go:94-104`). After a refusal the
    /// iterator ends: no later event is prepared.
    ///
    /// # Errors
    ///
    /// An item is the refusal of the event at its position, with that
    /// position and its cause.
    pub fn prepare<'a, S, E>(
        self,
        batch: &'a mut BatchContext<'_, S>,
    ) -> impl Iterator<Item = Result<PreparedEvent, PrepareError>> + 'a
    where
        S: FnMut() -> Result<i64, E> + 'a,
        E: From<DrawMarkerError> + Into<Box<dyn StdError + Send + Sync>> + 'a,
    {
        let mut events = self.events.into_iter().enumerate();
        let mut refused = false;
        std::iter::from_fn(move || {
            if refused {
                return None;
            }
            let (position, params) = events.next()?;
            let prepared = prepare_at(position, params, batch)
                .map_err(|cause| PrepareError::new(position, cause));
            refused = prepared.is_err();
            Some(prepared)
        })
    }
}

impl<P: Payload + Send + 'static> From<EventParams<P>> for EventBatch {
    /// A batch of the one event.
    fn from(params: EventParams<P>) -> Self {
        let mut batch = Self::new();
        batch.push(params);
        batch
    }
}

impl<P: Payload + Send + 'static> Extend<EventParams<P>> for EventBatch {
    fn extend<I: IntoIterator<Item = EventParams<P>>>(&mut self, events: I) {
        for params in events {
            self.push(params);
        }
    }
}

impl<P: Payload + Send + 'static> FromIterator<EventParams<P>> for EventBatch {
    fn from_iter<I: IntoIterator<Item = EventParams<P>>>(events: I) -> Self {
        let mut batch = Self::new();
        batch.extend(events);
        batch
    }
}

impl fmt::Debug for EventBatch {
    /// The schema types of the events, in order.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_list()
            .entries(
                self.events
                    .iter()
                    .map(|params| params.payload.schema_type()),
            )
            .finish()
    }
}
