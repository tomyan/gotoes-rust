//! Tests of the reader's wait for a wake-up, which need no database.

use std::time::Duration;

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
