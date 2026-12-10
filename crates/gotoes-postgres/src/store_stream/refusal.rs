//! Why a query was refused before its stream read anything.

use crate::{Error, PrimaryUnavailable, ReadError};

/// Why a query was refused, from which each item's error is made.
#[derive(Debug, Clone)]
pub(crate) enum Refusal {
    /// A live query on a store not started.
    NotStarted,
    /// A live query on a store closed.
    Closed,
    /// An option the store does not know.
    NotSupported(&'static str),
    /// A read the query made before it returned failed.
    Read(ReadError),
    /// A historical query while the primary is down.
    PrimaryUnavailable(PrimaryUnavailable),
}

impl Refusal {
    pub(super) fn to_error(&self) -> Error {
        match self {
            Self::NotStarted => Error::StoreNotStarted,
            Self::Closed => Error::StoreClosed,
            Self::NotSupported(operation) => {
                Error::NotSupported(gotoes::NotSupported::new(*operation))
            }
            Self::Read(error) => Error::Read(error.clone()),
            Self::PrimaryUnavailable(error) => Error::PrimaryUnavailable(error.clone()),
        }
    }
}
