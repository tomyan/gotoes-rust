//! Where a stream connection resumes: after the sequence the client names
//! in `Last-Event-ID`, read as Go's `sse.streamOptions` reads it.

use gotoes::{ParseSeqError, Seq, Start};
use http::HeaderValue;

use crate::request_error::StreamRequestError;

#[cfg(test)]
mod tests;

/// The start a `Last-Event-ID` value names, or `None` when there is no
/// value. An empty value is treated as no header, as Go's `Header.Get`
/// makes it. A value is read by [`Seq::from_str`](std::str::FromStr),
/// which reads decimal digits with at most one sign before them, as Go's
/// `strconv.ParseInt(value, 10, 64)` does; a value of 0, which Go reads as
/// a resume from the beginning, gives [`Start::Beginning`].
///
/// # Errors
///
/// [`StreamRequestError::LastEventIdNotText`] for a value that
/// `HeaderValue::to_str` refuses, and
/// [`StreamRequestError::InvalidLastEventId`] for one that is not a
/// sequence and not 0.
pub(crate) fn resume_start(
    last_event_id: Option<&HeaderValue>,
) -> Result<Option<Start>, StreamRequestError> {
    let Some(value) = last_event_id.filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let text = value
        .to_str()
        .map_err(|_| StreamRequestError::LastEventIdNotText)?;
    match text.parse::<Seq>() {
        Ok(seq) => Ok(Some(Start::AfterSeq(seq))),
        Err(ParseSeqError::OutOfRange(below_one)) if below_one.value() == 0 => {
            Ok(Some(Start::Beginning))
        }
        Err(reason) => Err(StreamRequestError::InvalidLastEventId(reason)),
    }
}
