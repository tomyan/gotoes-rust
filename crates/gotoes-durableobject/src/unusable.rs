//! Why a database is not one this store wrote: the store's own refusals of
//! a database, told apart from the storage's failures. The same reasons as
//! the `SQLite` store's, from the same shared open (`common/`).

use std::fmt;

use crate::common::sql::SCHEMA_VERSION;

#[cfg(test)]
mod tests;

/// Why a database is not one this store can use: a state the store never
/// writes, found when it opens the database or reads its counter. Held by
/// [`OpenError::Unusable`](crate::OpenError::Unusable) and
/// [`Error::Unusable`](crate::Error::Unusable); a statement the storage
/// refused is their `Storage`.
///
/// # Examples
///
/// ```
/// use gotoes_durableobject::{OpenError, UnusableDatabase};
///
/// // What opening a database of a later store's schema gives.
/// let refused = OpenError::Unusable(UnusableDatabase::UnknownSchemaVersion { found: 2 });
/// assert_eq!(
///     refused.to_string(),
///     "durable object: open: the database's schema is version 2; this store reads version 1"
/// );
/// match refused {
///     OpenError::Unusable(UnusableDatabase::UnknownSchemaVersion { found }) if found > 1 => {
///         // A database written by a later store: open it with that store.
///     }
///     OpenError::Unusable(reason) => panic!("not this store's database: {reason}"),
///     other => panic!("{other}"),
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum UnusableDatabase {
    /// The events table holds rows and there is no sequence counter, so
    /// the store cannot tell which sequences were given.
    EventsWithoutCounter,
    /// The sequence counter's row is gone since the store opened the
    /// database.
    NoCounter,
    /// The counter's highest sequence is below 0.
    CounterBelowZero {
        /// The highest sequence the counter holds.
        last: i64,
    },
    /// The counter's seed is below 1.
    SeedBelowOne {
        /// The seed the counter holds.
        seed: i64,
    },
    /// The counter's highest sequence is below its seed; the store writes
    /// the seed as the highest sequence and only moves it up.
    CounterBelowSeed {
        /// The highest sequence the counter holds.
        last: i64,
        /// The seed the counter holds.
        seed: i64,
    },
    /// The database records a schema version this store does not read:
    /// above the store's version (a later store's database), or below 1.
    UnknownSchemaVersion {
        /// The version the database records.
        found: i64,
    },
    /// One of the store's tables lacks a column the store uses.
    MissingColumn {
        /// The table, by its name in the database (`gotoes_events`,
        /// `gotoes_sequence_counter`, `gotoes_schema_version`).
        table: &'static str,
        /// The first column missing, in the store's order.
        column: &'static str,
    },
}

impl fmt::Display for UnusableDatabase {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EventsWithoutCounter => {
                formatter.write_str("the database holds events and no sequence counter")
            }
            Self::NoCounter => formatter.write_str("the sequence counter is missing"),
            Self::CounterBelowZero { last } => {
                write!(formatter, "the sequence counter holds {last}, below 0")
            }
            Self::SeedBelowOne { seed } => {
                write!(formatter, "the sequence counter's seed is {seed}, below 1")
            }
            Self::CounterBelowSeed { last, seed } => write!(
                formatter,
                "the sequence counter holds {last}, below its seed {seed}"
            ),
            Self::UnknownSchemaVersion { found } if *found < 1 => {
                write!(
                    formatter,
                    "the database's schema version is {found}, below 1"
                )
            }
            Self::UnknownSchemaVersion { found } => write!(
                formatter,
                "the database's schema is version {found}; this store reads version {SCHEMA_VERSION}"
            ),
            Self::MissingColumn { table, column } => {
                write!(formatter, "the table {table} has no column {column}")
            }
        }
    }
}

impl std::error::Error for UnusableDatabase {}
