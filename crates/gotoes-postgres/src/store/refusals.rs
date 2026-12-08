//! What a historical read does with a write the server refused: the
//! warnings Go logs. Go: `warnFillRefusedOnce` and
//! `warnCheckpointRefusedOnce` (`ordered_reader_refusals.go`) at commit
//! d9c89c7.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use gotoes::{Clock, Seq};

use super::Store;
use crate::driver_error::cause_text;
use crate::health::details::sqlstate_text;
use crate::{CheckpointRefusal, FillRefusal, Warning};

impl<S, C: Clock> Store<S, C> {
    /// Waits `duration` on the store's clock.
    pub(crate) async fn sleep(&self, duration: Duration) {
        self.parts.clock.sleep(duration).await;
    }

    /// Hands a historical read's refused fill at `seq` to the warning
    /// handler. The read calls it once. Go: `warnFillRefusedOnce`.
    pub(crate) fn warn_fill_refused(&self, seq: Seq, error: tokio_postgres::Error) {
        self.parts.warnings.warn(Warning::FillRefused(FillRefusal {
            table: self.parts.table_name.clone(),
            seq,
            error: Arc::new(error),
        }));
    }

    /// Records a checkpoint a historical read had refused in a started
    /// store's health, as the checkpoint source of `writes_refused`; a
    /// store not started, or closed, hands its first such refusal to the
    /// warning handler. Go: `recordIfAnchored`'s `checkpointRefused`, then
    /// `warnCheckpointRefusedOnce`.
    pub(crate) fn checkpoint_refused(&self, watermark: Seq, error: tokio_postgres::Error) {
        let detail = error
            .code()
            .map_or_else(|| cause_text(&error), |code| sqlstate_text(code.code()));
        if !self.health().checkpoint_refused(detail, self.timestamp()) {
            self.warn_checkpoint_refused_once(watermark, error);
        }
    }

    /// Hands the store's first checkpoint a historical read had refused to
    /// the warning handler, and drops every later one. Go:
    /// `warnCheckpointRefusedOnce` on a store not started.
    fn warn_checkpoint_refused_once(&self, watermark: Seq, error: tokio_postgres::Error) {
        let warned = &self.parts.shared.checkpoint_refusal_warned;
        if warned.swap(true, Ordering::SeqCst) {
            return;
        }
        self.parts
            .warnings
            .warn(Warning::CheckpointRefused(CheckpointRefusal {
                table: self.parts.table_name.clone(),
                watermark,
                error: Arc::new(error),
            }));
    }
}
