//! The crate's error type, which holds each error its public functions
//! return (founder decision 4, 2026-12-03).

use std::fmt;

use gotoes::{StoreError, StoreErrorKind};

use crate::{ApplySchemaError, TableNameError};

/// Every error the crate's public functions return, in one type, for a
/// caller that handles them in one place. A function that can fail in one
/// way returns that way's own type, which converts into this one with
/// `From` (and so with `?`). `Display`, `source` and the [`StoreError`]
/// kind are those of the error held.
///
/// # Examples
///
/// ```
/// use gotoes_postgres::{Error, TableName};
///
/// fn table_for(carrier: &str) -> Result<TableName, Error> {
///     Ok(format!("{carrier}_quotes").parse()?)
/// }
///
/// assert!(table_for("parcel_co").is_ok());
/// let refused = table_for("Parcel Co").expect_err("refused");
/// assert!(matches!(refused, Error::TableName(_)));
/// ```
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// A table name was refused.
    TableName(TableNameError),
    /// Applying the schema failed.
    ApplySchema(ApplySchemaError),
}

impl From<TableNameError> for Error {
    fn from(error: TableNameError) -> Self {
        Self::TableName(error)
    }
}

impl From<ApplySchemaError> for Error {
    fn from(error: ApplySchemaError) -> Self {
        Self::ApplySchema(error)
    }
}

impl Error {
    /// The error held, as a standard error, and its kind.
    fn held(&self) -> (&(dyn std::error::Error + 'static), StoreErrorKind) {
        match self {
            Self::TableName(error) => (error, error.kind()),
            Self::ApplySchema(error) => (error, error.kind()),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.held().0, formatter)
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.held().0.source()
    }
}

impl StoreError for Error {
    fn kind(&self) -> StoreErrorKind {
        self.held().1
    }
}

#[cfg(test)]
mod tests;
