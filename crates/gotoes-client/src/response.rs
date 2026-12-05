//! Reading a response: the route's success status and body, or the error
//! it stands for (`PROTOCOL.md` sections 2 and 10).

use gotoes_protocol::ErrorBody;
use http::StatusCode;
use serde::de::DeserializeOwned;

use crate::exchange::Answer;
use crate::{Error, Refusal, ResponseError};

/// The error a response of status 400 or above stands for: a
/// [`Refusal`] when its body is an error body of the protocol, a
/// [`ResponseError`] holding the body as text otherwise.
pub(crate) fn refusal(route: &str, answer: &Answer) -> Error {
    match ErrorBody::decode(answer.status, &answer.body) {
        Ok(body) => Refusal::new(answer.status, body).into(),
        Err(error) => ResponseError::new(
            route,
            answer.status,
            format!(
                "{error}; the body was {:?}",
                String::from_utf8_lossy(&answer.body)
            ),
            answer.body.clone(),
        )
        .into(),
    }
}

/// The refusal an error body sent in a stream stands for, with the status
/// of the response that carried it, 200.
pub(crate) fn in_stream_error(body: &[u8]) -> Option<Error> {
    let body = ErrorBody::decode(StatusCode::OK, body).ok()?;
    Some(Refusal::new(StatusCode::OK, body).into())
}

/// Checks that `answer` has the status `success`, the one the route
/// answers with when it succeeds.
///
/// # Errors
///
/// For a status of 400 or above, the error [`refusal`] reads; for any
/// other status, a [`ResponseError`].
pub(crate) fn expect_status(
    route: &str,
    answer: &Answer,
    success: StatusCode,
) -> Result<(), Error> {
    if answer.status == success {
        Ok(())
    } else if answer.status.as_u16() >= 400 {
        Err(refusal(route, answer))
    } else {
        Err(unexpected_status(route, answer, &[success]))
    }
}

/// The error for a status below 400 that the route does not answer with.
pub(crate) fn unexpected_status(route: &str, answer: &Answer, expected: &[StatusCode]) -> Error {
    let expected: Vec<String> = expected.iter().map(StatusCode::to_string).collect();
    ResponseError::new(
        route,
        answer.status,
        format!("the route answers with {}", expected.join(" or ")),
        answer.body.clone(),
    )
    .into()
}

/// The success body of `answer`, decoded as `T`, whose decoder reads a
/// response as `PROTOCOL.md` section 2 says.
///
/// # Errors
///
/// A [`ResponseError`] when the body is not of the shape `T` decodes.
pub(crate) fn decode<T: DeserializeOwned>(route: &str, answer: &Answer) -> Result<T, Error> {
    serde_json::from_slice(&answer.body).map_err(|error| {
        ResponseError::new(route, answer.status, error.to_string(), answer.body.clone()).into()
    })
}

/// The error for a body of `answer` that is not what the route answers
/// with, for the reason `problem`.
pub(crate) fn malformed(route: &str, answer: &Answer, problem: impl Into<String>) -> Error {
    ResponseError::new(route, answer.status, problem, answer.body.clone()).into()
}
