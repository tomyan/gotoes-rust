//! Tests of the reader's wait for a wake-up and of a deferred start's
//! failed step, which need no database.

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

// Go: `startup` (shared_reader.go) returns the persisted watermark's load
// error as it is, and wraps the proof's and the prefill's with the step
// and the table.
#[test]
fn given_a_deferred_starts_failed_step_then_only_the_proof_and_the_prefill_are_wrapped() {
    let table = crate::TableName::try_from("quotes".to_owned()).expect("a table name");
    let cause = || crate::ReadError::scan("read", Box::new(std::fmt::Error));
    let text = |step| super::step_failure(&table, step, cause()).to_string();
    let bare = cause().to_string();
    assert_eq!(text(crate::StartStep::LoadWatermark), bare);
    assert_eq!(
        text(crate::StartStep::Prove),
        format!("prove contiguity of quotes: {bare}")
    );
    assert_eq!(
        text(crate::StartStep::Prefill),
        format!("prefill the buffer of quotes: {bare}")
    );
}
