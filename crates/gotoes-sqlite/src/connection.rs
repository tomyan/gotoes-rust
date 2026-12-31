//! The shared code's [`Database`] on a rusqlite connection: the store's
//! database is the connection itself.

use std::sync::Arc;

use rusqlite::ToSql;
use rusqlite::types::{Assign, ValueRef};
use rusqlite::{Connection, Transaction, TransactionBehavior, params_from_iter};

use crate::Error;
use crate::common::{Database, Row, Value};

/// A failure of rusqlite or `SQLite`, as the store's error.
fn storage(error: &rusqlite::Error) -> Error {
    Error::Storage {
        detail: error.to_string(),
    }
}

impl ToSql for Value {
    /// The value as rusqlite binds it.
    fn to_sql(&self, assign: Assign<'_>) -> rusqlite::Result<()> {
        match self {
            Self::Null => ValueRef::Null.to_sql(assign),
            Self::Integer(integer) => ValueRef::Integer(*integer).to_sql(assign),
            Self::Text(text) => ValueRef::Text(text.as_bytes()).to_sql(assign),
        }
    }
}

/// A column as `SQLite` gives it: text that is not UTF-8, a real or a blob,
/// none of which the store writes, is refused, with rusqlite's error, as
/// its `Row::get` gives it; `name` is the column's name.
fn column(value: ValueRef<'_>, index: usize, name: &str) -> rusqlite::Result<Value> {
    match value {
        ValueRef::Null => Ok(Value::Null),
        ValueRef::Integer(integer) => Ok(Value::Integer(integer)),
        ValueRef::Text(text) => std::str::from_utf8(text)
            .map(|text| Value::Text(text.to_owned()))
            .map_err(|error| rusqlite::Error::Utf8Error(index, error)),
        other => Err(rusqlite::Error::InvalidColumnType(
            index,
            name.to_owned(),
            other.data_type(),
        )),
    }
}

impl Database for Connection {
    fn execute(&self, sql: &str, parameters: &[Value]) -> Result<(), Error> {
        let mut statement = self.prepare_cached(sql).map_err(|e| storage(&e))?;
        let mut rows = statement
            .query(params_from_iter(parameters))
            .map_err(|e| storage(&e))?;
        while rows.next().map_err(|e| storage(&e))?.is_some() {}
        Ok(())
    }

    /// Each statement is taken from rusqlite's cache of prepared statements
    /// on the connection, so that a live read's poll does not parse its
    /// statement again. Nothing depends on the cache: a statement that is
    /// not in it is prepared, and the text and parameters are the same
    /// either way.
    fn query(&self, sql: &str, parameters: &[Value]) -> Result<Vec<Row>, Error> {
        let mut statement = self.prepare_cached(sql).map_err(|e| storage(&e))?;
        let names: Arc<[String]> = statement.column_names().map(str::to_owned).collect();
        let rows = statement
            .query_map(params_from_iter(parameters), |row| {
                let values = names
                    .iter()
                    .enumerate()
                    .map(|(index, name)| column(row.get_ref(index)?, index, name))
                    .collect::<rusqlite::Result<Vec<Value>>>()?;
                Ok(Row::new(values, Arc::clone(&names)))
            })
            .map_err(|e| storage(&e))?;
        rows.collect::<rusqlite::Result<Vec<Row>>>()
            .map_err(|e| storage(&e))
    }

    /// `BEGIN IMMEDIATE`, so that the write lock is held before the first
    /// read; a transaction left by an error or a panic is rolled back when
    /// rusqlite's guard is dropped.
    fn transaction<T>(&mut self, body: impl FnOnce(&Self) -> Result<T, Error>) -> Result<T, Error> {
        let transaction = Transaction::new_unchecked(self, TransactionBehavior::Immediate)
            .map_err(|e| storage(&e))?;
        let done = body(self)?;
        transaction.commit().map_err(|e| storage(&e))?;
        Ok(done)
    }
}
