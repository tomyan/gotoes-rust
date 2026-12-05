//! The owner an event appended without one is stored under. Go: the
//! store's `defaultOwner`, set by `NewWithOwner` and `Config.Owner`, and
//! `validateConfig`'s refusal of an empty one (`validate.go`).

use std::fmt;
use std::str::FromStr;

use gotoes::{StoreError, StoreErrorKind};

#[cfg(test)]
mod tests;

/// The owner a store gives an event appended without one: any text but
/// the empty string. [`Default`] is Go's, `default`.
///
/// # Examples
///
/// ```
/// use gotoes_postgres::{DefaultOwner, EmptyOwner};
///
/// let owner = DefaultOwner::try_from("parcel_co")?;
/// assert_eq!(owner.as_str(), "parcel_co");
/// assert_eq!(DefaultOwner::default().as_str(), "default");
/// let refused = DefaultOwner::try_from("").expect_err("an empty owner");
/// assert_eq!(refused.to_string(), "postgresstore: owner is empty");
/// # Ok::<(), EmptyOwner>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DefaultOwner(String);

impl DefaultOwner {
    /// The owner's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for DefaultOwner {
    /// `default`, the owner Go's constructors give a store.
    fn default() -> Self {
        Self("default".to_owned())
    }
}

impl TryFrom<String> for DefaultOwner {
    type Error = EmptyOwner;

    fn try_from(owner: String) -> Result<Self, EmptyOwner> {
        if owner.is_empty() {
            return Err(EmptyOwner);
        }
        Ok(Self(owner))
    }
}

impl TryFrom<&str> for DefaultOwner {
    type Error = EmptyOwner;

    fn try_from(owner: &str) -> Result<Self, EmptyOwner> {
        Self::try_from(owner.to_owned())
    }
}

impl FromStr for DefaultOwner {
    type Err = EmptyOwner;

    fn from_str(owner: &str) -> Result<Self, EmptyOwner> {
        Self::try_from(owner)
    }
}

impl AsRef<str> for DefaultOwner {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DefaultOwner {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(&self.0)
    }
}

/// An empty owner, which [`DefaultOwner`] refuses. `Display` is Go's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct EmptyOwner;

impl fmt::Display for EmptyOwner {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("postgresstore: owner is empty")
    }
}

impl std::error::Error for EmptyOwner {}

impl StoreError for EmptyOwner {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}
