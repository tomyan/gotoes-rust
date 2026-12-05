//! Reading a streamed response body a piece at a time, with a deadline for
//! each piece.

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http::Response;
use http::header::CONTENT_TYPE;
use http_body_util::BodyExt;
use hyper::body::{Frame, Incoming};

use crate::TransportError;
use crate::transport_error::Failure;

/// What [`Body::next`] read.
#[derive(Debug)]
pub(crate) enum Chunk {
    /// The next piece of the body.
    Data(Bytes),
    /// The end of the body.
    End,
}

/// A response body read as it arrives.
#[derive(Debug)]
pub(crate) struct Body {
    incoming: Incoming,
    route: String,
    /// The longest wait for the next piece.
    quiet: Duration,
}

impl Body {
    /// The body of `response` to the request `route`, waiting at most
    /// `quiet` for each piece.
    pub(crate) fn new(response: Response<Incoming>, route: &str, quiet: Duration) -> Self {
        Self {
            incoming: response.into_body(),
            route: route.to_owned(),
            quiet,
        }
    }

    /// The next piece of the body, or [`Chunk::End`] once it has ended.
    ///
    /// # Errors
    ///
    /// A [`TransportError`] when the connection broke, or when nothing
    /// arrived within the wait.
    pub(crate) async fn next(&mut self) -> Result<Chunk, TransportError> {
        loop {
            let frame = tokio::time::timeout(self.quiet, self.incoming.frame())
                .await
                .map_err(|_| self.failed(Failure::TimedOut(self.quiet)))?;
            match frame.map(|frame| frame.map(Frame::into_data)) {
                None => return Ok(Chunk::End),
                Some(Err(error)) => return Err(self.failed(Failure::Exchange(Arc::new(error)))),
                Some(Ok(Ok(data))) => return Ok(Chunk::Data(data)),
                // A frame of trailers, which holds no data.
                Some(Ok(Err(_))) => {}
            }
        }
    }

    fn failed(&self, failure: Failure) -> TransportError {
        TransportError::new(&self.route, failure)
    }
}

/// Whether the media type of the `Content-Type` of `response`, its
/// parameters left out, is `expected`, letter case ignored.
pub(crate) fn media_type_is(response: &Response<Incoming>, expected: &str) -> bool {
    response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|media_type| media_type.trim().eq_ignore_ascii_case(expected))
}
