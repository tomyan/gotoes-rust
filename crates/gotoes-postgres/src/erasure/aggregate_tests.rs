//! Tests of the erase-aggregate statement and its scope rule that need no
//! reference file.

use super::aggregate::erase_aggregate_statement;
use super::scope::{EraseScopeError, validate_erase_scope};
use crate::table_name::tests::table_name;

// Go: TestPostgresEraseAggregateEventsRejectsEmptyParametersWithoutDeleting
// (postgresstore/erase_aggregate_test.go) and
// TestEraseAggregateEventsRejectsEmptyParametersWithoutDeleting
// (memorystore/erase_aggregate_test.go), the same table. Go asserts an
// error and that nothing was deleted; here the error is the named one and
// there is no statement to run.
#[test]
fn given_one_parameter_empty_then_the_erase_is_refused_and_there_is_no_statement() {
    let cases = [
        (
            "empty owner",
            ["", "dino", "child_log", "child-1"],
            EraseScopeError::Owner,
        ),
        (
            "empty namespace",
            ["family-a", "", "child_log", "child-1"],
            EraseScopeError::Namespace,
        ),
        (
            "empty aggregate type",
            ["family-a", "dino", "", "child-1"],
            EraseScopeError::AggregateType,
        ),
        (
            "empty aggregate ID",
            ["family-a", "dino", "child_log", ""],
            EraseScopeError::AggregateId,
        ),
    ];
    for (name, [owner, namespace, aggregate_type, aggregate_id], expected) in cases {
        let checked = validate_erase_scope(owner, namespace, aggregate_type, aggregate_id);
        let statement = erase_aggregate_statement(
            &table_name("events"),
            owner,
            namespace,
            aggregate_type,
            aggregate_id,
        );

        assert_eq!(checked, Err(expected), "{name}");
        assert_eq!(statement, Err(expected), "{name}");
    }
}

// internal/store/erase.go: the error text names the parameter.
#[test]
fn given_each_refusal_then_its_text_is_gos() {
    let texts = [
        (EraseScopeError::Owner, "erase owner is required"),
        (EraseScopeError::Namespace, "erase namespace is required"),
        (
            EraseScopeError::AggregateType,
            "erase aggregate type is required",
        ),
        (
            EraseScopeError::AggregateId,
            "erase aggregate ID is required",
        ),
    ];
    for (error, text) in texts {
        assert_eq!(error.to_string(), text);
    }
}

#[test]
fn given_several_parameters_empty_then_the_first_in_gos_order_is_named() {
    assert_eq!(
        validate_erase_scope("", "", "", ""),
        Err(EraseScopeError::Owner)
    );
    assert_eq!(
        validate_erase_scope("o", "", "", ""),
        Err(EraseScopeError::Namespace)
    );
    assert_eq!(
        validate_erase_scope("o", "n", "", ""),
        Err(EraseScopeError::AggregateType)
    );
    assert_eq!(
        validate_erase_scope("o", "n", "t", ""),
        Err(EraseScopeError::AggregateId)
    );
    assert_eq!(validate_erase_scope("o", "n", "t", "i"), Ok(()));
}
