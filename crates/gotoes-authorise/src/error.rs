//! The refusals of the read-filter rules.

use std::fmt;

#[cfg(test)]
mod tests;

/// Why a read grant, a client's filters or their intersection was refused.
///
/// `Display` gives the text of the Go error word for word. A `branch` is
/// the position of a filter in its list, counted from 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadFilterError {
    /// The read grant has no filter.
    EmptyGrant,
    /// The read grant has more filters than the limit.
    GrantBranchLimit {
        /// The number of filters in the grant.
        branches: usize,
        /// The most filters a grant may have.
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
    /// The client sent more filters than the limit.
    ClientBranchLimit {
        /// The number of filters the client sent.
        branches: usize,
        /// The most filters a client may send.
        limit: usize,
    },
    /// A client filter names owners. Owners come from the grant only.
    ClientFilterWithOwners {
        /// The position of the filter in the client's list.
        branch: usize,
    },
    /// One selector of a filter has more values than the limit.
    SelectorLimit {
        /// Whose filter it is: `"read grant"` or `"client"`.
        source: &'static str,
        /// The position of the filter in its list.
        branch: usize,
        /// The selector: `"owners"`, `"schema types"` or `"aggregate IDs"`.
        selector: &'static str,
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
            Self::GrantBranchLimit { branches, limit } => {
                write!(out, "read grant has {branches} branches; limit is {limit}")
            }
            Self::GrantFilterWithoutOwner { branch } => write!(
                out,
                "read grant filter {branch} must contain at least one concrete owner"
            ),
            Self::GrantFilterNonConcreteOwner { branch } => write!(
                out,
                "read grant filter {branch} contains a non-concrete owner"
            ),
            Self::ClientBranchLimit { branches, limit } => {
                write!(out, "client read has {branches} branches; limit is {limit}")
            }
            Self::ClientFilterWithOwners { branch } => {
                write!(out, "client filter {branch} must not contain owners")
            }
            Self::SelectorLimit {
                source,
                branch,
                selector,
                values,
                limit,
            } => write!(
                out,
                "{source} filter {branch} {selector} has {values} values; limit is {limit}"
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
