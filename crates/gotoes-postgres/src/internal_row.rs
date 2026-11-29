//! Recognising the rows the store writes for itself, which no read returns.
//! A port of Go's `isInternalRow` (`postgresstore/query_match.go`).

use gotoes::EventMetadata;

use crate::checkpoint;
use crate::system::{GapFilledCheckpoint, GapMarker, NAMESPACE, OWNER};

#[cfg(test)]
mod tests;

/// True for a gap marker, and for a checkpoint under the store's own key.
/// A row of the checkpoint's schema type under another namespace or
/// aggregate type is not the store's and is returned like any other.
pub(crate) fn is_internal_row(metadata: &EventMetadata) -> bool {
    if metadata.owner != OWNER {
        return false;
    }
    metadata.schema_type == GapMarker::SCHEMA_TYPE
        || metadata.schema_type == GapFilledCheckpoint::SCHEMA_TYPE
            && metadata.namespace == NAMESPACE
            && metadata.aggregate_type == checkpoint::AGGREGATE_TYPE
}
