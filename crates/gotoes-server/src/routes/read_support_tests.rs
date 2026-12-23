//! A store whose read by sequence, wait and health a test gives, for the
//! answers of section 9 a memory store cannot cause: an event above the
//! protocol's highest sequence, a wait that never ends, and each health
//! state.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use gotoes::{
    Event, EventBatch, EventParams, EventStore, Filter, Health, HealthReporter, HealthState,
    Payload, QueryOptions, Seq, StoreErrorKind,
};
use time::OffsetDateTime;

use super::error_body_tests::Refused;
use super::scripted_tests::Items;
use crate::{RequestLimits, Server};

/// What the store's wait does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Wait {
    /// Returns `Ok` at once.
    Done,
    /// Never returns.
    Never,
    /// Refuses with kind `Other` once this time has passed.
    FailsAfter(Duration),
    /// Refuses with kind `WaitTimeout`, a deadline of the store's own,
    /// once this time has passed.
    DeadlineAfter(Duration),
}

/// A store that answers a read by sequence with the event it holds (or
/// refuses with kind `Other`), a wait as [`Wait`] says, and its health
/// with the value it holds; it records each sequence it is asked for.
pub(super) struct Reading {
    pub(super) event: Option<Event>,
    pub(super) wait: Wait,
    pub(super) health: Mutex<Health>,
    pub(super) asked: Mutex<Vec<i64>>,
}

impl Reading {
    /// A store with no event, whose wait does as `wait` says, and whose
    /// health is `ok` with no reasons.
    pub(super) fn waiting(wait: Wait) -> Self {
        Self {
            event: None,
            wait,
            health: Mutex::new(Health::new(
                HealthState::Ok,
                Vec::new(),
                OffsetDateTime::UNIX_EPOCH,
            )),
            asked: Mutex::new(Vec::new()),
        }
    }

    /// The sequences the store was asked to read or wait for, in order.
    pub(super) fn asked(&self) -> Vec<i64> {
        self.asked.lock().unwrap().clone()
    }
}

impl EventStore for Reading {
    type Error = Refused;
    type EventStream = Items;

    async fn add_event<P: Payload + Send + 'static>(
        &self,
        _: EventParams<P>,
    ) -> Result<Seq, Refused> {
        Err(Refused::default())
    }

    async fn add_event_batch(&self, _: EventBatch) -> Result<Vec<Seq>, Refused> {
        Err(Refused::default())
    }

    async fn query_events(&self, _: Vec<Filter>, _: QueryOptions) -> Items {
        Items(
            std::collections::VecDeque::new(),
            super::scripted_tests::Starts::default(),
        )
    }

    async fn event_by_seq(&self, seq: Seq) -> Result<Event, Refused> {
        self.asked.lock().unwrap().push(seq.get());
        self.event.clone().ok_or_else(Refused::default)
    }

    async fn wait_for_sequence(&self, seq: Seq) -> Result<(), Refused> {
        self.asked.lock().unwrap().push(seq.get());
        match self.wait {
            Wait::Done => Ok(()),
            Wait::Never => std::future::pending().await,
            Wait::FailsAfter(delay) => {
                tokio::time::sleep(delay).await;
                Err(Refused::default())
            }
            Wait::DeadlineAfter(delay) => {
                tokio::time::sleep(delay).await;
                Err(Refused {
                    kind: Some(StoreErrorKind::WaitTimeout),
                    ..Refused::default()
                })
            }
        }
    }
}

impl HealthReporter for Reading {
    fn health(&self) -> Health {
        self.health.lock().unwrap().clone()
    }
}

/// The router over `store` with `limits`.
pub(super) fn reading_router(store: &Arc<Reading>, limits: RequestLimits) -> Router {
    Server::new(Arc::clone(store))
        .with_limits(limits)
        .into_router()
}
