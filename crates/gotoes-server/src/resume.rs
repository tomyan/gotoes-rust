//! The query options one stream connection uses: the configured options, or
//! a resume after the sequence the client names in `Last-Event-ID`.

use std::fmt;

use gotoes::QueryOptions;

#[cfg(test)]
mod tests;

/// The HTTP status 400 Bad Request.
const BAD_REQUEST: u16 = 400;

/// An HTTP status and message to answer a request with, written before any
/// stream headers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestRefusal {
    /// The HTTP status code.
    pub status: u16,
    /// The text of the response.
    pub message: String,
}

impl fmt::Display for RequestRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for RequestRefusal {}

/// The query options for one connection: `configured` with `stream` set,
/// and with a resume in place of every start selector when the request
/// carries a `Last-Event-ID` header.
///
/// `last_event_id` is the header's value, or `None` when the request has no
/// such header. An empty value is treated as no header, as Go does. A value
/// is a sequence when it is decimal digits with at most one sign before
/// them, and is not negative and not above the largest `i64`.
///
/// The result is not validated again. `stream` is not a start selector and
/// [`resume_after`] leaves `since_sequence` as the only one.
///
/// # Errors
///
/// A value that is not a sequence is refused with status 400 and the
/// message `invalid Last-Event-ID`.
pub fn stream_options(
    configured: &QueryOptions,
    last_event_id: Option<&str>,
) -> Result<QueryOptions, RequestRefusal> {
    let options = QueryOptions {
        stream: true,
        ..configured.clone()
    };
    let Some(last_event_id) = last_event_id.filter(|value| !value.is_empty()) else {
        return Ok(options);
    };
    match last_event_id.parse::<i64>() {
        Ok(sequence) if sequence >= 0 => Ok(resume_after(options, sequence)),
        _ => Err(RequestRefusal {
            status: BAD_REQUEST,
            message: "invalid Last-Event-ID".to_owned(),
        }),
    }
}

/// Replaces every start selector, and `latest_n`, with `since_sequence` set
/// to `sequence`. `to_sequence` and the options that are not start
/// selectors are kept.
#[must_use]
pub fn resume_after(mut options: QueryOptions, sequence: i64) -> QueryOptions {
    options.since_sequence = Some(sequence);
    options.from_now = false;
    options.from_time = None;
    options.from_interval = None;
    options.from_latest_schema_type = None;
    options.latest_n = None;
    options
}
