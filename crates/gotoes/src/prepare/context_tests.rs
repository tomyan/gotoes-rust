//! The batch's context: one set of markers for every event of a batch.

use std::cell::Cell;

use super::reference_tests::{MARKER_A, MARKER_B, MarkerNested, spent_markers};
use crate::{BatchContext, EventParams, EventSeqRef, PreparedEvent};

// Go: prepareBatch (postgresstore/append_statement.go:94) and memorystore's
// append make one SeqRefMarkers for a batch, so no two events of a batch
// are given one marker. Here the batch's context holds them.
#[test]
fn given_one_context_for_a_batch_when_two_events_are_prepared_then_a_marker_is_not_handed_out_twice()
 {
    // Given: a source that answers MARKER_A twice before MARKER_B
    let draws = Cell::new(0);
    let mut batch = BatchContext::new(
        "shipper-1",
        time::OffsetDateTime::UNIX_EPOCH,
        spent_markers(&[MARKER_A, MARKER_A, MARKER_B], &draws),
    );
    let payload = || MarkerNested {
        refs: vec![EventSeqRef::new(0)],
        ..MarkerNested::default()
    };

    // When
    let first = PreparedEvent::prepare(1, EventParams::new("a", "1", payload()), &mut batch)
        .expect("prepare the first");
    let second = PreparedEvent::prepare(2, EventParams::new("a", "2", payload()), &mut batch)
        .expect("prepare the second");

    // Then
    assert_eq!(first.markers[0].marker, MARKER_A);
    assert_eq!(second.markers[0].marker, MARKER_B);
    assert_eq!(draws.get(), 3);
    assert_eq!(
        [first.key.owner, second.key.owner],
        ["shipper-1", "shipper-1"]
    );
}
