//! The shared reader's two conditions' inputs, from what the reader
//! already knows: the sequence it stops below, and its watermark against
//! the persisted one. Go: `health_reader_conditions.go` at commit d9c89c7.

use gotoes::Seq;

use super::inputs::HealthInputs;
use crate::reader_problem::Timestamp;

/// The missing sequence the shared reader stops below, and when it first
/// found it missing. Go: `trackedHole`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Hole {
    pub(crate) seq: Seq,
    pub(crate) since: Timestamp,
}

/// The persisted watermark P that rows were first seen past P+1 at, and
/// since when. Go: `trackedLag`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Lag {
    pub(crate) persisted: i64,
    pub(crate) since: Timestamp,
}

/// A watermark as Go's `int64`: 0 for none.
fn level(watermark: Option<Seq>) -> i64 {
    watermark.map_or(0, Seq::get)
}

impl HealthInputs {
    /// Records `seq` as the hole at `at`; the same sequence keeps its first
    /// time. Go: `recordHole`.
    pub(crate) fn record_hole(&mut self, seq: Seq, at: Timestamp) -> bool {
        if self.hole.is_some_and(|hole| hole.seq == seq) {
            return false;
        }
        self.hole = Some(Hole { seq, since: at });
        true
    }

    /// Clears the hole once the reader's watermark has reached it. Go:
    /// `watermarkReached`.
    pub(crate) fn watermark_reached(&mut self, watermark: Option<Seq>) -> bool {
        match self.hole {
            Some(hole) if level(watermark) >= hole.seq.get() => {
                self.hole = None;
                true
            }
            _ => false,
        }
    }

    /// Records the reader's watermark against the persisted watermark at
    /// `at`. The checkpoint row takes the sequence above the value it
    /// records, so a watermark of P+1 is not past it; a rise of P starts
    /// the time again. Go: `observeCheckpointLag`.
    pub(crate) fn observe_checkpoint_lag(
        &mut self,
        watermark: Option<Seq>,
        persisted: Option<Seq>,
        at: Timestamp,
    ) -> bool {
        let persisted = level(persisted);
        if level(watermark) <= persisted.saturating_add(1) {
            return self.lag.take().is_some();
        }
        if self.lag.is_some_and(|lag| lag.persisted == persisted) {
            return false;
        }
        self.lag = Some(Lag {
            persisted,
            since: at,
        });
        true
    }
}
