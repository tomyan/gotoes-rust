//! The server's limits on a request, from `PROTOCOL.md` section 11.

use std::num::NonZeroUsize;

use crate::NonZeroDuration;

#[cfg(test)]
mod tests;

/// The limits of `PROTOCOL.md` section 11 on what one request may ask of
/// the server. [`RequestLimits::default`] holds the section's values.
///
/// Nothing enforces them yet; the handler slices are to read them. Under
/// the section, a body over `max_body_bytes` is to be answered with 413
/// and kind `body_too_large`, a batch of more than `max_batch_events` with
/// 400 and kind `invalid_request`, and a wait's time limit lowered to
/// `max_wait_timeout` (passed to `gotoes_protocol::wait_timeout`). The
/// filter limits of the section are `gotoes_authorise`'s
/// `ReadGrant::MAX_BRANCHES` and `ReadGrant::MAX_SELECTOR_VALUES`.
///
/// # Examples
///
/// ```
/// use std::num::NonZeroUsize;
///
/// use gotoes_server::RequestLimits;
///
/// // A carrier sends its quotes in batches of at most 50.
/// let fifty = NonZeroUsize::new(50).ok_or("50 is not zero")?;
/// let limits = RequestLimits::default().with_max_batch_events(fifty);
/// assert_eq!(limits.max_batch_events.get(), 50);
/// assert_eq!(limits.max_body_bytes, RequestLimits::DEFAULT_MAX_BODY_BYTES);
/// # Ok::<(), &str>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct RequestLimits {
    /// The largest request body, in bytes.
    pub max_body_bytes: NonZeroUsize,
    /// The most events in one batch.
    pub max_batch_events: NonZeroUsize,
    /// The highest time limit of a wait.
    pub max_wait_timeout: NonZeroDuration,
}

impl RequestLimits {
    /// The largest request body by default: 16 MiB.
    pub const DEFAULT_MAX_BODY_BYTES: NonZeroUsize = NonZeroUsize::new(16 * 1024 * 1024).unwrap();

    /// The most events in one batch by default: 1000.
    pub const DEFAULT_MAX_BATCH_EVENTS: NonZeroUsize = NonZeroUsize::new(1_000).unwrap();

    /// The highest time limit of a wait by default: 60 seconds.
    pub const DEFAULT_MAX_WAIT_TIMEOUT: NonZeroDuration = NonZeroDuration::from_secs(60);

    /// The limits with `limit` as the largest request body, in bytes.
    #[must_use]
    pub const fn with_max_body_bytes(mut self, limit: NonZeroUsize) -> Self {
        self.max_body_bytes = limit;
        self
    }

    /// The limits with `limit` as the most events in one batch.
    #[must_use]
    pub const fn with_max_batch_events(mut self, limit: NonZeroUsize) -> Self {
        self.max_batch_events = limit;
        self
    }

    /// The limits with `limit` as the highest time limit of a wait.
    #[must_use]
    pub const fn with_max_wait_timeout(mut self, limit: NonZeroDuration) -> Self {
        self.max_wait_timeout = limit;
        self
    }
}

impl Default for RequestLimits {
    /// The three `DEFAULT_` limits.
    fn default() -> Self {
        Self {
            max_body_bytes: Self::DEFAULT_MAX_BODY_BYTES,
            max_batch_events: Self::DEFAULT_MAX_BATCH_EVENTS,
            max_wait_timeout: Self::DEFAULT_MAX_WAIT_TIMEOUT,
        }
    }
}
