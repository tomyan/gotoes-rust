//! Error bodies (`PROTOCOL.md` section 10): the one place a store's error
//! becomes a wire kind, and the response that carries a body.

use axum::response::{IntoResponse, Response};
use gotoes::{StoreError, StoreErrorKind};
use gotoes_protocol::{ErrorBody, ErrorKind, MAX_SEQUENCE, WireName};
use http::StatusCode;
use http::header::CONTENT_TYPE;

/// Where an error arose: an append of one event, or another request, whose
/// errors carry no `position`; or a batch, whose do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Request {
    /// `POST /v1/events`, or a request that appends nothing.
    Single,
    /// `POST /v1/events/batch`.
    Batch,
}

/// The error body for a store's error, by its kind. A kind section 10 has
/// no row for, and a kind whose extra fields the error does not give, is
/// `internal`: no value is made up. The message is the error's text.
pub(super) fn store_error_body<E: StoreError>(error: &E, request: Request) -> ErrorBody {
    let kind = wire_kind(error, request).unwrap_or(ErrorKind::Internal);
    ErrorBody::new(kind, error.to_string())
}

/// The wire kind of `error`, or `None` when it is `internal`.
fn wire_kind<E: StoreError>(error: &E, request: Request) -> Option<ErrorKind> {
    let batch = request == Request::Batch;
    let position = error.batch_position().filter(|_| batch);
    // On the batch route a duplicate without a sequence is a key repeated
    // inside the batch, Go's 0 (decision 48); on the single append it has
    // no such reading.
    let sequence = || match error.existing_seq() {
        Some(seq) => Some(seq.get()),
        None => batch.then_some(0),
    };
    Some(match error.kind() {
        StoreErrorKind::EventAlreadyExists => ErrorKind::EventAlreadyExists {
            sequence: sequence()?,
            position,
        },
        StoreErrorKind::IdempotencyConflict => ErrorKind::IdempotencyConflict {
            sequence: sequence()?,
            reason: WireName::from(error.conflict_reason()?),
            position,
        },
        StoreErrorKind::InvalidSeqRef => ErrorKind::InvalidSeqRef {
            position: if batch { position? } else { 0 },
        },
        StoreErrorKind::ReservedKey => ErrorKind::ReservedKey,
        StoreErrorKind::StoreReadOnly => ErrorKind::StoreReadOnly,
        StoreErrorKind::PrimaryUnavailable => ErrorKind::PrimaryUnavailable,
        StoreErrorKind::StoreNotStarted => ErrorKind::StoreNotStarted,
        StoreErrorKind::StoreClosed => ErrorKind::StoreClosed,
        _ => return None,
    })
}

/// The `internal` body for a sequence the protocol does not let a server
/// issue: one above [`MAX_SEQUENCE`] (`PROTOCOL.md` section 2).
pub(super) fn sequence_too_large(seq: gotoes::Seq) -> ErrorBody {
    ErrorBody::new(
        ErrorKind::Internal,
        format!("the store issued sequence {seq}, above the protocol's highest, {MAX_SEQUENCE}"),
    )
}

/// Whether `seq` may be sent: 1 to [`MAX_SEQUENCE`].
pub(super) fn may_issue(seq: gotoes::Seq) -> bool {
    seq.get() <= MAX_SEQUENCE
}

/// The response that carries `body`, with the status of its kind.
pub(super) fn error_response(body: &ErrorBody) -> Response {
    json_response(body.kind.status(), body)
}

/// A JSON response of `status`, or `internal` when `value` cannot be
/// written.
pub(super) fn json_response<T: serde::Serialize>(status: StatusCode, value: &T) -> Response {
    match serde_json::to_vec(value) {
        Ok(json) => (status, [(CONTENT_TYPE, "application/json")], json).into_response(),
        Err(error) => {
            let body = ErrorBody::new(
                ErrorKind::Internal,
                format!("the response could not be written: {error}"),
            );
            let json = serde_json::to_vec(&body).unwrap_or_default();
            let status = StatusCode::INTERNAL_SERVER_ERROR;
            (status, [(CONTENT_TYPE, "application/json")], json).into_response()
        }
    }
}

/// The answer to a path, or a method on a path, the server does not know:
/// 404 `not_found`. Section 10 has no kind for a method.
pub(crate) async fn not_found() -> Response {
    error_response(&ErrorBody::new(
        ErrorKind::NotFound,
        "the server has no route for this method and path",
    ))
}
