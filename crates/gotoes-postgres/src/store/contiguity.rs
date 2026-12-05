//! The contiguous watermark: how far every sequence above a position has a
//! committed row, filling each missing sequence with a gap marker. Go:
//! `advanceWatermark`, `fillOrStop` and `persistedBound`
//! (`postgresstore/contiguity.go`) at commit d9c89c7, for a writable
//! store with one endpoint and without the shared reader's hole record
//! (slices E5 and E6).

use gotoes::{Clock, Seq};

use super::PostgresStore;
use crate::error::read::Failure;
use crate::gap_fill::{GapFillError, fill_missing};
use crate::{ConnectionSource, ReadError};

/// How far one advance got. Go: `advance`, without `held`, a replica's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Advance {
    /// Every sequence above the advance's start, up to and including this
    /// one, has a committed row.
    pub(crate) watermark: i64,
    /// The missing sequence directly above `watermark` that the advance
    /// left without a row, with committed rows above it: a fill that did
    /// not wait found a transaction holding it. `None` when the advance
    /// stopped because nothing above `watermark` is visible, or at the end
    /// of its page.
    pub(crate) unfilled: Option<Seq>,
}

/// An advance and how it ended: the watermark it reached is kept when it
/// fails, as Go returns `advance{watermark: ...}` beside its error.
#[derive(Debug)]
pub(crate) struct Advanced {
    /// How far the advance got.
    pub(crate) advance: Advance,
    /// The failure that stopped it, if one did.
    pub(crate) failure: Option<AdvanceFailure>,
}

/// Why an advance stopped short: a fill, kept whole so that a refused one
/// can be told apart and reported, or any other read.
#[derive(Debug)]
pub(crate) enum AdvanceFailure {
    /// A gap fill failed or was refused.
    Fill(GapFillError),
    /// Any other step failed.
    Read(ReadError),
}

impl From<ReadError> for AdvanceFailure {
    fn from(error: ReadError) -> Self {
        Self::Read(error)
    }
}

impl AdvanceFailure {
    /// The failure as a read's error.
    pub(crate) fn into_read_error(self) -> ReadError {
        match self {
            Self::Fill(error) => ReadError::new(Failure::Fill(error)),
            Self::Read(error) => error,
        }
    }
}

/// Whether a missing sequence is at or below the persisted watermark,
/// which is loaded afresh at the first missing sequence of an advance.
/// Go: `persistedBound` on a writable store.
#[derive(Debug, Default)]
struct PersistedBound {
    /// Whether the persisted watermark has been loaded.
    loaded: bool,
    /// The persisted watermark loaded; `None` for none.
    value: Option<Seq>,
}

impl<S: ConnectionSource, C: Clock> PostgresStore<S, C> {
    /// Returns the highest `W >= from` such that every sequence in
    /// `(from, W]` has a committed row, reading at most one page of
    /// sequences above `from`. A missing sequence at or below the persisted
    /// watermark was erased since it was proven and is passed over; any
    /// other is filled with a gap marker. Only the first, directly above
    /// `from`, may wait for the transaction holding it; the rest of the
    /// page is filled without waiting, and the advance stops below the
    /// first sequence it could not fill. Go: `advanceWatermark`.
    pub(crate) async fn advance_watermark(&self, from: i64) -> Advanced {
        let mut watermark = from;
        let stopped = |watermark, unfilled, failure| Advanced {
            advance: Advance {
                watermark,
                unfilled,
            },
            failure,
        };
        let visible = match self.visible_sequences_above(from).await {
            Ok(visible) => visible,
            Err(failure) => return stopped(from, None, Some(failure.into())),
        };
        let mut persisted = PersistedBound::default();
        for seq in visible {
            match self
                .pass_gaps_below(&mut persisted, from, watermark, seq)
                .await
            {
                Ok(None) => watermark = seq,
                Ok(Some((reached, unfilled))) => return stopped(reached, Some(unfilled), None),
                Err((reached, failure)) => return stopped(reached, None, Some(failure)),
            }
        }
        stopped(watermark, None, None)
    }

    /// Passes or fills each missing sequence above `watermark` and below
    /// `seq`, a visible one. `None` when every one was passed; otherwise
    /// how far the advance got and the sequence it could not fill. A
    /// failure carries how far the advance got before it.
    async fn pass_gaps_below(
        &self,
        persisted: &mut PersistedBound,
        from: i64,
        mut watermark: i64,
        seq: i64,
    ) -> Result<Option<(i64, Seq)>, (i64, AdvanceFailure)> {
        // Every missing sequence is above `from`, which is at least 0.
        let missing_seqs = (watermark + 1..seq).filter_map(|missing| Seq::try_from(missing).ok());
        for missing in missing_seqs {
            let wait = watermark == from;
            match self.pass_or_fill(persisted, missing, wait).await {
                Ok(true) => watermark = missing.get(),
                Ok(false) => return Ok(Some((watermark, missing))),
                Err(failure) => return Err((watermark, failure)),
            }
        }
        Ok(None)
    }

    /// Whether the advance may pass `missing`: it is at or below the
    /// persisted watermark, or it was filled, waiting for a transaction
    /// holding it when `wait`. Go: `persistedBound.covers` and
    /// `fillOrStop`.
    async fn pass_or_fill(
        &self,
        persisted: &mut PersistedBound,
        missing: Seq,
        wait: bool,
    ) -> Result<bool, AdvanceFailure> {
        if !persisted.loaded {
            persisted.value = self
                .reload_persisted_watermark(&|| self.timestamp())
                .await
                .map_err(|error| ReadError::new(Failure::WatermarkLoad(error)))?;
            persisted.loaded = true;
        }
        let bound = persisted.value;
        if bound.is_some_and(|bound| missing <= bound) {
            return Ok(true);
        }
        self.fill(missing, wait).await
    }

    /// Fills `missing` on one connection from the source. Go:
    /// `fillUnlessReadOnly` on a writable store.
    async fn fill(&self, missing: Seq, wait: bool) -> Result<bool, AdvanceFailure> {
        let connection = self.parts.source.connection().await.map_err(|error| {
            ReadError::connection(format!("fill gap at sequence {missing}"), error)
        })?;
        let client = S::client(&connection);
        let table_name = &self.parts.table_name;
        fill_missing(client, table_name, missing, wait, self.parts.clock.now())
            .await
            .map_err(AdvanceFailure::Fill)
    }
}
