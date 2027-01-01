//! The conversions between the store's error and `gotoes-localstore`'s,
//! whose machinery the store's append and reads run.

use super::Error;

impl Error {
    /// The error of `gotoes-localstore`'s machinery as this store's: the
    /// variant of the same name, or the store's own error that a read the
    /// machinery asked of it gave (`Store`), as it was.
    pub(crate) fn from_local(error: gotoes_localstore::Error<Self>) -> Self {
        use gotoes_localstore::Error as Local;
        match error {
            Local::Prepare(error) => Self::Prepare(error),
            Local::SeqRef { position, source } => Self::SeqRef { position, source },
            Local::PatchedData { position, detail } => Self::PatchedData { position, detail },
            Local::EventAlreadyExists(error) => Self::EventAlreadyExists(error),
            Local::IdempotencyConflict(error) => Self::IdempotencyConflict(error),
            Local::SequenceNotCommitted(error) => Self::SequenceNotCommitted(error),
            Local::SequencesExhausted => Self::SequencesExhausted,
            Local::StoreNotStarted => Self::StoreNotStarted,
            Local::StoreClosed => Self::StoreClosed,
            Local::StreamClosed => Self::StreamClosed,
            Local::NotSupported(error) => Self::NotSupported(error),
            Local::Store(error) => error,
        }
    }

    /// This error as `gotoes-localstore`'s, for a stream to hold: the
    /// variant of the same name, or `Store` holding this error for a
    /// variant the machinery does not have; [`from_local`](Self::from_local)
    /// gives it back as it was.
    pub(crate) fn into_local(self) -> gotoes_localstore::Error<Self> {
        use gotoes_localstore::Error as Local;
        match self {
            Self::Prepare(error) => Local::Prepare(error),
            Self::SeqRef { position, source } => Local::SeqRef { position, source },
            Self::PatchedData { position, detail } => Local::PatchedData { position, detail },
            Self::EventAlreadyExists(error) => Local::EventAlreadyExists(error),
            Self::IdempotencyConflict(error) => Local::IdempotencyConflict(error),
            Self::SequenceNotCommitted(error) => Local::SequenceNotCommitted(error),
            Self::SequencesExhausted => Local::SequencesExhausted,
            Self::StoreNotStarted => Local::StoreNotStarted,
            Self::StoreClosed => Local::StoreClosed,
            Self::StreamClosed => Local::StreamClosed,
            Self::NotSupported(error) => Local::NotSupported(error),
            own @ (Self::EventNotFound(_)
            | Self::SequenceNotAvailable { .. }
            | Self::Storage { .. }
            | Self::Unusable(_)
            | Self::EventTooLarge { .. }) => Local::Store(own),
        }
    }
}
