//! Whether a buffered row is one a live stream delivers: the Go form of
//! the `WHERE` clause a table read sends (`query_sql::ReadQuery`). Go:
//! `matchesQuery` and the functions beside it (`query_match.go`) at
//! commit d9c89c7. `Start::LatestN` is not judged here: a live stream
//! resolves it to its start position.

use std::cmp::Ordering;

use gotoes::{EventMetadata, Filter, Seq, Start};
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
    matches_branches(metadata, selection)
        && matches_range(metadata, selection)
        && !expired_at(metadata, now)
        && !is_internal_row(metadata)
}

/// The OR of the filter branches. A branch with a boundary of the latest
/// event of a schema type selects the boundary row itself and the rows
/// above it that the branch matches. With no filters, a read from the
/// latest event of a schema type has one branch that matches every row.
/// Go: `matchesBranches`.
fn matches_branches(metadata: &EventMetadata, selection: &Selection) -> bool {
    let latest = matches!(selection.start, Start::LatestOfSchemaType(_));
    let every_row = [Filter::default()];
    let branches: &[Filter] = if selection.filters.is_empty() && latest {
        &every_row
    } else {
        &selection.filters
    };
    if branches.is_empty() {
        return true;
    }
    branches.iter().enumerate().any(|(index, branch)| {
        let boundary = latest.then(|| boundary_of(selection, index)).flatten();
        matches_branch(metadata, branch, boundary)
    })
}

/// The branch's boundary, or `None` when it has none. Go: `boundaryOf`,
/// whose 0 is `None`.
fn boundary_of(selection: &Selection, index: usize) -> Option<Seq> {
    selection.boundaries.as_ref()?.get(index).copied().flatten()
}

/// Go: `matchesBranch`.
fn matches_branch(metadata: &EventMetadata, branch: &Filter, boundary: Option<Seq>) -> bool {
    match boundary {
        None => branch.matches(metadata),
        Some(boundary) => match metadata.seq.cmp(&boundary) {
            Ordering::Equal => true,
            Ordering::Greater => branch.matches(metadata),
            Ordering::Less => false,
        },
    }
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
