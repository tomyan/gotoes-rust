//! A statement as it is sent: its SQL text and the value of each positional
//! parameter. Building one runs nothing; [`BoundStatement::execute`] runs
//! one.

use time::OffsetDateTime;
use tokio_postgres::Client;
use tokio_postgres::types::{ToSql, Type};

use crate::filter_sql::QueryArgs;
use crate::pq_text::pq_timestamp;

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

impl Parameter {
    /// The text lib/pq v1.10.9 sends for the value: a time as
    /// [`pq_timestamp`] writes it, an integer in decimal, a text as it is.
    pub(crate) fn pq_text(&self) -> String {
        match self {
            Self::Timestamp(time) => pq_timestamp(*time),
            Self::BigInt(value) => value.to_string(),
            Self::Text(text) => text.clone(),
        }
    }
}

impl BoundStatement {
    /// Runs the statement on `client` as the unnamed statement, every
    /// parameter declared `text` and sent as lib/pq's text for its value
    /// ([`Parameter::pq_text`]), and returns the number of rows it changed.
    /// lib/pq sends every parameter as text and lets the server give each
    /// its type; declaring each `text` has the server read the same text
    /// with the same input function where the statement casts it.
    pub(crate) async fn execute(&self, client: &Client) -> Result<u64, tokio_postgres::Error> {
        let values: Vec<String> = self.parameters.iter().map(Parameter::pq_text).collect();
        let bound: Vec<(&(dyn ToSql + Sync), Type)> = values
            .iter()
            .map(|value| (value as &(dyn ToSql + Sync), Type::TEXT))
            .collect();
        client.execute_typed(&self.sql, &bound).await
    }

    /// The parameters as lib/pq's text for each value
    /// ([`Parameter::pq_text`]), each declared with the type of the column
    /// it is compared with: `timestamptz`, `int8` or `text`. The erasure
    /// statements do not cast their parameters, so the server needs the
    /// type to compare them.
    pub(crate) fn args(&self) -> QueryArgs {
        let mut args = QueryArgs::default();
        for parameter in &self.parameters {
            let ty = match parameter {
                Parameter::Timestamp(_) => Type::TIMESTAMPTZ,
                Parameter::BigInt(_) => Type::INT8,
                Parameter::Text(_) => Type::TEXT,
            };
            args.add_typed(parameter.pq_text(), ty);
        }
        args
    }
}

#[cfg(test)]
pub(crate) mod tests;
