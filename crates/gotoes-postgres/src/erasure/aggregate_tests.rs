use gotoes::{EraseScope, EraseScopeError};

use super::aggregate::erase_aggregate_statement;
use crate::bound_statement::Parameter;
use crate::table_name::tests::table_name;

// Go: TestPostgresEraseAggregateEventsRejectsEmptyParametersWithoutDeleting
// (postgresstore/erase_aggregate_test.go) and
// TestEraseAggregateEventsRejectsEmptyParametersWithoutDeleting
// (memorystore/erase_aggregate_test.go), the same table. Go asserts an
// error and that nothing was deleted; here the scope the statement takes
// cannot be made with an empty parameter (founder decision 48), so there
// is no statement to run. That nothing is deleted is checked against the
// store in `database_tests::erasure_tests`.
#[test]
fn given_one_parameter_empty_then_no_scope_is_made_and_there_is_no_statement() {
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
        let scope = EraseScope::new(owner, namespace, aggregate_type, aggregate_id);

        assert_eq!(scope, Err(expected), "{name}");
    }
}

// Go: eraseAggregateEvents binds the owner, namespace, aggregate type and
// aggregate ID as $1 to $4, in that order.
#[test]
fn given_a_scope_then_its_four_values_are_bound_in_gos_order() {
    let scope =
        EraseScope::new("family-a", "dino", "child_log", "child-1").expect("every value is set");

    let statement = erase_aggregate_statement(&table_name("events"), &scope);

    assert_eq!(
        statement.parameters,
        ["family-a", "dino", "child_log", "child-1"].map(|value| Parameter::Text(value.to_owned()))
    );
    assert!(
        statement.sql.contains("DELETE FROM events"),
        "{}",
        statement.sql
    );
    assert!(
        statement.sql.ends_with("RETURNING seq"),
        "{}",
        statement.sql
    );
}
