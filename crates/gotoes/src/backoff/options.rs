//! How an [`ErrorBackoff`](super::ErrorBackoff) waits and when it stops.
//! Go: `ChannelOptions`, `DefaultChannelOptions` and the constants of
//! `internal/stream/constants.go`.

use std::fmt;
use std::num::NonZeroU32;
use std::time::Duration;

use crate::{StoreError, StoreErrorKind};

/// How an [`ErrorBackoff`](super::ErrorBackoff) waits before passing on an
/// error, and when it stops. Go: `ChannelOptions`. `Default` is Go's
/// `DefaultChannelOptions()`: no stop on an error, no limit on retries, a
/// first wait of 10 ms and a longest of 5 s.
///
/// No wait can be zero: Go reads a zero as its default, and here the
/// setters refuse it.
///
/// # Examples
///
/// Give up on a carrier's quote stream after three errors in a row:
///
/// ```
/// use std::num::NonZeroU32;
/// use std::time::Duration;
///
/// use gotoes::BackoffOptions;
///
/// let options = BackoffOptions::default()
///     .with_max_error_retries(NonZeroU32::new(3).ok_or("zero")?)
///     .with_max_backoff(Duration::from_secs(1))?;
/// assert_eq!(options.initial_backoff(), BackoffOptions::DEFAULT_INITIAL_BACKOFF);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackoffOptions {
    close_on_error: bool,
    max_error_retries: Option<NonZeroU32>,
    initial_backoff: Duration,
    max_backoff: Duration,
}

impl BackoffOptions {
    /// The first wait unless set: 10 ms. Go: `DefaultInitialBackoff`.
    pub const DEFAULT_INITIAL_BACKOFF: Duration = Duration::from_millis(10);

    /// The longest wait unless set: 5 s. Go: `DefaultMaxBackoff`.
    pub const DEFAULT_MAX_BACKOFF: Duration = Duration::from_secs(5);

    /// Whether the stream ends after the first error it passes on. Go:
    /// `CloseOnError`.
    #[must_use]
    pub const fn close_on_error(&self) -> bool {
        self.close_on_error
    }

    /// How many consecutive errors are passed on before the stream ends
    /// with [`BackoffError::RetriesExceeded`](super::BackoffError::RetriesExceeded);
    /// `None` for no limit. Go: `MaxErrorRetries`, whose 0 is no limit.
    #[must_use]
    pub const fn max_error_retries(&self) -> Option<NonZeroU32> {
        self.max_error_retries
    }

    /// The wait before the first of consecutive errors. Go:
    /// `InitialBackoff`.
    #[must_use]
    pub const fn initial_backoff(&self) -> Duration {
        self.initial_backoff
    }

    /// The longest wait. Go: `MaxBackoff`.
    #[must_use]
    pub const fn max_backoff(&self) -> Duration {
        self.max_backoff
    }

    /// These options with `close_on_error` set.
    #[must_use]
    pub const fn with_close_on_error(mut self, close_on_error: bool) -> Self {
        self.close_on_error = close_on_error;
        self
    }

    /// These options with a limit on consecutive errors.
    #[must_use]
    pub const fn with_max_error_retries(mut self, max_error_retries: NonZeroU32) -> Self {
        self.max_error_retries = Some(max_error_retries);
        self
    }

    /// These options with the first wait set.
    ///
    /// # Errors
    ///
    /// [`ZeroBackoff`] when `initial_backoff` is zero.
    pub const fn with_initial_backoff(
        mut self,
        initial_backoff: Duration,
    ) -> Result<Self, ZeroBackoff> {
        if initial_backoff.is_zero() {
            return Err(ZeroBackoff);
        }
        self.initial_backoff = initial_backoff;
        Ok(self)
    }

    /// These options with the longest wait set.
    ///
    /// # Errors
    ///
    /// [`ZeroBackoff`] when `max_backoff` is zero.
    pub const fn with_max_backoff(mut self, max_backoff: Duration) -> Result<Self, ZeroBackoff> {
        if max_backoff.is_zero() {
            return Err(ZeroBackoff);
        }
        self.max_backoff = max_backoff;
        Ok(self)
    }

    /// The wait before passing on the `count`th consecutive error:
    /// `initial_backoff` doubled `count - 1` times, at most `max_backoff`.
    /// The doubling stops once the wait reaches `max_backoff`, so it
    /// cannot overflow.
    /// Go: the back-off of `StreamToChannelWithOptions`.
    pub(crate) fn backoff(&self, count: u32) -> Duration {
        let mut wait = self.initial_backoff;
        for _ in 1..count {
            if wait >= self.max_backoff {
                break;
            }
            wait = wait.saturating_mul(2);
        }
        wait.min(self.max_backoff)
    }
}

impl Default for BackoffOptions {
    fn default() -> Self {
        Self {
            close_on_error: false,
            max_error_retries: None,
            initial_backoff: Self::DEFAULT_INITIAL_BACKOFF,
            max_backoff: Self::DEFAULT_MAX_BACKOFF,
        }
    }
}

/// A back-off of zero, which [`BackoffOptions`] refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ZeroBackoff;

impl fmt::Display for ZeroBackoff {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a back-off must be longer than zero")
    }
}

impl std::error::Error for ZeroBackoff {}

impl StoreError for ZeroBackoff {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}
