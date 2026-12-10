//! Tests of the next item of a stream within a deadline.
//! Not in Go: the helper is the kit's (factoring finding 128).
//!
//! Each test runs on Tokio's paused clock, which moves to the next timer
//! when every task waits, so the sleeps below take no real time and an
//! item due 1 ms after a deadline comes after it every time (factoring
//! finding 132).

use std::collections::VecDeque;
use std::future::Future as _;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;

use futures_core::Stream;

use super::next_within;

/// How long these tests give an item that is ready or comes soon. Chosen:
/// on the paused clock any length is exact.
const WITHIN: Duration = Duration::from_secs(1);

/// A deadline these tests expect to pass: the stream's item is due 5 s
/// later.
const SHORT: Duration = Duration::from_millis(50);

/// A stream of the items given, then its end.
struct Items(VecDeque<u32>);

impl Stream for Items {
    type Item = u32;

    fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<u32>> {
        Poll::Ready(self.0.pop_front())
    }
}

/// A stream that gives one item once `delay` has passed, then ends.
fn later(delay: Duration) -> impl Stream<Item = u32> {
    let (sender, receiver) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        tokio::time::sleep(delay).await;
        let _ = sender.send(7);
    });
    Later(Some(receiver))
}

/// The stream of [`later`]: the receiver of its one item, until read.
struct Later(Option<tokio::sync::oneshot::Receiver<u32>>);

impl Stream for Later {
    type Item = u32;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<u32>> {
        let Some(receiver) = self.0.as_mut() else {
            return Poll::Ready(None);
        };
        let item = std::task::ready!(Pin::new(receiver).poll(context)).ok();
        self.0 = None;
        Poll::Ready(item)
    }
}

#[tokio::test(start_paused = true)]
async fn given_ready_items_then_each_is_read_in_turn_and_then_the_end() {
    let mut items = Items(VecDeque::from([3, 5]));

    assert_eq!(next_within(&mut items, WITHIN).await, Some(3));
    assert_eq!(next_within(&mut items, WITHIN).await, Some(5));
    assert_eq!(next_within(&mut items, WITHIN).await, None);
}

#[tokio::test(start_paused = true)]
async fn given_an_item_that_comes_before_the_deadline_then_it_is_read() {
    let mut stream = Box::pin(later(Duration::from_millis(20)));

    assert_eq!(next_within(&mut stream, WITHIN).await, Some(7));
}

#[tokio::test(start_paused = true)]
#[should_panic(expected = "no item of the stream within 50ms, read at ")]
async fn given_no_item_within_the_deadline_then_it_panics_naming_the_deadline() {
    let mut stream = Box::pin(later(Duration::from_secs(5)));

    next_within(&mut stream, SHORT).await;
}

#[tokio::test(start_paused = true)]
async fn given_no_item_within_the_deadline_then_the_panic_names_the_line_that_read() {
    let line = Arc::new(AtomicU32::new(0));
    let read_line = Arc::clone(&line);
    let read = tokio::spawn(async move {
        let mut stream = Box::pin(later(Duration::from_secs(5)));
        let (called, reading) = (line!(), next_within(&mut stream, SHORT));
        read_line.store(called, Ordering::SeqCst);
        let _ = reading.await;
    });

    let failure = read.await.expect_err("the read panics").into_panic();

    let message = failure
        .downcast_ref::<String>()
        .expect("a formatted message");
    let place = format!("read at {}:{}:", file!(), line.load(Ordering::SeqCst));
    assert!(message.contains(&place), "{message}, want {place}");
}

#[tokio::test(start_paused = true)]
async fn given_a_read_then_its_debug_names_its_deadline_and_caller() {
    let mut items = Items(VecDeque::new());
    let line = line!() + 1;
    let reading = next_within(&mut items, WITHIN);

    let debug = format!("{reading:?}");

    assert!(
        debug.starts_with("NextWithin { within: 1s, caller: Location {"),
        "{debug}"
    );
    assert!(debug.contains(&format!("line: {line},")), "{debug}");
    assert_eq!(reading.await, None);
}

#[tokio::test(start_paused = true)]
async fn given_a_read_made_before_it_is_awaited_then_the_deadline_counts_from_the_await() {
    let mut stream = Box::pin(later(Duration::from_secs(1)));
    let reading = next_within(&mut stream, Duration::from_millis(700));
    tokio::time::sleep(Duration::from_millis(500)).await;

    assert_eq!(reading.await, Some(7));
}

#[tokio::test(start_paused = true)]
async fn given_an_item_due_past_half_the_deadline_then_it_is_read() {
    let mut stream = Box::pin(later(Duration::from_millis(600)));

    assert_eq!(
        next_within(&mut stream, Duration::from_secs(1)).await,
        Some(7)
    );
}

#[tokio::test(start_paused = true)]
async fn given_a_deadline_of_part_of_a_second_then_it_is_kept_whole() {
    let mut stream = Box::pin(later(Duration::from_millis(1200)));

    assert_eq!(
        next_within(&mut stream, Duration::from_millis(1500)).await,
        Some(7)
    );
}

#[tokio::test(start_paused = true)]
async fn given_no_item_then_the_panic_comes_at_the_deadline_and_not_long_after() {
    let read = tokio::spawn(async {
        let mut stream = Box::pin(later(Duration::from_secs(5)));
        let _ = next_within(&mut stream, SHORT).await;
    });

    let ended = tokio::time::timeout(Duration::from_millis(500), read).await;

    let failure = ended.expect("the read ends within 500 ms");
    assert!(failure.expect_err("the read panics").is_panic());
}

/// `TIDY.md` "2026-12-10, slice TK2" item 6, nw1: a read that waits past its
/// deadline, by 100 ms or twice as long, is refused.
#[tokio::test(start_paused = true)]
#[should_panic(expected = "no item of the stream within 1s, read at ")]
async fn given_an_item_due_1_ms_after_the_deadline_then_it_panics() {
    let mut stream = Box::pin(later(WITHIN + Duration::from_millis(1)));

    next_within(&mut stream, WITHIN).await;
}

#[tokio::test(start_paused = true)]
async fn given_an_item_due_1_ms_before_the_deadline_then_it_is_read() {
    let mut stream = Box::pin(later(Duration::from_millis(999)));

    assert_eq!(next_within(&mut stream, WITHIN).await, Some(7));
}

/// A stream whose one item is ready once the clock has reached the instant
/// it holds, then ends. It reads the clock when polled and registers no
/// timer of its own, so that whether it is ready at the deadline does not
/// depend on which of two timers due at one instant Tokio fires first:
/// the deadline's wake polls it.
struct DueAt(Option<tokio::time::Instant>);

impl Stream for DueAt {
    type Item = u32;

    fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<u32>> {
        let Some(due) = self.0 else {
            return Poll::Ready(None);
        };
        if tokio::time::Instant::now() < due {
            return Poll::Pending;
        }
        self.0 = None;
        Poll::Ready(Some(7))
    }
}

/// `reviews/T18/adversary.md`, N1: the stream is polled before the
/// deadline, so an item ready at the deadline itself is read, as
/// `tokio::time::timeout` polls its future first.
#[tokio::test(start_paused = true)]
async fn given_an_item_ready_exactly_at_the_deadline_then_it_is_read() {
    let mut stream = DueAt(Some(tokio::time::Instant::now() + WITHIN));

    assert_eq!(next_within(&mut stream, WITHIN).await, Some(7));
}
