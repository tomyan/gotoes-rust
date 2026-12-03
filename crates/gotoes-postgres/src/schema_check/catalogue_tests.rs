//! Tests of the comparison that Go has no test for, written from Go's
//! source: `checkSchema` and `differencesFrom` in `schema_check.go`.

use std::error::Error;

use super::tests::{REFUSED, Rows, TABLE, column, refusal};
use super::{SchemaCheckError, check_schema};
use crate::table_name::tests::table_name;

// From Go's source: where two rows have one name, the map keeps the later.
#[test]
fn given_a_name_reported_twice_then_the_later_row_is_compared() {
    let wrong = column("owner", "integer", true, "", "'default'::text");
    let mut later_wrong = Rows::applied(TABLE);
    later_wrong.columns.push(wrong.clone());
    let mut earlier_wrong = Rows::applied(TABLE);
    earlier_wrong.columns.insert(0, wrong);

    assert_eq!(
        refusal(later_wrong),
        format!("{REFUSED}column owner has type integer, want text")
    );
    assert_eq!(earlier_wrong.check(TABLE), Ok(()));
}

// From Go's source: the comparison looks rows up by name, so their order
// does not matter and the differences come in the definition's order.
#[test]
fn given_the_rows_in_another_order_then_the_result_is_the_same() {
    let mut reversed = Rows::applied(TABLE)
        .without_column("id")
        .without_index("idx_quotes_owner");
    reversed.columns.reverse();
    reversed.indexes.reverse();
    reversed.constraints.reverse();

    assert_eq!(
        refusal(reversed),
        format!("{REFUSED}missing column id; missing index idx_quotes_owner")
    );
}

#[test]
fn the_refusal_is_an_error_with_no_source() {
    let error: Box<dyn Error> =
        Box::new(check_schema(&table_name(TABLE), None).expect_err("there is no table"));

    assert!(error.source().is_none());
}

// A table checked under another table's name has none of the indexes and
// constraints, whose names hold the table's name.
#[test]
fn given_the_rows_of_a_table_of_another_name_then_every_index_and_constraint_is_missing() {
    let error = Rows::applied("carrier_quotes")
        .check(TABLE)
        .expect_err("the names differ");

    let SchemaCheckError::Differs {
        table_name,
        differences,
    } = error
    else {
        panic!("the table exists, so the refusal lists differences");
    };
    assert_eq!(table_name.as_str(), TABLE);
    let wanted: Vec<String> = [
        "index idx_quotes_owner",
        "index idx_quotes_owner_namespace",
        "index idx_quotes_namespace",
        "index idx_quotes_aggregate",
        "index idx_quotes_created",
        "index idx_quotes_schema_type",
        "index idx_quotes_owner_schema_type_seq_desc",
        "index idx_quotes_erasure_expires",
        "constraint quotes_pkey",
        "constraint quotes_unique_event",
    ]
    .iter()
    .map(|name| format!("missing {name}"))
    .collect();
    assert_eq!(differences, wanted);
}
