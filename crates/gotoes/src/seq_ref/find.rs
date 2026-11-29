//! Locating markers in encoded data.

use super::SeqRefError;

/// One sequence reference in an event's data: the marker written in place
/// of its sequence, the batch position it names and, once
/// [`find_seq_ref_markers`] has located it, the bounds of the marker's
/// digits in the encoded data.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SeqRefMarker {
    /// The integer written where the sequence goes.
    pub marker: i64,
    /// The position in the batch of the event whose sequence is referred to.
    pub batch_index: usize,
    /// The byte offset of the marker's first decimal digit in the encoded
    /// data. Set by [`find_seq_ref_markers`].
    pub start: usize,
    /// The byte offset after the marker's last decimal digit in the encoded
    /// data. Set by [`find_seq_ref_markers`].
    pub end: usize,
}

/// Locates each of `markers` in `data` and returns them, in the order given,
/// with `start` and `end` set.
///
/// Each marker's decimal digits must occur exactly once in `data`, and that
/// occurrence must be a whole number token: not preceded or followed by a
/// digit, `.`, `e`, `E`, `-` or `+`. No occurrence means the encoding hides
/// the reference; more than one, or one that is part of a longer token,
/// means the data contains the marker's digits and the reference cannot be
/// told apart from them. An occurrence inside a JSON string counts: the
/// PostgreSQL append statement patches with `replace()` over the whole text,
/// so the rule is what `replace()` would touch, and
/// [`patch_seq_ref_markers`](super::patch_seq_ref_markers) patches the same
/// bytes. Nothing checks that `data` is JSON or that a marker is in the
/// marker range.
///
/// # Errors
///
/// Returns the refusal for the first marker, in the order given, whose
/// digits are missing from `data`, occur more than once, or occur once
/// inside a longer token. Each names the batch position the reference names.
pub fn find_seq_ref_markers(
    data: &[u8],
    markers: &[SeqRefMarker],
) -> Result<Vec<SeqRefMarker>, SeqRefError> {
    markers.iter().map(|marker| locate(data, *marker)).collect()
}

/// `reference` with the bounds of its one occurrence in `data`.
fn locate(data: &[u8], reference: SeqRefMarker) -> Result<SeqRefMarker, SeqRefError> {
    let SeqRefMarker {
        marker,
        batch_index,
        ..
    } = reference;
    let digits = marker.to_string();
    let mut occurrences = occurrences(data, digits.as_bytes());
    let Some(start) = occurrences.next() else {
        return Err(SeqRefError::MarkerMissing {
            batch_index,
            marker,
        });
    };
    let others = occurrences.count();
    if others > 0 {
        let count = others + 1;
        return Err(SeqRefError::MarkerRepeated {
            batch_index,
            marker,
            count,
        });
    }
    let end = start + digits.len();
    if !is_whole_number_token(data, start, end) {
        return Err(SeqRefError::MarkerInsideLongerToken {
            batch_index,
            marker,
        });
    }
    Ok(SeqRefMarker {
        marker,
        batch_index,
        start,
        end,
    })
}

/// Every index at which `digits` occurs in `data`, overlapping occurrences
/// included, in ascending order. `digits` is the text of an integer, so it
/// is never empty.
fn occurrences<'a>(data: &'a [u8], digits: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    data.windows(digits.len())
        .enumerate()
        .filter_map(move |(index, window)| (window == digits).then_some(index))
}

/// Reports whether `data[start..end]` is bounded on both sides by the edge
/// of the data or by a byte that cannot continue a JSON number.
fn is_whole_number_token(data: &[u8], start: usize, end: usize) -> bool {
    let before = start.checked_sub(1).and_then(|index| data.get(index));
    let after = data.get(end);
    !before
        .into_iter()
        .chain(after)
        .any(|byte| continues_number(*byte))
}

fn continues_number(byte: u8) -> bool {
    byte.is_ascii_digit() || matches!(byte, b'.' | b'e' | b'E' | b'-' | b'+')
}
