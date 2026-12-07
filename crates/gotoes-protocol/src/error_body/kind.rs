//! The table of error kinds (`PROTOCOL.md` section 10): each kind's name on
//! the wire, its status and its extra fields as they are written. Reading
//! a kind from a decoded body is in `read`.

use std::fmt;

use gotoes::IdempotencyConflictReason;
use http::StatusCode;
use serde_json::Value;

use crate::wire_name::WireName;

mod read;

/// The kind of an error, with the extra fields the kind carries.
///
/// `#[non_exhaustive]`: the table of section 10 grows when Go adds an
/// error.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// `invalid_request`: the request does not have the stated shape.
    InvalidRequest,
    /// `invalid_query_options`: the query options are refused.
    InvalidQueryOptions,
    /// `invalid_seq_ref`: a sequence reference of a batch is refused.
    InvalidSeqRef {
        /// The zero-based position in the batch of the event.
        position: usize,
    },
    /// `reserved_key`: the event's key is one the store reserves.
    ReservedKey,
    /// `unauthenticated`: the caller cannot be identified.
    Unauthenticated,
    /// `forbidden`: the grant does not cover the request.
    Forbidden,
    /// `not_found`: the server does not know the path.
    NotFound,
    /// `event_not_found`: no visible event has the sequence.
    EventNotFound {
        /// The sequence asked for.
        sequence: i64,
    },
    /// `wait_timeout`: the wait's time limit passed first.
    WaitTimeout,
    /// `idempotency_conflict`: the key holds an event with other content.
    IdempotencyConflict {
        /// The stored event's sequence.
        sequence: i64,
        /// How the content differs: one of Go's two reasons, or any other
        /// text sent, which a client must not refuse.
        reason: WireName<IdempotencyConflictReason>,
        /// In a batch, the zero-based position of the event; `None` for
        /// an append of one event.
        position: Option<usize>,
    },
    /// `event_already_exists`: the key already holds an event with the
    /// same schema type and data.
    EventAlreadyExists {
        /// The stored event's sequence; in a batch, 0 when the key is
        /// repeated inside the batch and nothing is stored under it.
        sequence: i64,
        /// In a batch, the zero-based position of the event; `None` for an
        /// append of one event.
        position: Option<usize>,
    },
    /// `body_too_large`: the request body is over the server's limit.
    BodyTooLarge,
    /// `sequence_not_committed`: the read asked for a sequence the store
    /// has not assigned.
    SequenceNotCommitted {
        /// The sequence the read asked for.
        wanted: i64,
        /// The highest sequence the store had assigned.
        highest: i64,
    },
    /// `not_supported`: the store does not support the operation.
    NotSupported {
        /// The operation's name.
        operation: String,
    },
    /// `store_read_only`: the store is declared read-only.
    StoreReadOnly,
    /// `primary_unavailable`: the read needs a primary and the store has
    /// none it can use.
    PrimaryUnavailable,
    /// `replica_behind`: the replica had not reached the sequence the read
    /// asked for.
    ReplicaBehind {
        /// The replica's name.
        endpoint: String,
        /// The sequence the read asked for.
        wanted: i64,
        /// The sequence the replica had reached.
        reached: i64,
    },
    /// `store_not_started`: the store has not been started.
    StoreNotStarted,
    /// `store_closed`: the store has been closed.
    StoreClosed,
    /// `internal`: any other failure of the store.
    Internal,
    /// A kind this crate does not know. No typed error is guessed from the
    /// status.
    Unknown {
        /// The response's status.
        status: StatusCode,
        /// The kind, as the text sent.
        kind: String,
    },
}

impl ErrorKind {
    /// The kind's name on the wire.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::InvalidQueryOptions => "invalid_query_options",
            Self::InvalidSeqRef { .. } => "invalid_seq_ref",
            Self::ReservedKey => "reserved_key",
            Self::Unauthenticated => "unauthenticated",
            Self::Forbidden => "forbidden",
            Self::NotFound => "not_found",
            Self::EventNotFound { .. } => "event_not_found",
            Self::WaitTimeout => "wait_timeout",
            Self::IdempotencyConflict { .. } => "idempotency_conflict",
            Self::EventAlreadyExists { .. } => "event_already_exists",
            Self::SequenceNotCommitted { .. } => "sequence_not_committed",
            Self::BodyTooLarge => "body_too_large",
            Self::NotSupported { .. } => "not_supported",
            Self::StoreReadOnly => "store_read_only",
            Self::PrimaryUnavailable => "primary_unavailable",
            Self::ReplicaBehind { .. } => "replica_behind",
            Self::StoreNotStarted => "store_not_started",
            Self::StoreClosed => "store_closed",
            Self::Internal => "internal",
            Self::Unknown { kind, .. } => kind,
        }
    }

    /// The kind of `gotoes` error the kind stands for: one of the twelve
    /// whose Go error section 10 names, `wait_timeout` as
    /// [`StoreErrorKind::WaitTimeout`](gotoes::StoreErrorKind::WaitTimeout)
    /// (founder decision 55), and
    /// [`StoreErrorKind::Other`](gotoes::StoreErrorKind::Other) for every
    /// other kind, a kind this crate does not know included. A server's
    /// error body of a store's error has the store error's kind here, and a
    /// client's error of an error body is of this kind.
    #[must_use]
    pub fn store_error_kind(&self) -> gotoes::StoreErrorKind {
        use gotoes::StoreErrorKind as Kind;
        match self {
            Self::EventAlreadyExists { .. } => Kind::EventAlreadyExists,
            Self::IdempotencyConflict { .. } => Kind::IdempotencyConflict,
            Self::EventNotFound { .. } => Kind::EventNotFound,
            Self::SequenceNotCommitted { .. } => Kind::SequenceNotCommitted,
            Self::NotSupported { .. } => Kind::NotSupported,
            Self::StoreReadOnly => Kind::StoreReadOnly,
            Self::PrimaryUnavailable => Kind::PrimaryUnavailable,
            Self::ReplicaBehind { .. } => Kind::ReplicaBehind,
            Self::StoreNotStarted => Kind::StoreNotStarted,
            Self::StoreClosed => Kind::StoreClosed,
            Self::ReservedKey => Kind::ReservedKey,
            Self::InvalidSeqRef { .. } => Kind::InvalidSeqRef,
            Self::WaitTimeout => Kind::WaitTimeout,
            _ => Kind::Other,
        }
    }

    /// The status the table of section 10 gives the kind; for
    /// [`ErrorKind::Unknown`], the status the response had.
    #[must_use]
    pub fn status(&self) -> StatusCode {
        match self {
            Self::InvalidRequest
            | Self::InvalidQueryOptions
            | Self::InvalidSeqRef { .. }
            | Self::ReservedKey => StatusCode::BAD_REQUEST,
            Self::Unauthenticated => StatusCode::UNAUTHORIZED,
            Self::Forbidden => StatusCode::FORBIDDEN,
            Self::NotFound | Self::EventNotFound { .. } => StatusCode::NOT_FOUND,
            Self::WaitTimeout => StatusCode::REQUEST_TIMEOUT,
            Self::BodyTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Self::IdempotencyConflict { .. }
            | Self::EventAlreadyExists { .. }
            | Self::SequenceNotCommitted { .. } => StatusCode::CONFLICT,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
            Self::NotSupported { .. } => StatusCode::NOT_IMPLEMENTED,
            Self::StoreReadOnly
            | Self::PrimaryUnavailable
            | Self::ReplicaBehind { .. }
            | Self::StoreNotStarted
            | Self::StoreClosed => StatusCode::SERVICE_UNAVAILABLE,
            Self::Unknown { status, .. } => *status,
        }
    }

    /// The kind's extra fields, as they are written beside `kind` and
    /// `message`.
    pub(crate) fn extra_fields(&self) -> Vec<(&'static str, Value)> {
        match self {
            Self::InvalidSeqRef { position } => vec![("position", Value::from(*position))],
            Self::EventNotFound { sequence } => vec![("sequence", Value::from(*sequence))],
            Self::IdempotencyConflict {
                sequence,
                reason,
                position,
            } => with_position(
                vec![
                    ("sequence", Value::from(*sequence)),
                    ("reason", Value::from(reason.to_string())),
                ],
                *position,
            ),
            Self::EventAlreadyExists { sequence, position } => {
                with_position(vec![("sequence", Value::from(*sequence))], *position)
            }
            Self::SequenceNotCommitted { wanted, highest } => vec![
                ("wanted", Value::from(*wanted)),
                ("highest", Value::from(*highest)),
            ],
            Self::NotSupported { operation } => {
                vec![("operation", Value::from(operation.as_str()))]
            }
            Self::ReplicaBehind {
                endpoint,
                wanted,
                reached,
            } => vec![
                ("endpoint", Value::from(endpoint.as_str())),
                ("wanted", Value::from(*wanted)),
                ("reached", Value::from(*reached)),
            ],
            _ => Vec::new(),
        }
    }
}

impl fmt::Display for ErrorKind {
    /// Writes [`ErrorKind::name`] as a string is written: a width, fill,
    /// alignment or precision in the format is applied.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(self.name())
    }
}

/// `fields`, then `position` when there is one: the extra fields of a
/// conflict, which carries a position only in a batch.
fn with_position(
    mut fields: Vec<(&'static str, Value)>,
    position: Option<usize>,
) -> Vec<(&'static str, Value)> {
    fields.extend(position.map(|position| ("position", Value::from(position))));
    fields
}
