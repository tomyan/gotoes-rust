//! Events and fakes the crate's tests share: quotes from carriers for a
//! delivery, as the Go repository's examples use, and a store's read that
//! the test sets.

use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Wake, Waker};

use futures_core::Stream;
use gotoes::query_rules::Selection;
use gotoes::{
    Event, EventKey, EventMetadata, Filter, NotSupported, QueryOptions, Seq, StreamEvent,
};
use serde_json::value::RawValue;
use time::OffsetDateTime;

use crate::{Error, LiveSource, QueryStream};

/// The sequence `value`: the kit's, which the tests of several crates use.
pub(crate) use gotoes_testkit::seq;

/// The time every event of these tests was appended at: 2026-12-31 09:00
/// UTC.
pub(crate) fn appended_at() -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(1_798_707_600).expect("a time")
}

/// The key of the quote `id` for delivery `delivery-1` in `namespace`.
pub(crate) fn key(namespace: &str, id: &str) -> EventKey {
    EventKey {
        owner: "default".to_owned(),
        namespace: namespace.to_owned(),
        aggregate_type: "delivery".to_owned(),
        aggregate_id: "delivery-1".to_owned(),
        id: id.to_owned(),
    }
}

/// The quote `id` from carrier acme in `namespace`, stored at `seq`.
pub(crate) fn quote_at(seq_value: i64, namespace: &str, id: &str) -> Event {
    let metadata = EventMetadata::new(
        seq(seq_value),
        key(namespace, id),
        appended_at(),
        "quote_received_v1".to_owned(),
    );
    let data =
        RawValue::from_string(r#"{"carrier":"acme","price":"12.50"}"#.to_owned()).expect("JSON");
    Event { metadata, data }
}

/// The selection of the filter of `namespace`, or of every event for
/// `None`, from the beginning.
pub(crate) fn selection_of(namespace: Option<&str>) -> Selection {
    let filters = namespace.map_or_else(Vec::new, |namespace| {
        vec![Filter::default().with_namespace(namespace)]
    });
    Selection::new(
        filters,
        &QueryOptions::default(),
        appended_at(),
        std::iter::empty::<Result<&Event, NotSupported>>(),
    )
    .expect("a selection")
}

/// A store's read that the test sets: its events, whether its next read
/// fails, and every position it was asked to read after.
#[derive(Clone, Default)]
pub(crate) struct Source {
    shared: Arc<Mutex<SourceState>>,
}

#[derive(Default)]
struct SourceState {
    events: Vec<Event>,
    failing: bool,
    reads: Vec<Option<Seq>>,
}

impl Source {
    pub(crate) fn holding(events: Vec<Event>) -> Self {
        let source = Self::default();
        source.state().events = events;
        source
    }

    pub(crate) fn push(&self, event: Event) {
        self.state().events.push(event);
    }

    /// Makes each later read fail, or succeed again.
    pub(crate) fn fail(&self, failing: bool) {
        self.state().failing = failing;
    }

    /// The positions read after, in order.
    pub(crate) fn reads(&self) -> Vec<Option<Seq>> {
        self.state().reads.clone()
    }

    fn state(&self) -> std::sync::MutexGuard<'_, SourceState> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl LiveSource for Source {
    type Error = String;

    fn next_event(
        &self,
        after: Option<Seq>,
        selection: &Selection,
    ) -> Result<Option<Event>, String> {
        let mut state = self.state();
        state.reads.push(after);
        if state.failing {
            return Err("disk I/O error".to_owned());
        }
        Ok(state
            .events
            .iter()
            .find(|event| {
                Some(event.metadata.seq) > after
                    && selection.accepts(&event.metadata, appended_at())
            })
            .cloned())
    }
}

/// A waker that counts its wakes.
#[derive(Default)]
pub(crate) struct Counting(AtomicUsize);

impl Counting {
    pub(crate) fn wakes(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

impl Wake for Counting {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// `stream` polled once with `waker`.
pub(crate) fn poll_with(
    stream: &mut QueryStream<Source, String>,
    waker: &Waker,
) -> Poll<Option<Result<StreamEvent, Error<String>>>> {
    Pin::new(stream).poll_next(&mut Context::from_waker(waker))
}

/// `stream` polled once: `Pending` when it is waiting.
pub(crate) fn ready(
    stream: &mut QueryStream<Source, String>,
) -> Poll<Option<Result<StreamEvent, Error<String>>>> {
    poll_with(stream, Waker::noop())
}

/// The event `stream` yields next, which must be ready.
pub(crate) fn next_event(stream: &mut QueryStream<Source, String>) -> StreamEvent {
    match ready(stream) {
        Poll::Ready(Some(Ok(event))) => event,
        other => panic!("not an event: {other:?}"),
    }
}

/// A live stream of `options` from `source`, over the events of
/// `namespace` (every event for `None`), registered with `subscribers`,
/// made when `highest` was the highest sequence assigned and `stored` the
/// stored events.
pub(crate) fn live_stream(
    source: &Source,
    subscribers: &crate::Subscribers,
    namespace: Option<&str>,
    options: &QueryOptions,
    highest: Option<i64>,
) -> QueryStream<Source, String> {
    let filters = namespace.map_or_else(Vec::new, |namespace| {
        vec![Filter::default().with_namespace(namespace)]
    });
    let stored = source.state().events.clone();
    let newest_first = || stored.iter().rev().map(Ok::<&Event, NotSupported>);
    let selection =
        Selection::new(filters, options, appended_at(), newest_first()).expect("a selection");
    let highest = highest.map(seq);
    let resolved =
        gotoes::query_rules::ResolvedStart::new(&selection, highest, appended_at(), newest_first())
            .expect("a start");
    let subscription = subscribers.register(selection);
    QueryStream::live(source.clone(), subscription, &resolved, options, highest)
}

/// Whether `stream`'s next poll is its end.
pub(crate) fn ended(stream: &mut QueryStream<Source, String>) -> bool {
    matches!(ready(stream), Poll::Ready(None))
}

/// The error `stream` yields next, which must be ready.
pub(crate) fn failure(stream: &mut QueryStream<Source, String>) -> Error<String> {
    match ready(stream) {
        Poll::Ready(Some(Err(error))) => error,
        other => panic!("not an error: {other:?}"),
    }
}
