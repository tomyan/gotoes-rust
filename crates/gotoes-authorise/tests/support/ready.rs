//! Polls a future once: shared by the unit tests (`src/support_tests.rs`)
//! and the integration tests of this crate, through `#[path]`.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

/// The output of `future`, which must be ready when first polled: every
/// future these tests make completes without waiting, so a future that
/// waits is a failure, not a hang.
pub(crate) fn ready<F: Future>(future: F) -> F::Output {
    let mut context = Context::from_waker(Waker::noop());
    match pin!(future).poll(&mut context) {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("the future waited; every future here completes at once"),
    }
}
