//! Tests of the shared reader's state alone. The reader's steps, and the
//! Go tests of `shared_reader_*_test.go`, run on the store against the
//! run's cluster.

use std::time::Duration;

use super::SharedReader;
use crate::ReadError;
use crate::fixture_tests::seq;

/// How long a woken wait may take: it is woken in the same process.
const WAKE: Duration = Duration::from_secs(1);

// No Go test: Go's `publish` closes `moved`, which a stream holding it
// sees; here a stream that marked the state seen is woken by a publish.
#[tokio::test]
async fn given_a_stream_that_marked_the_state_seen_when_the_watermark_is_published_then_it_is_woken()
 {
    let reader = SharedReader::new(1024);
    let mut moved = reader.subscribe();
    moved.borrow_and_update();
    reader.publish(Some(seq(4)));
    tokio::time::timeout(WAKE, moved.changed())
        .await
        .expect("woken")
        .expect("the reader is held");
    assert_eq!(reader.current(), Some(seq(4)));
    assert_eq!(reader.stats().watermark, Some(seq(4)));
}

// No Go test: a cover alone, Go's `cover`, wakes no stream.
#[tokio::test]
async fn given_a_cover_without_a_publish_then_no_stream_is_woken() {
    let reader = SharedReader::new(1024);
    let mut moved = reader.subscribe();
    moved.borrow_and_update();
    reader.cover(Some(seq(2)));
    assert!(!moved.has_changed().expect("the reader is held"));
    assert_eq!(reader.current(), Some(seq(2)));
}

// No Go test: Go's `failed` and `ended` after an unrecoverable failure.
#[tokio::test]
async fn given_the_reader_fails_then_its_failure_is_kept_and_the_streams_are_woken() {
    let reader = SharedReader::new(1024);
    let mut moved = reader.subscribe();
    moved.borrow_and_update();
    assert!(reader.failed().is_none());
    reader.fail(ReadError::scan(
        "prove contiguity",
        Box::new(std::io::Error::other("relation does not exist")),
    ));
    assert!(moved.has_changed().expect("the reader is held"));
    let failure = reader.failed().expect("the failure is kept");
    assert_eq!(
        failure.to_string(),
        "prove contiguity: relation does not exist"
    );
}
