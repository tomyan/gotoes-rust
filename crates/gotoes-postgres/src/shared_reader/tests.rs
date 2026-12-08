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

// Go's `failed` and `ended` after an unrecoverable failure, and
// TestSharedReaderFail_WhenAStreamWakesOnTheFailure_ThenHealthIsAlreadyFailed
// (health_tracker_internal_test.go): the reader's failure is set, and
// handed on to be recorded as `reader_stopped`, before any stream wakes.
#[tokio::test]
async fn given_the_reader_fails_then_its_failure_is_kept_and_recorded_before_the_streams_are_woken()
{
    let reader = SharedReader::new(1024);
    let mut moved = reader.subscribe();
    moved.borrow_and_update();
    assert!(reader.failed().is_none());
    reader.cover(Some(seq(3)));
    let table = crate::TableName::try_from("carrier_quotes").expect("a table name");
    let mut recorded = None;
    reader.fail(
        &table,
        ReadError::scan(
            "prove contiguity",
            Box::new(std::io::Error::other("relation does not exist")),
        ),
        |stopped| {
            assert!(
                !moved.has_changed().expect("the reader is held"),
                "no stream is woken before the stop is recorded"
            );
            assert!(reader.failed().is_some(), "the failure is set first");
            recorded = Some(stopped.to_string());
        },
    );
    assert!(moved.has_changed().expect("the reader is held"));
    assert_eq!(
        recorded.as_deref(),
        Some(
            "postgresstore: the shared reader on carrier_quotes stopped at sequence 3: prove contiguity: relation does not exist"
        )
    );
    let failure = reader.failed().expect("the failure is kept");
    assert_eq!(
        failure.to_string(),
        "postgresstore: the shared reader on carrier_quotes stopped at sequence 3: prove contiguity: relation does not exist"
    );
    let source = std::error::Error::source(&failure).expect("the failure stopped on");
    assert_eq!(
        source.to_string(),
        "prove contiguity: relation does not exist"
    );
}

// No Go test of its own: Go's `beginRead`, `endRead` and `addUnlessErased`
// (`buffer_erase.go`), whose store tests are slice E7's. A row erased
// while a read is in progress is not taken by that read; once the read
// has ended, a later read takes what it finds.
#[test]
fn given_a_row_erased_during_a_read_then_that_read_does_not_take_it_and_a_later_read_does() {
    let reader = SharedReader::new(1024);
    let erased = std::collections::HashSet::from([seq(5)]);
    reader.begin_read();
    reader.lock().buffer.drop_erased(&erased);
    reader.take(crate::buffer::tests::entry(5, 8));
    reader.end_read();
    assert_eq!(reader.stats().entries, 0, "the erased row is not taken");
    reader
        .lock()
        .buffer
        .drop_erased(&std::collections::HashSet::from([seq(6)]));
    reader.begin_read();
    reader.take(crate::buffer::tests::entry(6, 8));
    reader.end_read();
    assert_eq!(
        reader.stats().entries,
        1,
        "an erasure outside a read is forgotten"
    );
}
