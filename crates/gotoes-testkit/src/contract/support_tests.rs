//! Tests of the suites' checks.

use super::support::{same, same_ids};

#[test]
fn given_equal_values_then_same_passes() {
    same(&1, &1, "one");
    same_ids(&["a".to_owned()], &["a"], "a");
}

#[test]
#[should_panic(expected = "the count: 1, want 2")]
fn given_different_values_then_same_fails_naming_them() {
    same(&1, &2, "the count");
}

#[test]
#[should_panic(expected = r#"the IDs: ["a"], want ["b"]"#)]
fn given_different_ids_then_same_ids_fails_naming_them() {
    same_ids(&["a".to_owned()], &["b"], "the IDs");
}
