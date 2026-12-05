//! A length of time above zero, the type of the server's time limits.

use std::fmt;
use std::time::Duration;

#[cfg(test)]
mod tests;

/// A [`Duration`] that is not zero, as [`std::num::NonZeroU64`] is a `u64`
/// that is not zero. The server's time limits have this type, so a limit
/// of zero cannot be written.
///
/// Go's settings read a limit of zero as "use the default". Code that
/// reads settings from outside the program, such as a configuration file,
/// keeps that reading with [`NonZeroDuration::new`] and `unwrap_or`.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// use gotoes_server::{NonZeroDuration, StreamSettings};
///
/// // How long a carrier's quote stream may wait on one write.
/// let write_timeout = NonZeroDuration::try_from(Duration::from_secs(10))?;
/// assert_eq!(write_timeout.get(), Duration::from_secs(10));
/// assert!(NonZeroDuration::try_from(Duration::ZERO).is_err());
///
/// // A configuration file that gives 0 asks for the default.
/// let read = Duration::ZERO;
/// let chosen = NonZeroDuration::new(read).unwrap_or(StreamSettings::DEFAULT_WRITE_TIMEOUT);
/// assert_eq!(chosen.get(), Duration::from_secs(15));
/// # Ok::<(), gotoes_server::ZeroDurationError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NonZeroDuration(Duration);

impl NonZeroDuration {
    /// `duration`, or `None` when it is zero.
    #[must_use]
    pub const fn new(duration: Duration) -> Option<Self> {
        if duration.is_zero() {
            None
        } else {
            Some(Self(duration))
        }
    }

    /// The length of time, which is not zero.
    #[must_use]
    pub const fn get(self) -> Duration {
        self.0
    }

    /// `seconds` seconds, for the defaults; `seconds` is not zero.
    pub(crate) const fn from_secs(seconds: u64) -> Self {
        Self(Duration::from_secs(seconds))
    }
}

impl TryFrom<Duration> for NonZeroDuration {
    type Error = ZeroDurationError;

    fn try_from(duration: Duration) -> Result<Self, Self::Error> {
        Self::new(duration).ok_or(ZeroDurationError)
    }
}

impl From<NonZeroDuration> for Duration {
    fn from(duration: NonZeroDuration) -> Self {
        duration.get()
    }
}

/// The refusal of a zero [`Duration`] where a [`NonZeroDuration`] is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ZeroDurationError;

impl fmt::Display for ZeroDurationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("duration must be greater than zero")
    }
}

impl std::error::Error for ZeroDurationError {}
