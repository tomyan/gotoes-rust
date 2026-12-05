//! The `gotoes` type of Go's error that an error body stands for, built
//! from the body's fields when the type can hold them.

use gotoes::{
    EventAlreadyExists, EventNotFound, IdempotencyConflict, NotSupported, ReplicaBehind, Seq,
    SeqOutOfRange, SequenceNotCommitted, StoreErrorDetail,
};
use gotoes_protocol::ErrorKind;

/// One of Go's error types, owned, as a refusal holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Held {
    EventAlreadyExists(EventAlreadyExists),
    IdempotencyConflict(IdempotencyConflict),
    EventNotFound(EventNotFound),
    SequenceNotCommitted(SequenceNotCommitted),
    ReplicaBehind(ReplicaBehind),
    NotSupported(NotSupported),
}

impl Held {
    /// The type `kind` stands for; `None` for a kind with none, and for a
    /// field the type cannot hold.
    pub(crate) fn of(kind: &ErrorKind) -> Option<Self> {
        Some(match kind {
            ErrorKind::EventAlreadyExists { sequence, .. } => {
                Self::EventAlreadyExists(EventAlreadyExists::new(none_at_zero(*sequence).ok()?))
            }
            ErrorKind::IdempotencyConflict {
                sequence, reason, ..
            } => Self::IdempotencyConflict(IdempotencyConflict::new(
                none_at_zero(*sequence).ok()?,
                *reason.known()?,
            )),
            ErrorKind::EventNotFound { sequence } => {
                Self::EventNotFound(EventNotFound::new(Seq::try_from(*sequence).ok()?))
            }
            ErrorKind::SequenceNotCommitted { wanted, highest } => {
                Self::SequenceNotCommitted(SequenceNotCommitted::new(
                    Seq::try_from(*wanted).ok()?,
                    none_at_zero(*highest).ok()?,
                ))
            }
            ErrorKind::ReplicaBehind {
                endpoint,
                wanted,
                reached,
            } => Self::ReplicaBehind(ReplicaBehind::new(
                endpoint.as_str(),
                Seq::try_from(*wanted).ok()?,
                none_at_zero(*reached).ok()?,
            )),
            ErrorKind::NotSupported { operation } => {
                Self::NotSupported(NotSupported::new(operation.as_str()))
            }
            _ => return None,
        })
    }

    /// The held type, borrowed.
    pub(crate) const fn detail(&self) -> StoreErrorDetail<'_> {
        match self {
            Self::EventAlreadyExists(error) => StoreErrorDetail::EventAlreadyExists(error),
            Self::IdempotencyConflict(error) => StoreErrorDetail::IdempotencyConflict(error),
            Self::EventNotFound(error) => StoreErrorDetail::EventNotFound(error),
            Self::SequenceNotCommitted(error) => StoreErrorDetail::SequenceNotCommitted(error),
            Self::ReplicaBehind(error) => StoreErrorDetail::ReplicaBehind(error),
            Self::NotSupported(error) => StoreErrorDetail::NotSupported(error),
        }
    }
}

/// A body's sequence where Go writes 0 for none: `None` for 0, the
/// sequence for 1 or above, and an error for a value below 0, which the
/// type cannot hold.
fn none_at_zero(value: i64) -> Result<Option<Seq>, SeqOutOfRange> {
    if value == 0 {
        return Ok(None);
    }
    Seq::try_from(value).map(Some)
}
