Commit: 3f8b0c7be5a9d5fea94543c7b414da382b99d448
Verdict: pass

# Test adversary: slice C1 (read-filter rules, crates/gotoes-authorise)

Base b00c5b6c97a19e7d702580185d1ef3b4e2c8c247. Pass rule: `.claude/agents/test-adversary.md`
at the reviewed commit (class (c) and bound-only variants are listed and do not fail the slice).

Method: a scratch work tree at the reviewed commit. Each variant was applied to
`crates/gotoes-authorise/src/read_filters.rs` or `src/error.rs`, formatted with
`cargo fmt --all`, and judged by `timeout 200 cargo nextest run -p gotoes-authorise --no-fail-fast`
(CARGO_TARGET_DIR unset). The unmodified commit passes 59 of 59 tests.

77 variants were tried:

- 22 re-tries of the earlier round's survivors (R01 to R22): the 16 class (b) variants, the
  class (c) i25, and the five bound-only ones. Every class (b) and class (c) survivor of the
  earlier round is now caught, and so are three of the five bound-only ones (R18 to R20: the
  tests now use 19-byte namespaces, 35-byte IDs and a 200-value granted list); R21 and R22
  (the `% 256` wraps) still pass and are listed below. Most of them are caught by two or three tests: the new rows in
  `value_tests.rs` / `attack_tests.rs` / `error/tests.rs`, the regenerated golden table, and the
  generated-input property in `property_tests.rs`.
- 55 fresh variants (F, G, B series).
- Result: 67 caught, 7 passed only by a bound beyond every size the tests use, 3 found to be
  equivalent to the slice's code. **No class (a), (b) or (c) wrong implementation passed.**

The property test `given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`
is the test that refuses whole families: any comparison that is not byte for byte on the
alphabet `a b A " " "\t" "a " " a" "a/" "*" ""` (trimming, case folding, blank-as-empty,
`*`-as-any, prefix or suffix, keeping one side on a mismatch) fails it, independently of Go's
table, because its oracle is `gotoes::Filter::matches`. It does not see result order,
de-duplication, error order or limits; those are held by the golden table and the boundary tests,
which caught every such variant tried.

## Wrong implementations that passed

None of class (a), (b) or (c).

## Passed only by a bound beyond every size the tests use (do not count)

The tests cover ranges of sizes, not one example: grant branch counts 1 to 200 and client branch
counts 0 to 66 (golden table and `attack_tests.rs`), selector counts 0 to 5 and 99 to 103,
granted value lists of up to 200 values, namespaces and aggregate types of 0 to 19 bytes with
pairs differing only in the last byte (take(N) for N up to 19 is caught; B06 below), list values
up to 35 bytes differing in the last byte. Each variant below is also a deliberate edit (a
`% 256` wrap or a `take(N)` cut); a truncating `as u8` cast, the careless form of a wrap, is
refused by the gate's `clippy::pedantic` (`cast_possible_truncation`).
Optional tests that would refuse each: 300 client filters, 300 grant filters, a selector of 300
values, namespaces / aggregate types / list values of 64 bytes differing in the last byte, a
granted list of 300 values with the requested value last.

### R21_client_branches_mod256

Caught by: none.

```diff
@@ -72,7 +72,7 @@ fn is_concrete(owner: &str) -> bool {
 /// The first rule broken, in this order: the number of filters; then, for
 /// each filter in turn, its naming no owner and its selector limits.
 pub fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError> {
-    if filters.len() > MAX_FILTER_BRANCHES {
+    if filters.len() % 256 > MAX_FILTER_BRANCHES {
         return Err(ReadFilterError::ClientBranchLimit {
             branches: filters.len(),
             limit: MAX_FILTER_BRANCHES,
```

### R22_selector_mod256

Caught by: none.

```diff
@@ -100,7 +100,7 @@ fn validate_selector_cardinality(
         ("aggregate IDs", filter.aggregate_ids.len()),
     ];
     for (selector, values) in selectors {
-        if values > MAX_SELECTOR_VALUES {
+        if values % 256 > MAX_SELECTOR_VALUES {
             return Err(ReadFilterError::SelectorLimit {
                 source,
                 branch,
```

### B04_grant_branches_mod256

Caught by: none.

```diff
@@ -40,7 +40,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
     if filters.is_empty() {
         return Err(ReadFilterError::EmptyGrant);
     }
-    if filters.len() > MAX_FILTER_BRANCHES {
+    if filters.len() % 256 > MAX_FILTER_BRANCHES {
         return Err(ReadFilterError::GrantBranchLimit {
             branches: filters.len(),
             limit: MAX_FILTER_BRANCHES,
```

### B01_ns_take20

Caught by: none.

```diff
@@ -177,7 +177,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
 fn intersect_value(granted: &str, requested: &str) -> Result<String, Impossible> {
     if granted.is_empty() {
         Ok(requested.to_owned())
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty() || granted.bytes().take(20).eq(requested.bytes().take(20)) {
         Ok(granted.to_owned())
     } else {
         Err(Impossible)
```

### B02_list_take40

Caught by: none.

```diff
@@ -210,7 +210,11 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
     }
     let mut intersection: Vec<String> = Vec::new();
     for value in granted {
-        if requested.contains(value) && !intersection.contains(value) {
+        if requested
+            .iter()
+            .any(|other| other.bytes().take(40).eq(value.bytes().take(40)))
+            && !intersection.contains(value)
+        {
             intersection.push(value.clone());
         }
     }
```

### B03_granted_take256

Caught by: none.

```diff
@@ -209,7 +209,7 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
         return Ok(granted.to_vec());
     }
     let mut intersection: Vec<String> = Vec::new();
-    for value in granted {
+    for value in granted.iter().take(256) {
         if requested.contains(value) && !intersection.contains(value) {
             intersection.push(value.clone());
         }
```

### B05_type_take20

Caught by: none.

```diff
@@ -193,7 +193,11 @@ fn intersect_optional_value(
 ) -> Result<Option<String>, Impossible> {
     match (granted, requested) {
         (None, other) | (other, None) => Ok(other.cloned()),
-        (Some(granted), Some(requested)) if granted == requested => Ok(Some(granted.clone())),
+        (Some(granted), Some(requested))
+            if granted.bytes().take(20).eq(requested.bytes().take(20)) =>
+        {
+            Ok(Some(granted.clone()))
+        }
         _ => Err(Impossible),
     }
 }
```

## Attempts that turned out equivalent to the slice's code (not faults)

- F07: the intersection limit checked once after the loop instead of on each push. Same
  result for every input; only the work done on an over-limit input differs (at most
  grant.len() x 64 pairs, since the client list is validated to 64 first).
- F20: on equal namespaces, return the requested copy instead of the granted one. Equal strings.
- G28: a per-granted-filter cut that can never trigger before the global limit does.

### F07_limit_after_loop

```diff
@@ -141,13 +141,13 @@ pub fn intersect_read_filters(
                 continue;
             };
             effective.push(conjunction);
-            if effective.len() > MAX_FILTER_BRANCHES {
-                return Err(ReadFilterError::IntersectionBranchLimit {
-                    limit: MAX_FILTER_BRANCHES,
-                });
-            }
         }
     }
+    if effective.len() > MAX_FILTER_BRANCHES {
+        return Err(ReadFilterError::IntersectionBranchLimit {
+            limit: MAX_FILTER_BRANCHES,
+        });
+    }
     if effective.is_empty() {
         return Err(ReadFilterError::EmptyIntersection);
     }
```

### F20_ns_wins_requested_on_equal

```diff
@@ -177,8 +177,10 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
 fn intersect_value(granted: &str, requested: &str) -> Result<String, Impossible> {
     if granted.is_empty() {
         Ok(requested.to_owned())
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty() {
         Ok(granted.to_owned())
+    } else if granted == requested {
+        Ok(requested.to_owned())
     } else {
         Err(Impossible)
     }
```

### G28_limit_per_grant_filter

```diff
@@ -136,7 +136,11 @@ pub fn intersect_read_filters(
     }
     let mut effective = Vec::new();
     for granted in grant {
+        let start = effective.len();
         for requested in narrowing {
+            if effective.len() - start > MAX_FILTER_BRANCHES {
+                break;
+            }
             let Ok(conjunction) = intersect_read_filter(granted, requested) else {
                 continue;
             };
```

## Caught attempts

Each with every test that failed (the runs used `--no-fail-fast`). B06 is the aggregate-type
`take(N)` cut for N = 6, 7, 9, 12 and 16, run as five variants.

### R01_ns_granted_blank_is_empty

Caught by: `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_a_blank_padded_or_wildcard_namespace_then_it_is_a_value_like_any_other`

```diff
@@ -175,7 +175,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
 /// Two values of which an empty one matches everything: the one that is
 /// set, or the value both are.
 fn intersect_value(granted: &str, requested: &str) -> Result<String, Impossible> {
-    if granted.is_empty() {
+    if granted.trim().is_empty() {
         Ok(requested.to_owned())
     } else if requested.is_empty() || granted == requested {
         Ok(granted.to_owned())
```

### R02_ns_requested_blank_is_empty

Caught by: `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_a_blank_padded_or_wildcard_namespace_then_it_is_a_value_like_any_other`

```diff
@@ -177,7 +177,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
 fn intersect_value(granted: &str, requested: &str) -> Result<String, Impossible> {
     if granted.is_empty() {
         Ok(requested.to_owned())
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.trim().is_empty() || granted == requested {
         Ok(granted.to_owned())
     } else {
         Err(Impossible)
```

### R03_ns_trim_end

Caught by: `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_a_blank_padded_or_wildcard_namespace_then_it_is_a_value_like_any_other`

```diff
@@ -177,7 +177,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
 fn intersect_value(granted: &str, requested: &str) -> Result<String, Impossible> {
     if granted.is_empty() {
         Ok(requested.to_owned())
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty() || granted.trim_end() == requested.trim_end() {
         Ok(granted.to_owned())
     } else {
         Err(Impossible)
```

### R04_ns_trailing_slash

Caught by: `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_a_blank_padded_or_wildcard_namespace_then_it_is_a_value_like_any_other`

```diff
@@ -177,7 +177,9 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
 fn intersect_value(granted: &str, requested: &str) -> Result<String, Impossible> {
     if granted.is_empty() {
         Ok(requested.to_owned())
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty()
+        || granted.trim_end_matches('/') == requested.trim_end_matches('/')
+    {
         Ok(granted.to_owned())
     } else {
         Err(Impossible)
```

### R05_ns_nul

Caught by: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_a_blank_padded_or_wildcard_namespace_then_it_is_a_value_like_any_other`

```diff
@@ -177,7 +177,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
 fn intersect_value(granted: &str, requested: &str) -> Result<String, Impossible> {
     if granted.is_empty() {
         Ok(requested.to_owned())
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty() || granted.split('\0').next() == requested.split('\0').next() {
         Ok(granted.to_owned())
     } else {
         Err(Impossible)
```

### R06_type_granted_blank_absent

Caught by: `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_a_blank_padded_or_wildcard_aggregate_type_then_it_is_a_value_like_any_other`

```diff
@@ -191,6 +191,7 @@ fn intersect_optional_value(
     granted: Option<&String>,
     requested: Option<&String>,
 ) -> Result<Option<String>, Impossible> {
+    let granted = granted.filter(|value| value.is_empty() || !value.trim().is_empty());
     match (granted, requested) {
         (None, other) | (other, None) => Ok(other.cloned()),
         (Some(granted), Some(requested)) if granted == requested => Ok(Some(granted.clone())),
```

### R07_type_requested_blank_absent

Caught by: `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_a_blank_padded_or_wildcard_aggregate_type_then_it_is_a_value_like_any_other`

```diff
@@ -191,6 +191,7 @@ fn intersect_optional_value(
     granted: Option<&String>,
     requested: Option<&String>,
 ) -> Result<Option<String>, Impossible> {
+    let requested = requested.filter(|value| value.is_empty() || !value.trim().is_empty());
     match (granted, requested) {
         (None, other) | (other, None) => Ok(other.cloned()),
         (Some(granted), Some(requested)) if granted == requested => Ok(Some(granted.clone())),
```

### R08_list_granted_all_blank_any

Caught by: `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_a_blank_or_padded_list_value_then_it_is_a_value_like_any_other`

```diff
@@ -202,7 +202,10 @@ fn intersect_optional_value(
 /// a copy of the other as it is. Otherwise the granted values that are
 /// also requested, in the granted order, each once.
 fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<String>, Impossible> {
-    if granted.is_empty() {
+    if granted
+        .iter()
+        .all(|value| !value.is_empty() && value.trim().is_empty())
+    {
         return Ok(requested.to_vec());
     }
     if requested.is_empty() {
```

### R09_list_requested_all_blank_any

Caught by: `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_a_blank_or_padded_list_value_then_it_is_a_value_like_any_other`

```diff
@@ -205,7 +205,10 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
     if granted.is_empty() {
         return Ok(requested.to_vec());
     }
-    if requested.is_empty() {
+    if requested
+        .iter()
+        .all(|value| !value.is_empty() && value.trim().is_empty())
+    {
         return Ok(granted.to_vec());
     }
     let mut intersection: Vec<String> = Vec::new();
```

### R10_list_trim_start

Caught by: `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_a_blank_or_padded_list_value_then_it_is_a_value_like_any_other`

```diff
@@ -210,7 +210,11 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
     }
     let mut intersection: Vec<String> = Vec::new();
     for value in granted {
-        if requested.contains(value) && !intersection.contains(value) {
+        if requested
+            .iter()
+            .any(|other| other.trim_start() == value.trim_start())
+            && !intersection.contains(value)
+        {
             intersection.push(value.clone());
         }
     }
```

### R11_list_granted_star_any

Caught by: `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_the_owner_wildcard_in_a_list_then_it_is_a_value_like_any_other`

```diff
@@ -202,7 +202,7 @@ fn intersect_optional_value(
 /// a copy of the other as it is. Otherwise the granted values that are
 /// also requested, in the granted order, each once.
 fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<String>, Impossible> {
-    if granted.is_empty() {
+    if granted.is_empty() || granted.iter().any(|value| value == "*") {
         return Ok(requested.to_vec());
     }
     if requested.is_empty() {
```

### R12_list_requested_star_any

Caught by: `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_the_owner_wildcard_in_a_list_then_it_is_a_value_like_any_other`

```diff
@@ -205,7 +205,7 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
     if granted.is_empty() {
         return Ok(requested.to_vec());
     }
-    if requested.is_empty() {
+    if requested.is_empty() || requested.iter().any(|value| value == "*") {
         return Ok(granted.to_vec());
     }
     let mut intersection: Vec<String> = Vec::new();
```

### R13_client_blank_owners_accepted

Caught by: `read_filters::attack_tests::given_client_owners_then_they_are_refused_whatever_else_the_filter_holds`

```diff
@@ -79,7 +79,11 @@ pub fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError
         });
     }
     for (branch, filter) in filters.iter().enumerate() {
-        if !filter.owners.is_empty() {
+        if filter
+            .owners
+            .iter()
+            .any(|owner| owner.is_empty() || !owner.trim().is_empty())
+        {
             return Err(ReadFilterError::ClientFilterWithOwners { branch });
         }
         validate_selector_cardinality("client", branch, filter)?;
```

### R14_owner_tab_wildcard

Caught by: `read_filters::attack_tests::given_an_owner_that_only_resembles_the_wildcard_then_the_grant_is_accepted`

```diff
@@ -60,7 +60,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
 
 /// True for an owner that names one owner: not empty and not the wildcard.
 fn is_concrete(owner: &str) -> bool {
-    !owner.is_empty() && owner != OWNER_WILDCARD
+    !owner.is_empty() && owner.trim_matches('\t') != OWNER_WILDCARD
 }
 
 /// Checks the filters a client sent to narrow its read: at most
```

### R15_display_pad_empty_intersection

Caught by: `error::tests::given_a_width_and_a_precision_then_every_refusal_is_written_whole_and_unpadded`

```diff
@@ -102,7 +102,7 @@ impl fmt::Display for ReadFilterError {
                 out,
                 "read filter intersection exceeds the {limit}-branch limit"
             ),
-            Self::EmptyIntersection => write!(out, "read filter intersection is empty"),
+            Self::EmptyIntersection => out.pad("read filter intersection is empty"),
         }
     }
 }
```

### R16_display_pad_empty_grant

Caught by: `error::tests::given_a_width_and_a_precision_then_every_refusal_is_written_whole_and_unpadded`

```diff
@@ -70,7 +70,7 @@ pub enum ReadFilterError {
 impl fmt::Display for ReadFilterError {
     fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
         match self {
-            Self::EmptyGrant => write!(out, "read grant must contain at least one filter"),
+            Self::EmptyGrant => out.pad("read grant must contain at least one filter"),
             Self::GrantBranchLimit { branches, limit } => {
                 write!(out, "read grant has {branches} branches; limit is {limit}")
             }
```

### R17_multi_owner_dup_grant_dropped

Caught by: `read_filters::intersection_tests::given_the_same_granted_filter_twice_then_its_conjunctions_are_in_the_result_twice`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -135,7 +135,10 @@ pub fn intersect_read_filters(
         return Ok(grant.to_vec());
     }
     let mut effective = Vec::new();
-    for granted in grant {
+    for (index, granted) in grant.iter().enumerate() {
+        if grant[..index].contains(granted) && granted.owners.len() > 1 {
+            continue;
+        }
         for requested in narrowing {
             let Ok(conjunction) = intersect_read_filter(granted, requested) else {
                 continue;
```

### R18_ns_take16

Caught by: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_two_namespaces_then_they_meet_only_when_equal_or_one_is_empty`

```diff
@@ -177,7 +177,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
 fn intersect_value(granted: &str, requested: &str) -> Result<String, Impossible> {
     if granted.is_empty() {
         Ok(requested.to_owned())
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty() || granted.bytes().take(16).eq(requested.bytes().take(16)) {
         Ok(granted.to_owned())
     } else {
         Err(Impossible)
```

### R19_list_take32

Caught by: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_long_list_values_that_differ_in_the_last_byte_then_they_do_not_meet`

```diff
@@ -210,7 +210,11 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
     }
     let mut intersection: Vec<String> = Vec::new();
     for value in granted {
-        if requested.contains(value) && !intersection.contains(value) {
+        if requested
+            .iter()
+            .any(|other| other.bytes().take(32).eq(value.bytes().take(32)))
+            && !intersection.contains(value)
+        {
             intersection.push(value.clone());
         }
     }
```

### R20_list_granted_take128

Caught by: `read_filters::value_tests::given_long_list_values_that_differ_in_the_last_byte_then_they_do_not_meet`

```diff
@@ -209,7 +209,7 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
         return Ok(granted.to_vec());
     }
     let mut intersection: Vec<String> = Vec::new();
-    for value in granted {
+    for value in granted.iter().take(128) {
         if requested.contains(value) && !intersection.contains(value) {
             intersection.push(value.clone());
         }
```

### F01_empty_intersection_ok

Caught by: `given_each_refusal_of_an_intersection_then_its_variant_and_fields_can_be_matched`, `read_filters::intersection_tests::given_a_grant_that_is_not_valid_then_intersection_does_not_refuse_it`, `read_filters::intersection_tests::given_one_selector_that_cannot_be_met_then_the_others_do_not_save_the_conjunction`, `read_filters::intersection_tests::given_pairs_that_cannot_be_met_then_they_do_not_count_towards_the_branch_limit`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::tests::given_a_client_filter_outside_the_grant_then_the_empty_intersection_is_refused`, `read_filters::value_tests::given_a_blank_or_padded_list_value_then_it_is_a_value_like_any_other`, `read_filters::value_tests::given_a_blank_padded_or_wildcard_aggregate_type_then_it_is_a_value_like_any_other`, `read_filters::value_tests::given_a_blank_padded_or_wildcard_namespace_then_it_is_a_value_like_any_other`, `read_filters::value_tests::given_long_list_values_that_differ_in_the_last_byte_then_they_do_not_meet`, `read_filters::value_tests::given_the_owner_wildcard_in_a_list_then_it_is_a_value_like_any_other`, `read_filters::value_tests::given_two_aggregate_types_then_they_meet_only_when_equal_or_one_is_absent`, `read_filters::value_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grants_order_once_each`, `read_filters::value_tests::given_two_namespaces_then_they_meet_only_when_equal_or_one_is_empty`

```diff
@@ -148,9 +148,7 @@ pub fn intersect_read_filters(
             }
         }
     }
-    if effective.is_empty() {
-        return Err(ReadFilterError::EmptyIntersection);
-    }
+
     Ok(effective)
 }
 
```

### F02_total_selector_across_client_branches

Caught by: `given_each_refusal_of_a_client_list_then_its_variant_and_fields_can_be_matched`, `read_filters::attack_tests::given_a_client_selector_at_the_limit_then_it_is_accepted_and_one_more_is_refused`, `read_filters::attack_tests::given_client_owners_then_they_are_refused_whatever_else_the_filter_holds`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::table_tests::given_every_client_list_of_the_table_when_validated_then_the_result_is_gos`, `read_filters::tests::given_a_narrowing_over_a_limit_then_it_is_refused`, `read_filters::tests::given_more_selector_values_than_the_limit_then_the_refusal_reports_the_limit`

```diff
@@ -78,6 +78,15 @@ pub fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError
             limit: MAX_FILTER_BRANCHES,
         });
     }
+    if filters.iter().map(|f| f.schema_types.len()).sum::<usize>() > MAX_SELECTOR_VALUES {
+        return Err(ReadFilterError::SelectorLimit {
+            source: "client",
+            branch: 0,
+            selector: "schema types",
+            values: 0,
+            limit: MAX_SELECTOR_VALUES,
+        });
+    }
     for (branch, filter) in filters.iter().enumerate() {
         if !filter.owners.is_empty() {
             return Err(ReadFilterError::ClientFilterWithOwners { branch });
```

### F03_type_mismatch_keeps_granted

Caught by: `read_filters::intersection_tests::given_one_selector_that_cannot_be_met_then_the_others_do_not_save_the_conjunction`, `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_a_blank_padded_or_wildcard_aggregate_type_then_it_is_a_value_like_any_other`, `read_filters::value_tests::given_two_aggregate_types_then_they_meet_only_when_equal_or_one_is_absent`

```diff
@@ -194,7 +194,7 @@ fn intersect_optional_value(
     match (granted, requested) {
         (None, other) | (other, None) => Ok(other.cloned()),
         (Some(granted), Some(requested)) if granted == requested => Ok(Some(granted.clone())),
-        _ => Err(Impossible),
+        (Some(granted), Some(_)) => Ok(Some(granted.clone())),
     }
 }
 
```

### F04_ns_mismatch_keeps_granted

Caught by: `given_each_refusal_of_an_intersection_then_its_variant_and_fields_can_be_matched`, `read_filters::intersection_tests::given_one_selector_that_cannot_be_met_then_the_others_do_not_save_the_conjunction`, `read_filters::intersection_tests::given_pairs_that_cannot_be_met_then_they_do_not_count_towards_the_branch_limit`, `read_filters::intersection_tests::given_several_filters_on_each_side_then_the_result_is_in_order_of_grant_then_request`, `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::tests::given_a_client_filter_outside_the_grant_then_the_empty_intersection_is_refused`, `read_filters::tests::given_two_branches_on_each_side_then_only_the_possible_conjunctions_remain`, `read_filters::value_tests::given_a_blank_padded_or_wildcard_namespace_then_it_is_a_value_like_any_other`, `read_filters::value_tests::given_two_namespaces_then_they_meet_only_when_equal_or_one_is_empty`

```diff
@@ -180,7 +180,7 @@ fn intersect_value(granted: &str, requested: &str) -> Result<String, Impossible>
     } else if requested.is_empty() || granted == requested {
         Ok(granted.to_owned())
     } else {
-        Err(Impossible)
+        Ok(granted.to_owned())
     }
 }
 
```

### F05_list_disjoint_keeps_granted

Caught by: `read_filters::intersection_tests::given_one_selector_that_cannot_be_met_then_the_others_do_not_save_the_conjunction`, `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_a_blank_or_padded_list_value_then_it_is_a_value_like_any_other`, `read_filters::value_tests::given_long_list_values_that_differ_in_the_last_byte_then_they_do_not_meet`, `read_filters::value_tests::given_the_owner_wildcard_in_a_list_then_it_is_a_value_like_any_other`, `read_filters::value_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grants_order_once_each`

```diff
@@ -215,7 +215,7 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
         }
     }
     if intersection.is_empty() {
-        Err(Impossible)
+        Ok(granted.to_vec())
     } else {
         Ok(intersection)
     }
```

### F06_limit_ge

Caught by: `read_filters::intersection_tests::given_an_intersection_at_the_branch_limit_then_it_is_accepted_and_one_more_is_refused`, `read_filters::intersection_tests::given_pairs_that_cannot_be_met_then_they_do_not_count_towards_the_branch_limit`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -141,7 +141,7 @@ pub fn intersect_read_filters(
                 continue;
             };
             effective.push(conjunction);
-            if effective.len() > MAX_FILTER_BRANCHES {
+            if effective.len() >= MAX_FILTER_BRANCHES {
                 return Err(ReadFilterError::IntersectionBranchLimit {
                     limit: MAX_FILTER_BRANCHES,
                 });
```

### F08_limit_on_pairs

Caught by: `read_filters::intersection_tests::given_pairs_that_cannot_be_met_then_they_do_not_count_towards_the_branch_limit`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -134,6 +134,11 @@ pub fn intersect_read_filters(
     if narrowing.is_empty() {
         return Ok(grant.to_vec());
     }
+    if grant.len() * narrowing.len() > MAX_FILTER_BRANCHES {
+        return Err(ReadFilterError::IntersectionBranchLimit {
+            limit: MAX_FILTER_BRANCHES,
+        });
+    }
     let mut effective = Vec::new();
     for granted in grant {
         for requested in narrowing {
```

### F09_owner_concrete_starts_star

Caught by: `read_filters::attack_tests::given_an_owner_that_only_resembles_the_wildcard_then_the_grant_is_accepted`, `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos`

```diff
@@ -60,7 +60,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
 
 /// True for an owner that names one owner: not empty and not the wildcard.
 fn is_concrete(owner: &str) -> bool {
-    !owner.is_empty() && owner != OWNER_WILDCARD
+    !owner.is_empty() && !owner.starts_with('*')
 }
 
 /// Checks the filters a client sent to narrow its read: at most
```

### F10_owner_all_stars

Caught by: `read_filters::attack_tests::given_an_owner_that_only_resembles_the_wildcard_then_the_grant_is_accepted`, `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos`

```diff
@@ -60,7 +60,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
 
 /// True for an owner that names one owner: not empty and not the wildcard.
 fn is_concrete(owner: &str) -> bool {
-    !owner.is_empty() && owner != OWNER_WILDCARD
+    !owner.is_empty() && !owner.chars().all(|c| c == '*')
 }
 
 /// Checks the filters a client sent to narrow its read: at most
```

### F11_owner_contains_star

Caught by: `read_filters::attack_tests::given_an_owner_that_only_resembles_the_wildcard_then_the_grant_is_accepted`, `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos`

```diff
@@ -60,7 +60,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
 
 /// True for an owner that names one owner: not empty and not the wildcard.
 fn is_concrete(owner: &str) -> bool {
-    !owner.is_empty() && owner != OWNER_WILDCARD
+    !owner.is_empty() && !owner.contains('*')
 }
 
 /// Checks the filters a client sent to narrow its read: at most
```

### F12_owner_blank_nonconcrete

Caught by: `read_filters::attack_tests::given_an_owner_that_only_resembles_the_wildcard_then_the_grant_is_accepted`, `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos`

```diff
@@ -60,7 +60,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
 
 /// True for an owner that names one owner: not empty and not the wildcard.
 fn is_concrete(owner: &str) -> bool {
-    !owner.is_empty() && owner != OWNER_WILDCARD
+    !owner.trim().is_empty() && owner != OWNER_WILDCARD
 }
 
 /// Checks the filters a client sent to narrow its read: at most
```

### F13_ids_vs_types_swapped

Caught by: `read_filters::intersection_tests::given_a_grant_that_is_not_valid_then_intersection_does_not_refuse_it`, `read_filters::intersection_tests::given_one_selector_that_cannot_be_met_then_the_others_do_not_save_the_conjunction`, `read_filters::intersection_tests::given_several_filters_on_each_side_then_the_result_is_in_order_of_grant_then_request`, `read_filters::intersection_tests::given_the_same_granted_filter_twice_then_its_conjunctions_are_in_the_result_twice`, `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::tests::given_selectors_on_both_sides_then_each_is_narrowed_to_what_both_hold`, `read_filters::tests::given_two_branches_on_each_side_then_only_the_possible_conjunctions_remain`, `read_filters::value_tests::given_a_blank_or_padded_list_value_then_it_is_a_value_like_any_other`, `read_filters::value_tests::given_long_list_values_that_differ_in_the_last_byte_then_they_do_not_meet`, `read_filters::value_tests::given_the_owner_wildcard_in_a_list_then_it_is_a_value_like_any_other`, `read_filters::value_tests::given_two_equal_lists_with_a_value_twice_then_the_result_holds_it_once`, `read_filters::value_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grants_order_once_each`

```diff
@@ -168,7 +168,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
             granted.aggregate_type.as_ref(),
             requested.aggregate_type.as_ref(),
         )?,
-        aggregate_ids: intersect_values(&granted.aggregate_ids, &requested.aggregate_ids)?,
+        aggregate_ids: intersect_values(&granted.aggregate_ids, &requested.schema_types)?,
     })
 }
 
```

### F14_selector_check_skip_owners

Caught by: `read_filters::attack_tests::given_a_grant_selector_at_the_limit_then_it_is_accepted_and_one_more_is_refused`, `read_filters::attack_tests::given_several_faults_in_a_grant_then_the_refusal_is_the_one_go_reaches_first`, `read_filters::attack_tests::given_several_selectors_over_the_limit_then_the_first_in_gos_order_is_named`, `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos`, `read_filters::tests::given_more_selector_values_than_the_limit_then_the_refusal_reports_the_limit`

```diff
@@ -95,7 +95,6 @@ fn validate_selector_cardinality(
     filter: &Filter,
 ) -> Result<(), ReadFilterError> {
     let selectors = [
-        ("owners", filter.owners.len()),
         ("schema types", filter.schema_types.len()),
         ("aggregate IDs", filter.aggregate_ids.len()),
     ];
```

### F15_grant_without_owner_before_cardinality

Caught by: `read_filters::attack_tests::given_several_faults_in_a_grant_then_the_refusal_is_the_one_go_reaches_first`, `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos`

```diff
@@ -47,10 +47,10 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
         });
     }
     for (branch, filter) in filters.iter().enumerate() {
-        validate_selector_cardinality("read grant", branch, filter)?;
         if filter.owners.is_empty() {
             return Err(ReadFilterError::GrantFilterWithoutOwner { branch });
         }
+        validate_selector_cardinality("read grant", branch, filter)?;
         if !filter.owners.iter().all(|owner| is_concrete(owner)) {
             return Err(ReadFilterError::GrantFilterNonConcreteOwner { branch });
         }
```

### F16_client_selector_before_owner

Caught by: `read_filters::attack_tests::given_client_owners_then_they_are_refused_whatever_else_the_filter_holds`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::table_tests::given_every_client_list_of_the_table_when_validated_then_the_result_is_gos`

```diff
@@ -79,10 +79,10 @@ pub fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError
         });
     }
     for (branch, filter) in filters.iter().enumerate() {
+        validate_selector_cardinality("client", branch, filter)?;
         if !filter.owners.is_empty() {
             return Err(ReadFilterError::ClientFilterWithOwners { branch });
         }
-        validate_selector_cardinality("client", branch, filter)?;
     }
     Ok(())
 }
```

### F17_list_hashset_order

Caught by: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_two_equal_lists_with_a_value_twice_then_the_result_holds_it_once`, `read_filters::value_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grants_order_once_each`

```diff
@@ -208,12 +208,9 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
     if requested.is_empty() {
         return Ok(granted.to_vec());
     }
-    let mut intersection: Vec<String> = Vec::new();
-    for value in granted {
-        if requested.contains(value) && !intersection.contains(value) {
-            intersection.push(value.clone());
-        }
-    }
+    let set: std::collections::BTreeSet<&String> =
+        granted.iter().filter(|v| requested.contains(v)).collect();
+    let intersection: Vec<String> = set.into_iter().cloned().collect();
     if intersection.is_empty() {
         Err(Impossible)
     } else {
```

### F18_result_owners_dedup_sorted

Caught by: `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -161,7 +161,12 @@ struct Impossible;
 /// `requested`. Its owners are the granted ones.
 fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter, Impossible> {
     Ok(Filter {
-        owners: granted.owners.clone(),
+        owners: {
+            let mut o = granted.owners.clone();
+            o.sort();
+            o.dedup();
+            o
+        },
         namespace: intersect_value(&granted.namespace, &requested.namespace)?,
         schema_types: intersect_values(&granted.schema_types, &requested.schema_types)?,
         aggregate_type: intersect_optional_value(
```

### F19_type_some_empty_equals_none

Caught by: `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_two_aggregate_types_then_they_meet_only_when_equal_or_one_is_absent`

```diff
@@ -193,6 +193,8 @@ fn intersect_optional_value(
 ) -> Result<Option<String>, Impossible> {
     match (granted, requested) {
         (None, other) | (other, None) => Ok(other.cloned()),
+        (Some(g), Some(_)) if g.is_empty() => Ok(requested.cloned()),
+        (Some(_), Some(r)) if r.is_empty() => Ok(granted.cloned()),
         (Some(granted), Some(requested)) if granted == requested => Ok(Some(granted.clone())),
         _ => Err(Impossible),
     }
```

### F21_grant_limit_report_limit

Caught by: `read_filters::attack_tests::given_a_grant_at_the_branch_limit_then_it_is_accepted_and_one_more_is_refused`, `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos`

```diff
@@ -42,7 +42,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
     }
     if filters.len() > MAX_FILTER_BRANCHES {
         return Err(ReadFilterError::GrantBranchLimit {
-            branches: filters.len(),
+            branches: MAX_FILTER_BRANCHES + 1,
             limit: MAX_FILTER_BRANCHES,
         });
     }
```

### F22_dedup_effective

Caught by: `given_each_refusal_of_an_intersection_then_its_variant_and_fields_can_be_matched`, `read_filters::intersection_tests::given_an_intersection_at_the_branch_limit_then_it_is_accepted_and_one_more_is_refused`, `read_filters::intersection_tests::given_pairs_that_cannot_be_met_then_they_do_not_count_towards_the_branch_limit`, `read_filters::intersection_tests::given_several_filters_on_each_side_then_the_result_is_in_order_of_grant_then_request`, `read_filters::intersection_tests::given_the_same_granted_filter_twice_then_its_conjunctions_are_in_the_result_twice`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::tests::given_nine_granted_and_eight_requested_branches_then_the_intersection_is_refused`

```diff
@@ -140,6 +140,9 @@ pub fn intersect_read_filters(
             let Ok(conjunction) = intersect_read_filter(granted, requested) else {
                 continue;
             };
+            if effective.contains(&conjunction) {
+                continue;
+            }
             effective.push(conjunction);
             if effective.len() > MAX_FILTER_BRANCHES {
                 return Err(ReadFilterError::IntersectionBranchLimit {
```

### F23_skip_default_narrowing

Caught by: `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -137,6 +137,9 @@ pub fn intersect_read_filters(
     let mut effective = Vec::new();
     for granted in grant {
         for requested in narrowing {
+            if *requested == Filter::default() && narrowing.len() > 1 {
+                continue;
+            }
             let Ok(conjunction) = intersect_read_filter(granted, requested) else {
                 continue;
             };
```

### F24_validate_grant_in_intersect

Caught by: `given_each_refusal_of_an_intersection_then_its_variant_and_fields_can_be_matched`, `read_filters::intersection_tests::given_a_grant_that_is_not_valid_then_intersection_does_not_refuse_it`, `read_filters::intersection_tests::given_an_intersection_at_the_branch_limit_then_it_is_accepted_and_one_more_is_refused`, `read_filters::intersection_tests::given_no_client_filter_then_the_result_is_the_grant_unchecked_and_unshared`, `read_filters::intersection_tests::given_pairs_that_cannot_be_met_then_they_do_not_count_towards_the_branch_limit`, `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_long_list_values_that_differ_in_the_last_byte_then_they_do_not_meet`

```diff
@@ -131,6 +131,9 @@ pub fn intersect_read_filters(
     narrowing: &[Filter],
 ) -> Result<Vec<Filter>, ReadFilterError> {
     validate_client_filters(narrowing)?;
+    if !grant.is_empty() {
+        validate_read_grant(grant)?;
+    }
     if narrowing.is_empty() {
         return Ok(grant.to_vec());
     }
```

### G04_distinct_owner_count

Caught by: `read_filters::attack_tests::given_a_grant_selector_at_the_limit_then_it_is_accepted_and_one_more_is_refused`, `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos`

```diff
@@ -95,7 +95,14 @@ fn validate_selector_cardinality(
     filter: &Filter,
 ) -> Result<(), ReadFilterError> {
     let selectors = [
-        ("owners", filter.owners.len()),
+        (
+            "owners",
+            filter
+                .owners
+                .iter()
+                .collect::<std::collections::BTreeSet<_>>()
+                .len(),
+        ),
         ("schema types", filter.schema_types.len()),
         ("aggregate IDs", filter.aggregate_ids.len()),
     ];
```

### G06_requested_empty_dedups_granted

Caught by: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grants_order_once_each`

```diff
@@ -206,7 +206,13 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
         return Ok(requested.to_vec());
     }
     if requested.is_empty() {
-        return Ok(granted.to_vec());
+        let mut v: Vec<String> = Vec::new();
+        for g in granted {
+            if !v.contains(g) {
+                v.push(g.clone());
+            }
+        }
+        return Ok(v);
     }
     let mut intersection: Vec<String> = Vec::new();
     for value in granted {
```

### G07_granted_empty_dedups_requested

Caught by: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grants_order_once_each`

```diff
@@ -203,7 +203,13 @@ fn intersect_optional_value(
 /// also requested, in the granted order, each once.
 fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<String>, Impossible> {
     if granted.is_empty() {
-        return Ok(requested.to_vec());
+        let mut v: Vec<String> = Vec::new();
+        for g in requested {
+            if !v.contains(g) {
+                v.push(g.clone());
+            }
+        }
+        return Ok(v);
     }
     if requested.is_empty() {
         return Ok(granted.to_vec());
```

### G09_truncate_at_limit

Caught by: `given_each_refusal_of_an_intersection_then_its_variant_and_fields_can_be_matched`, `read_filters::intersection_tests::given_an_intersection_at_the_branch_limit_then_it_is_accepted_and_one_more_is_refused`, `read_filters::intersection_tests::given_pairs_that_cannot_be_met_then_they_do_not_count_towards_the_branch_limit`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::tests::given_nine_granted_and_eight_requested_branches_then_the_intersection_is_refused`

```diff
@@ -142,9 +142,8 @@ pub fn intersect_read_filters(
             };
             effective.push(conjunction);
             if effective.len() > MAX_FILTER_BRANCHES {
-                return Err(ReadFilterError::IntersectionBranchLimit {
-                    limit: MAX_FILTER_BRANCHES,
-                });
+                effective.pop();
+                return Ok(effective);
             }
         }
     }
```

### G10_result_owners_concrete_only

Caught by: `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -161,7 +161,12 @@ struct Impossible;
 /// `requested`. Its owners are the granted ones.
 fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter, Impossible> {
     Ok(Filter {
-        owners: granted.owners.clone(),
+        owners: granted
+            .owners
+            .iter()
+            .filter(|o| is_concrete(o))
+            .cloned()
+            .collect(),
         namespace: intersect_value(&granted.namespace, &requested.namespace)?,
         schema_types: intersect_values(&granted.schema_types, &requested.schema_types)?,
         aggregate_type: intersect_optional_value(
```

### G11_validate_first_client_only

Caught by: `read_filters::attack_tests::given_a_client_selector_at_the_limit_then_it_is_accepted_and_one_more_is_refused`, `read_filters::attack_tests::given_client_owners_then_they_are_refused_whatever_else_the_filter_holds`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::tests::given_a_narrowing_over_a_limit_then_it_is_refused`, `read_filters::tests::given_more_branches_than_the_limit_then_the_refusal_reports_the_limit`

```diff
@@ -130,7 +130,7 @@ pub fn intersect_read_filters(
     grant: &[Filter],
     narrowing: &[Filter],
 ) -> Result<Vec<Filter>, ReadFilterError> {
-    validate_client_filters(narrowing)?;
+    validate_client_filters(&narrowing[..narrowing.len().min(1)])?;
     if narrowing.is_empty() {
         return Ok(grant.to_vec());
     }
```

### G16_all_ownerless_is_empty_grant

Caught by: `read_filters::attack_tests::given_several_faults_in_a_grant_then_the_refusal_is_the_one_go_reaches_first`, `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos`, `read_filters::tests::given_an_invalid_grant_then_it_is_refused`

```diff
@@ -37,7 +37,7 @@ pub const MAX_SELECTOR_VALUES: usize = 100;
 /// each filter in turn, its selector limits, its having an owner, and its
 /// owners being concrete.
 pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-    if filters.is_empty() {
+    if filters.iter().all(|f| f.owners.is_empty()) {
         return Err(ReadFilterError::EmptyGrant);
     }
     if filters.len() > MAX_FILTER_BRANCHES {
```

### G20_adjacent_dedup

Caught by: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_two_equal_lists_with_a_value_twice_then_the_result_holds_it_once`, `read_filters::value_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grants_order_once_each`

```diff
@@ -210,7 +210,7 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
     }
     let mut intersection: Vec<String> = Vec::new();
     for value in granted {
-        if requested.contains(value) && !intersection.contains(value) {
+        if requested.contains(value) && intersection.last() != Some(value) {
             intersection.push(value.clone());
         }
     }
```

### G21_result_owners_empty

Caught by: `given_only_public_items_then_a_grant_and_a_client_list_are_validated_and_intersected`, `read_filters::intersection_tests::given_one_selector_that_cannot_be_met_then_the_others_do_not_save_the_conjunction`, `read_filters::intersection_tests::given_pairs_that_cannot_be_met_then_they_do_not_count_towards_the_branch_limit`, `read_filters::intersection_tests::given_several_filters_on_each_side_then_the_result_is_in_order_of_grant_then_request`, `read_filters::intersection_tests::given_the_same_granted_filter_twice_then_its_conjunctions_are_in_the_result_twice`, `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::tests::given_selectors_on_both_sides_then_each_is_narrowed_to_what_both_hold`, `read_filters::tests::given_two_branches_on_each_side_then_only_the_possible_conjunctions_remain`, `read_filters::value_tests::given_a_blank_or_padded_list_value_then_it_is_a_value_like_any_other`, `read_filters::value_tests::given_a_blank_padded_or_wildcard_aggregate_type_then_it_is_a_value_like_any_other`, `read_filters::value_tests::given_a_blank_padded_or_wildcard_namespace_then_it_is_a_value_like_any_other`, `read_filters::value_tests::given_long_list_values_that_differ_in_the_last_byte_then_they_do_not_meet`, `read_filters::value_tests::given_the_owner_wildcard_in_a_list_then_it_is_a_value_like_any_other`, `read_filters::value_tests::given_two_aggregate_types_then_they_meet_only_when_equal_or_one_is_absent`, `read_filters::value_tests::given_two_equal_lists_with_a_value_twice_then_the_result_holds_it_once`, `read_filters::value_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grants_order_once_each`, `read_filters::value_tests::given_two_namespaces_then_they_meet_only_when_equal_or_one_is_empty`

```diff
@@ -161,7 +161,7 @@ struct Impossible;
 /// `requested`. Its owners are the granted ones.
 fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter, Impossible> {
     Ok(Filter {
-        owners: granted.owners.clone(),
+        owners: Vec::new(),
         namespace: intersect_value(&granted.namespace, &requested.namespace)?,
         schema_types: intersect_values(&granted.schema_types, &requested.schema_types)?,
         aggregate_type: intersect_optional_value(
```

### G22_narrowing_outer

Caught by: `read_filters::intersection_tests::given_several_filters_on_each_side_then_the_result_is_in_order_of_grant_then_request`, `read_filters::intersection_tests::given_the_same_granted_filter_twice_then_its_conjunctions_are_in_the_result_twice`, `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -135,8 +135,8 @@ pub fn intersect_read_filters(
         return Ok(grant.to_vec());
     }
     let mut effective = Vec::new();
-    for granted in grant {
-        for requested in narrowing {
+    for requested in narrowing {
+        for granted in grant {
             let Ok(conjunction) = intersect_read_filter(granted, requested) else {
                 continue;
             };
```

### G24_selector_branch_zero

Caught by: `given_each_refusal_of_a_client_list_then_its_variant_and_fields_can_be_matched`, `read_filters::attack_tests::given_a_client_selector_at_the_limit_then_it_is_accepted_and_one_more_is_refused`, `read_filters::attack_tests::given_a_grant_selector_at_the_limit_then_it_is_accepted_and_one_more_is_refused`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::table_tests::given_every_client_list_of_the_table_when_validated_then_the_result_is_gos`, `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos`

```diff
@@ -103,7 +103,7 @@ fn validate_selector_cardinality(
         if values > MAX_SELECTOR_VALUES {
             return Err(ReadFilterError::SelectorLimit {
                 source,
-                branch,
+                branch: 0,
                 selector,
                 values,
                 limit: MAX_SELECTOR_VALUES,
```

### G25_grant_concrete_first_only

Caught by: `read_filters::attack_tests::given_an_empty_or_wildcard_owner_anywhere_in_a_grant_then_it_is_refused`, `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos`, `read_filters::tests::given_an_invalid_grant_then_it_is_refused`

```diff
@@ -51,7 +51,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
         if filter.owners.is_empty() {
             return Err(ReadFilterError::GrantFilterWithoutOwner { branch });
         }
-        if !filter.owners.iter().all(|owner| is_concrete(owner)) {
+        if !filter.owners.first().is_none_or(|owner| is_concrete(owner)) {
             return Err(ReadFilterError::GrantFilterNonConcreteOwner { branch });
         }
     }
```

### G26_client_owner_check_skips_when_also_other_selectors

Caught by: `read_filters::attack_tests::given_client_owners_then_they_are_refused_whatever_else_the_filter_holds`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::table_tests::given_every_client_list_of_the_table_when_validated_then_the_result_is_gos`

```diff
@@ -79,7 +79,7 @@ pub fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError
         });
     }
     for (branch, filter) in filters.iter().enumerate() {
-        if !filter.owners.is_empty() {
+        if !filter.owners.is_empty() && filter.namespace.is_empty() {
             return Err(ReadFilterError::ClientFilterWithOwners { branch });
         }
         validate_selector_cardinality("client", branch, filter)?;
```

### G27_requested_order

Caught by: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_long_list_values_that_differ_in_the_last_byte_then_they_do_not_meet`, `read_filters::value_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grants_order_once_each`

```diff
@@ -209,8 +209,8 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
         return Ok(granted.to_vec());
     }
     let mut intersection: Vec<String> = Vec::new();
-    for value in granted {
-        if requested.contains(value) && !intersection.contains(value) {
+    for value in requested {
+        if granted.contains(value) && !intersection.contains(value) {
             intersection.push(value.clone());
         }
     }
```

### G29_skip_empty_narrowing_filters_validation_when_grant_empty

Caught by: `read_filters::attack_tests::given_client_owners_then_they_are_refused_whatever_else_the_filter_holds`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -130,6 +130,9 @@ pub fn intersect_read_filters(
     grant: &[Filter],
     narrowing: &[Filter],
 ) -> Result<Vec<Filter>, ReadFilterError> {
+    if grant.is_empty() && !narrowing.is_empty() {
+        return Err(ReadFilterError::EmptyIntersection);
+    }
     validate_client_filters(narrowing)?;
     if narrowing.is_empty() {
         return Ok(grant.to_vec());
```

### G30_ns_case_insensitive

Caught by: `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_two_namespaces_then_they_meet_only_when_equal_or_one_is_empty`

```diff
@@ -177,7 +177,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
 fn intersect_value(granted: &str, requested: &str) -> Result<String, Impossible> {
     if granted.is_empty() {
         Ok(requested.to_owned())
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty() || granted.eq_ignore_ascii_case(requested) {
         Ok(granted.to_owned())
     } else {
         Err(Impossible)
```

### G31_type_trim

Caught by: `read_filters::property_tests::given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::value_tests::given_a_blank_padded_or_wildcard_aggregate_type_then_it_is_a_value_like_any_other`

```diff
@@ -193,7 +193,9 @@ fn intersect_optional_value(
 ) -> Result<Option<String>, Impossible> {
     match (granted, requested) {
         (None, other) | (other, None) => Ok(other.cloned()),
-        (Some(granted), Some(requested)) if granted == requested => Ok(Some(granted.clone())),
+        (Some(granted), Some(requested)) if granted.trim() == requested.trim() => {
+            Ok(Some(granted.clone()))
+        }
         _ => Err(Impossible),
     }
 }
```

### G32_grant_limit_ge

Caught by: `read_filters::attack_tests::given_a_grant_at_the_branch_limit_then_it_is_accepted_and_one_more_is_refused`, `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos`

```diff
@@ -40,7 +40,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
     if filters.is_empty() {
         return Err(ReadFilterError::EmptyGrant);
     }
-    if filters.len() > MAX_FILTER_BRANCHES {
+    if filters.len() >= MAX_FILTER_BRANCHES {
         return Err(ReadFilterError::GrantBranchLimit {
             branches: filters.len(),
             limit: MAX_FILTER_BRANCHES,
```

### G33_client_limit_ge

Caught by: `read_filters::attack_tests::given_a_client_list_at_the_branch_limit_then_it_is_accepted_and_one_more_is_refused`, `read_filters::intersection_tests::given_an_intersection_at_the_branch_limit_then_it_is_accepted_and_one_more_is_refused`, `read_filters::intersection_tests::given_pairs_that_cannot_be_met_then_they_do_not_count_towards_the_branch_limit`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::table_tests::given_every_client_list_of_the_table_when_validated_then_the_result_is_gos`

```diff
@@ -72,7 +72,7 @@ fn is_concrete(owner: &str) -> bool {
 /// The first rule broken, in this order: the number of filters; then, for
 /// each filter in turn, its naming no owner and its selector limits.
 pub fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError> {
-    if filters.len() > MAX_FILTER_BRANCHES {
+    if filters.len() >= MAX_FILTER_BRANCHES {
         return Err(ReadFilterError::ClientBranchLimit {
             branches: filters.len(),
             limit: MAX_FILTER_BRANCHES,
```

### G34_selector_ge

Caught by: `read_filters::attack_tests::given_a_client_selector_at_the_limit_then_it_is_accepted_and_one_more_is_refused`, `read_filters::attack_tests::given_a_grant_selector_at_the_limit_then_it_is_accepted_and_one_more_is_refused`, `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`, `read_filters::table_tests::given_every_client_list_of_the_table_when_validated_then_the_result_is_gos`, `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos`

```diff
@@ -100,7 +100,7 @@ fn validate_selector_cardinality(
         ("aggregate IDs", filter.aggregate_ids.len()),
     ];
     for (selector, values) in selectors {
-        if values > MAX_SELECTOR_VALUES {
+        if values >= MAX_SELECTOR_VALUES {
             return Err(ReadFilterError::SelectorLimit {
                 source,
                 branch,
```

### B06_type_take6

Caught by: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -193,7 +193,11 @@ fn intersect_optional_value(
 ) -> Result<Option<String>, Impossible> {
     match (granted, requested) {
         (None, other) | (other, None) => Ok(other.cloned()),
-        (Some(granted), Some(requested)) if granted == requested => Ok(Some(granted.clone())),
+        (Some(granted), Some(requested))
+            if granted.bytes().take(6).eq(requested.bytes().take(6)) =>
+        {
+            Ok(Some(granted.clone()))
+        }
         _ => Err(Impossible),
     }
 }
```

### B06_type_take7

Caught by: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -193,7 +193,11 @@ fn intersect_optional_value(
 ) -> Result<Option<String>, Impossible> {
     match (granted, requested) {
         (None, other) | (other, None) => Ok(other.cloned()),
-        (Some(granted), Some(requested)) if granted == requested => Ok(Some(granted.clone())),
+        (Some(granted), Some(requested))
+            if granted.bytes().take(7).eq(requested.bytes().take(7)) =>
+        {
+            Ok(Some(granted.clone()))
+        }
         _ => Err(Impossible),
     }
 }
```

### B06_type_take9

Caught by: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -193,7 +193,11 @@ fn intersect_optional_value(
 ) -> Result<Option<String>, Impossible> {
     match (granted, requested) {
         (None, other) | (other, None) => Ok(other.cloned()),
-        (Some(granted), Some(requested)) if granted == requested => Ok(Some(granted.clone())),
+        (Some(granted), Some(requested))
+            if granted.bytes().take(9).eq(requested.bytes().take(9)) =>
+        {
+            Ok(Some(granted.clone()))
+        }
         _ => Err(Impossible),
     }
 }
```

### B06_type_take12

Caught by: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -193,7 +193,11 @@ fn intersect_optional_value(
 ) -> Result<Option<String>, Impossible> {
     match (granted, requested) {
         (None, other) | (other, None) => Ok(other.cloned()),
-        (Some(granted), Some(requested)) if granted == requested => Ok(Some(granted.clone())),
+        (Some(granted), Some(requested))
+            if granted.bytes().take(12).eq(requested.bytes().take(12)) =>
+        {
+            Ok(Some(granted.clone()))
+        }
         _ => Err(Impossible),
     }
 }
```

### B06_type_take16

Caught by: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -193,7 +193,11 @@ fn intersect_optional_value(
 ) -> Result<Option<String>, Impossible> {
     match (granted, requested) {
         (None, other) | (other, None) => Ok(other.cloned()),
-        (Some(granted), Some(requested)) if granted == requested => Ok(Some(granted.clone())),
+        (Some(granted), Some(requested))
+            if granted.bytes().take(16).eq(requested.bytes().take(16)) =>
+        {
+            Ok(Some(granted.clone()))
+        }
         _ => Err(Impossible),
     }
 }
```

