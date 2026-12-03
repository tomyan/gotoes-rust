//! Go's `postgresstore/schema.sql`, the events table for operators who
//! apply schema with their own tooling, against `apply_schema`. The file is
//! copied unchanged from Go commit d9c89c7 to `golden/postgres_schema.sql`.

use super::{connect_in_new_schema, read_catalogue};
use crate::apply_schema;
use crate::table_name::tests::table_name;

const SCHEMA_SQL: &str = include_str!("../../../../golden/postgres_schema.sql");

// Go: TestSchemaSQL_GivenAFreshSchema_WhenApplied_ThenItMatchesApplySchemaColumnByColumnAndIndexByIndex
// (schema_sql_test.go). Each is applied to a table named events in a schema
// of its own, and the two catalogues must agree.
#[tokio::test]
async fn given_a_fresh_schema_when_applied_then_go_schema_sql_matches_apply_schema_column_by_column_and_index_by_index()
 {
    // Given
    let mut from_apply = connect_in_new_schema().await;
    let from_file = connect_in_new_schema().await;

    // When
    apply_schema(&mut from_apply, &table_name("events"))
        .await
        .expect("apply");
    from_file
        .batch_execute(SCHEMA_SQL)
        .await
        .expect("run Go's schema.sql");

    // Then
    let want = read_catalogue(&from_apply, &table_name("events")).await;
    assert!(!want.columns.is_empty());
    assert!(!want.indexes.is_empty());
    assert_eq!(
        read_catalogue(&from_file, &table_name("events")).await,
        want
    );
}
