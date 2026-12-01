Commit: 61aabeae4a02198a6af5a7191ea389be0c77939a
Verdict: fail

# Slice P4: test adversary (second review)

The wrong implementations were tried in a separate scratch worktree, detached at
61aabea. Each was run with `timeout 200 cargo nextest run -p gotoes-postgres
--no-fail-fast` and then reverted. Baseline: 309 tests, all pass. The survivors
were also applied together and run with `cargo nextest run` over the whole
workspace: 658 tests run, 658 passed.

Commit 61aabea refuses all four families found at 32c2352 (S1 to S4), and every
variant of them tried here. It does not close the S4 family completely: the
comparisons in `is_internal_row` can still be loosened in other ways that no
test refuses. Seven wrong implementations passed. All are class (b), so the
slice fails. None is class (a) or (c).

## The four survivors of 32c2352, now refused

| Id | Edit | Refused by |
|---|---|---|
| S1 | `folded`: `name.to_lowercase().to_uppercase()` | `checkpoint_decode::tests::a_dotless_i_or_a_capital_i_with_a_dot_does_not_match_an_i`, `every_golden_payload_go_decodes_gives_the_same_three_values`, `checkpoint::tests::every_golden_stored_checkpoint_is_read_as_go_reads_it` |
| S1b | `name.to_uppercase().to_lowercase().to_uppercase()` | same three |
| F5 | each character's `to_uppercase()` when it is one character, Kelvin sign mapped | same three |
| F6 | each character's first `to_lowercase()` character, then ASCII upper case, long s mapped (only U+0130 shows it) | same three |
| F7 | each character's `to_uppercase()` when the result is ASCII | same three |
| S2 | `malformed_checkpoint`: id written as `"{id}"` | `checkpoint::tests::every_golden_stored_checkpoint_is_read_as_go_reads_it` |
| S2b | id written with Rust's `{id:?}` | same |
| S2c | id written by `go_text::json_string` | same |
| S2d | only `\` and `"` escaped | same |
| S2e | `str::escape_default` | same |
| S2f | ASCII controls, tab, line break, `\` and `"` escaped; U+00A0 printed | same |
| Q2' | `mismatched_checkpoint`: `{id:?}` | `the_id_in_an_error_is_quoted_as_go_quotes_it`, golden |
| S3 | `offset`: minutes not multiplied by the sign | `go_time::tests::a_negative_offset_under_an_hour_keeps_its_sign`, `checkpoint_decode::tests::every_golden_payload_go_decodes_gives_the_same_three_values` |
| S3b | sign applied to the minutes only when the hours are not 0 | same two |
| S3c | sign of the minutes taken from the signed hours | same two |
| S3d | `from_whole_seconds(sign * hours * 3600 + minutes * 60)` | same two, and four other `go_time` tests |
| S4 | namespace and aggregate type by `eq_ignore_ascii_case` | `internal_row::tests::every_golden_row_is_internal_exactly_when_go_says_so` |
| S4b | namespace alone by `eq_ignore_ascii_case` | same |
| S4c | aggregate type alone by `eq_ignore_ascii_case` | same |

## New wrong implementations refused

| Id | Edit | Refused by |
|---|---|---|
| N2 | gap marker schema type by `eq_ignore_ascii_case` | `every_golden_row_is_internal_exactly_when_go_says_so` |
| N3 | owner by `eq_ignore_ascii_case` | same, `a_gap_marker_is_internal_only_under_owner_system` |
| N7 | `namespace.to_lowercase() == NAMESPACE` | `every_golden_row_is_internal_exactly_when_go_says_so` |
| N11 | namespace or aggregate type, not both | same, `a_checkpoint_is_internal_only_under_the_stores_key` |
| N12 | empty namespace also accepted | `every_golden_row_is_internal_exactly_when_go_says_so` |
| N13 | empty owner also accepted | same, `a_gap_marker_is_internal_only_under_owner_system` |

## Survivors that fail the slice

All seven are in `internal_row::is_internal_row`. Go compares all four fields
exactly (`postgresstore/query_match.go:94-100`). The generator's product of
values (`postgres_records_gen_test.go.txt`, `zzInternalRows`) now holds case
variants of the owner, namespace and aggregate type and of the gap marker
schema type, but no case variant of the checkpoint schema type and no value
that differs from the right one by a prefix, a suffix or surrounding spaces.
Each mutant makes Go's "not internal" rows internal, so a read hides an
application's row. The rows that show it (owner `system` with the checkpoint
schema type and a namespace such as `system-eu`, or a value with a space)
are outside realistic use, and none of the edits needs intent: each is a
common way to write a comparison that compares less than it should. Class (b).

### N1 (b): checkpoint schema type compared ignoring ASCII case

```diff
     metadata.schema_type == GapMarker::SCHEMA_TYPE
-        || metadata.schema_type == GapFilledCheckpoint::SCHEMA_TYPE
+        || metadata.schema_type.eq_ignore_ascii_case(GapFilledCheckpoint::SCHEMA_TYPE)
             && metadata.namespace == NAMESPACE
```

This is in the S4 family. The same edit on the gap marker schema type (N2) is
refused by `GAP_MARKER_V1`; there is no `GAP_FILLED_CHECKPOINT_V1`.
Test needed: add `"GAP_FILLED_CHECKPOINT_V1"` (or `"Gap_Filled_Checkpoint_V1"`)
to `schemaTypes` in `zzInternalRows` and regenerate.

### N4 (b): namespace compared by prefix

```diff
-            && metadata.namespace == NAMESPACE
+            && metadata.namespace.starts_with(NAMESPACE)
```

### N6 (b): namespace compared by `contains`

```diff
-            && metadata.namespace == NAMESPACE
+            && metadata.namespace.contains(NAMESPACE)
```

### N5 (b): aggregate type compared by prefix

```diff
-            && metadata.aggregate_type == checkpoint::AGGREGATE_TYPE
+            && metadata.aggregate_type.starts_with(checkpoint::AGGREGATE_TYPE)
```

Test needed for N4, N5 and N6: a namespace that holds `system` and is longer,
for example `"system-eu"` (refuses N4 and N6) and `"eu-system"` (refuses N6),
and an aggregate type `"watermarks"`, in `namespaces` and `aggregateTypes` of
`zzInternalRows`.

### N8 (b): namespace trimmed before comparing

```diff
-            && metadata.namespace == NAMESPACE
+            && metadata.namespace.trim() == NAMESPACE
```

### N9 (b): aggregate type trimmed before comparing

```diff
-            && metadata.aggregate_type == checkpoint::AGGREGATE_TYPE
+            && metadata.aggregate_type.trim() == checkpoint::AGGREGATE_TYPE
```

### N10 (b): owner trimmed before comparing

```diff
-    if metadata.owner != OWNER {
+    if metadata.owner.trim() != OWNER {
```

For N10 the hidden row is any row with owner `" system"` or `"system "` and
schema type `gap_marker_v1`, whatever its namespace and aggregate type.
Test needed for N8, N9 and N10: `"system "` in `namespaces`, `" watermark"` in
`aggregateTypes` and `"system "` in `owners` of `zzInternalRows`. If the product
grows too large, the values can be added as a short list of single-field
variations of the two internal rows instead of to the product.

The combined diff of the survivors that were run together over the workspace
(N1, N4, N9, N10) is

```diff
-    if metadata.owner != OWNER {
+    if metadata.owner.trim() != OWNER {
         return false;
     }
     metadata.schema_type == GapMarker::SCHEMA_TYPE
-        || metadata.schema_type == GapFilledCheckpoint::SCHEMA_TYPE
-            && metadata.namespace == NAMESPACE
-            && metadata.aggregate_type == checkpoint::AGGREGATE_TYPE
+        || metadata.schema_type.eq_ignore_ascii_case(GapFilledCheckpoint::SCHEMA_TYPE)
+            && metadata.namespace.starts_with(NAMESPACE)
+            && metadata.aggregate_type.trim() == checkpoint::AGGREGATE_TYPE
```

## Class (c) variants that passed (they do not fail the slice)

None in this review. H2 of the first review (the row's sequence returned when
it is not positive) is unchanged by 61aabea and still passes; it stays class
(c).

## Equivalent edits

The three listed in the first review (E5, S4', S5') are unchanged.
