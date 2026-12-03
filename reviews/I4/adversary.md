Commit: 291bd5d1c83bbedf20815d424af5f345cf13969f
Verdict: pass

# Test adversary, slice I4, round 1

Base 6fbc6a0. Go reference: `authorise/filters.go` at d9c89c7. I wrote each
attempt in a scratch worktree and ran
`timeout 120 cargo nextest run -p gotoes-authorise --all-targets` and
`timeout 120 cargo test -p gotoes-authorise --doc` against it. The suite is
68 tests and 6 doc tests, and all of them pass on the commit as it is.

No wrong implementation of class (a), (b) or (c) passed. Two public-surface
changes (attempts 21 and 22) passed every test. The gate's
`scripts/structure-check` refuses both through `public-surface.txt`. They are
listed under their own heading below.

## Attempts

Paths are under `crates/gotoes-authorise/src/`.

### 1. ClientFilters drops match-all filters on conversion (input not kept unchanged)
```diff
 fn try_from(filters: Vec<Filter>) -> Result<Self, Self::Error> {
     validate_client_filters(&filters)?;
+    let mut filters = filters;
+    filters.retain(|f| f != &Filter::default());
     Ok(Self(filters))
```
Caught: `public_api::given_each_refusal_of_a_narrowing_then_its_variant_and_fields_can_be_matched`, `table_tests::given_every_client_list_of_the_table_when_validated_then_the_result_is_gos`, property and table narrowing tests.

### 2. ReadGrant removes adjacent duplicate filters on conversion
```diff
     validate_read_grant(&filters)?;
+    let mut filters = filters;
+    filters.dedup();
     Ok(Self(filters))
```
Caught: 13 tests, among them `intersection_tests::given_the_same_granted_filter_twice_then_its_conjunctions_are_in_the_result_twice` and `tests::given_nine_granted_and_eight_requested_branches_then_the_intersection_is_refused`.

### 3. Client owners checked before the branch count
```diff
 fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError> {
+    for (branch, filter) in filters.iter().enumerate() { if !filter.owners.is_empty() { return Err(ReadFilterError::ClientFilterWithOwners { branch }); } }
```
Caught: `attack_tests::given_a_client_list_at_the_branch_limit_then_it_is_accepted_and_one_more_is_refused`, `attack_tests::given_two_faulty_client_filters_then_the_earlier_one_is_reported`, table tests.

### 4. Grant's missing-owner check made before its selector limits
The `GrantFilterWithoutOwner` check moved above `validate_selector_cardinality`.
Caught: `attack_tests::given_several_faults_in_a_grant_then_the_refusal_is_the_one_go_reaches_first`, `table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos`.

### 5. Aggregate IDs left out of the selector limits
```diff
-        (Selector::AggregateIds, filter.aggregate_ids.len()),
```
Caught: 8 tests, among them `attack_tests::given_a_client_selector_at_the_limit_then_it_is_accepted_and_one_more_is_refused` and `public_api::given_each_refusal_of_a_client_list_then_its_variant_and_fields_can_be_matched`.

### 6. Selector limit counts distinct values
```diff
-        (Selector::SchemaTypes, filter.schema_types.len()),
+        (Selector::SchemaTypes, filter.schema_types.iter().collect::<std::collections::HashSet<_>>().len()),
```
Caught: `tests::given_a_grant_over_a_limit_then_it_is_refused`, `tests::given_a_narrowing_over_a_limit_then_it_is_refused`, the public API test, the `ReadFilterError` doc test, and others.

### 7. Error's Display repeats the refusal's text
```diff
-            Self::ReadFilter(_) => out.write_str("read filters refused"),
+            Self::ReadFilter(r) => write!(out, "read filters refused: {r}"),
```
Caught: `error::tests::given_a_read_filter_refusal_then_it_is_the_source_and_its_text_is_not_repeated`, `public_api::given_a_refusal_then_the_crate_error_holds_it_as_its_source`, the `Error` doc test.

### 8. Error's source() returns None
```diff
-            Self::ReadFilter(refusal) => Some(refusal),
+            Self::ReadFilter(_) => None,
```
Caught: the same two tests and the doc test.

### 9. Error's Display pads and cuts to the width and precision
```diff
-            Self::ReadFilter(_) => out.write_str("read filters refused"),
+            Self::ReadFilter(_) => out.pad("read filters refused"),
```
Caught: `error::tests::given_a_width_and_a_precision_then_the_error_is_written_whole_and_unpadded`.

### 10. Selector's Display pads (the same change on FilterSource has the same test)
```diff
-        out.write_str(match self {
+        out.pad(match self {
```
Caught: `refusal::tests::given_a_width_and_a_precision_then_each_word_is_written_whole_and_unpadded`.

### 11. BranchLimit for a client writes FilterSource's word ("client has ...")
```diff
-                    FilterSource::Client => "client read",
+                    FilterSource::Client => "client",
```
Caught: `tests::given_more_branches_than_the_limit_then_the_refusal_reports_the_limit`, `refusal::tests::given_each_refusal_of_a_client_or_an_intersection_then_its_text_is_the_go_message`, `refusal::tests::given_the_fields_of_a_refusal_then_the_text_holds_them_and_not_the_limits`, table tests.

### 12. narrow intersects even when the client sent no filter
```diff
-    if narrowing.is_empty() {
-        return Ok(grant.to_vec());
-    }
```
Caught: `public_api::given_only_public_items_then_a_grant_and_a_client_list_are_made_and_narrowed`, `intersection_tests::given_no_client_filter_then_the_result_is_the_grant_unshared`, the `narrow` doc test, and others.

### 13. A list copied from the other side is deduplicated when one side is empty
```diff
-        return Ok(requested.to_vec());
+        let mut v = requested.to_vec(); v.dedup(); return Ok(v);
```
Caught: `table_tests::given_every_case_of_the_table_with_a_valid_grant_when_narrowed_then_the_result_is_gos`.

### 14. Owners of a conjunction deduplicated
```diff
-        owners: granted.owners.clone(),
+        owners: { let mut o = granted.owners.clone(); o.dedup(); o },
```
Caught: property test and table narrowing test.

### 15. Wildcard owner matched without regard to case or surrounding blanks
```diff
-    !owner.is_empty() && owner != OWNER_WILDCARD
+    !owner.is_empty() && !owner.eq_ignore_ascii_case(OWNER_WILDCARD) && owner.trim() != OWNER_WILDCARD
```
Caught: `attack_tests::given_an_owner_that_only_resembles_the_wildcard_then_the_grant_is_accepted`, table tests.

### 16. Client filter with only empty owners accepted
```diff
-        if !filter.owners.is_empty() {
+        if filter.owners.iter().any(|o| !o.is_empty()) {
```
Caught: `attack_tests::given_client_owners_then_they_are_refused_whatever_else_the_filter_holds`, table tests.

### 17. Aggregate type dropped when only the grant sets it
```diff
-        (None, other) | (other, None) => Ok(other.cloned()),
+        (None, other) => Ok(other.cloned()),
+        (_, None) => Ok(None),
```
Caught: `value_tests::given_two_aggregate_types_then_they_meet_only_when_equal_or_one_is_absent` and three others.

### 18. List intersection in the client's order
The loop runs over `requested` and keeps the values `granted` holds.
Caught: `value_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grants_order_once_each` and two others.

### 19. Namespaces compared without regard to case
```diff
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty() || granted.eq_ignore_ascii_case(requested) {
```
Caught: `value_tests::given_two_namespaces_then_they_meet_only_when_equal_or_one_is_empty`, property test, table test.

### 20. Equivalent changes, not counted
- The intersection's branch limit checked once after the loop and not on
  each push. The count only grows, so the result is the same; only the
  memory used differs.
- The client branch limit taken from `ReadGrant::MAX_BRANCHES` and not
  `ClientFilters::MAX_BRANCHES`. These are the same constant by
  definition, and `attack_tests::given_the_limits_then_they_are_gos` and
  `public_api::given_only_public_items_then_the_limits_are_numbers_of_filters_and_values`
  pin all four constants.
- The selector limit's owners check skipped for a client. A client filter
  with owners has already been refused by then.

## Changes to the public surface that pass every test

These two change the public surface and break the rule that a grant cannot
exist unchecked. They pass `cargo nextest run`. `scripts/structure-check`
refuses both because `public-surface.txt` no longer matches; I confirmed
this for 21. An author who rewrites `public-surface.txt` gets them past the
gate, and then only the cold reviewer, reading that file against
`MAPPING.md`, stops them. They are not wrong implementations of a behaviour
and so are not given a class. They are listed here for the founder.

### 21. ReadGrant derives Default (a copy of ClientFilters' derive)
```diff
-#[derive(Debug, Clone, PartialEq, Eq)]
+#[derive(Debug, Clone, Default, PartialEq, Eq)]
 pub struct ReadGrant(Vec<Filter>);
```
No test caught it; `structure-check` did. A `compile_fail` doc test,
`ReadGrant::default()`, on `ReadGrant` would refuse it in the tests.

### 22. ReadGrant's field made public
```diff
-pub struct ReadGrant(Vec<Filter>);
+pub struct ReadGrant(pub Vec<Filter>);
```
No test caught it; `structure-check` refuses it through `public-surface.txt`.
A `compile_fail` doc test that builds `ReadGrant(vec![])` would refuse it in
the tests. The same holds for `ClientFilters`.

## Class (c) variants that passed

None.
