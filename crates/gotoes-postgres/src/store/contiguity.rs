//! The contiguous watermark: how far every sequence above a position has a
//! committed row, filling each missing sequence with a gap marker. Go:
//! `advanceWatermark`, `fillOrStop` and `persistedBound`
//! (`postgresstore/contiguity.go`) at commit d9c89c7, for a writable
//! store with one endpoint and without the shared reader's hole record
//! (slices E5 and E6).

use gotoes::{Clock, Seq};

use super::Store;
use crate::error::read::ReadFailure;
use crate::gap_fill::{GapFillError, fill_missing};
use crate::health::inputs::WriteSource;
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

/// Where an advance hands the missing sequence it has reached, if
/// anywhere. Go: `holeRecorder`.
pub(crate) type Holes<'a> = Option<&'a (dyn Fn(Seq) + Sync)>;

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
            Self::Fill(error) => ReadError::new(ReadFailure::Fill(error)),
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

/// One advance in progress: where it started, how far it has got, and
/// the persisted watermark once loaded. Go: the locals of
/// `advanceWatermark`.
#[derive(Debug)]
struct Advancing {
    /// The watermark the advance started from.
    from: i64,
    /// Every sequence in `(from, watermark]` has a committed row.
    watermark: i64,
    /// The persisted watermark, loaded at the first missing sequence.
    persisted: PersistedBound,
}

impl Advancing {
    /// The advance as it ends: at its watermark, with the sequence it
    /// could not fill and the failure that stopped it, if any.
    const fn stopped(&self, unfilled: Option<Seq>, failure: Option<AdvanceFailure>) -> Advanced {
        Advanced {
            advance: Advance {
                watermark: self.watermark,
                unfilled,
            },
            failure,
        }
    }

    /// Passes or fills each missing sequence above the watermark and below
    /// `seq`, a visible one, raising the watermark past each. An `Err`
    /// stops the advance: with the sequence it could not fill, or with the
    /// failure.
    async fn pass_gaps_below<S: ConnectionSource, C: Clock>(
        &mut self,
        store: &Store<S, C>,
        seq: i64,
        holes: Holes<'_>,
    ) -> Result<(), (Option<Seq>, Option<AdvanceFailure>)> {
        // Every missing sequence is above `from`, which is at least 0.
        let missing_seqs =
            (self.watermark + 1..seq).filter_map(|missing| Seq::try_from(missing).ok());
        for missing in missing_seqs {
            let wait = self.watermark == self.from;
            match store
                .pass_or_fill(&mut self.persisted, missing, wait, holes)
                .await
            {
                Ok(true) => self.watermark = missing.get(),
                Ok(false) => return Err((Some(missing), None)),
                Err(failure) => return Err((None, Some(failure))),
            }
        }
        Ok(())
    }
}

impl<S: ConnectionSource, C: Clock> Store<S, C> {
    /// Returns the highest `W >= from` such that every sequence in
    /// `(from, W]` has a committed row, reading at most one page of
    /// sequences above `from`. A missing sequence at or below the persisted
    /// watermark was erased since it was proven and is passed over; any
    /// other is filled with a gap marker. Only the first, directly above
    /// `from`, may wait for the transaction holding it; the rest of the
    /// page is filled without waiting, and the advance stops below the
    /// first sequence it could not fill. Go: `advanceWatermark`.
    ///
    /// `holes`, when given, receives the missing sequence the advance has
    /// reached before a fill that waits, and whenever the advance stops at
    /// it or its fill fails. Go: `holeRecorder`, given by the shared
    /// reader.
    pub(crate) async fn advance_watermark(&self, from: i64, holes: Holes<'_>) -> Advanced {
        let mut advancing = Advancing {
            from,
            watermark: from,
            persisted: PersistedBound::default(),
        };
        let visible = match self.visible_sequences_above(from).await {
            Ok(visible) => visible,
            Err(failure) => return advancing.stopped(None, Some(failure.into())),
        };
        for seq in visible {
            if let Err((unfilled, failure)) = advancing.pass_gaps_below(self, seq, holes).await {
                return advancing.stopped(unfilled, failure);
            }
            advancing.watermark = seq;
        }
        advancing.stopped(None, None)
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
        holes: Holes<'_>,
    ) -> Result<bool, AdvanceFailure> {
        if !persisted.loaded {
            persisted.value = self
                .reload_persisted_watermark(&|| self.timestamp())
                .await
                .map_err(|error| ReadError::new(ReadFailure::WatermarkLoad(error)))?;
            persisted.loaded = true;
        }
        let bound = persisted.value;
        if bound.is_some_and(|bound| missing <= bound) {
            return Ok(true);
        }
        // Go: `fillOrStop`.
        let found = |seq| {
            if let Some(holes) = holes {
                holes(seq);
            }
        };
        if wait {
            found(missing);
        }
        let filled = self.fill(missing, wait).await;
        if !matches!(filled, Ok(true)) {
            found(missing);
        }
        filled
    }

    /// Fills `missing` on one connection from the source. Go:
    /// `fillUnlessReadOnly` on a writable store.
    async fn fill(&self, missing: Seq, wait: bool) -> Result<bool, AdvanceFailure> {
        let connection = self.parts.source.connection().await.map_err(|error| {
            AdvanceFailure::Fill(GapFillError::Connection {
                seq: missing,
                source: Box::new(error),
            })
        })?;
        let client = S::client(&connection);
        let table_name = &self.parts.table_name;
        let filled = fill_missing(client, table_name, missing, wait, self.parts.clock.now())
            .await
            .map_err(AdvanceFailure::Fill)?;
        if filled {
            // Go: `writeAccepted(writeSourceFill)` in `fillGap` and
            // `fillGapWithoutWaiting`.
            self.health()
                .write_accepted(WriteSource::Fill, self.timestamp());
        }
        Ok(filled)
    }
}
