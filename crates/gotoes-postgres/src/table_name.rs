//! The one check on a table name, and the names derived from a table name.
//! A port of Go's `postgresstore/table_name.go`.
//!
//! Every statement of the store writes the table name into SQL unquoted, as
//! are the notification channel and the index and constraint names derived
//! from it, so the name must be a plain unquoted identifier:
//! `^[a-z_][a-z0-9_]*$`. Lower case only: `PostgreSQL` folds an unquoted
//! identifier to lower case, so a name with a capital would resolve to a
//! different table from the one the caller wrote.

use std::fmt;

use crate::go_quote::{quote, quote_char};
use crate::schema::{EVENT_CONSTRAINTS, EVENT_INDEXES, constraint_name, index_name};

/// `PostgreSQL`'s limit on an identifier and on a notification channel name
/// (`NAMEDATALEN - 1`). The server truncates a longer identifier, which then
/// names another object.
pub(crate) const MAX_IDENTIFIER_BYTES: usize = 63;

/// Why a table name was refused. `Display` gives Go's error text word for
/// word, including its `postgresstore:` prefix.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum TableNameError {
    /// The name is empty.
    Empty,
    /// The first byte outside `[a-z_][a-z0-9_]*`, at its 1-based byte
    /// position.
    InvalidByte {
        table_name: String,
        byte: u8,
        position: usize,
    },
    /// The longest index or constraint name derived from the table name is
    /// over [`MAX_IDENTIFIER_BYTES`].
    DerivedNameTooLong { table_name: String, longest: String },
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

/// Checks that a table name is an unquoted identifier and that every
/// identifier derived from it is at most [`MAX_IDENTIFIER_BYTES`]: Go's
/// `validateTableName`. Only the longest derived name is measured: it is the
/// table name and more, so it is over the limit whenever the table name or
/// the notification channel would be. Positions and lengths are in bytes.
pub(crate) fn validate_table_name(table_name: &str) -> Result<(), TableNameError> {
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

/// The `LISTEN`/`NOTIFY` channel for appends to the table: the table name,
/// so a listener wakes only for its own table. Go's
/// `Store.notificationChannel`.
pub(crate) fn notification_channel(table_name: &str) -> &str {
    table_name
}
