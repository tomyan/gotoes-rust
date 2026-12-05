//! A request the server refused with an error body of the protocol
//! (`PROTOCOL.md` section 10), and the Go error each kind stands for.

use std::fmt;

use gotoes::{Seq, StoreError, StoreErrorKind};
use gotoes_protocol::{ErrorBody, ErrorKind};
use http::StatusCode;

/// A response of status 400 or above whose body is an error body of the
/// protocol: the status, and the kind and message the server wrote.
///
/// The kind decides which Go error it stands for, not the status
/// (`PROTOCOL.md` section 10, W10). The data a Go error carries (a
/// sequence, a reason, a position) is in the body's
/// [`ErrorKind`].
///
/// # Examples
///
/// A carrier's quote appended twice with other content: the stored
/// sequence through [`StoreError::existing_seq`], and the reason from the
/// body.
///
/// ```
/// use gotoes::{Seq, StoreError};
/// use gotoes_client::Error;
/// use gotoes_protocol::ErrorKind;
///
/// fn conflict(error: &Error) -> Option<(Seq, String)> {
///     let Error::Refused(refusal) = error else {
///         return None;
///     };
///     match &refusal.body().kind {
///         ErrorKind::IdempotencyConflict { reason, .. } => {
///             Some((refusal.existing_seq()?, reason.to_string()))
///         }
///         _ => None,
///     }
/// }
/// # let _ = conflict;
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    status: StatusCode,
    body: ErrorBody,
}

impl Refusal {
    pub(crate) const fn new(status: StatusCode, body: ErrorBody) -> Self {
        Self { status, body }
    }

    /// The response's status.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        self.status
    }

    /// The error body: its kind, with the kind's fields, and its message.
    #[must_use]
    pub const fn body(&self) -> &ErrorBody {
        &self.body
    }

    /// The error body, taken out.
    #[must_use]
    pub fn into_body(self) -> ErrorBody {
        self.body
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the server refused the request with status {}, kind {}: {}",
            self.status, self.body.kind, self.body.message
        )
    }
}

impl std::error::Error for Refusal {}

impl StoreError for Refusal {
    /// The kind of Go error the body's kind stands for: the twelve kinds
    /// whose Go error `PROTOCOL.md` section 10 names and
    /// [`StoreErrorKind`] has, and [`StoreErrorKind::Other`] for every
    /// other kind, an unknown one among them.
    fn kind(&self) -> StoreErrorKind {
        store_error_kind(&self.body.kind)
    }

    /// The `sequence` of an `event_already_exists` or
    /// `idempotency_conflict` body, when it is a sequence (1 or above):
    /// `None` for the 0 a batch sends for a key repeated inside it, and
    /// for every other kind.
    fn existing_seq(&self) -> Option<Seq> {
        match self.body.kind {
            ErrorKind::EventAlreadyExists { sequence, .. }
            | ErrorKind::IdempotencyConflict { sequence, .. } => Seq::try_from(sequence).ok(),
            _ => None,
        }
    }
}

/// The [`StoreErrorKind`] of an error body's kind.
fn store_error_kind(kind: &ErrorKind) -> StoreErrorKind {
    match kind {
        ErrorKind::EventAlreadyExists { .. } => StoreErrorKind::EventAlreadyExists,
        ErrorKind::IdempotencyConflict { .. } => StoreErrorKind::IdempotencyConflict,
        ErrorKind::EventNotFound { .. } => StoreErrorKind::EventNotFound,
        ErrorKind::SequenceNotCommitted { .. } => StoreErrorKind::SequenceNotCommitted,
        ErrorKind::NotSupported { .. } => StoreErrorKind::NotSupported,
        ErrorKind::StoreReadOnly => StoreErrorKind::StoreReadOnly,
        ErrorKind::PrimaryUnavailable => StoreErrorKind::PrimaryUnavailable,
        ErrorKind::ReplicaBehind { .. } => StoreErrorKind::ReplicaBehind,
        ErrorKind::StoreNotStarted => StoreErrorKind::StoreNotStarted,
        ErrorKind::StoreClosed => StoreErrorKind::StoreClosed,
        ErrorKind::ReservedKey => StoreErrorKind::ReservedKey,
        ErrorKind::InvalidSeqRef { .. } => StoreErrorKind::InvalidSeqRef,
        _ => StoreErrorKind::Other,
    }
}
