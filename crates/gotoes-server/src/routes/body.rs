//! Reading a request body: up to the server's limit, then as JSON.

use axum::body::Body;
use gotoes_protocol::{ErrorBody, ErrorKind};
use http_body_util::{BodyExt, LengthLimitError, Limited};
use serde::de::DeserializeOwned;

/// The body decoded as `T`: refused with `body_too_large` when it is longer
/// than `max_bytes`, and with `invalid_request` when it cannot be read or
/// is not a `T`, with the decoder's text.
pub(super) async fn read_json<T: DeserializeOwned>(
    body: Body,
    max_bytes: usize,
) -> Result<T, ErrorBody> {
    let bytes = match Limited::new(body, max_bytes).collect().await {
        Ok(collected) => collected.to_bytes(),
        Err(error) if error.downcast_ref::<LengthLimitError>().is_some() => {
            return Err(ErrorBody::new(
                ErrorKind::BodyTooLarge,
                format!("the request body is longer than {max_bytes} bytes"),
            ));
        }
        Err(error) => {
            return Err(ErrorBody::new(
                ErrorKind::InvalidRequest,
                format!("the request body could not be read: {error}"),
            ));
        }
    };
    serde_json::from_slice(&bytes)
        .map_err(|error| ErrorBody::new(ErrorKind::InvalidRequest, error.to_string()))
}
