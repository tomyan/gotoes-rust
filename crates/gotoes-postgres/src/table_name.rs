//! The one check on a table name, the type that holds a checked name, and
//! the names derived from a table name. A port of Go's
//! `postgresstore/table_name.go`.
//!
//! Every statement of the store writes the table name into SQL unquoted, as
//! are the notification channel and the index and constraint names derived
//! from it, so the name must be a plain unquoted identifier:
//! `^[a-z_][a-z0-9_]*$`. Lower case only: `PostgreSQL` folds an unquoted
//! identifier to lower case, so a name with a capital would resolve to a
//! different table from the one the caller wrote.

use std::fmt;
use std::str::FromStr;

use gotoes::{StoreError, StoreErrorKind};

use crate::go_quote::{quote, quote_char};
use crate::schema::{EVENT_CONSTRAINTS, EVENT_INDEXES, constraint_name, index_name};

/// `PostgreSQL`'s limit on an identifier and on a notification channel name
/// (`NAMEDATALEN - 1`). The server truncates a longer identifier, which then
/// names another object.
pub(crate) const MAX_IDENTIFIER_BYTES: usize = 63;

/// The name of a store's events table, checked once when it is made.
///
/// Every statement of the store writes the table name into SQL unquoted, so
/// the name must be an unquoted identifier: a lower-case ASCII letter or
/// `_`, then lower-case ASCII letters, digits and `_`. Each index and
/// constraint name derived from it must also fit `PostgreSQL`'s 63 bytes.
/// Any other name is refused with a [`TableNameError`] whose text is Go's.
/// A function that takes a `TableName` does not check it again.
///
/// # Examples
///
/// ```
/// use gotoes_postgres::{TableName, TableNameError};
///
/// let table: TableName = "carrier_quotes".parse()?;
/// assert_eq!(table.as_str(), "carrier_quotes");
/// assert_eq!(table.to_string(), "carrier_quotes");
///
/// let refused = TableName::try_from("CarrierQuotes");
/// assert!(matches!(
///     refused,
///     Err(TableNameError::InvalidByte { byte: b'C', position: 1, .. })
/// ));
/// # Ok::<(), TableNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TableName(String);

impl TableName {
    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for TableName {
    type Error = TableNameError;

    /// Checks `table_name` with Go's rules (`validateTableName`) and holds
    /// it when it passes.
    fn try_from(table_name: &str) -> Result<Self, Self::Error> {
        validate_table_name(table_name)?;
        Ok(Self(table_name.to_owned()))
    }
}

impl TryFrom<String> for TableName {
    type Error = TableNameError;

    /// Checks `table_name` with Go's rules (`validateTableName`) and holds
    /// it when it passes, without copying it.
    fn try_from(table_name: String) -> Result<Self, Self::Error> {
        validate_table_name(&table_name)?;
        Ok(Self(table_name))
    }
}

impl FromStr for TableName {
    type Err = TableNameError;

    /// As [`TableName::try_from`].
    fn from_str(table_name: &str) -> Result<Self, Self::Err> {
        Self::try_from(table_name)
    }
}

impl AsRef<str> for TableName {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TableName {
    /// Writes the name as it is, as every statement writes it, padded to
    /// the width the format asks for.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(&self.0)
    }
}

/// Why a table name was refused. `Display` gives Go's error text word for
/// word, including its `postgresstore:` prefix, which names the Go package.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TableNameError {
    /// The name is empty.
    Empty,
    /// The name holds a byte outside `[a-z_][a-z0-9_]*`.
    InvalidByte {
        /// The refused name.
        table_name: String,
        /// The first byte that is refused.
        byte: u8,
        /// The byte's position in the name, counted in bytes from 1.
        position: usize,
    },
    /// The longest index or constraint name derived from the table name is
    /// over `PostgreSQL`'s 63 bytes.
    DerivedNameTooLong {
        /// The refused name.
        table_name: String,
        /// The longest derived name.
        longest: String,
    },
}

impl fmt::Display for TableNameError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str(
                "postgresstore: table name is empty; a table name is an unquoted identifier: a lower-case letter or underscore, then lower-case letters, digits and underscores",
            ),
            Self::InvalidByte {
                table_name,
                byte,
                position,
            } => {
                let rule = if *position == 1 {
                    "starts with a lower-case letter or underscore"
                } else {
                    "has only lower-case letters, digits and underscores"
                };
                write!(
                    formatter,
                    "postgresstore: table name {} has {} at position {position}; an unquoted identifier {rule}",
                    quote(table_name),
                    describe_byte(*byte),
                )
            }
            Self::DerivedNameTooLong {
                table_name,
                longest,
            } => write!(
                formatter,
                "postgresstore: table name {} is {} bytes; its index or constraint name {} would be {} bytes; PostgreSQL identifiers are at most {MAX_IDENTIFIER_BYTES} bytes",
                quote(table_name),
                table_name.len(),
                quote(longest),
                longest.len(),
            ),
        }
    }
}

impl std::error::Error for TableNameError {}

/// The kind is [`StoreErrorKind::Other`]: Go's refusal is an untyped error,
/// none of Go's sentinel errors.
impl StoreError for TableNameError {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}

/// Checks that a table name is an unquoted identifier and that every
/// identifier derived from it is at most [`MAX_IDENTIFIER_BYTES`]: Go's
/// `validateTableName`. Only the longest derived name is measured: it is the
/// table name and more, so it is over the limit whenever the table name or
/// the notification channel would be. Positions and lengths are in bytes.
fn validate_table_name(table_name: &str) -> Result<(), TableNameError> {
    if table_name.is_empty() {
        return Err(TableNameError::Empty);
    }
    check_characters(table_name)?;
    check_derived_name_length(table_name)
}

/// Refuses the first byte outside `[a-z_][a-z0-9_]*`. Only ASCII passes, so
/// the name is walked and reported by byte.
fn check_characters(table_name: &str) -> Result<(), TableNameError> {
    let refused = table_name
        .bytes()
        .enumerate()
        .find(|&(index, byte)| !is_identifier_byte(byte, index == 0));
    match refused {
        None => Ok(()),
        Some((index, byte)) => Err(TableNameError::InvalidByte {
            table_name: table_name.to_owned(),
            byte,
            position: index + 1,
        }),
    }
}

/// Whether an unquoted identifier may hold the byte, as its first or as a
/// later one.
fn is_identifier_byte(byte: u8, first: bool) -> bool {
    byte == b'_' || byte.is_ascii_lowercase() || (!first && byte.is_ascii_digit())
}

/// What the error text calls one byte of a table name: an ASCII byte is its
/// character as Go's `%q` writes it, any other byte (part of a character
/// outside ASCII) its hex value.
pub(crate) fn describe_byte(byte: u8) -> String {
    if byte.is_ascii() {
        quote_char(char::from(byte))
    } else {
        format!("the byte {byte:#x}")
    }
}

/// Refuses a table name whose longest index or constraint name would be
/// over [`MAX_IDENTIFIER_BYTES`].
fn check_derived_name_length(table_name: &str) -> Result<(), TableNameError> {
    let longest = longest_derived_identifier(table_name);
    if longest.len() <= MAX_IDENTIFIER_BYTES {
        return Ok(());
    }
    Err(TableNameError::DerivedNameTooLong {
        table_name: table_name.to_owned(),
        longest,
    })
}

/// Every identifier the schema derives from the table name: the index
/// names, then the constraint names, each in the schema's order.
pub(crate) fn derived_identifiers(table_name: &str) -> Vec<String> {
    let indexes = EVENT_INDEXES
        .iter()
        .map(|index| index_name(table_name, index.suffix));
    let constraints = EVENT_CONSTRAINTS
        .iter()
        .map(|constraint| constraint_name(table_name, constraint.suffix));
    indexes.chain(constraints).collect()
}

/// The longest of the derived identifiers; of several of that length, the
/// first, as in Go. `max_by_key` returns the last of the greatest, so the
/// names are walked in reverse.
pub(crate) fn longest_derived_identifier(table_name: &str) -> String {
    derived_identifiers(table_name)
        .into_iter()
        .rev()
        .max_by_key(String::len)
        .unwrap_or_default()
}

#[cfg(test)]
mod golden_tests;
#[cfg(test)]
pub(crate) mod tests;
