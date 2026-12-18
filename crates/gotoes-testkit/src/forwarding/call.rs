//! What a [`ForwardingStore`](crate::ForwardingStore) records of each call.

use gotoes::{Filter, QueryOptions, Seq};

/// One call made through a [`ForwardingStore`](crate::ForwardingStore),
/// with its arguments where a test reads them.
///
/// An append records no payload or batch: `add_event` is generic over its
/// payload, and [`gotoes::EventBatch`] is neither `Clone` nor `PartialEq`.
/// Not exhaustive: a method added to [`gotoes::EventStore`] adds a variant.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Call {
    /// [`EventStore::add_event`](gotoes::EventStore::add_event).
    AddEvent,
    /// [`EventStore::add_event_batch`](gotoes::EventStore::add_event_batch).
    AddEventBatch,
    /// [`EventStore::query_events`](gotoes::EventStore::query_events), with
    /// its filters and options.
    QueryEvents {
        /// The query's filters.
        filters: Vec<Filter>,
        /// The query's options.
        options: QueryOptions,
    },
    /// [`EventStore::event_by_seq`](gotoes::EventStore::event_by_seq), with
    /// the sequence asked for.
    EventBySeq(Seq),
    /// [`EventStore::wait_for_sequence`](gotoes::EventStore::wait_for_sequence),
    /// with the sequence waited for.
    WaitForSequence(Seq),
}

impl Call {
    /// The method called.
    #[must_use]
    pub fn method(&self) -> Method {
        match self {
            Self::AddEvent => Method::AddEvent,
            Self::AddEventBatch => Method::AddEventBatch,
            Self::QueryEvents { .. } => Method::QueryEvents,
            Self::EventBySeq(_) => Method::EventBySeq,
            Self::WaitForSequence(_) => Method::WaitForSequence,
        }
    }
}

/// A method of [`gotoes::EventStore`], as
/// [`ForwardingStore::with_hold`](crate::ForwardingStore::with_hold),
/// [`with_refusal`](crate::ForwardingStore::with_refusal) and
/// [`called_within`](crate::ForwardingStore::called_within) name it.
/// Not exhaustive: a method added to the trait adds a variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Method {
    /// `add_event`.
    AddEvent,
    /// `add_event_batch`.
    AddEventBatch,
    /// `query_events`.
    QueryEvents,
    /// `event_by_seq`.
    EventBySeq,
    /// `wait_for_sequence`.
    WaitForSequence,
}
