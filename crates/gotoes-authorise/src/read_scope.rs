//! What a subscriber may read: a validated grant, and an optional
//! filter/map. Go: `ReadGrant[C]` of `authorise/read_scope.go`.

#[cfg(test)]
mod tests;

use crate::{NoFilterMap, ReadGrant};

/// The scope a [`ReadScopeResolver`](crate::ReadScopeResolver) gives a
/// subscriber: the filters it may read, already validated, and an
/// optional [`EventFilterMap`](crate::EventFilterMap) applied to each
/// event they select. `filter_map` `None` applies none.
///
/// # Examples
///
/// A carrier may read its own quotes, with no filter/map:
///
/// ```
/// use gotoes::{Filter, Owners};
/// use gotoes_authorise::{ReadGrant, ReadScope};
///
/// let grant = ReadGrant::try_from(vec![Filter::default()
///     .with_owners(Owners::Only(vec!["carrier:north".to_owned()]))
///     .with_namespace("quotes")])?;
/// let scope: ReadScope = ReadScope::new(grant.clone());
/// assert_eq!(scope.grant, grant);
/// assert!(scope.filter_map.is_none());
/// # Ok::<(), gotoes_authorise::ReadFilterError>(())
/// ```
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadScope<M = NoFilterMap> {
    /// The filters the subscriber may read.
    pub grant: ReadGrant,
    /// Applied to each event the grant selects, when set.
    pub filter_map: Option<M>,
}

impl<M> ReadScope<M> {
    /// The scope of a grant, with no filter/map. Where nothing else fixes
    /// `M`, name it: `ReadScope::<NoFilterMap>::new`, or a return type
    /// `ReadScope`.
    #[must_use]
    pub const fn new(grant: ReadGrant) -> Self {
        Self {
            grant,
            filter_map: None,
        }
    }

    /// The same grant, with `filter_map` applied to each event it selects.
    #[must_use]
    pub fn with_filter_map(mut self, filter_map: M) -> Self {
        self.filter_map = Some(filter_map);
        self
    }
}

impl<M> From<ReadGrant> for ReadScope<M> {
    fn from(grant: ReadGrant) -> Self {
        Self::new(grant)
    }
}
