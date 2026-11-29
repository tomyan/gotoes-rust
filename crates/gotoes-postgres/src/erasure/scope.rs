//! Which aggregate an erase call names. Go's `internal/store/erase.go` holds
//! this rule for both of its stores.

use std::fmt;

/// An erase call was refused because a scope parameter is empty. `Display`
/// gives the text of the error Go's `store.ValidateEraseScope` returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EraseScopeError {
    /// The owner is empty: `erase owner is required`.
    Owner,
    /// The namespace is empty: `erase namespace is required`.
    Namespace,
    /// The aggregate type is empty: `erase aggregate type is required`.
    AggregateType,
    /// The aggregate ID is empty: `erase aggregate ID is required`.
    AggregateId,
}

impl fmt::Display for EraseScopeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parameter = match self {
            Self::Owner => "owner",
            Self::Namespace => "namespace",
            Self::AggregateType => "aggregate type",
            Self::AggregateId => "aggregate ID",
        };
        write!(f, "erase {parameter} is required")
    }
}

impl std::error::Error for EraseScopeError {}

/// Refuses an erase call unless every scope parameter is concrete. Erasure
/// has no wildcards: an empty parameter is an error, never a broader match.
/// The first empty parameter, in the order owner, namespace, aggregate
/// type, aggregate ID, is the one named. Only the empty string is empty: a
/// space, `*` or `%` is a concrete value. Go's `store.ValidateEraseScope`.
pub(crate) fn validate_erase_scope(
    owner: &str,
    namespace: &str,
    aggregate_type: &str,
    aggregate_id: &str,
) -> Result<(), EraseScopeError> {
    let parameters = [
        (owner, EraseScopeError::Owner),
        (namespace, EraseScopeError::Namespace),
        (aggregate_type, EraseScopeError::AggregateType),
        (aggregate_id, EraseScopeError::AggregateId),
    ];
    match parameters.into_iter().find(|(value, _)| value.is_empty()) {
        Some((_, refusal)) => Err(refusal),
        None => Ok(()),
    }
}
