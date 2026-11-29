//! A statement as it is sent: its SQL text and the value of each positional
//! parameter. Building one runs nothing.

use time::OffsetDateTime;

/// The value of one positional parameter of a statement, with the
/// PostgreSQL type the statement gives that parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Parameter {
    /// A `timestamptz`. Go passes a `time.Time`.
    Timestamp(OffsetDateTime),
    /// A `bigint`. Go passes an `int64`, or an `int` that `database/sql`
    /// converts to one.
    BigInt(i64),
    /// A `text`. Go passes a `string`.
    Text(String),
}

/// A statement's SQL text and its parameters in order: `parameters[0]` is
/// `$1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BoundStatement {
    /// The SQL text, byte for byte what the Go store sends.
    pub(crate) sql: String,
    /// The values of `$1`, `$2` and so on.
    pub(crate) parameters: Vec<Parameter>,
}

#[cfg(test)]
pub(crate) mod tests;
