//! A store whose answers a test gives: the lines and the sequences a
//! memory store cannot cause.

use std::sync::{Arc, Mutex};

use gotoes::{
    Event, EventBatch, EventParams, EventStore, Filter, Payload, QueryOptions, Seq, StoreErrorKind,
    StreamEvent, StreamState,
};

use gotoes_testkit::ScriptedStream;

use super::error_body_tests::Refused;
use crate::Server;

/// A store that answers every query with the items it is given.
pub(super) struct Scripted {
    items: Mutex<Vec<Result<StreamEvent, Refused>>>,
    /// The sequences every batch append is answered with.
    seqs: Vec<i64>,
    /// What every query's stream answers `QueryStart` with.
    starts: Starts,
}

/// What a scripted stream answers `QueryStart` with: a start and a window,
/// or the kind of the error each gives.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Starts {
    pub(super) after: Option<Seq>,
    pub(super) window: Option<gotoes::StartWindow>,
    pub(super) after_refused: Option<StoreErrorKind>,
    pub(super) window_refused: Option<StoreErrorKind>,
    pub(super) time: Option<time::OffsetDateTime>,
    pub(super) time_refused: Option<StoreErrorKind>,
}

/// The stream of a scripted query.
pub(super) type Items = ScriptedStream<Refused>;

/// A stream that yields `items`, then ends, and answers `QueryStart` as
/// `starts` says: by default from the first event, with no window and no
/// time.
pub(super) fn items_starting(
    items: impl IntoIterator<Item = Result<StreamEvent, Refused>>,
    starts: Starts,
) -> Items {
    ScriptedStream::new(items)
        .with_start_after(answer(starts.after, starts.after_refused))
        .with_window(answer(starts.window, starts.window_refused))
        .with_start_time(answer(starts.time, starts.time_refused))
}

/// `value`, or a refusal of the kind `refused` when there is one.
fn answer<T>(value: T, refused: Option<StoreErrorKind>) -> Result<T, Refused> {
    match refused {
        Some(kind) => Err(Refused {
            kind: Some(kind),
            ..Refused::default()
        }),
        None => Ok(value),
    }
}

impl EventStore for Scripted {
    type Error = Refused;
    type EventStream = Items;

    async fn add_event<P: Payload + Send + 'static>(
        &self,
        _: EventParams<P>,
    ) -> Result<Seq, Refused> {
        Err(Refused::default())
    }

    async fn add_event_batch(&self, _: EventBatch) -> Result<Vec<Seq>, Refused> {
        Ok(self
            .seqs
            .iter()
            .map(|seq| Seq::try_from(*seq).unwrap())
            .collect())
    }

    async fn query_events(&self, _: Vec<Filter>, _: QueryOptions) -> Items {
        items_starting(self.items.lock().unwrap().drain(..), self.starts)
    }

    async fn event_by_seq(&self, _: Seq) -> Result<Event, Refused> {
        Err(Refused::default())
    }

    async fn wait_for_sequence(&self, _: Seq) -> Result<(), Refused> {
        Ok(())
    }
}

pub(super) fn stream_event(seq: i64) -> StreamEvent {
    let text = format!(
        r#"{{"metadata": {{"seq": {seq}, "id": "q{seq}", "owner": "o", "created": "2026-12-05T09:00:00Z",
            "schema_type": "quote_received_v1", "aggregate_type": "delivery", "aggregate_id": "d",
            "namespace": "quotes", "origin": {{"actor": ""}}}},
            "data": {{"lines":
            [1,
            2]}}}}"#
    );
    let event: Event = serde_json::from_str(&text).unwrap();
    StreamEvent {
        event,
        state: StreamState::default(),
    }
}

impl gotoes::HealthReporter for Scripted {
    /// `ok` with no reasons: this store has no health of its own.
    fn health(&self) -> gotoes::Health {
        gotoes::Health::new(
            gotoes::HealthState::Ok,
            Vec::new(),
            time::OffsetDateTime::UNIX_EPOCH,
        )
    }
}

/// The router over a store whose queries give `items` and whose appends
/// are answered with a sequence above the protocol's highest.
pub(super) fn scripted(items: Vec<Result<StreamEvent, Refused>>) -> axum::Router {
    answering(items, vec![gotoes_protocol::MAX_SEQUENCE + 1])
}

/// The router over a store whose queries give `items` and whose appends
/// are answered with `seqs`.
pub(super) fn answering(items: Vec<Result<StreamEvent, Refused>>, seqs: Vec<i64>) -> axum::Router {
    Server::new(store(items, seqs)).into_router()
}

/// A store whose queries give `items` and whose appends are answered with
/// `seqs`.
pub(super) fn store(items: Vec<Result<StreamEvent, Refused>>, seqs: Vec<i64>) -> Arc<Scripted> {
    Arc::new(Scripted {
        items: Mutex::new(items),
        seqs,
        starts: Starts::default(),
    })
}

/// The router over a store whose queries give `items`, and whose streams
/// answer `QueryStart` as `starts` says.
pub(super) fn starting(items: Vec<Result<StreamEvent, Refused>>, starts: Starts) -> axum::Router {
    Server::new(Arc::new(Scripted {
        items: Mutex::new(items),
        seqs: Vec::new(),
        starts,
    }))
    .into_router()
}

pub(super) fn refused(kind: StoreErrorKind) -> Result<StreamEvent, Refused> {
    Err(Refused {
        kind: Some(kind),
        ..Refused::default()
    })
}
