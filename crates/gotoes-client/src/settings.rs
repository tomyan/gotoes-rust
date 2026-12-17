//! The client's deadlines (one attempt's, the retries', and the wait it
//! asks of `GET /v1/events/wait/{seq}`) and the longest response body it
//! reads.

use std::time::Duration;

/// The deadlines a [`Client`](crate::Client) works to, and the longest
/// response body it reads.
///
/// Zero has its literal meaning in each field: an attempt with no time
/// to complete, no attempt after the first, a wait that only checks, no
/// body.
///
/// `#[non_exhaustive]`: made with [`Default`] and the `with_*` methods.
///
/// # Examples
///
/// A quote service that waits up to 2 s for its appended quotes:
///
/// ```
/// use std::time::Duration;
///
/// use gotoes_client::Settings;
///
/// let settings = Settings::default().with_wait_timeout(Duration::from_secs(2));
/// assert_eq!(settings.wait_timeout, Duration::from_secs(2));
/// assert_eq!(settings.request_timeout, Settings::DEFAULT_REQUEST_TIMEOUT);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Settings {
    /// The deadline of one attempt, from sending the request to reading
    /// the whole response. An attempt of
    /// [`wait_for_sequence`](gotoes::EventStore::wait_for_sequence) has this
    /// plus [`wait_timeout`](Self::wait_timeout). For a query, whose
    /// response is read as it arrives, it is the deadline up to the
    /// response's status and headers, and then the longest wait for each
    /// piece of a historical response's body.
    pub request_timeout: Duration,
    /// No attempt starts once this has passed since the first attempt of
    /// a call started. It bounds the opening of a live stream, not its
    /// reconnects (section 7). Once a historical query's response has
    /// opened, it is counted from the first interruption (no response, a
    /// 5xx, a response cut off) since then or since the last event
    /// yielded, and starts again once an event is yielded (founder
    /// decision 87).
    pub retry_deadline: Duration,
    /// The wait that
    /// [`wait_for_sequence`](gotoes::EventStore::wait_for_sequence)
    /// asks of the server, sent as `timeout_ms` in whole milliseconds. A
    /// server caps it (`PROTOCOL.md` section 9). A fraction of a
    /// millisecond is dropped.
    pub wait_timeout: Duration,
    /// A response body longer than this, in bytes, is not read: it is an
    /// [`Error::Response`](crate::Error::Response). For a query, whose body
    /// has no bound, it bounds each line of a historical response and each
    /// frame of a live stream.
    pub max_response_bytes: usize,
}

impl Settings {
    /// 30 s: chosen, not measured (`TIDY.md`, "2026-12-05, slice K1").
    pub const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

    /// 10 s: chosen, not measured (`TIDY.md`, "2026-12-05, slice K1").
    pub const DEFAULT_RETRY_DEADLINE: Duration = Duration::from_secs(10);

    /// 32 MiB: chosen, twice the Rust server's request body limit of
    /// `PROTOCOL.md` section 11, so that an event that server accepted is
    /// read back (`TIDY.md`, "2026-12-05, slice K1").
    pub const DEFAULT_MAX_RESPONSE_BYTES: usize = 32 * 1024 * 1024;

    /// These settings with `request_timeout` set.
    #[must_use]
    pub const fn with_request_timeout(mut self, request_timeout: Duration) -> Self {
        self.request_timeout = request_timeout;
        self
    }

    /// These settings with `retry_deadline` set.
    #[must_use]
    pub const fn with_retry_deadline(mut self, retry_deadline: Duration) -> Self {
        self.retry_deadline = retry_deadline;
        self
    }

    /// These settings with `wait_timeout` set.
    #[must_use]
    pub const fn with_wait_timeout(mut self, wait_timeout: Duration) -> Self {
        self.wait_timeout = wait_timeout;
        self
    }

    /// These settings with `max_response_bytes` set.
    #[must_use]
    pub const fn with_max_response_bytes(mut self, max_response_bytes: usize) -> Self {
        self.max_response_bytes = max_response_bytes;
        self
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            request_timeout: Self::DEFAULT_REQUEST_TIMEOUT,
            retry_deadline: Self::DEFAULT_RETRY_DEADLINE,
            wait_timeout: gotoes_protocol::DEFAULT_WAIT_TIMEOUT,
            max_response_bytes: Self::DEFAULT_MAX_RESPONSE_BYTES,
        }
    }
}
