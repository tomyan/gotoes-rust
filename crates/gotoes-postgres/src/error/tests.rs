//! Tests for the crate's error enum.

use std::error::Error as _;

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
