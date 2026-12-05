//! The refusals of the read-filter rules.

use std::fmt;

use gotoes::{StoreError, StoreErrorKind};

#[cfg(test)]
mod tests;

/// Why a read grant, a client's filters or their intersection was refused.
///
/// `Display` gives the text of the Go error word for word. A `branch` is
/// the position of a filter in its list, counted from 0. No value of Go's
/// `errors.go` stands for a refusal, so its [`StoreError`] kind is
/// [`StoreErrorKind::Other`].
///
/// # Examples
///
/// ```
/// use gotoes::Filter;
/// use gotoes_authorise::{ClientFilters, FilterSource, ReadFilterError, Selector};
///
/// let asked = vec![Filter::default().with_schema_types(vec!["quote_received_v1"; 101])];
/// let refusal = ClientFilters::try_from(asked).unwrap_err();
/// assert_eq!(
///     refusal,
///     ReadFilterError::SelectorLimit {
///         from: FilterSource::Client,
///         branch: 0,
///         selector: Selector::SchemaTypes,
///         values: 101,
///         limit: 100,
///     }
/// );
/// assert_eq!(
///     refusal.to_string(),
///     "client filter 0 schema types has 101 values; limit is 100"
/// );
/// ```
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadFilterError {
    /// The read grant has no filter.
    EmptyGrant,
    /// The read grant or the client's list has more filters than the limit.
    BranchLimit {
        /// Whose list it is.
        from: FilterSource,
        /// The number of filters in the list.
        branches: usize,
        /// The most filters the list may have.
        limit: usize,
    },
    /// A filter of the read grant names no owner.
    GrantFilterWithoutOwner {
        /// The position of the filter in the grant.
        branch: usize,
    },
    /// A filter of the read grant names an owner that is empty or the
    /// wildcard.
    GrantFilterNonConcreteOwner {
        /// The position of the filter in the grant.
        branch: usize,
    },
    /// A client filter names owners. Owners come from the grant only.
    ClientFilterWithOwners {
        /// The position of the filter in the client's list.
        branch: usize,
    },
    /// One selector of a filter has more values than the limit.
    SelectorLimit {
        /// Whose filter it is.
        from: FilterSource,
        /// The position of the filter in its list.
        branch: usize,
        /// The selector that holds too many values.
        selector: Selector,
        /// The number of values the selector holds.
        values: usize,
        /// The most values a selector may hold.
        limit: usize,
    },
    /// The grant and the client's filters select more filters together
    /// than the limit.
    IntersectionBranchLimit {
        /// The most filters the intersection may have.
        limit: usize,
    },
    /// No granted filter can be met together with any filter the client
    /// sent.
    EmptyIntersection,
}

impl fmt::Display for ReadFilterError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyGrant => write!(out, "read grant must contain at least one filter"),
            Self::BranchLimit {
                from,
                branches,
                limit,
            } => {
                let whose = match from {
                    FilterSource::Grant => "read grant",
                    FilterSource::Client => "client read",
                };
                write!(out, "{whose} has {branches} branches; limit is {limit}")
            }
            Self::GrantFilterWithoutOwner { branch } => write!(
                out,
                "read grant filter {branch} must contain at least one concrete owner"
            ),
            Self::GrantFilterNonConcreteOwner { branch } => write!(
                out,
                "read grant filter {branch} contains a non-concrete owner"
            ),
            Self::ClientFilterWithOwners { branch } => {
                write!(out, "client filter {branch} must not contain owners")
            }
            Self::SelectorLimit {
                from,
                branch,
                selector,
                values,
                limit,
            } => write!(
                out,
                "{from} filter {branch} {selector} has {values} values; limit is {limit}"
            ),
            Self::IntersectionBranchLimit { limit } => write!(
                out,
                "read filter intersection exceeds the {limit}-branch limit"
            ),
            Self::EmptyIntersection => write!(out, "read filter intersection is empty"),
        }
    }
}

impl std::error::Error for ReadFilterError {}

impl StoreError for ReadFilterError {
    /// [`StoreErrorKind::Other`]: none of Go's error values stands for a
    /// refusal of the read-filter rules.
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}

/// Whose list of filters a refusal is about.
///
/// `Display` gives Go's words: `read grant` and `client`.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilterSource {
    /// The read grant: what the caller may read.
    Grant,
    /// The filters the client sent to narrow its read.
    Client,
}

impl fmt::Display for FilterSource {
    /// Writes the words, with a width, fill, alignment or precision in the
    /// format applied as for a string.
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.pad(match self {
            Self::Grant => "read grant",
            Self::Client => "client",
        })
    }
}

/// A selector of a filter that holds a list of values.
///
/// `Display` gives Go's words: `owners`, `schema types` and
/// `aggregate IDs`.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Selector {
    /// The owners of a filter.
    Owners,
    /// The schema types of a filter.
    SchemaTypes,
    /// The aggregate IDs of a filter.
    AggregateIds,
}

impl fmt::Display for Selector {
    /// Writes the words, with a width, fill, alignment or precision in the
    /// format applied as for a string.
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.pad(match self {
            Self::Owners => "owners",
            Self::SchemaTypes => "schema types",
            Self::AggregateIds => "aggregate IDs",
        })
    }
}
