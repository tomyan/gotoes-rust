//! Drawing markers and handing out distinct ones.

use std::collections::HashSet;

use super::DrawMarkerError;
use super::draw_error::RandomSourceError;

/// The lowest marker, 10^15. It keeps every marker at 16 digits, above any
/// sequence a store assigns (they count from 1) and above most integers
/// that event data carries.
pub const MIN_SEQ_REF_MARKER: i64 = 1_000_000_000_000_000;

/// The highest marker, 2^53 - 1. It is JavaScript's
/// `Number.MAX_SAFE_INTEGER`, so a JavaScript client can carry a marker
/// without rounding it.
pub const MAX_SEQ_REF_MARKER: i64 = (1 << 53) - 1;

/// How many values the marker range holds.
const SPAN: u64 = (MAX_SEQ_REF_MARKER - MIN_SEQ_REF_MARKER + 1).cast_unsigned();

/// The low 53 bits of a word: the fewest bits that hold every offset below
/// `SPAN`.
const OFFSET_BITS: u64 = (1 << 53) - 1;

/// The most draws [`SeqRefMarkers::draw`] makes for one marker. With
/// [`random_seq_ref_marker`] a draw repeats an earlier marker of the batch
/// with probability (markers so far) / 8.0e15, so the bound is not reached
/// by chance; it stops a source that keeps returning a marker already
/// handed out. The number is Go's `maxSeqRefMarkerDraws`.
pub(super) const MAX_SEQ_REF_MARKER_DRAWS: usize = 8;

/// Draws a marker uniformly from [[`MIN_SEQ_REF_MARKER`],
/// [`MAX_SEQ_REF_MARKER`]] with the operating system's random source.
///
/// # Errors
///
/// Returns [`DrawMarkerError::RandomSource`], holding the source's error,
/// when the random source fails.
pub fn random_seq_ref_marker() -> Result<i64, DrawMarkerError> {
    draw_marker(getrandom::u64)
}

/// Draws a marker from `random_bits`, a source of 64 random bits at a time.
/// A failure of the source is [`DrawMarkerError::RandomSource`] holding the
/// source's error.
pub(super) fn draw_marker(
    random_bits: impl FnMut() -> Result<u64, getrandom::Error>,
) -> Result<i64, DrawMarkerError> {
    marker_from_random_bits(random_bits)
        .map_err(|cause| DrawMarkerError::RandomSource(RandomSourceError::new(cause)))
}

/// Makes a marker from 64 random bits at a time. The low 53 bits are an
/// offset into the range; an offset past the end of the range is thrown
/// away and another is drawn, so that every marker is equally likely. About
/// one draw in nine is thrown away. Go's `crypto/rand.Int` draws the same
/// way, with no bound on the number of draws.
pub(super) fn marker_from_random_bits<E>(
    mut random_bits: impl FnMut() -> Result<u64, E>,
) -> Result<i64, E> {
    loop {
        let offset = random_bits()? & OFFSET_BITS;
        if offset < SPAN {
            return Ok(MIN_SEQ_REF_MARKER + offset.cast_signed());
        }
    }
}

/// Hands out the markers of one append, each distinct from the ones handed
/// out before it, so that every reference in the batch is found on its own.
/// An append builds one and takes its markers from it in order.
///
/// The source is any function returning a marker in [[`MIN_SEQ_REF_MARKER`],
/// [`MAX_SEQ_REF_MARKER`]], or its own error. [`random_seq_ref_marker`] is
/// such a function, and the one Go's stores pass; this repository has no
/// store yet.
///
/// # Examples
///
/// Two markers for a batch in which a carrier's quote refers to the
/// delivery request before it, found in the encoded quote and patched with
/// the sequence the request was stored at:
///
/// ```
/// use gotoes::{
///     Seq, SeqRefMarker, SeqRefMarkers, find_seq_ref_markers, patch_seq_ref_markers,
///     random_seq_ref_marker,
/// };
///
/// let mut markers = SeqRefMarkers::new(random_seq_ref_marker);
/// let marker = markers.draw()?;
/// assert_ne!(markers.draw()?, marker);
///
/// let quote = format!(r#"{{"carrier":"acme","request":{marker}}}"#);
/// let reference = SeqRefMarker { marker, batch_index: 0, ..SeqRefMarker::default() };
/// let located = find_seq_ref_markers(quote.as_bytes(), &[reference])?;
/// let patched = patch_seq_ref_markers(quote.as_bytes(), &located, &[Seq::try_from(41)?])?;
/// assert_eq!(&*patched, br#"{"carrier":"acme","request":41}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug)]
pub struct SeqRefMarkers<S> {
    source: S,
    used: HashSet<i64>,
}

impl<S: FnMut() -> Result<i64, E>, E: From<DrawMarkerError>> SeqRefMarkers<S> {
    /// Starts handing out markers from `source`.
    #[must_use]
    pub fn new(source: S) -> Self {
        let used = HashSet::new();
        Self { source, used }
    }

    /// Returns a marker that no earlier call on this value returned. A
    /// marker the source has returned before is drawn again, up to eight
    /// draws in all.
    ///
    /// # Errors
    ///
    /// Returns the source's error unchanged when the source fails;
    /// [`DrawMarkerError::MarkerOutOfRange`] when the source returns a
    /// value outside the marker range; and
    /// [`DrawMarkerError::MarkerSourceRepeats`] when eight draws in a row
    /// each return a marker already handed out. Go: `SeqRefMarkers.Next`.
    pub fn draw(&mut self) -> Result<i64, E> {
        for _ in 0..MAX_SEQ_REF_MARKER_DRAWS {
            let marker = (self.source)()?;
            if !(MIN_SEQ_REF_MARKER..=MAX_SEQ_REF_MARKER).contains(&marker) {
                return Err(DrawMarkerError::MarkerOutOfRange(marker).into());
            }
            if self.used.insert(marker) {
                return Ok(marker);
            }
        }
        Err(DrawMarkerError::MarkerSourceRepeats.into())
    }
}
