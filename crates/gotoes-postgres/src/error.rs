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

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TableName(error) => error.fmt(formatter),
            Self::ApplySchema(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::TableName(error) => std::error::Error::source(error),
            Self::ApplySchema(error) => std::error::Error::source(error),
        }
    }
}

impl StoreError for Error {
    fn kind(&self) -> StoreErrorKind {
        match self {
            Self::TableName(error) => error.kind(),
            Self::ApplySchema(error) => error.kind(),
        }
    }
}

#[cfg(test)]
mod tests;
