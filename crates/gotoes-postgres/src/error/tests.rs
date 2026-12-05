//! Tests for the crate's error enum.

use std::error::Error as _;

use gotoes::{StoreError, StoreErrorKind};

use crate::{Error, TableName, TableNameError};

#[test]
fn given_a_refused_table_name_then_the_error_holds_it_with_its_text_and_no_source() {
    let refusal = TableName::try_from("Quotes").expect_err("refused");

    let error = Error::from(refusal.clone());

    assert_eq!(error.to_string(), refusal.to_string());
    assert!(error.source().is_none());
    assert!(matches!(&error, Error::TableName(held) if *held == refusal));
}

#[test]
fn given_a_refused_table_name_then_the_question_mark_converts_it() {
    fn parse(text: &str) -> Result<TableName, Error> {
        Ok(text.parse::<TableName>()?)
    }

    let error = parse("").expect_err("refused");

    assert!(matches!(error, Error::TableName(TableNameError::Empty)));
    assert!(parse("carrier_quotes").is_ok());
}

// No Go test: Go's table name errors are untyped and none of the sentinels
// of `errors.go`, so `errors.Is` reports false for every sentinel. Slice
// I5b; founder decision 4.
#[test]
fn given_each_refused_table_name_then_its_kind_is_other_alone_and_in_the_crate_error() {
    let refusals = ["", "Quotes", &"q".repeat(63)]
        .map(|name| TableName::try_from(name).expect_err("each of the three rules refuses one"));
    let rules = refusals.each_ref().map(|refusal| match refusal {
        TableNameError::Empty => "empty",
        TableNameError::InvalidByte { .. } => "byte",
        TableNameError::DerivedNameTooLong { .. } => "length",
    });
    assert_eq!(rules, ["empty", "byte", "length"]);

    let kinds = refusals.each_ref().map(StoreError::kind);
    let errors = refusals.map(Error::from);
    let error_kinds = errors.each_ref().map(StoreError::kind);
    let closed = errors.each_ref().map(StoreError::is_store_closed);

    assert_eq!(kinds, [StoreErrorKind::Other; 3]);
    assert_eq!(error_kinds, [StoreErrorKind::Other; 3]);
    assert_eq!(closed, [false; 3]);
}
