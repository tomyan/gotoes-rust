//! Whether a buffered row is one a live stream delivers: the Go form of
//! the `WHERE` clause a table read sends (`query_sql::ReadQuery`). Go:
//! `matchesQuery` and the functions beside it (`query_match.go`) at
//! commit d9c89c7, with Go `8fb72a1`'s `matchesSelection` for a read from
//! the latest event of a schema type (founder decisions 103 and 106).
//! `Start::LatestN` is not judged here: a live stream resolves it to its
//! start position.

use gotoes::{EventMetadata, Start, matches_filters};
use time::OffsetDateTime;

use crate::internal_row::is_internal_row;
use crate::ordered_reader::Selection;

#[cfg(test)]
pub(crate) mod tests;

/// True when `selection` selects the row of `metadata`, with expiry judged
/// at `now`, which stands for the server's `NOW()`. Go: `matchesQuery`.
pub(crate) fn matches_query(
    metadata: &EventMetadata,
    selection: &Selection,
    now: OffsetDateTime,
) -> bool {
    matches_selection(metadata, selection)
        && matches_range(metadata, selection)
        && !expired_at(metadata, now)
        && !is_internal_row(metadata)
}

/// The filters accept the row, and for a read from the latest event of a
/// schema type with a boundary, the row is at or above the boundary: the
/// boundary row too is selected only if the filters accept it (founder
/// decisions 103 and 106). Only that start resolves a boundary. With no
/// filters every row is accepted. Go:
/// `matchesSelection` at `8fb72a1`, which replaces `matchesBranches`,
/// `matchesBranch` and `boundaryOf`.
fn matches_selection(metadata: &EventMetadata, selection: &Selection) -> bool {
    selection
        .resolved_boundary()
        .is_none_or(|boundary| metadata.seq >= boundary)
        && matches_filters(metadata, &selection.filters)
}

/// Above an `AfterSeq` start, at or below `to_seq`, and created at or
/// after a time start. Go: `matchesRange`.
fn matches_range(metadata: &EventMetadata, selection: &Selection) -> bool {
    if let Start::AfterSeq(after) = selection.start
        && metadata.seq <= after
    {
        return false;
    }
    if selection.to_seq.is_some_and(|to_seq| metadata.seq > to_seq) {
        return false;
    }
    match selection.start {
        Start::Time(from) => metadata.created >= from,
        _ => true,
    }
}

/// True when the row's erasure time is at or before `now`. Go:
/// `expiredAt`.
fn expired_at(metadata: &EventMetadata, now: OffsetDateTime) -> bool {
    metadata
        .erasure
        .as_ref()
        .and_then(|erasure| erasure.expires_at)
        .is_some_and(|expires_at| expires_at <= now)
}
