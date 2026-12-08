//! The store's health: its tracker, the task that hands each change to
//! the health change handler, and the task that evaluates the inputs again
//! when a threshold is crossed. Go: `Store.Health`, `deliverChanges`
//! (`health_callback.go`), the tracker's `crossing` timer (`health.go`)
//! and `reportCheckpointLag` (`shared_reader_buffer.go`) at commit
//! d9c89c7.

use gotoes::{Clock, Health};
use tokio::runtime::Handle;
use tokio::task::JoinHandle;

use super::Store;
use crate::ConnectionSource;
use crate::health::{HealthTracker, Started};
use crate::shared_reader::SharedReader;

impl<S, C> Store<S, C> {
    /// The store's health tracker.
    pub(crate) fn health(&self) -> &HealthTracker {
        &self.parts.shared.health
    }

    /// The `Health` the store last published. Go: `Health`.
    pub(crate) fn current_health(&self) -> Health {
        self.health().current()
    }
}

impl<S: ConnectionSource, C: Clock> Store<S, C> {
    /// Gives the tracker the reader's watermark against the persisted
    /// watermark the store last loaded or recorded, with no query. Go:
    /// `reportCheckpointLag`.
    pub(super) fn report_checkpoint_lag(&self, reader: &SharedReader) {
        let persisted = self.cached_persisted_watermark();
        self.health()
            .checkpoint_lag_at(reader.current(), persisted, self.timestamp());
    }
}

impl<S, C> Store<S, C>
where
    S: ConnectionSource + Clone + 'static,
    C: Clock + Clone + 'static,
{
    /// Spawns, on `runtime`, the task that hands each change of the
    /// store's health to the handler, starting from `started`, and the task
    /// that evaluates the inputs again at each threshold crossing.
    pub(super) fn spawn_health(&self, runtime: &Handle, started: Started) -> Vec<JoinHandle<()>> {
        let delivering = self.handle();
        let crossing = self.handle();
        vec![
            runtime.spawn(async move { delivering.deliver_changes(started.delivered).await }),
            runtime.spawn(async move { crossing.evaluate_at_crossings().await }),
        ]
    }

    /// Hands each published `Health` that differs from the last handed on
    /// to the handler, one call at a time; a change published during a
    /// call wakes the next, which carries the latest. Runs until the task
    /// is dropped. Go: `deliverChanges`.
    async fn deliver_changes(&self, mut delivered: Option<Health>) {
        loop {
            self.health().changed.notified().await;
            let Some(next) = self.health().undelivered(delivered.as_ref()) else {
                continue;
            };
            self.parts
                .shared
                .health_change_handler
                .call(next.clone())
                .await;
            delivered = Some(next);
        }
    }

    /// Evaluates the inputs again when the next threshold crossing comes,
    /// waiting on the store's clock, and waits for a new crossing after
    /// every evaluation. Runs until the task is dropped. Go: the tracker's
    /// `time.AfterFunc`.
    async fn evaluate_at_crossings(&self) {
        let clock = &self.parts.clock;
        loop {
            let Some(at) = self.health().next_crossing(clock.instant()) else {
                self.health().rescheduled.notified().await;
                continue;
            };
            let wait = at.saturating_duration_since(clock.instant());
            tokio::select! {
                () = self.health().rescheduled.notified() => {}
                () = clock.sleep(wait) => self.health().evaluate_again(self.timestamp()),
            }
        }
    }
}
