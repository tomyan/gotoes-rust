//! The read-filter rules: what a read grant must be, what a client may ask
//! for, and the intersection of the two.

use gotoes::{Filter, Owners};

mod intersection;
mod refusal;

pub use refusal::{FilterSource, ReadFilterError, Selector};

#[cfg(test)]
mod intersection_tests;
#[cfg(test)]
mod owners_tests;
#[cfg(test)]
mod property_tests;
#[cfg(test)]
mod table_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod validation_tests;
#[cfg(test)]
mod value_tests;

/// The filters a caller may read: a query selects what any one of them
/// selects. Made with `TryFrom<Vec<Filter>>`, which applies Go's rules, so
/// a grant that has not been checked cannot be made.
///
/// A grant has at least one filter and at most [`ReadGrant::MAX_BRANCHES`].
/// No selector of a filter holds more than
/// [`ReadGrant::MAX_SELECTOR_VALUES`] values, and every filter names at
/// least one owner, none of them empty or the wildcard.
///
/// # Examples
///
/// ```
/// use gotoes::{Filter, Owners};
/// use gotoes_authorise::{ReadFilterError, ReadGrant};
///
/// let carrier =
///     Filter::default().with_owners(Owners::Only(vec!["carrier:north".to_owned()]));
/// let grant = ReadGrant::try_from(vec![carrier.clone()])?;
/// assert_eq!(grant.filters(), &[carrier]);
///
/// let anyone = Filter::default().with_owners(Owners::Only(vec![Owners::WILDCARD.to_owned()]));
/// let refusal = ReadGrant::try_from(vec![anyone]).unwrap_err();
/// assert_eq!(refusal, ReadFilterError::GrantFilterNonConcreteOwner { branch: 0 });
/// # Ok::<(), ReadFilterError>(())
/// ```
///
/// A grant cannot be made any other way: it has no default, and its field
/// is private.
///
/// ```compile_fail
/// let grant = gotoes_authorise::ReadGrant::default();
/// ```
///
/// ```compile_fail
/// let grant = gotoes_authorise::ReadGrant(Vec::new());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadGrant(Vec<Filter>);

impl ReadGrant {
    /// The most filters a read grant, or the result of
    /// [`ReadGrant::narrow`], may have.
    pub const MAX_BRANCHES: usize = 64;

    /// The most values the owners, the schema types or the aggregate IDs of
    /// one filter of a grant may hold. A value written twice counts twice.
    pub const MAX_SELECTOR_VALUES: usize = 100;

    /// The filters of the grant, as they were given and in their order.
    #[must_use]
    pub fn filters(&self) -> &[Filter] {
        &self.0
    }

    /// The grant a read runs with when the client asks for `by`: every
    /// conjunction of a filter of the grant with a filter of `by` that an
    /// event could meet, ordered by the granted filter and then by the
    /// requested one. With no filter in `by`, a copy of the grant.
    ///
    /// The owners of each conjunction are those of its granted filter, so
    /// the result selects no event the grant does not. The result meets
    /// every rule of a grant: it is not empty, has at most
    /// [`ReadGrant::MAX_BRANCHES`] filters, takes the granted owners, and
    /// each of its schema-type and aggregate-ID lists is the granted list,
    /// the client's list or a part of the granted list.
    ///
    /// # Errors
    ///
    /// [`ReadFilterError::IntersectionBranchLimit`] when more than
    /// [`ReadGrant::MAX_BRANCHES`] conjunctions can be met, or
    /// [`ReadFilterError::EmptyIntersection`] when none can.
    ///
    /// # Examples
    ///
    /// ```
    /// use gotoes::{Filter, Owners};
    /// use gotoes_authorise::{ClientFilters, ReadFilterError, ReadGrant};
    ///
    /// let north = Owners::Only(vec!["carrier:north".to_owned()]);
    /// let grant =
    ///     ReadGrant::try_from(vec![Filter::default().with_owners(north).with_namespace("quotes")])?;
    /// let billing = ClientFilters::try_from(vec![Filter::default().with_namespace("billing")])?;
    /// assert_eq!(grant.narrow(&billing), Err(ReadFilterError::EmptyIntersection));
    /// assert_eq!(grant.narrow(&ClientFilters::default())?, grant);
    /// # Ok::<(), ReadFilterError>(())
    /// ```
    pub fn narrow(&self, by: &ClientFilters) -> Result<Self, ReadFilterError> {
        intersection::intersect_read_filters(&self.0, &by.0).map(Self)
    }
}

impl TryFrom<Vec<Filter>> for ReadGrant {
    type Error = ReadFilterError;

    /// Checks the filters of a read grant.
    ///
    /// # Errors
    ///
    /// The first rule broken, in Go's order: the number of filters (none,
    /// then more than [`ReadGrant::MAX_BRANCHES`]); then, for each filter in
    /// turn, its selector limits, its having an owner, and its owners being
    /// concrete.
    fn try_from(filters: Vec<Filter>) -> Result<Self, Self::Error> {
        validate_read_grant(&filters)?;
        Ok(Self(filters))
    }
}

/// The filters a client sent to narrow its read. Made with
/// `TryFrom<Vec<Filter>>`, which applies Go's rules. The default is no
/// filter: no narrowing.
///
/// A client's list has at most [`ClientFilters::MAX_BRANCHES`] filters,
/// none of them naming owners, and no selector of a filter holds more than
/// [`ClientFilters::MAX_SELECTOR_VALUES`] values.
///
/// # Examples
///
/// ```
/// use gotoes::{Filter, Owners};
/// use gotoes_authorise::{ClientFilters, ReadFilterError};
///
/// let received = Filter::default().with_schema_types(["quote_received_v1"]);
/// let asked = ClientFilters::try_from(vec![received.clone()])?;
/// assert_eq!(asked.filters(), &[received]);
///
/// let widened =
///     Filter::default().with_owners(Owners::Only(vec!["carrier:south".to_owned()]));
/// let refusal = ClientFilters::try_from(vec![widened]).unwrap_err();
/// assert_eq!(refusal, ReadFilterError::ClientFilterWithOwners { branch: 0 });
/// # Ok::<(), ReadFilterError>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClientFilters(Vec<Filter>);

impl ClientFilters {
    /// The most filters a client may send: [`ReadGrant::MAX_BRANCHES`].
    pub const MAX_BRANCHES: usize = ReadGrant::MAX_BRANCHES;

    /// The most values one selector of a client's filter may hold:
    /// [`ReadGrant::MAX_SELECTOR_VALUES`]. A value written twice counts
    /// twice.
    pub const MAX_SELECTOR_VALUES: usize = ReadGrant::MAX_SELECTOR_VALUES;

    /// The filters the client sent, as they were given and in their order.
    #[must_use]
    pub fn filters(&self) -> &[Filter] {
        &self.0
    }
}

impl TryFrom<Vec<Filter>> for ClientFilters {
    type Error = ReadFilterError;

    /// Checks the filters a client sent. No filter at all is accepted.
    ///
    /// # Errors
    ///
    /// The first rule broken, in Go's order: the number of filters; then,
    /// for each filter in turn, its naming no owner and its selector limits.
    fn try_from(filters: Vec<Filter>) -> Result<Self, Self::Error> {
        validate_client_filters(&filters)?;
        Ok(Self(filters))
    }
}

/// Go's `validateReadGrant`.
fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
    if filters.is_empty() {
        return Err(ReadFilterError::EmptyGrant);
    }
    if filters.len() > ReadGrant::MAX_BRANCHES {
        return Err(ReadFilterError::BranchLimit {
            from: FilterSource::Grant,
            branches: filters.len(),
            limit: ReadGrant::MAX_BRANCHES,
        });
    }
    for (branch, filter) in filters.iter().enumerate() {
        validate_selector_cardinality(FilterSource::Grant, branch, filter)?;
        let owners = match &filter.owners {
            Owners::Only(owners) if !owners.is_empty() => owners,
            Owners::Any | Owners::Only(_) => {
                return Err(ReadFilterError::GrantFilterWithoutOwner { branch });
            }
        };
        if !owners.iter().all(|owner| is_concrete(owner)) {
            return Err(ReadFilterError::GrantFilterNonConcreteOwner { branch });
        }
    }
    Ok(())
}

/// How many owners `owners` lists: none for [`Owners::Any`], which is Go's
/// empty list.
const fn owner_count(owners: &Owners) -> usize {
    match owners {
        Owners::Any => 0,
        Owners::Only(owners) => owners.len(),
    }
}

/// True for an owner that names one owner: not empty and not the wildcard.
fn is_concrete(owner: &str) -> bool {
    !owner.is_empty() && owner != Owners::WILDCARD
}

/// Go's `validateClientFilters`.
fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError> {
    if filters.len() > ClientFilters::MAX_BRANCHES {
        return Err(ReadFilterError::BranchLimit {
            from: FilterSource::Client,
            branches: filters.len(),
            limit: ClientFilters::MAX_BRANCHES,
        });
    }
    for (branch, filter) in filters.iter().enumerate() {
        if filter.owners != Owners::Any {
            return Err(ReadFilterError::ClientFilterWithOwners { branch });
        }
        validate_selector_cardinality(FilterSource::Client, branch, filter)?;
    }
    Ok(())
}

/// Refuses the first of the owners, the schema types and the aggregate IDs
/// of `filter` that holds more than [`ReadGrant::MAX_SELECTOR_VALUES`]
/// values. The limit of a client's list is the same number.
fn validate_selector_cardinality(
    from: FilterSource,
    branch: usize,
    filter: &Filter,
) -> Result<(), ReadFilterError> {
    let selectors = [
        (Selector::Owners, owner_count(&filter.owners)),
        (Selector::SchemaTypes, filter.schema_types.len()),
        (Selector::AggregateIds, filter.aggregate_ids.len()),
    ];
    for (selector, values) in selectors {
        if values > ReadGrant::MAX_SELECTOR_VALUES {
            return Err(ReadFilterError::SelectorLimit {
                from,
                branch,
                selector,
                values,
                limit: ReadGrant::MAX_SELECTOR_VALUES,
            });
        }
    }
    Ok(())
}
