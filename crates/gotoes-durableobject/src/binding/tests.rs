//! How values are bound to the storage and read from it: integers above
//! the sequence limit as text, and every column type the store does not
//! write refused. Not in Go, which has no Durable Object store.

use worker::SqlStorageValue;

use super::{Binding, binding, read};
use crate::common::Value;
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
fn given_a_column_the_store_does_not_write_then_it_is_storage() {
    for value in [
        SqlStorageValue::Float(9_007_199_254_740_992.0),
        SqlStorageValue::Float(0.5),
        SqlStorageValue::Boolean(true),
        SqlStorageValue::Blob(vec![1]),
    ] {
        let read = read(value.clone());

        assert!(
            matches!(&read, Err(Error::Storage { detail }) if detail.contains("not an integer within ±9007199254740991, text or NULL")),
            "{value:?}: {read:?}"
        );
    }
}
