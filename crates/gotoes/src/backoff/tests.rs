//! Tests of the error back-off: Go's channel of
//! `StreamToChannelWithOptions` (`internal/stream/channel.go`), whose Go
//! tests are `internal/stream/channel_test.go`. The clock is the tests'
//! manual clock, so each wait asked for is recorded and lasts until the
//! test moves the clock.

use std::collections::VecDeque;
use std::fmt;
use std::num::NonZeroU32;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use futures_core::Stream;

use super::{BackoffError, BackoffOptions, ErrorBackoff, ZeroBackoff};
use crate::manual_clock_tests::ManualClock;
use crate::{Event, Seq, StoreError, StoreErrorKind, StreamEvent, StreamState};

/// An error of a scripted stream, of a given kind.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Failure {
    kind: StoreErrorKind,
    text: &'static str,
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.text)
    }
}

impl std::error::Error for Failure {}

impl StoreError for Failure {
    fn kind(&self) -> StoreErrorKind {
        self.kind
    }

    fn existing_seq(&self) -> Option<Seq> {
        (self.kind == StoreErrorKind::EventAlreadyExists).then(|| Seq::try_from(4).unwrap())
    }
}

const READ_FAILED: Failure = Failure {
    kind: StoreErrorKind::Other,
    text: "read quotes: connection reset",
};

const CLOSED: Failure = Failure {
    kind: StoreErrorKind::StreamClosed,
    text: "stream closed",
};

/// One step of a scripted stream.
enum Step {
    Event(i64),
    Fail(Failure),
    /// Not ready once.
    Pending,
}

/// A stream that takes its steps in order and then ends.
struct Script(VecDeque<Step>);

fn script(steps: impl IntoIterator<Item = Step>) -> Script {
    Script(steps.into_iter().collect())
}

impl Stream for Script {
    type Item = Result<StreamEvent, Failure>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        match self.0.pop_front() {
            None => Poll::Ready(None),
            Some(Step::Event(seq)) => Poll::Ready(Some(Ok(stream_event(seq)))),
            Some(Step::Fail(failure)) => Poll::Ready(Some(Err(failure))),
            Some(Step::Pending) => {
                context.waker().wake_by_ref();
                Poll::Pending
            }
        }
    }
}

fn stream_event(seq: i64) -> StreamEvent {
    let event: Event = serde_json::from_str(&format!(
        r#"{{"metadata":{{"seq":{seq},"id":"quote-{seq}","owner":"team:demo","created":"2026-12-03T09:30:00Z","schema_type":"quote_received_v1","aggregate_type":"delivery","aggregate_id":"delivery-1","namespace":"quotes","origin":{{"actor":"carrier:acme"}}}},"data":{{"price":"12.50"}}}}"#
    ))
    .unwrap();
    StreamEvent {
        event,
        state: StreamState::default(),
    }
}

type Backoff = ErrorBackoff<Script, ManualClock>;

/// What one poll gives, as text that names each item: an event's
/// sequence, an error's text, `retries exceeded`, `end` or `pending`.
fn poll(stream: &mut Backoff) -> String {
    let mut context = Context::from_waker(Waker::noop());
    match Pin::new(stream).poll_next(&mut context) {
        Poll::Pending => "pending".to_owned(),
        Poll::Ready(None) => "end".to_owned(),
        Poll::Ready(Some(Ok(event))) => format!("event {}", event.event.metadata.seq),
        Poll::Ready(Some(Err(BackoffError::Stream(error)))) => format!("error {error}"),
        Poll::Ready(Some(Err(BackoffError::RetriesExceeded))) => "retries exceeded".to_owned(),
    }
}

/// Polls until the stream ends, moving the clock on by each wait it asks
/// for, and returns what each poll gave that was not `pending`.
fn drain(stream: &mut Backoff, clock: &ManualClock) -> Vec<String> {
    let mut items = Vec::new();
    for _ in 0..100 {
        let item = poll(stream);
        if item == "pending" {
            clock.advance(Duration::from_hours(1));
            continue;
        }
        items.push(item.clone());
        if item == "end" {
            return items;
        }
    }
    panic!("the stream did not end within 100 polls: {items:?}");
}

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn retries(limit: u32) -> NonZeroU32 {
    NonZeroU32::new(limit).unwrap()
}

fn options(initial: u64, max: u64) -> BackoffOptions {
    BackoffOptions::default()
        .with_initial_backoff(ms(initial))
        .unwrap()
        .with_max_backoff(ms(max))
        .unwrap()
}

// Go: TestStreamToChannel.
#[test]
fn given_a_stream_of_events_then_each_is_passed_on_in_order_and_the_stream_ends() {
    let clock = ManualClock::new();
    let events = script([Step::Event(1), Step::Event(2), Step::Event(3)]);
    let mut stream = ErrorBackoff::new(events, clock.clone(), BackoffOptions::default());

    let items = drain(&mut stream, &clock);

    assert_eq!(items, ["event 1", "event 2", "event 3", "end"]);
    assert_eq!(clock.requested(), Vec::<Duration>::new());
}

// Go: TestStreamToChannelWithError.
#[test]
fn given_a_stream_that_keeps_failing_and_a_limit_of_two_then_two_errors_then_retries_exceeded_end_it()
 {
    let clock = ManualClock::new();
    let events = script((0..10).map(|_| Step::Fail(READ_FAILED)));
    let options = options(10, 50).with_max_error_retries(retries(2));
    let mut stream = ErrorBackoff::new(events, clock.clone(), options);

    let items = drain(&mut stream, &clock);

    assert_eq!(
        items,
        [
            "error read quotes: connection reset",
            "error read quotes: connection reset",
            "retries exceeded",
            "end"
        ]
    );
    assert_eq!(clock.requested(), [ms(10), ms(20)]);
}

#[test]
fn given_an_error_then_it_is_passed_on_only_once_the_clock_has_moved_by_its_wait() {
    let clock = ManualClock::new();
    let events = script([Step::Fail(READ_FAILED), Step::Event(5)]);
    let mut stream = ErrorBackoff::new(events, clock.clone(), BackoffOptions::default());

    assert_eq!(poll(&mut stream), "pending");
    clock.advance(ms(9));
    assert_eq!(poll(&mut stream), "pending");
    clock.advance(ms(1));
    assert_eq!(poll(&mut stream), "error read quotes: connection reset");
    assert_eq!(poll(&mut stream), "event 5");
    assert_eq!(clock.requested(), [BackoffOptions::DEFAULT_INITIAL_BACKOFF]);
}

#[test]
fn given_consecutive_errors_then_each_wait_doubles_up_to_the_longest() {
    let clock = ManualClock::new();
    let events = script((0..6).map(|_| Step::Fail(READ_FAILED)));
    let mut stream = ErrorBackoff::new(events, clock.clone(), options(10, 50));

    let items = drain(&mut stream, &clock);

    assert_eq!(items.len(), 7);
    assert_eq!(
        clock.requested(),
        [ms(10), ms(20), ms(40), ms(50), ms(50), ms(50)]
    );
}

#[test]
fn given_an_event_between_errors_then_the_count_starts_again() {
    let clock = ManualClock::new();
    let events = script([
        Step::Fail(READ_FAILED),
        Step::Fail(READ_FAILED),
        Step::Event(3),
        Step::Fail(READ_FAILED),
        Step::Fail(READ_FAILED),
        Step::Fail(READ_FAILED),
    ]);
    let options = options(10, 1000).with_max_error_retries(retries(2));
    let mut stream = ErrorBackoff::new(events, clock.clone(), options);

    let items = drain(&mut stream, &clock);

    assert_eq!(items[2], "event 3");
    assert_eq!(
        &items[3..],
        [
            "error read quotes: connection reset",
            "error read quotes: connection reset",
            "retries exceeded",
            "end"
        ]
    );
    assert_eq!(clock.requested(), [ms(10), ms(20), ms(10), ms(20)]);
}

#[test]
fn given_a_stream_closed_error_then_it_is_passed_on_at_once_and_ends_the_stream() {
    let clock = ManualClock::new();
    let events = script([Step::Fail(READ_FAILED), Step::Fail(CLOSED), Step::Event(9)]);
    let mut stream = ErrorBackoff::new(events, clock.clone(), BackoffOptions::default());

    let items = drain(&mut stream, &clock);

    assert_eq!(
        items,
        [
            "error read quotes: connection reset",
            "error stream closed",
            "end"
        ]
    );
    assert_eq!(clock.requested(), [ms(10)]);
    assert_eq!(poll(&mut stream), "end");
}

#[test]
fn given_a_stream_closed_error_past_the_limit_then_it_is_passed_on_not_replaced() {
    let clock = ManualClock::new();
    let events = script([Step::Fail(READ_FAILED), Step::Fail(CLOSED)]);
    let options = BackoffOptions::default().with_max_error_retries(retries(1));
    let mut stream = ErrorBackoff::new(events, clock.clone(), options);

    let items = drain(&mut stream, &clock);

    assert_eq!(
        items,
        [
            "error read quotes: connection reset",
            "error stream closed",
            "end"
        ]
    );
}

#[test]
fn given_close_on_error_then_the_first_error_is_passed_on_after_its_wait_and_ends_the_stream() {
    let clock = ManualClock::new();
    let events = script([Step::Event(1), Step::Fail(READ_FAILED), Step::Event(2)]);
    let options = BackoffOptions::default().with_close_on_error(true);
    let mut stream = ErrorBackoff::new(events, clock.clone(), options);

    let items = drain(&mut stream, &clock);

    assert_eq!(
        items,
        ["event 1", "error read quotes: connection reset", "end"]
    );
    assert_eq!(clock.requested(), [ms(10)]);
}

#[test]
fn given_a_wrapped_stream_that_is_not_ready_then_the_back_off_is_not_ready() {
    let clock = ManualClock::new();
    let events = script([Step::Pending, Step::Event(1)]);
    let mut stream = ErrorBackoff::new(events, clock.clone(), BackoffOptions::default());

    assert_eq!(poll(&mut stream), "pending");
    assert_eq!(poll(&mut stream), "event 1");
    assert_eq!(poll(&mut stream), "end");
    assert_eq!(poll(&mut stream), "end");
}

#[test]
fn given_the_default_options_then_they_are_gos_default_channel_options() {
    let options = BackoffOptions::default();

    assert!(!options.close_on_error());
    assert_eq!(options.max_error_retries(), None);
    assert_eq!(options.initial_backoff(), ms(10));
    assert_eq!(options.max_backoff(), Duration::from_secs(5));
    assert_eq!(BackoffOptions::DEFAULT_INITIAL_BACKOFF, ms(10));
    assert_eq!(BackoffOptions::DEFAULT_MAX_BACKOFF, Duration::from_secs(5));
}

#[test]
fn given_each_setter_then_it_sets_its_option_and_keeps_the_others() {
    let options = BackoffOptions::default()
        .with_close_on_error(true)
        .with_max_error_retries(retries(3))
        .with_initial_backoff(ms(7))
        .unwrap()
        .with_max_backoff(ms(70))
        .unwrap();

    assert!(options.close_on_error());
    assert_eq!(options.max_error_retries(), Some(retries(3)));
    assert_eq!(options.initial_backoff(), ms(7));
    assert_eq!(options.max_backoff(), ms(70));
    assert!(!options.with_close_on_error(false).close_on_error());
}

#[test]
fn given_a_zero_back_off_then_each_setter_refuses_it() {
    let options = BackoffOptions::default();

    assert_eq!(
        options.with_initial_backoff(Duration::ZERO),
        Err(ZeroBackoff)
    );
    assert_eq!(options.with_max_backoff(Duration::ZERO), Err(ZeroBackoff));
    assert_eq!(
        options
            .with_initial_backoff(Duration::from_nanos(1))
            .map(|set| set.initial_backoff()),
        Ok(Duration::from_nanos(1))
    );
    assert_eq!(
        options
            .with_max_backoff(Duration::from_nanos(1))
            .map(|set| set.max_backoff()),
        Ok(Duration::from_nanos(1))
    );
    assert_eq!(
        ZeroBackoff.to_string(),
        "a back-off must be longer than zero"
    );
    assert_eq!(ZeroBackoff.kind(), StoreErrorKind::Other);
}

#[test]
fn given_a_first_wait_above_the_longest_then_every_wait_is_the_longest() {
    let options = options(80, 30);

    assert_eq!(
        [1, 2, 3].map(|count| options.backoff(count)),
        [ms(30), ms(30), ms(30)]
    );
}

#[test]
fn given_a_long_run_of_errors_then_the_doubling_saturates_at_the_longest() {
    let defaults = BackoffOptions::default();
    let huge = BackoffOptions::default()
        .with_initial_backoff(Duration::MAX)
        .unwrap()
        .with_max_backoff(Duration::MAX)
        .unwrap();

    assert_eq!(defaults.backoff(9), Duration::from_millis(2560));
    assert_eq!(defaults.backoff(10), Duration::from_secs(5));
    assert_eq!(defaults.backoff(33), Duration::from_secs(5));
    assert_eq!(defaults.backoff(u32::MAX), Duration::from_secs(5));
    assert_eq!(huge.backoff(2), Duration::MAX);
}

// The adversary's capped survivor d5 of slice A8 (reviews/A8/adversary.md):
// a doubling that overflows, and so panics, in place of saturating.
#[test]
fn given_a_first_wait_above_half_the_longest_possible_then_the_next_wait_is_the_longest_possible() {
    let options = BackoffOptions::default()
        .with_initial_backoff(Duration::MAX / 2 + Duration::from_nanos(1))
        .unwrap()
        .with_max_backoff(Duration::MAX)
        .unwrap();

    assert_eq!(options.backoff(2), Duration::MAX);
}

#[test]
fn given_a_longest_wait_far_above_the_first_then_the_wait_doubles_past_32_doublings_as_gos_does() {
    assert_eq!(options(1, u64::MAX).backoff(32), ms(1 << 31));
    assert_eq!(options(1, u64::MAX).backoff(33), ms(1 << 32));
    assert_eq!(options(1, u64::MAX).backoff(41), ms(1 << 40));
    assert_eq!(options(1, 1 << 40).backoff(u32::MAX), ms(1 << 40));
}

#[test]
fn given_each_back_off_error_then_its_text_source_kind_and_existing_sequence_are_its_errors() {
    let duplicate = Failure {
        kind: StoreErrorKind::EventAlreadyExists,
        text: "event already exists",
    };
    let passed: BackoffError<Failure> = BackoffError::Stream(duplicate);
    let exceeded: BackoffError<Failure> = BackoffError::RetriesExceeded;

    assert_eq!(passed.to_string(), "event already exists");
    assert_eq!(passed.kind(), StoreErrorKind::EventAlreadyExists);
    assert_eq!(passed.existing_seq(), Some(Seq::try_from(4).unwrap()));
    assert_eq!(exceeded.to_string(), "max error retries exceeded");
    assert_eq!(exceeded.kind(), StoreErrorKind::Other);
    assert_eq!(exceeded.existing_seq(), None);
    assert!(std::error::Error::source(&exceeded).is_none());
}

#[test]
fn given_a_back_off_then_its_debug_shows_its_options_and_count() {
    let clock = ManualClock::new();
    let mut stream = ErrorBackoff::new(
        script([Step::Fail(READ_FAILED)]),
        clock,
        BackoffOptions::default(),
    );
    poll(&mut stream);

    let shown = format!("{stream:?}");

    assert!(
        shown.starts_with("ErrorBackoff { options: BackoffOptions {"),
        "{shown}"
    );
    assert!(
        shown.contains("consecutive_errors: 1, waiting: true, ended: false"),
        "{shown}"
    );
}

#[test]
fn given_a_passed_on_error_with_a_source_then_its_source_is_the_errors() {
    let not_a_seq = "seven".parse::<Seq>().unwrap_err();
    let passed = BackoffError::Stream(not_a_seq.clone());

    let source = std::error::Error::source(&passed).map(ToString::to_string);

    assert_eq!(
        source,
        std::error::Error::source(&not_a_seq).map(ToString::to_string)
    );
    assert_eq!(source.as_deref(), Some("invalid digit found in string"));
}
