//! The table of error kinds (`PROTOCOL.md` section 10): each kind's name on
//! the wire, its status and its extra fields.

use serde_json::Value;

use crate::fields::Fields;

/// The `reason` of an `idempotency_conflict` whose stored event has another
/// schema type. Go's `store.IdempotencySchemaTypeReason`.
pub const REASON_SCHEMA_TYPE_DIFFERS: &str = "schema type differs";

/// The `reason` of an `idempotency_conflict` whose stored event has other
/// data. Go's `store.IdempotencyPayloadReason`.
pub const REASON_PAYLOAD_DIFFERS: &str = "payload differs";

/// What a `position` must be, in the words of a refusal.
const POSITION: &str = "a non-negative integer";
/// What a sequence must be, in the words of a refusal.
const INTEGER: &str = "an integer";
/// What a text field must be, in the words of a refusal.
const STRING: &str = "a string";

/// The kind of an error, with the extra fields the kind carries.
#[derive(Debug, Clone, PartialEq, Eq)]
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
        /// [`REASON_SCHEMA_TYPE_DIFFERS`] or [`REASON_PAYLOAD_DIFFERS`],
        /// as the text sent.
        reason: String,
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
        status: u16,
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

    /// The status the table of section 10 gives the kind; for
    /// [`ErrorKind::Unknown`], the status the response had.
    #[must_use]
    pub fn status(&self) -> u16 {
        match self {
            Self::InvalidRequest
            | Self::InvalidQueryOptions
            | Self::InvalidSeqRef { .. }
            | Self::ReservedKey => 400,
            Self::Unauthenticated => 401,
            Self::Forbidden => 403,
            Self::NotFound | Self::EventNotFound { .. } => 404,
            Self::WaitTimeout => 408,
            Self::BodyTooLarge => 413,
            Self::IdempotencyConflict { .. }
            | Self::EventAlreadyExists { .. }
            | Self::SequenceNotCommitted { .. } => 409,
            Self::Internal => 500,
            Self::NotSupported { .. } => 501,
            Self::StoreReadOnly
            | Self::PrimaryUnavailable
            | Self::ReplicaBehind { .. }
            | Self::StoreNotStarted
            | Self::StoreClosed => 503,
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
            } => [
                Some(("sequence", Value::from(*sequence))),
                Some(("reason", Value::from(reason.as_str()))),
                position.map(|position| ("position", Value::from(position))),
            ]
            .into_iter()
            .flatten()
            .collect(),
            Self::EventAlreadyExists { sequence, position } => [
                Some(("sequence", Value::from(*sequence))),
                position.map(|position| ("position", Value::from(position))),
            ]
            .into_iter()
            .flatten()
            .collect(),
            other => other.more_extra_fields(),
        }
    }

    /// [`ErrorKind::extra_fields`] for the kinds below
    /// `event_already_exists` in the table.
    fn more_extra_fields(&self) -> Vec<(&'static str, Value)> {
        match self {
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

    /// The kind named `name`, with its extra fields taken from `fields`.
    /// A name that is not in the table gives [`ErrorKind::Unknown`] with
    /// `status`.
    pub(crate) fn read(status: u16, name: &str, fields: &mut Fields) -> Result<Self, String> {
        if let Some(kind) = Self::without_fields(name) {
            return Ok(kind);
        }
        Ok(match name {
            "invalid_seq_ref" => Self::InvalidSeqRef {
                position: fields.required("position", POSITION)?,
            },
            "event_not_found" => Self::EventNotFound {
                sequence: fields.required("sequence", INTEGER)?,
            },
            "idempotency_conflict" => Self::IdempotencyConflict {
                sequence: fields.required("sequence", INTEGER)?,
                reason: fields.required("reason", STRING)?,
                position: fields.optional("position", POSITION)?,
            },
            "event_already_exists" => Self::EventAlreadyExists {
                sequence: fields.required("sequence", INTEGER)?,
                position: fields.optional("position", POSITION)?,
            },
            "sequence_not_committed" => Self::SequenceNotCommitted {
                wanted: fields.required("wanted", INTEGER)?,
                highest: fields.required("highest", INTEGER)?,
            },
            "not_supported" => Self::NotSupported {
                operation: fields.required("operation", STRING)?,
            },
            "replica_behind" => Self::ReplicaBehind {
                endpoint: fields.required("endpoint", STRING)?,
                wanted: fields.required("wanted", INTEGER)?,
                reached: fields.required("reached", INTEGER)?,
            },
            _ => Self::Unknown {
                status,
                kind: name.to_owned(),
            },
        })
    }

    /// The kind named `name` when it is one with no extra field.
    fn without_fields(name: &str) -> Option<Self> {
        Some(match name {
            "invalid_request" => Self::InvalidRequest,
            "invalid_query_options" => Self::InvalidQueryOptions,
            "reserved_key" => Self::ReservedKey,
            "unauthenticated" => Self::Unauthenticated,
            "forbidden" => Self::Forbidden,
            "not_found" => Self::NotFound,
            "wait_timeout" => Self::WaitTimeout,
            "body_too_large" => Self::BodyTooLarge,
            "store_read_only" => Self::StoreReadOnly,
            "primary_unavailable" => Self::PrimaryUnavailable,
            "store_not_started" => Self::StoreNotStarted,
            "store_closed" => Self::StoreClosed,
            "internal" => Self::Internal,
            _ => return None,
        })
    }
}
