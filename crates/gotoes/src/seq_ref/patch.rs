//! Replacing located markers with sequences.

use std::borrow::Cow;

use super::{SeqRefError, SeqRefMarker};

/// Replaces each marker in `data` with the sequence of the batch position
/// it names, `seqs[marker.batch_index]`, written in decimal. It is the form
/// of the `replace()` in the PostgreSQL append statement for a store that
/// assigns sequences itself.
///
/// The markers were located in this data by
/// [`find_seq_ref_markers`](super::find_seq_ref_markers) and may be given in
/// any order. The bytes are copied once with each marker's span swapped for
/// the sequence's digits; nothing else is changed or encoded again. With no
/// markers the data is returned as it was given, borrowed.
///
/// # Errors
///
/// The markers are checked in the order of their spans in the data. For
/// each, in this order: a span that is not inside the data, ends before it
/// starts, or starts inside the span of the marker before it is refused; so
/// is a span that does not hold the marker's digits; so is a batch position
/// that has no sequence. Each is a defect in the caller, not a payload to
/// store.
pub fn patch_seq_ref_markers<'a>(
    data: &'a [u8],
    markers: &[SeqRefMarker],
    seqs: &[i64],
) -> Result<Cow<'a, [u8]>, SeqRefError> {
    if markers.is_empty() {
        return Ok(Cow::Borrowed(data));
    }
    let mut ordered = markers.to_vec();
    ordered.sort_by_key(|marker| marker.start);
    let mut patched = Vec::with_capacity(data.len());
    let mut copied = 0;
    let mut after = data;
    for marker in &ordered {
        let unchanged;
        (unchanged, after) = bytes_around_marker(data, marker, copied)?;
        let batch_index = marker.batch_index;
        let assigned = seqs.len();
        let seq = seqs.get(batch_index).ok_or(SeqRefError::NoSequence {
            batch_index,
            assigned,
        })?;
        patched.extend_from_slice(unchanged);
        patched.extend_from_slice(seq.to_string().as_bytes());
        copied = marker.end;
    }
    patched.extend_from_slice(after);
    Ok(Cow::Owned(patched))
}

/// The bytes of `data` from `copied`, where the marker before this one
/// ended, up to this marker's span, and the bytes after the span. Refuses a
/// span that starts before `copied`, is not inside the data or ends before
/// it starts, and a span that does not hold the marker's digits.
fn bytes_around_marker<'a>(
    data: &'a [u8],
    marker: &SeqRefMarker,
    copied: usize,
) -> Result<(&'a [u8], &'a [u8]), SeqRefError> {
    let SeqRefMarker {
        marker,
        batch_index,
        start,
        end,
    } = *marker;
    let outside = SeqRefError::SpanOutsideData {
        batch_index,
        start,
        end,
    };
    let Some((up_to_end, after)) = data.split_at_checked(end) else {
        return Err(outside);
    };
    let (Some(unchanged), Some(held)) = (up_to_end.get(copied..start), up_to_end.get(start..))
    else {
        return Err(outside);
    };
    if held != marker.to_string().as_bytes() {
        let found = held.to_vec();
        return Err(SeqRefError::SpanHoldsOtherBytes {
            batch_index,
            found,
            start,
            end,
            marker,
        });
    }
    Ok((unchanged, after))
}
