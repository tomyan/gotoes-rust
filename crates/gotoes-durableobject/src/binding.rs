//! The shared code's [`Database`] on a Durable Object's SQL storage: each
//! statement through `SqlStorage::exec`, its rows through the cursor's
//! `raw()` arrays, and a transaction through `Storage::transaction_sync`,
//! as the storage takes no `BEGIN`. Every JavaScript exception of these
//! calls is caught and becomes [`Error::Storage`] with its text.
//!
//! Values are bound as integers and text only (slice DO1's report, point
//! 3). An integer whose magnitude is above [`SEQ_LIMIT`] is bound as its
//! decimal text: the only such integers the store binds are sequences a
//! read compares with the `seq` column, whose integer affinity has `SQLite`
//! convert the text to the exact integer before comparing, where a
//! JavaScript number would round it (DO1's report, point 1).

use std::sync::Arc;

use worker::send::SendWrapper;
use worker::wasm_bindgen::JsValue;
use worker::{SqlStorage, SqlStorageValue, Storage};

use crate::common::database::Unreadable;
use crate::common::{Database, Row, Value};
use crate::{Error, SEQ_LIMIT};

#[cfg(test)]
mod tests;

/// The object's storage, shared by the store's database and its alarm. A
/// Worker runs on one thread, so `SendWrapper` is sound there (workers-rs's
/// own reasoning, `worker/src/send.rs`); natively no `Storage` exists.
pub(crate) type ObjectStorage = Arc<SendWrapper<Storage>>;

/// A Durable Object's SQL storage: the store's database.
pub(crate) struct Sql {
    /// The object's storage, for its transactions.
    storage: ObjectStorage,
    /// The storage's SQL interface, for its statements.
    sql: SqlStorage,
}

impl Sql {
    /// The SQL storage of `storage`. `worker::Storage` gives no way to read
    /// its `sql` property but its own getter, which does not catch: on an
    /// object that is not `SQLite`-backed, the exception it throws is not
    /// caught here (`TIDY.md`, "2026-12-31, slice DO2").
    pub(crate) fn new(storage: ObjectStorage) -> Self {
        let sql = storage.sql();
        Self { storage, sql }
    }

    /// The rows of `sql` with `parameters` bound.
    fn rows(&self, sql: &str, parameters: &[Value]) -> Result<Vec<Row>, Error> {
        let bindings = parameters.iter().map(bound).collect::<Vec<_>>();
        let cursor = self.sql.exec_raw(sql, bindings).map_err(storage)?;
        let names: Arc<[String]> = cursor.column_names().into();
        cursor
            .raw()
            .map(|row| {
                let cells = row.map_err(storage)?.into_iter().map(read).collect();
                Ok(Row::new(cells, Arc::clone(&names)))
            })
            .collect()
    }
}

/// A refused call as the store's error.
fn storage(error: impl std::fmt::Display) -> Error {
    Error::Storage {
        detail: error.to_string(),
    }
}

/// A value as the storage is to bind it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Binding<'v> {
    /// `NULL`.
    Null,
    /// A JavaScript number, which holds the integer exactly.
    Number(f64),
    /// Text: a text value, or an integer above [`SEQ_LIMIT`] in decimal.
    Text(std::borrow::Cow<'v, str>),
}

/// How `value` is bound.
pub(crate) fn binding(value: &Value) -> Binding<'_> {
    match value {
        Value::Null => Binding::Null,
        Value::Integer(integer) if integer.unsigned_abs() <= SEQ_LIMIT.unsigned_abs() => {
            Binding::Number(exact(*integer))
        }
        Value::Integer(integer) => Binding::Text(integer.to_string().into()),
        Value::Text(text) => Binding::Text(text.as_str().into()),
    }
}

/// `value` as the storage binds it.
fn bound(value: &Value) -> JsValue {
    match binding(value) {
        Binding::Null => JsValue::NULL,
        Binding::Number(number) => JsValue::from_f64(number),
        Binding::Text(text) => JsValue::from_str(&text),
    }
}

/// `integer` as a JavaScript number; the caller has checked that its
/// magnitude is at most [`SEQ_LIMIT`], so the number holds it exactly.
#[expect(
    clippy::cast_precision_loss,
    reason = "the integer's magnitude is at most 2^53 - 1, which a number holds exactly"
)]
const fn exact(integer: i64) -> f64 {
    integer as f64
}

/// A column as the storage gives it, as the store reads it. workers-rs
/// gives a number that is a whole number within ±[`SEQ_LIMIT`] as an
/// integer, and any other number as a float, which the store hands over as
/// an unreadable `Real`; a blob is an unreadable `Blob`, and a boolean,
/// which workerd's SQL does not give, an unreadable `Boolean`. None of
/// them is one the store writes, and each is refused only when the store
/// reads its column, naming the column, as rusqlite refuses it on the
/// `SQLite` store (`TIDY.md`, "2026-12-31, slice DO2", items 13 and 14;
/// the workers stage's `columns` check). An integer stored beyond
/// ±[`SEQ_LIMIT`] therefore reads as a `Real`: JavaScript cannot give it
/// exactly.
pub(crate) fn read(value: SqlStorageValue) -> Result<Value, Unreadable> {
    let kind = match value {
        SqlStorageValue::Null => return Ok(Value::Null),
        SqlStorageValue::Integer(integer) => return Ok(Value::Integer(integer)),
        SqlStorageValue::String(text) => return Ok(Value::Text(text)),
        SqlStorageValue::Float(_) => "Real",
        SqlStorageValue::Blob(_) => "Blob",
        SqlStorageValue::Boolean(_) => "Boolean",
    };
    Err(Unreadable { kind, utf8: None })
}

impl Database for Sql {
    fn execute(&self, sql: &str, parameters: &[Value]) -> Result<(), Error> {
        self.rows(sql, parameters).map(drop)
    }

    fn query(&self, sql: &str, parameters: &[Value]) -> Result<Vec<Row>, Error> {
        self.rows(sql, parameters)
    }

    /// `body` in `transaction_sync`: committed when it returns `Ok`; when it
    /// returns `Err`, an error is thrown back to the storage, which rolls
    /// the transaction back, and `body`'s error is returned.
    fn transaction<T>(&mut self, body: impl FnOnce(&Self) -> Result<T, Error>) -> Result<T, Error> {
        let this: &Self = self;
        let mut refusal = None;
        let committed = this.storage.transaction_sync(|| match body(this) {
            Ok(done) => Ok(done),
            Err(error) => {
                let thrown = worker::Error::RustError(error.to_string());
                refusal = Some(error);
                Err(thrown)
            }
        });
        match (refusal, committed) {
            (Some(error), _) => Err(error),
            (None, committed) => committed.map_err(storage),
        }
    }
}
