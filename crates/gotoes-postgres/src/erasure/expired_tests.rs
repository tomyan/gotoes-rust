//! Tests of the time-based erasure statements that need no reference file.

use time::OffsetDateTime;

use super::expired::{
    BatchSizeBelowOne, ERASURE_BATCH_SIZE, erase_expired_statement, erasure_overdue_statement,
};
use crate::bound_statement::Parameter;
use crate::fixture_tests::seq;
use crate::table_name::tests::table_name;

const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

// Go: TestEraseExpiredEvents_GivenABatchSizeBelowOne_ThenItIsRefusedNamingIt
// (postgresstore/erasure_run_test.go). The Go test also checks that nothing
// was erased; here there is no statement to run.
#[test]
fn given_a_batch_size_below_one_then_it_is_refused_naming_it() {
    for batch_size in [0, -1] {
        let result = erase_expired_statement(&table_name("events"), NOW, Some(seq(41)), batch_size);

        let error = result.expect_err("a batch size below 1 is refused");
        assert_eq!(error, BatchSizeBelowOne(batch_size));
        assert!(
            error
                .to_string()
                .contains(&format!("batch size {batch_size} is below 1")),
            "{error}"
        );
    }
}

#[test]
fn given_a_batch_size_of_one_then_it_is_accepted() {
    let statement = erase_expired_statement(&table_name("events"), NOW, Some(seq(41)), 1)
        .expect("1 is not below 1");

    assert_eq!(statement.parameters[2], Parameter::BigInt(1));
}

// docs/design/event-storage.md, "Erasure": a run deletes "in batches of
// 1,000", at or below the persisted watermark.
#[test]
fn given_the_runs_batch_size_then_the_statement_limits_to_one_thousand_at_the_watermark() {
    let statement = erase_expired_statement(
        &table_name("events"),
        NOW,
        Some(seq(41)),
        ERASURE_BATCH_SIZE,
    )
    .expect("1,000 is accepted");

    assert_eq!(statement.parameters[1], Parameter::BigInt(41));
    assert_eq!(statement.parameters[2], Parameter::BigInt(1000));
}

// Go wraps and inspects errors as the `error` interface; here the refusals
// are `std::error::Error`, so the store's error type can carry them.
#[test]
fn given_the_refusals_then_each_is_an_error() {
    fn is_error<E: std::error::Error>(_: &E) {}

    is_error(&BatchSizeBelowOne(0));
    is_error(&super::scope::EraseScopeError::Owner);
}

// Go's errors have one text. A width or precision in a format string does
// not change these.
#[test]
fn given_a_format_width_or_precision_then_the_refusal_texts_are_unchanged() {
    let batch = BatchSizeBelowOne(-1);
    let scope = super::scope::EraseScopeError::AggregateId;

    assert_eq!(format!("{batch:>80}"), batch.to_string());
    assert_eq!(format!("{batch:.3}"), batch.to_string());
    assert_eq!(format!("{scope:>80}"), scope.to_string());
    assert_eq!(format!("{scope:.3}"), scope.to_string());
}

/// Founder decision 36: with no persisted watermark the bound is 0, as Go
/// binds it for a store that has none, so the run erases nothing.
#[test]
fn given_no_watermark_then_the_statements_are_bound_at_zero() {
    let erase = erase_expired_statement(&table_name("events"), NOW, None, ERASURE_BATCH_SIZE)
        .expect("1,000 is accepted");
    let overdue = erasure_overdue_statement(&table_name("events"), NOW, None);

    assert_eq!(erase.parameters[1], Parameter::BigInt(0));
    assert_eq!(overdue.parameters[1], Parameter::BigInt(0));
}
