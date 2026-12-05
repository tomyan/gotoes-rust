//! The aggregate an erasure deletes. Go: the four parameters of
//! `EraserStore.EraseAggregateEvents` (`gotoes.go`) and the rule both Go
//! stores apply to them first, `store.ValidateEraseScope`
//! (`internal/store/erase.go`).

use std::fmt;

use crate::error::{StoreError, StoreErrorKind};

#[cfg(test)]
mod tests;

/// The exact aggregate an erasure deletes: an owner, a namespace, an
/// aggregate type and an aggregate ID, each non-empty. Erasure has no
/// wildcards, so an empty value is refused when the scope is made, never
/// read as a broader match.
///
/// # Examples
///
/// The quotes of one delivery:
///
/// ```
/// use gotoes::{EraseScope, EraseScopeError};
///
/// let scope = EraseScope::new("team:demo", "quotes", "delivery", "delivery-1")?;
/// assert_eq!(scope.aggregate_id(), "delivery-1");
///
/// let refused = EraseScope::new("team:demo", "", "delivery", "delivery-1");
/// assert_eq!(refused, Err(EraseScopeError::Namespace));
/// # Ok::<(), EraseScopeError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EraseScope {
    owner: String,
    namespace: String,
    aggregate_type: String,
    aggregate_id: String,
}

impl EraseScope {
    /// The scope of the aggregate named by the four values.
    ///
    /// # Errors
    ///
    /// The first empty value, in Go's order: owner, namespace, aggregate
    /// type, aggregate ID.
    pub fn new(
        owner: impl Into<String>,
        namespace: impl Into<String>,
        aggregate_type: impl Into<String>,
        aggregate_id: impl Into<String>,
    ) -> Result<Self, EraseScopeError> {
        let scope = Self {
            owner: owner.into(),
            namespace: namespace.into(),
            aggregate_type: aggregate_type.into(),
            aggregate_id: aggregate_id.into(),
        };
        let refusal = [
            (&scope.owner, EraseScopeError::Owner),
            (&scope.namespace, EraseScopeError::Namespace),
            (&scope.aggregate_type, EraseScopeError::AggregateType),
            (&scope.aggregate_id, EraseScopeError::AggregateId),
        ]
        .into_iter()
        .find_map(|(value, refusal)| value.is_empty().then_some(refusal));
        match refusal {
            Some(refusal) => Err(refusal),
            None => Ok(scope),
        }
    }

    /// The owner.
    #[must_use]
    pub fn owner(&self) -> &str {
        &self.owner
    }

    /// The namespace.
    #[must_use]
    pub fn namespace(&self) -> &str {
        &self.namespace
    }

    /// The aggregate type.
    #[must_use]
    pub fn aggregate_type(&self) -> &str {
        &self.aggregate_type
    }

    /// The aggregate ID.
    #[must_use]
    pub fn aggregate_id(&self) -> &str {
        &self.aggregate_id
    }
}

/// The value of an [`EraseScope`] that was empty. Go: the errors of
/// `ValidateEraseScope`, whose texts `Display` gives word for word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum EraseScopeError {
    /// The owner was empty.
    Owner,
    /// The namespace was empty.
    Namespace,
    /// The aggregate type was empty.
    AggregateType,
    /// The aggregate ID was empty.
    AggregateId,
}

impl fmt::Display for EraseScopeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Owner => "owner",
            Self::Namespace => "namespace",
            Self::AggregateType => "aggregate type",
            Self::AggregateId => "aggregate ID",
        };
        write!(formatter, "erase {name} is required")
    }
}

impl std::error::Error for EraseScopeError {}

impl StoreError for EraseScopeError {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}
