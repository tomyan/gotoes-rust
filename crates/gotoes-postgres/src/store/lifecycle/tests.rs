//! Tests of the live half's set of tracked readers, which need no
//! database. Go has no test of `trackBuffer` and `untrackBuffer` alone;
//! `buffer_erase_test.go` reaches them through a store.

use std::sync::Arc;

use super::Live;
use crate::shared_reader::SharedReader;

fn reader() -> Arc<SharedReader> {
    Arc::new(SharedReader::new(1 << 20))
}

/// Whether `live` tracks `reader`.
fn tracks(live: &Live, reader: &Arc<SharedReader>) -> bool {
    super::locked(&live.tracked)
        .iter()
        .any(|tracked| Arc::ptr_eq(tracked, reader))
}

// Go: `untrackBuffer` on a failed start, and a start's guard dropped with
// its future, which Go has no counterpart of: the reader is no longer
// tracked, and a reader tracked by another start stays.
#[test]
fn given_two_tracked_readers_when_one_starts_guard_drops_then_only_that_one_is_untracked() {
    let live = Live::default();
    let (failed, other) = (reader(), reader());
    let failing = live.track(&failed);
    let kept = live.track(&other);

    drop(failing);

    assert!(!tracks(&live, &failed));
    assert!(tracks(&live, &other));
    kept.keep();
    assert!(tracks(&live, &other), "a kept reader stays tracked");
    assert_eq!(super::locked(&live.tracked).len(), 1);
}
