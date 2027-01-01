//! How values are bound to the storage and read from it: integers above
//! the sequence limit as text, and every column type the store does not
//! write handed over as unreadable, refused when its column is read. Not
//! in Go, which has no Durable Object store.

use std::sync::Arc;

use worker::SqlStorageValue;

use super::{Binding, binding, read};
use crate::common::database::{Columns, Unreadable};
use crate::common::{Row, Value};
use crate::{Error, SEQ_LIMIT};

#[test]
fn given_integers_within_the_limit_then_they_are_bound_as_numbers() {
    for integer in [0, 1, -1, 1_804_075_200, SEQ_LIMIT, -SEQ_LIMIT] {
        let value = Value::Integer(integer);
        let bound = binding(&value);

        let Binding::Number(number) = bound else {
            unreachable!("{integer} was bound as {bound:?}");
        };
        assert_eq!(number.to_string(), integer.to_string());
    }
}

#[test]
fn given_integers_beyond_the_limit_then_they_are_bound_as_their_decimal_text() {
    for integer in [SEQ_LIMIT + 1, -SEQ_LIMIT - 1, i64::MAX, i64::MIN] {
        assert_eq!(
            binding(&Value::Integer(integer)),
            Binding::Text(integer.to_string().into())
        );
    }
}

#[test]
fn given_text_and_null_then_they_are_bound_as_they_are() {
    assert_eq!(binding(&Value::Null), Binding::Null);
    assert_eq!(
        binding(&Value::Text("quotes".to_owned())),
        Binding::Text("quotes".into())
    );
}

#[test]
fn given_the_columns_the_store_writes_then_they_are_read() {
    assert_eq!(read(SqlStorageValue::Null), Ok(Value::Null));
    assert_eq!(
        read(SqlStorageValue::Integer(SEQ_LIMIT)),
        Ok(Value::Integer(SEQ_LIMIT))
    );
    assert_eq!(
        read(SqlStorageValue::String("delivery-1".to_owned())),
        Ok(Value::Text("delivery-1".to_owned()))
    );
}

#[test]
fn given_a_column_the_store_does_not_write_then_it_is_unreadable_as_its_kind() {
    for (value, kind) in [
        (SqlStorageValue::Float(9_007_199_254_740_992.0), "Real"),
        (SqlStorageValue::Float(0.5), "Real"),
        (SqlStorageValue::Blob(vec![1]), "Blob"),
        (SqlStorageValue::Boolean(true), "Boolean"),
    ] {
        assert_eq!(
            read(value.clone()),
            Err(Unreadable { kind, utf8: None }),
            "{value:?}"
        );
    }
}

/// The values of one row as `Sql::rows` makes it: each column read, the
/// columns named as the cursor names them.
fn row(values: Vec<SqlStorageValue>) -> Columns {
    let names: Arc<[String]> = ["seq", "erasure", "actor"].map(str::to_owned).into();
    Columns::new(Row::new(values.into_iter().map(read).collect(), names))
}

// A real, a blob or a boolean refuses the read only when the store reaches
// its column, naming it in rusqlite's words, as on the SQLite store; a
// column before it is read (TIDY.md, "2026-12-31, slice DO2", items 13 and
// 14: W1 to W3 of reviews/DO2/adversary.md; the workers stage's `columns`
// check runs the same on workerd).
#[test]
fn given_a_row_with_an_unreadable_column_then_the_read_refuses_it_when_it_reaches_it() {
    for (value, kind) in [
        (SqlStorageValue::Float(1.5), "Real"),
        (SqlStorageValue::Blob(vec![0]), "Blob"),
        (SqlStorageValue::Boolean(false), "Boolean"),
    ] {
        let mut columns = row(vec![
            SqlStorageValue::Integer(1),
            value,
            SqlStorageValue::Blob(vec![0]),
        ]);

        assert_eq!(columns.integer(), Ok(1));
        assert_eq!(
            columns.optional_integer(),
            Err(Error::Storage {
                detail: format!("Invalid column type {kind} at index: 1, name: erasure")
            })
        );
    }
}

#[test]
fn given_a_row_whose_first_wrong_column_is_text_then_a_later_blob_does_not_refuse_it_first() {
    let mut columns = row(vec![
        SqlStorageValue::Integer(1),
        SqlStorageValue::String("yes".to_owned()),
        SqlStorageValue::Blob(vec![0]),
    ]);

    assert_eq!(columns.integer(), Ok(1));
    assert_eq!(
        columns.integer(),
        Err(Error::Storage {
            detail: "Invalid column type Text at index: 1, name: erasure".to_owned()
        })
    );
}
