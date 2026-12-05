//! The clock a store reads: the wall time, the monotonic time and a wait.
//! Go: `timeprovider.Provider` (`timeprovider/provider.go`). Go's stores
//! read `time.Now()` and its timers directly and only its coordination and
//! workflow packages take a provider; here every store takes a [`Clock`],
//! so that a test can run a store on a clock it controls without a knob in
//! the store. The clock a test controls is a second implementation of the
//! trait, in test code.

use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};

use time::OffsetDateTime;

#[cfg(test)]
mod tests;

/// The time and the waits a store reads. Go: `timeprovider.Provider`.
///
/// Go's `After` and `NewTimer` are [`sleep`](Self::sleep): a timer is
/// stopped by dropping its future and reset by making another. Go's
/// `Sleep`, which blocks a goroutine, is awaiting `sleep`.
///
/// # Examples
///
/// A quote's expiry, read from the clock a store was given:
///
/// ```
/// use std::time::Duration;
///
/// use gotoes::{Clock, SystemClock};
///
/// fn quote_expires_at<C: Clock>(clock: &C) -> time::OffsetDateTime {
///     clock.now() + Duration::from_secs(15 * 60)
/// }
///
/// let expires = quote_expires_at(&SystemClock);
/// assert!(expires > SystemClock.now());
/// ```
pub trait Clock: Send + Sync {
    /// The future [`sleep`](Self::sleep) returns.
    type Sleep: Future<Output = ()> + Send;

    /// The wall time now, in UTC: the time an event is created at, and
    /// the time an expiry is compared with.
    fn now(&self) -> OffsetDateTime;

    /// The monotonic time now: what a store measures a duration with,
    /// such as how long a problem has lasted.
    fn instant(&self) -> Instant;

    /// A future that is ready once `duration` has passed on this clock.
    fn sleep(&self, duration: Duration) -> Self::Sleep;
}

/// The clock of the system: the operating system's wall and monotonic
/// times, and Tokio's timer. Go: `timeprovider.Real`.
///
/// [`sleep`](Clock::sleep) needs a Tokio runtime with its timer enabled,
/// as `tokio::time::sleep` does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SystemClock;

impl Clock for SystemClock {
    type Sleep = tokio::time::Sleep;

    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc()
    }

    fn instant(&self) -> Instant {
        Instant::now()
    }

    fn sleep(&self, duration: Duration) -> Self::Sleep {
        tokio::time::sleep(duration)
    }
}

impl<C: Clock + ?Sized> Clock for &C {
    type Sleep = C::Sleep;

    fn now(&self) -> OffsetDateTime {
        (**self).now()
    }

    fn instant(&self) -> Instant {
        (**self).instant()
    }

    fn sleep(&self, duration: Duration) -> Self::Sleep {
        (**self).sleep(duration)
    }
}

impl<C: Clock + ?Sized> Clock for Arc<C> {
    type Sleep = C::Sleep;

    fn now(&self) -> OffsetDateTime {
        (**self).now()
    }

    fn instant(&self) -> Instant {
        (**self).instant()
    }

    fn sleep(&self, duration: Duration) -> Self::Sleep {
        (**self).sleep(duration)
    }
}
