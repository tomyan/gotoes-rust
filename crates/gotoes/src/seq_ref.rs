//! Sequence reference markers. An event in a batch append can refer, inside
//! its payload, to the sequence of an earlier event of the same batch. No
//! sequence exists until the batch is stored, so each reference is written
//! as a marker: an integer put where the sequence goes
//! ([`SeqRefMarkers::draw`]), found again in the encoded JSON as a whole
//! number token ([`find_seq_ref_markers`]), and replaced with the assigned
//! sequence ([`patch_seq_ref_markers`]). Nothing about the JSON around the
//! marker is assumed.
//!
//! A marker is drawn uniformly at random from [[`MIN_SEQ_REF_MARKER`],
//! [`MAX_SEQ_REF_MARKER`]], one for each reference, for one append only. The
//! range holds 2^53 - 10^15 values, about 8.0e15, so a given integer in the
//! event data equals a given marker with probability about 1.2e-16. An
//! append with R references whose data holds V integers of 16 digits is
//! refused by chance (a marker found twice) with probability at most
//! R x V x 1.2e-16. With the same probability for each integer, a reference
//! the encoding hides is not detected when its marker's digits happen to
//! occur once in the data, and that integer is replaced by the sequence.

mod draw_error;
mod error;
mod find;
mod markers;
mod patch;

#[cfg(test)]
mod error_tests;
#[cfg(test)]
mod find_tests;
#[cfg(test)]
mod markers_tests;
#[cfg(test)]
mod patch_tests;
#[cfg(test)]
mod table_tests;

pub use draw_error::{DrawMarkerError, RandomSourceError};
pub use error::SeqRefError;
pub use find::{SeqRefMarker, find_seq_ref_markers};
pub use markers::{MAX_SEQ_REF_MARKER, MIN_SEQ_REF_MARKER, SeqRefMarkers, random_seq_ref_marker};
pub use patch::{patch_seq_ref_markers, seq_refs_as_written};
