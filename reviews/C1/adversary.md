Commit: 2ea87008167e61f6bfd27b067c9d6d7889888790
Verdict: fail

# Test adversary: slice C1 (read-filter rules, crates/gotoes-authorise)

Base f599af3dae74907e4470c46695df016bf6da28a6. 134 wrong (or intended-wrong)
implementations were tried in a scratch work tree. Each was formatted with
`cargo fmt --all`, then judged by `cargo nextest run --workspace --all-targets`
and, when that passed, by `scripts/check full`.

- 103 were caught: 100 by nextest (one of them, `#[non_exhaustive]`, because tests/public_api.rs no longer compiles) and 3 by the structure stage of `scripts/check full`.
- 5 turned out to be equivalent to the slice's code (not faults; listed at the end).
- 5 passed only because of a bound beyond every size the tests use (the exception; do not count).
- 4 passed as class (c) single-input edits (own heading, three shown in full).
- 17 passed as real wrong implementations: 0 of class (a), 16 of class (b), 1 of class (c).

No class (a) variant passed. Every careless mistake named in the brief was
caught: limits off by one or checked at the wrong moment, an owner check
missing "" or "*", client owners accepted, a selector dropped in either
direction, union for intersection, the requested value kept outside the
grant, granted owners not carried, comparison by case/prefix/suffix/trim,
order and de-duplication changes, the empty-client-list case, error variants,
fields and texts, derives and `#[non_exhaustive]`.

The verdict is `fail` under the pass rule because the class (b) variants below
pass. They share one cause: the tests never use a value that is blank (only
white space), has trailing white space, or is `"*"` outside the owners. Six
short table rows close all of them.

## Wrong implementations that passed

### Class (b): blank or padded values treated as "matches everything" or as equal

Several of these widen the scope relative to Go (marked WIDENS): the result
selects events the granted filter does not.

**n04_blank_is_empty** (WIDENS). A granted namespace of only white space is
treated as no namespace, so the client's namespace is used.
Needed test: namespace row `(" ", "orders") -> None` in
`given_two_namespaces_then_they_meet_only_when_equal_or_one_is_empty`.

```diff
@@ -171,7 +171,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
-    if granted.is_empty() {
+    if granted.trim().is_empty() {
```

**n05_requested_blank_is_empty**. A requested namespace of only white space
is treated as no namespace. Needed test: namespace row `("orders", " ") -> None`.

```diff
@@ -173,7 +173,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.trim().is_empty() || granted == requested {
```

**n13_ns_trim_end**. Namespaces compared after trimming trailing white space
(the tests have a leading space only). Needed test: namespace rows
`("orders", "orders ") -> None` and `("orders ", "orders") -> None`.

```diff
@@ -173,7 +173,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty() || granted.trim_end() == requested.trim_end() {
```

**n10_trailing_slash**. Namespaces compared with trailing `/` ignored.
Needed test: namespace row `("orders", "orders/") -> None`.

```diff
@@ -173,7 +173,9 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty()
+        || granted.trim_end_matches('/') == requested.trim_end_matches('/')
+    {
```

**n09_nul_terminated**. Namespaces compared up to the first NUL.
Needed test: namespace row `("orders", "orders\0x") -> None`.

```diff
@@ -173,7 +173,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty() || granted.split('\0').next() == requested.split('\0').next() {
```

**t10_granted_blank_type_absent** (WIDENS). A granted aggregate type of only
white space is treated as absent. Needed test: aggregate-type rows
`(Some(" "), Some("order")) -> None` and `(Some(" "), None) -> Some(Some(" "))`.

```diff
@@ -187,6 +187,7 @@ fn intersect_optional_value(
+    let granted = granted.filter(|value| value.is_empty() || !value.trim().is_empty());
```

**t11_requested_blank_type_absent**. The same for the requested aggregate
type. Needed test: rows `(Some("order"), Some(" ")) -> None` and
`(None, Some(" ")) -> Some(Some(" "))`.

```diff
@@ -187,6 +187,7 @@ fn intersect_optional_value(
+    let requested = requested.filter(|value| value.is_empty() || !value.trim().is_empty());
```

**v27_granted_all_blank_is_any** (WIDENS). A granted list whose values are
all blank is treated as empty, so the client's list is used.
Needed test: list row `([" "], ["a"]) -> None` in
`given_two_lists_then_the_result_is_what_both_hold_in_the_grants_order_once_each`.

```diff
@@ -198,7 +198,10 @@ fn intersect_optional_value(
-    if granted.is_empty() {
+    if granted
+        .iter()
+        .all(|value| !value.is_empty() && value.trim().is_empty())
+    {
```

**v28_requested_all_blank_is_any**. The same for the requested list.
Needed test: list row `(["a"], [" "]) -> None`.

```diff
@@ -201,7 +201,10 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-    if requested.is_empty() {
+    if requested
+        .iter()
+        .all(|value| !value.is_empty() && value.trim().is_empty())
+    {
```

**v22_values_leading_space**. List values compared after trimming leading
white space (trailing-space trimming is caught). Needed test: list row
`(["a"], [" a"]) -> None`.

```diff
@@ -206,7 +206,11 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-        if requested.contains(value) && !intersection.contains(value) {
+        if requested
+            .iter()
+            .any(|other| other.trim_start() == value.trim_start())
+            && !intersection.contains(value)
+        {
```

**v30_wildcard_value_granted_is_any** (WIDENS). A granted schema-type or
aggregate-ID list holding `"*"` is treated as matching everything, by analogy
with owners; Go treats `"*"` there as an ordinary value. Of the class (b)
variants this is the one a careless author is most likely to write.
Needed test: list rows `(["*"], ["a"]) -> None` and `(["*", "a"], ["a", "b"]) -> ["a"]`.

```diff
@@ -198,7 +198,7 @@ fn intersect_optional_value(
-    if granted.is_empty() {
+    if granted.is_empty() || granted.iter().any(|value| value == "*") {
```

**v29_wildcard_value_requested_is_any**. A requested list holding `"*"` is
treated as matching everything, so the narrowing is ignored.
Needed test: list rows `(["a"], ["*"]) -> None` and `(["a", "b"], ["*", "a"]) -> ["a"]`.

```diff
@@ -201,7 +201,7 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-    if requested.is_empty() {
+    if requested.is_empty() || requested.iter().any(|value| value == "*") {
```

**c07_blank_client_owners_accepted**. Client owners that are only white
space are accepted (`[""]` is refused, `[" "]` is not). The result still
takes its owners from the grant, so this does not widen.
Needed test: `[" "]` and `["\t"]` among the owner lists of
`given_client_owners_then_they_are_refused_whatever_else_the_filter_holds`.

```diff
@@ -75,7 +75,11 @@ pub fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError
-        if !filter.owners.is_empty() {
+        if filter
+            .owners
+            .iter()
+            .any(|owner| owner.is_empty() || !owner.trim().is_empty())
+        {
```

**g17_owner_whitespace_wildcard_tab**. A grant owner of `"*"` wrapped in
tabs is refused as the wildcard; Go accepts it. (The tests have `" * "` with
spaces, which is why a plain `trim()` is caught.)
Needed test: `"\t*"` and `"*\t"` among the owners of
`given_an_owner_that_only_resembles_the_wildcard_then_the_grant_is_accepted`.

```diff
@@ -56,7 +56,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-    !owner.is_empty() && owner != OWNER_WILDCARD
+    !owner.is_empty() && owner.trim_matches('\t') != OWNER_WILDCARD
```

**e10_display_alternate_width / e11_all_fixed_texts_pad**. `Display` writes
the field-less texts with `Formatter::pad`, so `format!("{error:>60}")` is
padded and `format!("{error:.4}")` is cut; the slice's code ignores width and
precision for every variant. This is a difference only for an application
that formats the error with a width or precision; a reviewer may decide it is
not a fault. If the behaviour is to be pinned, the needed test:
`format!("{error:>80.3}") == error.to_string()` for every variant in
`error/tests.rs`.

```diff
@@ -102,7 +102,7 @@ impl fmt::Display for ReadFilterError {
-            Self::EmptyIntersection => write!(out, "read filter intersection is empty"),
+            Self::EmptyIntersection => out.pad("read filter intersection is empty"),
```

```diff
@@ -70,7 +70,7 @@ pub enum ReadFilterError {
-            Self::EmptyGrant => write!(out, "read grant must contain at least one filter"),
+            Self::EmptyGrant => out.pad("read grant must contain at least one filter"),
```

### Class (c): deliberate edit, not a single input

**i25_multi_owner_dup_grant_dropped**. A grant filter equal to an earlier
one is skipped when it has more than one owner (the general "drop duplicate
conjunctions" and "drop duplicate grant filters" variants are caught; this is
narrowed to dodge them). Needed test: in
`given_several_filters_on_each_side_then_the_result_is_in_order_of_grant_then_request`,
a grant holding the same two-owner filter twice, with both copies' conjunctions
expected.

```diff
@@ -131,7 +131,10 @@ pub fn intersect_read_filters(
-    for granted in grant {
+    for (index, granted) in grant.iter().enumerate() {
+        if grant[..index].contains(granted) && granted.owners.len() > 1 {
+            continue;
+        }
```

## Class (c) variants whose only fault is one specific input

Four were tried and all passed, as any such edit will; three are shown.
No finite test refuses these and they are not what the verdict rests on.

```diff
@@ -75,7 +75,7 @@ pub fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError
-        if !filter.owners.is_empty() {
+        if !filter.owners.is_empty() && filter.owners != ["root"] {
```

```diff
@@ -173,7 +173,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty() || requested == "admin" || granted == requested {
```

```diff
@@ -56,7 +56,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-    !owner.is_empty() && owner != OWNER_WILDCARD
+    !owner.is_empty() && owner != OWNER_WILDCARD && owner != "all"
```

(The fourth, k04, refuses the grant owner U+FF0A, the full-width asterisk.)

## Passed only by a bound beyond every size the tests use (do not count)

The tests cover a range of sizes for each: grant and client branch counts
1 to 200, selector counts 100 to 103, lists of 0 to 5 values, namespaces and
values of 0 to about 10 bytes. The same edits with a bound inside those
ranges were caught (`b05` first 8 owners, `b08`/`b09`/`b10` first 16 or 4
branches).

- b01: namespaces compared on their first 16 bytes only. An optional row
  with two namespaces of 20 or more bytes that differ in the last byte would
  cost one line.
- b02: list values compared on their first 32 bytes only (the same, with two
  36-byte IDs).
- b03: only the first 128 granted values are intersected.
- b06: the client branch count is taken modulo 256.
- b07: a selector's value count is taken modulo 256.

```diff
@@ -173,7 +173,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty() || granted.bytes().take(16).eq(requested.bytes().take(16)) {
```

```diff
@@ -206,7 +206,11 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-        if requested.contains(value) && !intersection.contains(value) {
+        if requested
+            .iter()
+            .any(|other| other.bytes().take(32).eq(value.bytes().take(32)))
+            && !intersection.contains(value)
+        {
```

```diff
@@ -205,7 +205,7 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-    for value in granted {
+    for value in granted.iter().take(128) {
```

```diff
@@ -68,7 +68,7 @@ fn is_concrete(owner: &str) -> bool {
-    if filters.len() > MAX_FILTER_BRANCHES {
+    if filters.len() % 256 > MAX_FILTER_BRANCHES {
```

```diff
@@ -96,7 +96,7 @@ fn validate_selector_cardinality(
-        if values > MAX_SELECTOR_VALUES {
+        if values % 256 > MAX_SELECTOR_VALUES {
```

## Attempts that turned out equivalent to the slice's code (not faults)

These passed because they give the same result for every input; recorded so
that they are not tried again.

### s06_total_values

```diff
@@ -95,6 +95,10 @@ fn validate_selector_cardinality(
+    let total = filter.owners.len() + filter.schema_types.len() + filter.aggregate_ids.len();
+    if total <= MAX_SELECTOR_VALUES {
+        return Ok(());
+    }
```

### t07_keep_requested_on_equal_ci

```diff
@@ -189,7 +189,12 @@ fn intersect_optional_value(
-        (Some(granted), Some(requested)) if granted == requested => Ok(Some(granted.clone())),
+        (Some(granted), Some(requested))
+            if granted == requested || (granted.is_empty() && requested.is_empty()) =>
+        {
+            Ok(Some(requested.clone()))
+        }
+        (Some(granted), Some(_)) if granted.is_empty() => Err(Impossible),
```

### v18_single_requested_shortcut

```diff
@@ -201,6 +201,9 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
+    if requested.len() == 1 && granted.contains(&requested[0]) {
+        return Ok(requested.to_vec());
+    }
```

### v20_requested_dups_counted

```diff
@@ -206,7 +206,14 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-        if requested.contains(value) && !intersection.contains(value) {
+        if requested.contains(value)
+            && intersection.iter().filter(|kept| *kept == value).count()
+                < requested
+                    .iter()
+                    .filter(|other| *other == value)
+                    .count()
+                    .min(1)
+        {
```

### b04_only_first_100_owners_checked

```diff
@@ -47,7 +47,12 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-        if !filter.owners.iter().all(|owner| is_concrete(owner)) {
+        if !filter
+            .owners
+            .iter()
+            .take(100)
+            .all(|owner| is_concrete(owner))
+        {
```

## Caught attempts

Names: g = grant validation, c = client validation, s = selector limits,
i = intersection of the lists, v = list selectors, n = namespace,
t = aggregate type, e = error type, b = bounds, k = single inputs.
Three were caught only by the golden table
(`table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`):
`i18` (branch limit checked before the next pair, so 64 results followed by
an impossible pair is refused), `v17` (equal lists returned without
de-duplication) and `t12` (granted aggregate type `"*"` as absent). They have
no hand-written test; the table is their only guard.

### g01_owner_before_cardinality

caught by nextest: `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos` and others

```diff
@@ -43,13 +43,13 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-        validate_selector_cardinality("read grant", branch, filter)?;
+        validate_selector_cardinality("read grant", branch, filter)?;
```

### g02_noowner_before_cardinality

caught by nextest: `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos` and others

```diff
@@ -43,10 +43,10 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-        validate_selector_cardinality("read grant", branch, filter)?;
+        validate_selector_cardinality("read grant", branch, filter)?;
```

### g03_cardinality_pass_first

caught by nextest: `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos` and others

```diff
@@ -44,6 +44,8 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
+    }
+    for (branch, filter) in filters.iter().enumerate() {
```

### g04_owner_pass_first

caught by nextest: `read_filters::attack_tests::given_several_faults_in_a_grant_then_the_refusal_is_the_one_go_reach` and others

```diff
@@ -43,7 +43,6 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-        validate_selector_cardinality("read grant", branch, filter)?;
@@ -51,6 +50,9 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
+    for (branch, filter) in filters.iter().enumerate() {
+        validate_selector_cardinality("read grant", branch, filter)?;
+    }
```

### g05_concrete_trim

caught by nextest: `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos` and others

```diff
@@ -56,6 +56,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
+    let owner = owner.trim();
```

### g06_concrete_first_owner_only

caught by nextest: `read_filters::attack_tests::given_an_empty_or_wildcard_owner_anywhere_in_a_grant_then_it_is_refu`

```diff
@@ -47,7 +47,11 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-        if !filter.owners.iter().all(|owner| is_concrete(owner)) {
+        if !filter
+            .owners
+            .first()
+            .is_some_and(|owner| is_concrete(owner))
+        {
```

### g07_concrete_last_owner_only

caught by nextest: `read_filters::attack_tests::given_an_empty_or_wildcard_owner_anywhere_in_a_grant_then_it_is_refu`

```diff
@@ -47,7 +47,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-        if !filter.owners.iter().all(|owner| is_concrete(owner)) {
+        if !filter.owners.last().is_some_and(|owner| is_concrete(owner)) {
```

### g08_concrete_any

caught by nextest: `read_filters::attack_tests::given_an_empty_or_wildcard_owner_anywhere_in_a_grant_then_it_is_refu`

```diff
@@ -47,7 +47,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-        if !filter.owners.iter().all(|owner| is_concrete(owner)) {
+        if !filter.owners.iter().any(|owner| is_concrete(owner)) {
```

### g09_wildcard_contains

caught by nextest: `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos` and others

```diff
@@ -56,7 +56,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-    !owner.is_empty() && owner != OWNER_WILDCARD
+    !owner.is_empty() && !owner.contains(OWNER_WILDCARD)
```

### g10_only_wildcard

caught by nextest: `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos` and others

```diff
@@ -56,7 +56,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-    !owner.is_empty() && owner != OWNER_WILDCARD
+    owner != OWNER_WILDCARD
```

### g11_only_empty

caught by nextest: `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos` and others

```diff
@@ -56,7 +56,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-    !owner.is_empty() && owner != OWNER_WILDCARD
+    !owner.is_empty()
```

### g12_noncon_reported_as_noowner

caught by nextest: `read_filters::attack_tests::given_an_empty_or_wildcard_owner_anywhere_in_a_grant_then_it_is_refu` and others

```diff
@@ -48,7 +48,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-            return Err(ReadFilterError::GrantFilterNonConcreteOwner { branch });
+            return Err(ReadFilterError::GrantFilterWithoutOwner { branch });
```

### g13_all_empty_owners_is_noowner

caught by nextest: `read_filters::tests::given_an_invalid_grant_then_it_is_refused` and others

```diff
@@ -44,7 +44,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-        if filter.owners.is_empty() {
+        if filter.owners.iter().all(String::is_empty) {
```

### g14_grant_branches_hardcoded

caught by nextest: `read_filters::attack_tests::given_a_grant_at_the_branch_limit_then_it_is_accepted_and_one_more_i`

```diff
@@ -38,7 +38,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-            branches: filters.len(),
+            branches: MAX_FILTER_BRANCHES + 1,
```

### g15_wildcard_only_when_alone

caught by nextest: `read_filters::attack_tests::given_an_empty_or_wildcard_owner_anywhere_in_a_grant_then_it_is_refu`

```diff
@@ -47,7 +47,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-        if !filter.owners.iter().all(|owner| is_concrete(owner)) {
+        if filter.owners.iter().any(String::is_empty) || filter.owners == [OWNER_WILDCARD] {
```

### c01_cardinality_before_owner

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos` and others

```diff
@@ -75,10 +75,10 @@ pub fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError
+        validate_selector_cardinality("client", branch, filter)?;
-        validate_selector_cardinality("client", branch, filter)?;
```

### c02_owner_pass_first

caught by nextest: `read_filters::table_tests::given_every_client_list_of_the_table_when_validated_then_the_result_i` and others

```diff
@@ -78,6 +78,8 @@ pub fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError
+    }
+    for (branch, filter) in filters.iter().enumerate() {
```

### c03_owners_nonblank

caught by nextest: `read_filters::attack_tests::given_client_owners_then_they_are_refused_whatever_else_the_filter_h` and others

```diff
@@ -75,7 +75,7 @@ pub fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError
-        if !filter.owners.is_empty() {
+        if filter.owners.iter().any(|owner| !owner.is_empty()) {
```

### c04_client_branches_hardcoded

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos` and others

```diff
@@ -70,7 +70,7 @@ fn is_concrete(owner: &str) -> bool {
-            branches: filters.len(),
+            branches: MAX_FILTER_BRANCHES + 1,
```

### c05_wildcard_owner_allowed

caught by nextest: `read_filters::attack_tests::given_client_owners_then_they_are_refused_whatever_else_the_filter_h` and others

```diff
@@ -75,7 +75,7 @@ pub fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError
-        if !filter.owners.is_empty() {
+        if filter.owners.iter().any(|owner| owner != OWNER_WILDCARD) {
```

### c06_client_empty_refused

caught by nextest: `read_filters::attack_tests::given_a_client_list_at_the_branch_limit_then_it_is_accepted_and_one_` and others

```diff
@@ -68,6 +68,9 @@ fn is_concrete(owner: &str) -> bool {
+    if filters.is_empty() {
+        return Err(ReadFilterError::EmptyIntersection);
+    }
@@ -126,6 +129,9 @@ pub fn intersect_read_filters(
+    if narrowing.is_empty() {
+        return Ok(grant.to_vec());
+    }
```

### s01_values_hardcoded

caught by nextest: `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos` and others

```diff
@@ -101,7 +101,7 @@ fn validate_selector_cardinality(
-                values,
+                values: MAX_SELECTOR_VALUES + 1,
```

### s02_distinct_count

caught by nextest: `read_filters::attack_tests::given_a_grant_selector_at_the_limit_then_it_is_accepted_and_one_more` and others

```diff
@@ -92,8 +92,8 @@ fn validate_selector_cardinality(
-        ("schema types", filter.schema_types.len()),
-        ("aggregate IDs", filter.aggregate_ids.len()),
+        ("schema types", dedup(&filter.schema_types).len()),
+        ("aggregate IDs", dedup(&filter.aggregate_ids).len()),
@@ -109,6 +109,16 @@ fn validate_selector_cardinality(
+fn dedup(values: &[String]) -> Vec<String> {
+    let mut out: Vec<String> = Vec::new();
+    for value in values {
+        if !out.contains(value) {
+            out.push(value.clone());
+        }
+    }
+    out
+}
+
```

### s03_distinct_owners

caught by nextest: `read_filters::attack_tests::given_a_grant_selector_at_the_limit_then_it_is_accepted_and_one_more`

```diff
@@ -91,7 +91,7 @@ fn validate_selector_cardinality(
-        ("owners", filter.owners.len()),
+        ("owners", dedup(&filter.owners).len()),
@@ -109,6 +109,16 @@ fn validate_selector_cardinality(
+fn dedup(values: &[String]) -> Vec<String> {
+    let mut out: Vec<String> = Vec::new();
+    for value in values {
+        if !out.contains(value) {
+            out.push(value.clone());
+        }
+    }
+    out
+}
+
```

### s04_selector_order

caught by nextest: `read_filters::attack_tests::given_several_selectors_over_the_limit_then_the_first_in_gos_order_i` and others

```diff
@@ -91,8 +91,8 @@ fn validate_selector_cardinality(
-        ("owners", filter.owners.len()),
+        ("owners", filter.owners.len()),
```

### s05_selector_order_ids

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos` and others

```diff
@@ -92,8 +92,8 @@ fn validate_selector_cardinality(
-        ("schema types", filter.schema_types.len()),
+        ("schema types", filter.schema_types.len()),
```

### s07_branch_zero

caught by nextest: `read_filters::attack_tests::given_a_grant_selector_at_the_limit_then_it_is_accepted_and_one_more` and others

```diff
@@ -99,7 +99,7 @@ fn validate_selector_cardinality(
-                branch,
+                branch: 0,
```

### s08_largest_selector

caught by nextest: `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos` and others

```diff
@@ -95,6 +95,8 @@ fn validate_selector_cardinality(
+    let mut selectors = selectors;
+    selectors.sort_by_key(|(_, values)| std::cmp::Reverse(*values));
```

### i01_empty_grant_no_narrowing_refused

caught by nextest: `read_filters::intersection_tests::given_no_client_filter_then_the_result_is_the_grant_unchecked_` and others

```diff
@@ -127,6 +127,9 @@ pub fn intersect_read_filters(
+    if grant.is_empty() {
+        return Err(ReadFilterError::EmptyIntersection);
+    }
```

### i02_default_narrowing_shortcut

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -127,7 +127,7 @@ pub fn intersect_read_filters(
-    if narrowing.is_empty() {
+    if narrowing.iter().all(|filter| *filter == Filter::default()) {
```

### i03_any_default_narrowing_shortcut

caught by nextest: `public_api` and others

```diff
@@ -130,6 +130,9 @@ pub fn intersect_read_filters(
+    if narrowing.contains(&Filter::default()) {
+        return Ok(grant.to_vec());
+    }
```

### i04_dedup_conjunctions

caught by nextest: `read_filters::intersection_tests::given_several_filters_on_each_side_then_the_result_is_in_order` and others

```diff
@@ -136,6 +136,9 @@ pub fn intersect_read_filters(
+            if effective.contains(&conjunction) {
+                continue;
+            }
```

### i05_truncate_at_limit

caught by nextest: `read_filters::intersection_tests::given_an_intersection_at_the_branch_limit_then_it_is_accepted_` and others

```diff
@@ -138,9 +138,8 @@ pub fn intersect_read_filters(
-                return Err(ReadFilterError::IntersectionBranchLimit {
-                    limit: MAX_FILTER_BRANCHES,
-                });
+                effective.truncate(MAX_FILTER_BRANCHES);
+                return Ok(effective);
```

### i06_break_on_impossible

caught by nextest: `read_filters::intersection_tests::given_several_filters_on_each_side_then_the_result_is_in_order` and others

```diff
@@ -134,7 +134,7 @@ pub fn intersect_read_filters(
-                continue;
+                break;
```

### i07_narrowing_outer

caught by nextest: `read_filters::intersection_tests::given_several_filters_on_each_side_then_the_result_is_in_order` and others

```diff
@@ -131,8 +131,8 @@ pub fn intersect_read_filters(
-    for granted in grant {
-        for requested in narrowing {
+    for requested in narrowing {
+        for granted in grant {
```

### i08_validate_only_when_grant_nonempty

caught by nextest: `read_filters::attack_tests::given_client_owners_then_they_are_refused_whatever_else_the_filter_h` and others

```diff
@@ -126,7 +126,9 @@ pub fn intersect_read_filters(
-    validate_client_filters(narrowing)?;
+    if !grant.is_empty() {
+        validate_client_filters(narrowing)?;
+    }
```

### i09_no_cardinality_in_intersection

caught by nextest: `read_filters::attack_tests::given_a_client_selector_at_the_limit_then_it_is_accepted_and_one_mor` and others

```diff
@@ -126,7 +126,18 @@ pub fn intersect_read_filters(
-    validate_client_filters(narrowing)?;
+    if narrowing.len() > MAX_FILTER_BRANCHES {
+        return Err(ReadFilterError::ClientBranchLimit {
+            branches: narrowing.len(),
+            limit: MAX_FILTER_BRANCHES,
+        });
+    }
+    if let Some(branch) = narrowing
+        .iter()
+        .position(|filter| !filter.owners.is_empty())
+    {
+        return Err(ReadFilterError::ClientFilterWithOwners { branch });
+    }
```

### i10_owners_concrete_only

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -157,7 +157,12 @@ struct Impossible;
-        owners: granted.owners.clone(),
+        owners: granted
+            .owners
+            .iter()
+            .filter(|owner| is_concrete(owner))
+            .cloned()
+            .collect(),
```

### i11_owners_dedup

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -109,6 +109,16 @@ fn validate_selector_cardinality(
+fn dedup(values: &[String]) -> Vec<String> {
+    let mut out: Vec<String> = Vec::new();
+    for value in values {
+        if !out.contains(value) {
+            out.push(value.clone());
+        }
+    }
+    out
+}
+
@@ -157,7 +167,7 @@ struct Impossible;
-        owners: granted.owners.clone(),
+        owners: dedup(&granted.owners),
```

### i12_owners_sorted

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -157,7 +157,11 @@ struct Impossible;
-        owners: granted.owners.clone(),
+        owners: {
+            let mut owners = granted.owners.clone();
+            owners.sort();
+            owners
+        },
```

### i13_limit_on_pairs_when_all_meet

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -130,6 +130,11 @@ pub fn intersect_read_filters(
+    if grant.len() * narrowing.len() > MAX_FILTER_BRANCHES * MAX_FILTER_BRANCHES {
+        return Err(ReadFilterError::IntersectionBranchLimit {
+            limit: MAX_FILTER_BRANCHES,
+        });
+    }
```

### i14_empty_grant_with_narrowing_ok

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos` and others

```diff
@@ -130,6 +130,9 @@ pub fn intersect_read_filters(
+    if grant.is_empty() {
+        return Ok(Vec::new());
+    }
```

### i15_limit_before_empty_validation

caught by nextest: `read_filters::intersection_tests::given_an_intersection_at_the_branch_limit_then_it_is_accepted_` and others

```diff
@@ -147,6 +147,7 @@ pub fn intersect_read_filters(
+    effective.dedup();
```

### v01_requested_order

caught by nextest: `read_filters::intersection_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grant` and others

```diff
@@ -205,8 +205,8 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-    for value in granted {
-        if requested.contains(value) && !intersection.contains(value) {
+    for value in requested {
+        if granted.contains(value) && !intersection.contains(value) {
```

### v02_smaller_list_order

caught by nextest: `read_filters::intersection_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grant` and others

```diff
@@ -205,8 +205,13 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-    for value in granted {
-        if requested.contains(value) && !intersection.contains(value) {
+    let (outer, inner) = if granted.len() <= requested.len() {
+        (granted, requested)
+    } else {
+        (requested, granted)
+    };
+    for value in outer {
+        if inner.contains(value) && !intersection.contains(value) {
```

### v03_no_dedup

caught by nextest: `read_filters::intersection_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grant` and others

```diff
@@ -206,7 +206,7 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-        if requested.contains(value) && !intersection.contains(value) {
+        if requested.contains(value) {
```

### v04_adjacent_dedup

caught by nextest: `read_filters::intersection_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grant` and others

```diff
@@ -206,7 +206,7 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-        if requested.contains(value) && !intersection.contains(value) {
+        if requested.contains(value) && intersection.last() != Some(value) {
```

### v05_sorted

caught by nextest: `read_filters::intersection_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grant` and others

```diff
@@ -210,6 +210,7 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
+    intersection.sort();
```

### v06_dedup_requested_copy

caught by nextest: `read_filters::intersection_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grant` and others

```diff
@@ -109,6 +109,16 @@ fn validate_selector_cardinality(
+fn dedup(values: &[String]) -> Vec<String> {
+    let mut out: Vec<String> = Vec::new();
+    for value in values {
+        if !out.contains(value) {
+            out.push(value.clone());
+        }
+    }
+    out
+}
+
@@ -199,7 +209,7 @@ fn intersect_optional_value(
-        return Ok(requested.to_vec());
+        return Ok(dedup(requested));
```

### v07_dedup_granted_copy

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos` and others

```diff
@@ -109,6 +109,16 @@ fn validate_selector_cardinality(
+fn dedup(values: &[String]) -> Vec<String> {
+    let mut out: Vec<String> = Vec::new();
+    for value in values {
+        if !out.contains(value) {
+            out.push(value.clone());
+        }
+    }
+    out
+}
+
@@ -202,7 +212,7 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-        return Ok(granted.to_vec());
+        return Ok(dedup(granted));
```

### v08_case_insensitive

caught by nextest: `read_filters::intersection_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grant` and others

```diff
@@ -206,7 +206,11 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-        if requested.contains(value) && !intersection.contains(value) {
+        if requested
+            .iter()
+            .any(|other| other.eq_ignore_ascii_case(value))
+            && !intersection.contains(value)
+        {
```

### v09_prefix

caught by nextest: `read_filters::intersection_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grant` and others

```diff
@@ -206,7 +206,11 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-        if requested.contains(value) && !intersection.contains(value) {
+        if requested
+            .iter()
+            .any(|other| other.starts_with(value.as_str()))
+            && !intersection.contains(value)
+        {
```

### v10_trim

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -206,7 +206,9 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-        if requested.contains(value) && !intersection.contains(value) {
+        if requested.iter().any(|other| other.trim() == value.trim())
+            && !intersection.contains(value)
+        {
```

### v11_empty_is_ok

caught by nextest: `read_filters::intersection_tests::given_one_selector_that_cannot_be_met_then_the_others_do_not_s` and others

```diff
@@ -210,9 +210,5 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-    if intersection.is_empty() {
-        Err(Impossible)
-    } else {
-        Ok(intersection)
-    }
+    Ok(intersection)
```

### v12_union

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos` and others

```diff
@@ -205,8 +205,8 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-    for value in granted {
-        if requested.contains(value) && !intersection.contains(value) {
+    for value in granted.iter().chain(requested) {
+        if !intersection.contains(value) {
```

### v13_keep_requested_outside

caught by nextest: `read_filters::intersection_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grant` and others

```diff
@@ -212,6 +212,8 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
+    } else if intersection.len() == granted.len() {
+        Ok(requested.to_vec())
```

### v14_sorted_requested_copy

caught by nextest: `read_filters::intersection_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grant` and others

```diff
@@ -199,7 +199,9 @@ fn intersect_optional_value(
-        return Ok(requested.to_vec());
+        let mut copy = requested.to_vec();
+        copy.sort();
+        return Ok(copy);
```

### v15_dedup_requested_first_dup_only

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos` and others

```diff
@@ -206,7 +206,7 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-        if requested.contains(value) && !intersection.contains(value) {
+        if requested.contains(value) && intersection.first() != Some(value) {
```

### v16_empty_string_value_skipped

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -206,7 +206,7 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-        if requested.contains(value) && !intersection.contains(value) {
+        if !value.is_empty() && requested.contains(value) && !intersection.contains(value) {
```

### n01_case_insensitive

caught by nextest: `read_filters::intersection_tests::given_two_namespaces_then_they_meet_only_when_equal_or_one_is_` and others

```diff
@@ -173,7 +173,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty() || granted.eq_ignore_ascii_case(requested) {
```

### n02_prefix_keep_requested

caught by nextest: `read_filters::intersection_tests::given_two_namespaces_then_they_meet_only_when_equal_or_one_is_` and others

```diff
@@ -175,6 +175,8 @@ fn intersect_value(granted: &str, requested: &str) -> Result<String, Impossible>
+    } else if requested.starts_with(granted) {
+        Ok(requested.to_owned())
```

### n03_trim

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos` and others

```diff
@@ -173,7 +173,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty() || granted.trim() == requested.trim() {
```

### n06_wildcard_namespace

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -173,7 +173,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty() || requested == "*" || granted == requested {
```

### n07_granted_wildcard_namespace

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -171,7 +171,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
-    if granted.is_empty() {
+    if granted.is_empty() || granted == "*" {
```

### t01_granted_some_empty_absent

caught by nextest: `read_filters::intersection_tests::given_two_aggregate_types_then_they_meet_only_when_equal_or_on` and others

```diff
@@ -187,6 +187,7 @@ fn intersect_optional_value(
+    let granted = granted.filter(|value| !value.is_empty());
```

### t02_requested_some_empty_absent

caught by nextest: `read_filters::intersection_tests::given_two_aggregate_types_then_they_meet_only_when_equal_or_on` and others

```diff
@@ -187,6 +187,7 @@ fn intersect_optional_value(
+    let requested = requested.filter(|value| !value.is_empty());
```

### t03_case_insensitive

caught by nextest: `read_filters::intersection_tests::given_two_aggregate_types_then_they_meet_only_when_equal_or_on` and others

```diff
@@ -189,7 +189,9 @@ fn intersect_optional_value(
-        (Some(granted), Some(requested)) if granted == requested => Ok(Some(granted.clone())),
+        (Some(granted), Some(requested)) if granted.eq_ignore_ascii_case(requested) => {
+            Ok(Some(granted.clone()))
+        }
```

### t04_result_some_empty_to_none

caught by nextest: `read_filters::intersection_tests::given_two_aggregate_types_then_they_meet_only_when_equal_or_on` and others

```diff
@@ -188,7 +188,7 @@ fn intersect_optional_value(
-        (None, other) | (other, None) => Ok(other.cloned()),
+        (None, other) | (other, None) => Ok(other.filter(|value| !value.is_empty()).cloned()),
```

### t05_trim

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -189,7 +189,9 @@ fn intersect_optional_value(
-        (Some(granted), Some(requested)) if granted == requested => Ok(Some(granted.clone())),
+        (Some(granted), Some(requested)) if granted.trim() == requested.trim() => {
+            Ok(Some(granted.clone()))
+        }
```

### t06_prefix

caught by nextest: `read_filters::intersection_tests::given_two_aggregate_types_then_they_meet_only_when_equal_or_on` and others

```diff
@@ -189,7 +189,9 @@ fn intersect_optional_value(
-        (Some(granted), Some(requested)) if granted == requested => Ok(Some(granted.clone())),
+        (Some(granted), Some(requested)) if requested.starts_with(granted.as_str()) => {
+            Ok(Some(granted.clone()))
+        }
```

### e01_nonexhaustive

caught by nextest (does not compile against the tests)

```diff
@@ -10,6 +10,7 @@ mod tests;
+#[non_exhaustive]
```

### e02_derive_copy_hash

caught by `scripts/check full` (structure: public-surface.txt)

```diff
@@ -9,7 +9,7 @@ mod tests;
-#[derive(Debug, Clone, PartialEq, Eq)]
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
```

### e03_display_limit_const

caught by nextest: `error::tests::given_the_fields_of_a_refusal_then_the_text_holds_them_and_not_the_limits`

```diff
@@ -98,10 +98,9 @@ impl fmt::Display for ReadFilterError {
-            Self::IntersectionBranchLimit { limit } => write!(
-                out,
-                "read filter intersection exceeds the {limit}-branch limit"
-            ),
+            Self::IntersectionBranchLimit { .. } => {
+                write!(out, "read filter intersection exceeds the 64-branch limit")
+            }
```

### e04_display_selector_limit_const

caught by nextest: `error::tests::given_the_fields_of_a_refusal_then_the_text_holds_them_and_not_the_limits`

```diff
@@ -96,7 +96,7 @@ impl fmt::Display for ReadFilterError {
-                "{source} filter {branch} {selector} has {values} values; limit is {limit}"
+                "{source} filter {branch} {selector} has {values} values; limit is 100"
```

### e05_display_grant_limit_const

caught by nextest: `error::tests::given_the_fields_of_a_refusal_then_the_text_holds_them_and_not_the_limits`

```diff
@@ -72,7 +72,7 @@ impl fmt::Display for ReadFilterError {
-                write!(out, "read grant has {branches} branches; limit is {limit}")
+                write!(out, "read grant has {branches} branches; limit is 64")
```

### e06_display_client_limit_const

caught by nextest: `error::tests::given_the_fields_of_a_refusal_then_the_text_holds_them_and_not_the_limits`

```diff
@@ -83,7 +83,7 @@ impl fmt::Display for ReadFilterError {
-                write!(out, "client read has {branches} branches; limit is {limit}")
+                write!(out, "client read has {branches} branches; limit is 64")
```

### e07_error_source_self

caught by `scripts/check full` (structure: public-surface.txt)

```diff
@@ -107,4 +107,8 @@ impl fmt::Display for ReadFilterError {
-impl std::error::Error for ReadFilterError {}
+impl std::error::Error for ReadFilterError {
+    fn description(&self) -> &str {
+        "read filter refused"
+    }
+}
```

### e08_debug_manual

caught by nextest: `public_api`

```diff
@@ -9,7 +9,7 @@ mod tests;
-#[derive(Debug, Clone, PartialEq, Eq)]
+#[derive(Clone, PartialEq, Eq)]
@@ -107,4 +107,10 @@ impl fmt::Display for ReadFilterError {
+impl fmt::Debug for ReadFilterError {
+    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
+        write!(out, "ReadFilterError")
+    }
+}
+
```

### e09_partial_eq_variant_only

caught by `scripts/check full` (structure: public-surface.txt)

```diff
@@ -9,7 +9,7 @@ mod tests;
-#[derive(Debug, Clone, PartialEq, Eq)]
+#[derive(Debug, Clone, Eq)]
@@ -107,4 +107,10 @@ impl fmt::Display for ReadFilterError {
+impl PartialEq for ReadFilterError {
+    fn eq(&self, other: &Self) -> bool {
+        self.to_string() == other.to_string()
+    }
+}
+
```

### i16_validate_after_empty_check

caught by nextest: `read_filters::attack_tests::given_client_owners_then_they_are_refused_whatever_else_the_filter_h` and others

```diff
@@ -126,7 +126,6 @@ pub fn intersect_read_filters(
-    validate_client_filters(narrowing)?;
@@ -147,6 +146,7 @@ pub fn intersect_read_filters(
+    validate_client_filters(narrowing)?;
```

### i17_validate_before_empty_check_after_loop

caught by nextest: `read_filters::tests::given_a_narrowing_over_a_limit_then_it_is_refused` and others

```diff
@@ -126,7 +126,6 @@ pub fn intersect_read_filters(
-    validate_client_filters(narrowing)?;
@@ -144,6 +143,7 @@ pub fn intersect_read_filters(
+    validate_client_filters(narrowing)?;
```

### i18_limit_before_next_pair

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -133,6 +133,11 @@ pub fn intersect_read_filters(
+            if effective.len() >= MAX_FILTER_BRANCHES {
+                return Err(ReadFilterError::IntersectionBranchLimit {
+                    limit: MAX_FILTER_BRANCHES,
+                });
+            }
```

### i21_limit_per_grant_boundary_ge

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -132,6 +132,11 @@ pub fn intersect_read_filters(
+        if effective.len() >= MAX_FILTER_BRANCHES {
+            return Err(ReadFilterError::IntersectionBranchLimit {
+                limit: MAX_FILTER_BRANCHES,
+            });
+        }
```

### v17_equal_lists_shortcut

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -201,6 +201,9 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
+    if granted == requested {
+        return Ok(granted.to_vec());
+    }
```

### v19_subset_shortcut_returns_requested

caught by nextest: `read_filters::intersection_tests::given_two_lists_then_the_result_is_what_both_hold_in_the_grant` and others

```diff
@@ -201,6 +201,12 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
+    if requested.len() > 1
+        && requested.iter().all(|value| granted.contains(value))
+        && requested.len() == granted.len()
+    {
+        return Ok(requested.to_vec());
+    }
```

### b05_only_first_8_owners_checked

caught by nextest: `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos`

```diff
@@ -47,7 +47,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-        if !filter.owners.iter().all(|owner| is_concrete(owner)) {
+        if !filter.owners.iter().take(8).all(|owner| is_concrete(owner)) {
```

### b08_only_first_64_grant_branches_checked

caught by nextest: `read_filters::table_tests::given_every_grant_of_the_table_when_validated_then_the_result_is_gos`

```diff
@@ -42,7 +42,7 @@ pub fn validate_read_grant(filters: &[Filter]) -> Result<(), ReadFilterError> {
-    for (branch, filter) in filters.iter().enumerate() {
+    for (branch, filter) in filters.iter().enumerate().take(16) {
```

### b09_only_first_16_client_branches_checked

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos` and others

```diff
@@ -74,7 +74,7 @@ pub fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError
-    for (branch, filter) in filters.iter().enumerate() {
+    for (branch, filter) in filters.iter().enumerate().take(16) {
```

### b10_only_first_4_client_branches_checked

caught by nextest: `read_filters::table_tests::given_every_client_list_of_the_table_when_validated_then_the_result_i` and others

```diff
@@ -74,7 +74,7 @@ pub fn validate_client_filters(filters: &[Filter]) -> Result<(), ReadFilterError
-    for (branch, filter) in filters.iter().enumerate() {
+    for (branch, filter) in filters.iter().enumerate().take(4) {
```

### n08_unicode_nfc_fold

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos` and others

```diff
@@ -173,7 +173,11 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty()
+        || granted.to_lowercase() == requested.to_lowercase()
+            && granted.is_ascii() == requested.is_ascii()
+            && !granted.is_ascii()
+    {
```

### v21_values_trailing_space

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -206,7 +206,11 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-        if requested.contains(value) && !intersection.contains(value) {
+        if requested
+            .iter()
+            .any(|other| other.trim_end() == value.trim_end())
+            && !intersection.contains(value)
+        {
```

### v23_values_suffix

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -206,7 +206,11 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-        if requested.contains(value) && !intersection.contains(value) {
+        if requested
+            .iter()
+            .any(|other| other.ends_with(value.as_str()))
+            && !intersection.contains(value)
+        {
```

### v24_values_substring

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -206,7 +206,9 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-        if requested.contains(value) && !intersection.contains(value) {
+        if requested.iter().any(|other| value.contains(other.as_str()))
+            && !intersection.contains(value)
+        {
```

### t09_type_suffix

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -189,7 +189,12 @@ fn intersect_optional_value(
-        (Some(granted), Some(requested)) if granted == requested => Ok(Some(granted.clone())),
+        (Some(granted), Some(requested))
+            if granted.ends_with(requested.as_str()) && !requested.is_empty()
+                || granted == requested =>
+        {
+            Ok(Some(granted.clone()))
+        }
```

### n11_ns_suffix

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -173,7 +173,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty() || granted.ends_with(requested) {
```

### n12_ns_requested_prefix_of_granted

caught by nextest: `read_filters::intersection_tests::given_two_namespaces_then_they_meet_only_when_equal_or_one_is_` and others

```diff
@@ -173,7 +173,7 @@ fn intersect_read_filter(granted: &Filter, requested: &Filter) -> Result<Filter,
-    } else if requested.is_empty() || granted == requested {
+    } else if requested.is_empty() || granted.starts_with(requested) {
```

### s09_total_over_limit_refused

caught by nextest: `read_filters::attack_tests::given_several_selectors_over_the_limit_then_the_first_in_gos_order_i` and others

```diff
@@ -95,6 +95,16 @@ fn validate_selector_cardinality(
+    let total = filter.owners.len() + filter.schema_types.len() + filter.aggregate_ids.len();
+    if total > MAX_SELECTOR_VALUES {
+        return Err(ReadFilterError::SelectorLimit {
+            source,
+            branch,
+            selector: "owners",
+            values: total,
+            limit: MAX_SELECTOR_VALUES,
+        });
+    }
```

### v25_granted_all_empty_strings_is_any

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -198,7 +198,7 @@ fn intersect_optional_value(
-    if granted.is_empty() {
+    if granted.iter().all(String::is_empty) {
```

### v26_requested_all_empty_strings_is_any

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -201,7 +201,7 @@ fn intersect_values(granted: &[String], requested: &[String]) -> Result<Vec<Stri
-    if requested.is_empty() {
+    if requested.iter().all(String::is_empty) {
```

### t12_wildcard_type_granted

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -187,6 +187,7 @@ fn intersect_optional_value(
+    let granted = granted.filter(|value| *value != "*");
```

### i22_wildcard_owner_grant_skips_narrowing

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -132,6 +132,12 @@ pub fn intersect_read_filters(
+        if granted.owners.iter().any(|owner| owner == OWNER_WILDCARD)
+            && effective.len() < MAX_FILTER_BRANCHES
+        {
+            effective.push(granted.clone());
+            continue;
+        }
```

### i23_empty_owner_grant_dropped

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -132,6 +132,9 @@ pub fn intersect_read_filters(
+        if granted.owners.iter().any(String::is_empty) {
+            continue;
+        }
```

### i24_wildcard_owner_grant_dropped

caught by nextest: `read_filters::table_tests::given_every_case_of_the_table_when_intersected_then_the_result_is_gos`

```diff
@@ -132,6 +132,9 @@ pub fn intersect_read_filters(
+        if granted.owners.iter().any(|owner| owner == OWNER_WILDCARD) {
+            continue;
+        }
```

