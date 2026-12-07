//! Tests of the reader's count of failed attempts, which need no database.

use std::time::Duration;

use super::Problem;

// Go: readerProblem.record (shared_reader_failure.go): each failed attempt
// doubles the wait, from 1 s, and an attempt that moved the watermark
// before it failed starts the count again.
#[test]
fn given_failed_attempts_then_the_wait_doubles_until_one_progressed() {
    let mut problem = Problem::default();
    assert!(problem.due());
    assert_eq!(problem.failed(false), Duration::from_secs(1));
    assert_eq!(problem.failed(false), Duration::from_secs(2));
    assert_eq!(problem.failed(false), Duration::from_secs(4));
    assert!(!problem.due(), "the next attempt waits for its back-off");
    assert_eq!(problem.failed(true), Duration::from_secs(1));
    assert_eq!(problem.failed(false), Duration::from_secs(2));
}

// Go: waitForWakeUp (shared_reader.go): a notification wakes the reader at
// once, well before the 100 ms poll; with none, the poll does.
#[tokio::test]
async fn given_a_notification_then_the_reader_wakes_at_once_and_without_one_at_the_poll() {
    let wake = tokio::sync::Notify::new();
    wake.notify_one();
    let woken =
        tokio::time::timeout(Duration::from_millis(50), super::wait_for_wake_up(&wake)).await;
    assert!(woken.is_ok(), "the notification woke the reader");
    let started = tokio::time::Instant::now();
    super::wait_for_wake_up(&wake).await;
    assert!(started.elapsed() >= super::LIVE_POLL_INTERVAL);
}
