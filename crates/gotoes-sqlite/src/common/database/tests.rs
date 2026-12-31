//! The error for a column of the wrong type, in rusqlite's words: the
//! column's type, its index and its name. Not in Go, which has no `SQLite`
//! store; the text is rusqlite's, as the `SQLite` store gave it before its
//! rows were read through this reader (slice DO2's adversary review, round
//! 2, N2 and N3).

use std::sync::Arc;

use super::{Columns, Row, Unreadable, Value};
use crate::Error;

/// A row of one column, named `version`, holding `cell`.
fn one(cell: Result<Value, Unreadable>) -> Columns {
    let names: Arc<[String]> = Arc::new(["version".to_owned()]);
    Columns::new(Row::new(vec![cell], names))
}

/// The `Storage` error with `detail`.
fn storage(detail: &str) -> Result<(), Error> {
    Err(Error::Storage {
        detail: detail.to_owned(),
    })
}

#[test]
fn given_a_null_where_an_integer_or_text_is_wanted_then_its_type_is_null() {
    assert_eq!(
        one(Ok(Value::Null)).integer().map(drop),
        storage("Invalid column type Null at index: 0, name: version")
    );
    assert_eq!(
        one(Ok(Value::Null)).text().map(drop),
        storage("Invalid column type Null at index: 0, name: version")
    );
}

#[test]
fn given_an_integer_where_text_is_wanted_then_its_type_is_integer() {
    assert_eq!(
        one(Ok(Value::Integer(5))).text().map(drop),
        storage("Invalid column type Integer at index: 0, name: version")
    );
    assert_eq!(
        one(Ok(Value::Integer(5))).optional_text().map(drop),
        storage("Invalid column type Integer at index: 0, name: version")
    );
}

#[test]
fn given_text_where_an_integer_is_wanted_then_its_type_is_text() {
    assert_eq!(
        one(Ok(Value::Text("one".to_owned())))
            .optional_integer()
            .map(drop),
        storage("Invalid column type Text at index: 0, name: version")
    );
}

#[test]
fn given_an_unreadable_column_then_it_is_refused_with_its_type_or_its_utf8_error() {
    let real = || {
        one(Err(Unreadable {
            kind: "Real",
            utf8: None,
        }))
    };
    let not_utf8 = || {
        one(Err(Unreadable {
            kind: "Text",
            utf8: Some("invalid utf-8".to_owned()),
        }))
    };

    assert_eq!(
        real().text().map(drop),
        storage("Invalid column type Real at index: 0, name: version")
    );
    assert_eq!(
        not_utf8().integer().map(drop),
        storage("Invalid column type Text at index: 0, name: version")
    );
    assert_eq!(not_utf8().text().map(drop), storage("invalid utf-8"));
    assert_eq!(
        not_utf8().optional_text().map(drop),
        storage("invalid utf-8")
    );
}
