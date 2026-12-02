//! The checks on a batch's sequence references that need no store
//! (`PROTOCOL.md` section 5): the range of a marker, no marker repeated in
//! the request, and a `batch_index` that names an earlier event.
//!
//! Finding each marker in an event's data and replacing it is not done
//! here.

use std::collections::BTreeSet;
use std::fmt;

use crate::batch::{BatchRequest, SeqRef};

#[cfg(test)]
mod tests;

/// The lowest marker: 10^15.
pub const MARKER_MIN: i64 = 1_000_000_000_000_000;

/// The highest marker: 2^53 - 1.
pub const MARKER_MAX: i64 = (1 << 53) - 1;

/// A sequence reference the batch is refused for. The error kind is
/// `invalid_seq_ref`, and `position` is the position it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeqRefError {
    /// The zero-based position in the batch of the event whose `seq_refs`
    /// holds the reference.
    pub position: usize,
    /// What is wrong with the reference.
    pub problem: SeqRefProblem,
}

/// What is wrong with a sequence reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeqRefProblem {
    /// The marker is below [`MARKER_MIN`] or above [`MARKER_MAX`].
    MarkerOutOfRange {
        /// The marker.
        marker: i64,
    },
    /// The marker is the marker of an earlier reference in the request: one
    /// of an earlier event, or an earlier one of the same event.
    MarkerRepeated {
        /// The marker.
        marker: i64,
    },
    /// `batch_index` is negative, or names the event's own position or a
    /// later one.
    NotEarlier {
        /// The `batch_index` of the reference.
        batch_index: i64,
    },
}

impl fmt::Display for SeqRefError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let position = self.position;
        match self.problem {
            SeqRefProblem::MarkerOutOfRange { marker } => write!(
                formatter,
                "event {position}: marker {marker} is outside {MARKER_MIN} to {MARKER_MAX}"
            ),
            SeqRefProblem::MarkerRepeated { marker } => write!(
                formatter,
                "event {position}: marker {marker} is repeated in the request"
            ),
            SeqRefProblem::NotEarlier { batch_index } => write!(
                formatter,
                "event {position}: batch_index {batch_index} does not name an earlier event"
            ),
        }
    }
}

impl std::error::Error for SeqRefError {}

impl BatchRequest {
    /// Checks every sequence reference of the batch, in the order of the
    /// events and, within an event, of its `seq_refs`. The first reference
    /// that fails is reported; for one reference the checks run in the
    /// order of [`SeqRefProblem`]'s variants.
    ///
    /// # Errors
    ///
    /// A [`SeqRefError`] with the position of the event that holds the
    /// first reference that fails.
    pub fn validate_seq_refs(&self) -> Result<(), SeqRefError> {
        let mut seen = BTreeSet::new();
        let references = self
            .events
            .iter()
            .enumerate()
            .flat_map(|(position, event)| {
                let at_position = move |seq_ref: &SeqRef| (position, *seq_ref);
                event.seq_refs.iter().map(at_position)
            });
        for (position, seq_ref) in references {
            if let Some(problem) = problem(seq_ref, position, &mut seen) {
                return Err(SeqRefError { position, problem });
            }
        }
        Ok(())
    }
}

/// What is wrong with one reference of the event at `position`, given the
/// markers `seen` before it, to which its marker is added.
fn problem(seq_ref: SeqRef, position: usize, seen: &mut BTreeSet<i64>) -> Option<SeqRefProblem> {
    let SeqRef {
        marker,
        batch_index,
    } = seq_ref;
    if !(MARKER_MIN..=MARKER_MAX).contains(&marker) {
        return Some(SeqRefProblem::MarkerOutOfRange { marker });
    }
    if !seen.insert(marker) {
        return Some(SeqRefProblem::MarkerRepeated { marker });
    }
    if usize::try_from(batch_index).map_or(true, |index| index >= position) {
        return Some(SeqRefProblem::NotEarlier { batch_index });
    }
    None
}
