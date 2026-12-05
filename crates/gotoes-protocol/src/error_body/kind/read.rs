//! Reading an error kind and its extra fields from a decoded body.

use http::StatusCode;

use super::ErrorKind;
use crate::fields::Fields;
use crate::wire_name;

/// What a `position` must be, in the words of a refusal.
const POSITION: &str = "a non-negative integer";
/// What a sequence must be, in the words of a refusal.
const INTEGER: &str = "an integer";
/// What a text field must be, in the words of a refusal.
const STRING: &str = "a string";

impl ErrorKind {
    /// The kind named `name`, with its extra fields taken from `fields`.
    /// A name that is not in the table gives [`ErrorKind::Unknown`] with
    /// `status`.
    pub(crate) fn read(
        status: StatusCode,
        name: &str,
        fields: &mut Fields,
    ) -> Result<Self, String> {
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
                reason: wire_name::read(fields.required("reason", STRING)?),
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
        WITHOUT_FIELDS
            .iter()
            .find(|kind| kind.name() == name)
            .cloned()
    }
}

/// The kinds with no extra field, each named once, by [`ErrorKind::name`].
const WITHOUT_FIELDS: [ErrorKind; 13] = [
    ErrorKind::InvalidRequest,
    ErrorKind::InvalidQueryOptions,
    ErrorKind::ReservedKey,
    ErrorKind::Unauthenticated,
    ErrorKind::Forbidden,
    ErrorKind::NotFound,
    ErrorKind::WaitTimeout,
    ErrorKind::BodyTooLarge,
    ErrorKind::StoreReadOnly,
    ErrorKind::PrimaryUnavailable,
    ErrorKind::StoreNotStarted,
    ErrorKind::StoreClosed,
    ErrorKind::Internal,
];
