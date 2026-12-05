//! One exact projection scope: the events of one aggregate of one owner,
//! of the source schema types listed. Go: `validateExactScope` and
//! `copyFilter` of `writer.go`.

#[cfg(test)]
mod tests;

use std::fmt;

use gotoes::{Filter, Owners};

/// The events a projection folds: one owner, one namespace, one aggregate
/// type, one aggregate ID, and the source schema types listed. Made from a
/// [`Filter`] that names exactly those, so a writer or loader is only ever
/// given a scope that was checked.
///
/// The source schema types must not include a rollup schema: a fold of
/// the scope would otherwise read the projection's own rollups. Go states
/// this and does not check it, and neither does this type.
///
/// # Examples
///
/// The quotes carriers sent for one delivery:
///
/// ```
/// use gotoes::{Filter, Owners};
/// use gotoes_projection::{ProjectionScope, ScopeError};
///
/// let quotes = Filter::default()
///     .with_owners(Owners::Only(vec!["team:demo".to_owned()]))
///     .with_namespace("quotes")
///     .with_aggregate_type("delivery")
///     .with_aggregate_ids(["delivery-1"])
///     .with_schema_types(["quote_received_v1"]);
/// let scope = ProjectionScope::try_from(quotes.clone())?;
/// assert_eq!(scope.owner(), "team:demo");
/// assert_eq!(scope.filter(), &quotes);
///
/// let every_owner = quotes.with_owners(Owners::Any);
/// assert_eq!(ProjectionScope::try_from(every_owner), Err(ScopeError::Owner));
/// # Ok::<(), ScopeError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectionScope {
    filter: Filter,
}

impl ProjectionScope {
    /// The owner.
    #[must_use]
    pub fn owner(&self) -> &str {
        match &self.filter.owners {
            Owners::Only(owners) => owners.first().map_or("", String::as_str),
            Owners::Any => "",
        }
    }

    /// The namespace.
    #[must_use]
    pub fn namespace(&self) -> &str {
        self.filter.namespace.as_deref().unwrap_or_default()
    }

    /// The aggregate type.
    #[must_use]
    pub fn aggregate_type(&self) -> &str {
        self.filter.aggregate_type.as_deref().unwrap_or_default()
    }

    /// The aggregate ID.
    #[must_use]
    pub fn aggregate_id(&self) -> &str {
        self.filter.aggregate_ids.first().map_or("", String::as_str)
    }

    /// The source schema types, in the order the filter listed them.
    #[must_use]
    pub fn source_schema_types(&self) -> &[String] {
        &self.filter.schema_types
    }

    /// The scope as a filter.
    #[must_use]
    pub const fn filter(&self) -> &Filter {
        &self.filter
    }
}

impl TryFrom<Filter> for ProjectionScope {
    type Error = ScopeError;

    /// The scope `filter` names. Go's rules, in Go's order: one owner, not
    /// empty and not [`Owners::WILDCARD`]; a namespace, not empty; an
    /// aggregate type, not empty; one aggregate ID, not empty; at least
    /// one source schema type, none empty. Go: `validateExactScope`.
    ///
    /// # Errors
    ///
    /// The [`ScopeError`] of the first rule `filter` breaks.
    fn try_from(filter: Filter) -> Result<Self, ScopeError> {
        check(&filter)?;
        Ok(Self { filter })
    }
}

impl From<ProjectionScope> for Filter {
    fn from(scope: ProjectionScope) -> Self {
        scope.filter
    }
}

fn check(filter: &Filter) -> Result<(), ScopeError> {
    if !one_concrete_owner(&filter.owners) {
        return Err(ScopeError::Owner);
    }
    if filter.namespace.as_deref().is_none_or(str::is_empty) {
        return Err(ScopeError::Namespace);
    }
    if filter.aggregate_type.as_deref().is_none_or(str::is_empty) {
        return Err(ScopeError::AggregateType);
    }
    if !matches!(filter.aggregate_ids.as_slice(), [id] if !id.is_empty()) {
        return Err(ScopeError::AggregateId);
    }
    if filter.schema_types.is_empty() {
        return Err(ScopeError::NoSourceSchemaTypes);
    }
    if filter.schema_types.iter().any(String::is_empty) {
        return Err(ScopeError::EmptySourceSchemaType);
    }
    Ok(())
}

fn one_concrete_owner(owners: &Owners) -> bool {
    matches!(owners, Owners::Only(owners)
        if matches!(owners.as_slice(), [owner] if !owner.is_empty() && owner != Owners::WILDCARD))
}

/// A filter that is not one exact projection scope: the rule it breaks.
/// Go: the errors of `validateExactScope`, whose texts `Display` gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ScopeError {
    /// Not one owner, or an empty owner, or [`Owners::WILDCARD`].
    Owner,
    /// No namespace, or an empty one.
    Namespace,
    /// No aggregate type, or an empty one.
    AggregateType,
    /// Not one aggregate ID, or an empty one.
    AggregateId,
    /// No source schema type.
    NoSourceSchemaTypes,
    /// An empty source schema type.
    EmptySourceSchemaType,
}

impl fmt::Display for ScopeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Owner => "rollup scope must contain one concrete owner",
            Self::Namespace => "rollup scope namespace is required",
            Self::AggregateType => "rollup scope aggregate type is required",
            Self::AggregateId => "rollup scope must contain one aggregate ID",
            Self::NoSourceSchemaTypes => "rollup scope must list its source schema types",
            Self::EmptySourceSchemaType => "rollup scope source schema types must not be empty",
        })
    }
}

impl std::error::Error for ScopeError {}
