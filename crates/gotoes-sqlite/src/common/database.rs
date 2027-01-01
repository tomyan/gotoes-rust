//! What the store asks of the database it runs its statements on: a
//! statement with bound parameters, a query whose rows come back as
//! values, and a transaction around a closure. `gotoes-sqlite` implements
//! it over rusqlite, and `gotoes-durableobject` over a Durable Object's
//! `SqlStorage`, whose `exec` has neither prepared statements nor `BEGIN`
//! (`docs/research/2026-12-26-sqlite-store.md` on the branch
//! `spike-sqlite`, "Where rusqlite and the Durable Object `SqlStorage` API
//! differ").

use std::sync::Arc;

use crate::Error;

#[cfg(test)]
mod tests;

/// A value bound to a statement or read from a row: the only types the
/// store writes. A boolean is an integer, 0 or 1, and no blob is written,
/// as a Durable Object's bindings of either are not confirmed (slice DO1's
/// report, `docs/research/2026-12-31-workers-rs.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Value {
    /// SQL `NULL`.
    Null,
    /// A 64-bit integer.
    Integer(i64),
    /// UTF-8 text.
    Text(String),
}

/// One row of a query's answer: its columns in the order selected, and
/// the names of the statement's columns, which an error for a column of
/// the wrong type gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    cells: Vec<Result<Value, Unreadable>>,
    names: Arc<[String]>,
}

/// A column that is none of the values the store writes: a real, a blob,
/// a boolean, or text that is not UTF-8. Both implementations of
/// [`Database`] hand such a column over as this, in its place in the row
/// (the rusqlite connection, and the Durable Object binding since slice
/// DO3), and it is refused only when the store reads it, in column order,
/// as rusqlite's `Row::get` refused it. The error's text follows rusqlite's
/// words so that the `SQLite` store's errors are what they were before the
/// code was shared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unreadable {
    /// The column's type: `Real`, `Blob` or `Text` as rusqlite names them,
    /// or `Boolean`, which only the Durable Object binding gives (a value
    /// workers-rs can give and the store never writes).
    pub(crate) kind: &'static str,
    /// For text that is not UTF-8, rusqlite's error for a read of it as
    /// text.
    pub(crate) utf8: Option<String>,
}

impl Row {
    /// The row of `cells`, its columns in order, named `names`; a column
    /// the store cannot take is [`Unreadable`].
    pub(crate) fn new(cells: Vec<Result<Value, Unreadable>>, names: Arc<[String]>) -> Self {
        Self { cells, names }
    }
}

/// A database the store's statements run on.
pub(crate) trait Database {
    /// Runs one statement, binding `parameters` to its placeholders in
    /// order; the rows it returns, if any, are dropped.
    fn execute(&self, sql: &str, parameters: &[Value]) -> Result<(), Error>;

    /// Runs one query, binding `parameters` to its placeholders in order,
    /// and returns every row of its answer.
    fn query(&self, sql: &str, parameters: &[Value]) -> Result<Vec<Row>, Error>;

    /// Runs `body` in a transaction that holds the database's write lock
    /// from its start: committed when `body` returns `Ok`, rolled back when
    /// it returns `Err` or the commit fails, with `body`'s error or the
    /// commit's returned.
    fn transaction<T>(&mut self, body: impl FnOnce(&Self) -> Result<T, Error>) -> Result<T, Error>;
}

impl From<i64> for Value {
    fn from(value: i64) -> Self {
        Self::Integer(value)
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

impl From<Option<&str>> for Value {
    /// `NULL` for `None`.
    fn from(value: Option<&str>) -> Self {
        value.map_or(Self::Null, Self::from)
    }
}

/// The columns of a row, taken in order, each read as the type the store
/// wrote: a column of another type is [`Error::Storage`], naming the column.
pub(crate) struct Columns {
    values: std::vec::IntoIter<Result<Value, Unreadable>>,
    names: Arc<[String]>,
    index: usize,
}

impl Columns {
    /// The columns of `row`.
    pub(crate) fn new(row: Row) -> Self {
        Self {
            values: row.cells.into_iter(),
            names: row.names,
            index: 0,
        }
    }

    /// The next column, which is wanted as text when `text`: an
    /// [`Unreadable`] column is refused here, with rusqlite's text.
    fn next_value(&mut self, text: bool) -> Result<Value, Error> {
        let index = self.index;
        self.index += 1;
        let cell = self
            .values
            .next()
            .ok_or_else(|| super::sql::storage(format!("the row has no column {index}")))?;
        cell.map_err(|unreadable| match unreadable.utf8 {
            Some(utf8) if text => super::sql::storage(utf8),
            _ => self.wrong(unreadable.kind),
        })
    }

    /// The error for a column of the wrong type, in rusqlite's words
    /// (`Invalid column type Text at index: 10, name: erasure`), as the
    /// `SQLite` store gave it when it read its rows with rusqlite's
    /// `Row::get`.
    fn wrong(&self, kind: &str) -> Error {
        let index = self.index - 1;
        let name = self.names.get(index).map_or("", String::as_str);
        super::sql::storage(format!(
            "Invalid column type {kind} at index: {index}, name: {name}"
        ))
    }

    /// The next column, an integer.
    pub(crate) fn integer(&mut self) -> Result<i64, Error> {
        match self.next_value(false)? {
            Value::Integer(integer) => Ok(integer),
            other => Err(self.wrong(kind_of(&other))),
        }
    }

    /// The next column, an integer or `NULL`.
    pub(crate) fn optional_integer(&mut self) -> Result<Option<i64>, Error> {
        match self.next_value(false)? {
            Value::Integer(integer) => Ok(Some(integer)),
            Value::Null => Ok(None),
            other @ Value::Text(_) => Err(self.wrong(kind_of(&other))),
        }
    }

    /// The next column, text.
    pub(crate) fn text(&mut self) -> Result<String, Error> {
        match self.next_value(true)? {
            Value::Text(text) => Ok(text),
            other => Err(self.wrong(kind_of(&other))),
        }
    }

    /// The next column, text or `NULL`.
    pub(crate) fn optional_text(&mut self) -> Result<Option<String>, Error> {
        match self.next_value(true)? {
            Value::Text(text) => Ok(Some(text)),
            Value::Null => Ok(None),
            other @ Value::Integer(_) => Err(self.wrong(kind_of(&other))),
        }
    }

    /// The next column, an integer read as a boolean: true when it is not 0,
    /// as `SQLite` reads one.
    pub(crate) fn boolean(&mut self) -> Result<bool, Error> {
        Ok(self.integer()? != 0)
    }
}

/// A value's type as rusqlite names it.
fn kind_of(value: &Value) -> &'static str {
    match value {
        Value::Null => "Null",
        Value::Integer(_) => "Integer",
        Value::Text(_) => "Text",
    }
}
