//! Tests of the helpers. No Go test: Go has no counterpart of
//! `ready_now` (finding 185).

use std::future::{IntoFuture, Ready, ready};
use std::panic::{self, Location};
use std::sync::{Arc, Mutex};

use super::ready_now;

#[test]
fn given_a_ready_future_then_its_output_is_returned() {
    assert_eq!(ready_now(ready("quote-1")), "quote-1");
}

#[test]
fn given_an_async_block_that_does_not_wait_then_its_output_is_returned() {
    let price = ready_now(async { String::from("12.50") });
    assert_eq!(price, "12.50");
}

/// A quote request that is not a future itself, only `IntoFuture`, as a
/// builder that is awaited is.
struct QuoteRequest(&'static str);

impl IntoFuture for QuoteRequest {
    type Output = &'static str;
    type IntoFuture = Ready<&'static str>;

    fn into_future(self) -> Self::IntoFuture {
        ready(self.0)
    }
}

#[test]
fn given_an_into_future_then_its_future_is_polled() {
    assert_eq!(ready_now(QuoteRequest("acme")), "acme");
}

#[test]
#[should_panic(expected = "the future was pending at its first poll")]
fn given_a_pending_future_then_it_panics() {
    ready_now(std::future::pending::<()>());
}

#[test]
#[should_panic(expected = "the future was pending at its first poll")]
fn given_a_future_that_is_pending_once_then_it_panics_and_does_not_poll_again() {
    let mut polled = 0;
    ready_now(std::future::poll_fn(move |_| {
        polled += 1;
        if polled == 1 {
            std::task::Poll::Pending
        } else {
            std::task::Poll::Ready(())
        }
    }));
}

// A future that wakes itself before it returns pending is still pending
// at its first poll: `ready_now` panics and does not poll it again.
#[test]
#[should_panic(expected = "the future was pending at its first poll")]
fn given_a_future_that_wakes_itself_and_is_pending_once_then_it_panics() {
    let mut polled = 0;
    ready_now(std::future::poll_fn(move |cx| {
        polled += 1;
        if polled == 1 {
            cx.waker().wake_by_ref();
            std::task::Poll::Pending
        } else {
            std::task::Poll::Ready(())
        }
    }));
}

// The waker does nothing: a future that wakes itself and is ready at the
// same poll gives its output (`reviews/T25/adversary.md`, round 2, V11b).
#[test]
fn given_a_future_that_wakes_itself_and_is_ready_then_its_output_is_returned() {
    let quote = ready_now(std::future::poll_fn(|cx| {
        cx.waker().wake_by_ref();
        std::task::Poll::Ready("quote-1")
    }));
    assert_eq!(quote, "quote-1");
}

// nextest runs each test in a process of its own, so the panic hook this
// test sets is seen by no other test.
#[test]
fn given_a_pending_future_then_the_panic_is_at_the_callers_line() {
    let location = Arc::new(Mutex::new(None));
    let kept = Arc::clone(&location);
    panic::set_hook(Box::new(move |info| {
        let at = info.location().map(|at| (at.file().to_owned(), at.line()));
        *kept.lock().expect("lock") = at;
    }));
    let caller = Location::caller();
    let line = line!() + 1;
    let result = panic::catch_unwind(|| ready_now(std::future::pending::<()>()));
    let _ = panic::take_hook();
    assert!(result.is_err(), "a pending future panics");
    let at = location.lock().expect("lock").clone();
    assert_eq!(at, Some((caller.file().to_owned(), line)));
}
