//! Small helpers the tests of several crates write (factoring finding 84).

use std::fmt::Debug;
use std::future::{Future, IntoFuture};
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use gotoes::Seq;

#[cfg(test)]
mod tests;

/// The sequence `value`, which a test names by number.
///
/// # Panics
///
/// When `value` is below 1, which no sequence is.
///
/// # Examples
///
/// ```
/// assert_eq!(gotoes_testkit::seq(7).get(), 7);
/// ```
#[must_use]
pub fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a test's sequence is 1 or more")
}

/// Does nothing; compiles only when `T` has the traits a value type has:
/// `Clone`, `Debug`, `PartialEq`, `Eq`, `Send`, `Sync` and `'static`.
///
/// # Examples
///
/// ```
/// gotoes_testkit::assert_value_type::<gotoes::Seq>();
/// ```
pub fn assert_value_type<T: Clone + Debug + PartialEq + Eq + Send + Sync + 'static>() {}

/// The output of `future`, polled once: for the futures of the stores that
/// hold their events in process, which complete at their first poll
/// (factoring finding 185). A test with no runtime calls them through it,
/// and a test that must show a call did not wait uses it as the check.
///
/// `future` is turned into its future, as `.await` turns an
/// [`IntoFuture`], and polled once with a waker that does nothing
/// ([`Waker::noop`]); it is not polled again.
///
/// # Panics
///
/// When `future` is pending at that poll. The panic's location is the
/// line that called `ready_now`.
///
/// # Examples
///
/// ```
/// let price = gotoes_testkit::ready_now(async { "12.50" });
/// assert_eq!(price, "12.50");
/// ```
#[track_caller]
pub fn ready_now<F: IntoFuture>(future: F) -> F::Output {
    let mut future = pin!(future.into_future());
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("the future was pending at its first poll"),
    }
}
