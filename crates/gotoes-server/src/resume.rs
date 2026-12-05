//! The query options one stream connection uses: the configured options as
//! a live query, resumed after the sequence the client names in
//! `Last-Event-ID`.

use gotoes::{Delivery, ParseSeqError, QueryOptions, Seq, Start};
use http::HeaderValue;

use crate::StreamRequestError;

#[cfg(test)]
mod tests;

/// The query options for one connection: `configured` as a live query
/// (its delivery is [`Delivery::Live`]), with the start replaced by
/// [`Start::AfterSeq`] when the request names a sequence in its
/// `Last-Event-ID` header. Every other option is kept.
///
/// `last_event_id` is the header's value, or `None` when the request has
/// no such header. An empty value is treated as no header, as Go does. A
/// value that `HeaderValue::to_str` refuses, one holding a byte that is
/// neither visible ASCII nor a tab, is refused. A value is read by [`Seq::from_str`](std::str::FromStr), which reads
/// decimal digits with at most one sign before them; a value of 0, which
/// Go reads as a resume from the beginning, gives [`Start::Beginning`].
///
/// A configured [`Delivery::Historical`] read that sets `from_primary` or
/// `at_least` is refused, as Go's stores refuse it on a live query; one
/// that sets neither, which is the default, becomes live. The header is
/// read first, as in Go. The result is not checked again.
///
/// # Errors
///
/// [`StreamRequestError::LastEventIdNotText`] for a value that
/// `HeaderValue::to_str` refuses, and [`StreamRequestError::InvalidLastEventId`] for one
/// that is not a sequence and not 0. [`StreamRequestError::FromPrimaryOnLiveQuery`] for a
/// configured read from the primary, and otherwise
/// [`StreamRequestError::AtLeastSequenceOnLiveQuery`] for a configured read
/// that waits for a sequence.
///
/// # Examples
///
/// ```
/// use gotoes::{Delivery, QueryOptions, Seq, Start};
/// use gotoes_server::stream_options;
///
/// // A client reconnects to a stream of carriers' quotes after quote 41.
/// let configured = QueryOptions::default().with_start(Start::Now);
/// let header = http::HeaderValue::from_static("41");
/// let options = stream_options(&configured, Some(&header))?;
/// assert_eq!(options.start, Start::AfterSeq(Seq::try_from(41)?));
/// assert_eq!(options.delivery, Delivery::Live);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn stream_options(
    configured: &QueryOptions,
    last_event_id: Option<&HeaderValue>,
) -> Result<QueryOptions, StreamRequestError> {
    let start = resume_start(last_event_id)?;
    if let Delivery::Historical(read) = &configured.delivery {
        if read.from_primary {
            return Err(StreamRequestError::FromPrimaryOnLiveQuery);
        }
        if read.at_least.is_some() {
            return Err(StreamRequestError::AtLeastSequenceOnLiveQuery);
        }
    }
    let options = configured.clone().with_delivery(Delivery::Live);
    Ok(match start {
        Some(start) => options.with_start(start),
        None => options,
    })
}

/// The start a `Last-Event-ID` value names, or `None` when there is no
/// value.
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
