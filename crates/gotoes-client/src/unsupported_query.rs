//! A query the protocol cannot carry.

use std::fmt;

use gotoes::{NotSupported, StoreError, StoreErrorDetail, StoreErrorKind};

#[cfg(test)]
mod tests;

/// What the client cannot carry out: what makes a query one the protocol
/// cannot carry, or the start of a snapshot's stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum UnsupportedReason {
    /// The filter at this position is `Owners::Only` with no owners, which
    /// matches no owner; on the wire an empty list matches every owner.
    NoOwners {
        /// The filter's position in the query's filters.
        filter: usize,
    },
    /// The filter at this position has the namespace `Some("")`, which
    /// matches only `""`; on the wire an empty namespace matches every
    /// namespace.
    EmptyNamespace {
        /// The filter's position in the query's filters.
        filter: usize,
    },
    /// A [`Start`](gotoes::Start) this crate does not know.
    UnknownStart,
    /// A [`Delivery`](gotoes::Delivery) this crate does not know.
    UnknownDelivery,
    /// The start of a snapshot's stream, asked of
    /// [`QueryStart::start_after`](gotoes::QueryStart::start_after) or
    /// [`QueryStart::window`](gotoes::QueryStart::window): the stream a
    /// [`ConsistentSnapshotStore`](gotoes::ConsistentSnapshotStore) builder
    /// is given, which has no start to report.
    SnapshotStart,
}

/// An operation the client cannot carry out: a query the protocol cannot
/// carry, refused before anything is sent rather than sent as a query
/// that selects other events; or the start of a snapshot's stream, which
/// has none to report. Go:
/// `gotoes.ErrNotSupported`, as Go's `eventclient` returns it for an
/// option it cannot send.
///
/// # Examples
///
/// ```
/// use gotoes::{StoreError, StoreErrorKind};
/// use gotoes_client::{Error, UnsupportedReason};
///
/// fn filter_refused(error: &Error) -> Option<usize> {
///     let Error::NotSupported(unsupported) = error else {
///         return None;
///     };
///     assert_eq!(unsupported.kind(), StoreErrorKind::NotSupported);
///     match unsupported.reason() {
///         UnsupportedReason::NoOwners { filter } | UnsupportedReason::EmptyNamespace { filter } => {
///             Some(filter)
///         }
///         _ => None,
///     }
/// }
/// # let _ = filter_refused;
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsupportedQuery {
    reason: UnsupportedReason,
    /// Go's `ErrNotSupported`, naming the operation.
    held: NotSupported,
}

impl UnsupportedQuery {
    pub(crate) fn new(reason: UnsupportedReason) -> Self {
        Self {
            reason,
            held: NotSupported::new(operation(reason)),
        }
    }

    /// What the protocol cannot carry.
    #[must_use]
    pub const fn reason(&self) -> UnsupportedReason {
        self.reason
    }
}

/// The operation the protocol cannot carry, as the text before ` is not
/// supported` names it.
fn operation(reason: UnsupportedReason) -> String {
    match reason {
        UnsupportedReason::NoOwners { filter } => {
            format!("a filter listing no owners (filter {filter})")
        }
        UnsupportedReason::EmptyNamespace { filter } => {
            format!("a filter whose namespace is empty (filter {filter})")
        }
        UnsupportedReason::UnknownStart => "a query start this client does not know".to_owned(),
        UnsupportedReason::UnknownDelivery => {
            "a query delivery this client does not know".to_owned()
        }
        UnsupportedReason::SnapshotStart => "the start of a snapshot's stream".to_owned(),
    }
}

impl fmt::Display for UnsupportedQuery {
    /// Go's form, `<operation> is not supported`.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.held, formatter)
    }
}

impl std::error::Error for UnsupportedQuery {}

impl StoreError for UnsupportedQuery {
    /// [`StoreErrorKind::NotSupported`], Go's `ErrNotSupported`.
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::NotSupported
    }

    /// The `gotoes::NotSupported` it holds, with the operation.
    fn detail(&self) -> Option<StoreErrorDetail<'_>> {
        Some(StoreErrorDetail::NotSupported(&self.held))
    }
}
