Commit: 74f03c8abf9a9be2d7263dbc3d51d7e97b7d57a3
Verdict: fail

# Slice P4: test adversary (third review, on 74f03c8)

The wrong implementations were tried in a separate scratch worktree, detached
at 74f03c8. Each was run with `timeout 200 cargo nextest run -p gotoes-postgres
--no-fail-fast` and then reverted. Baseline: 309 tests, all pass. The newline
survivors were also applied together and run with `cargo nextest run
--workspace`: 658 tests run, 658 passed.

Commit 74f03c8 adds `zzNearMisses` to the generator: each field of the two
internal rows is varied in turn to a value with a space before or after it, a
tab before it, a NUL after it, `s` after it, `x` or `eu-` before it, `-eu`
after it, its last or first character removed, upper case, a capital first
letter, and the empty string. All seven survivors of 61aabea (N1, N4, N5, N6,
N8, N9, N10) and every variant of them tried here are now refused.

The near-miss list does not hold a value that ends in a line break. A
comparison that strips trailing line breaks before comparing passes every
test, on each of the four fields. That is class (b), so the slice fails.

## The seven survivors of 61aabea, now refused

Every edit below is refused by
`internal_row::tests::every_golden_row_is_internal_exactly_when_go_says_so`
(and, where named, by another test too).

| Id | Edit (in `is_internal_row`) | Also refused by |
|---|---|---|
| N1 | checkpoint schema type by `eq_ignore_ascii_case` | |
| N1b | checkpoint schema type by `to_lowercase() ==` | |
| N1c | gap marker schema type by `to_ascii_lowercase() ==` | |
| N4 | namespace by `starts_with(NAMESPACE)` | |
| N4b | namespace by `ends_with(NAMESPACE)` | |
| N6 | namespace by `contains(NAMESPACE)` | |
| N6b | `NAMESPACE.starts_with(namespace)` | |
| N5 | aggregate type by `starts_with` | |
| N5b | aggregate type by `contains` | |
| N5c | aggregate type by `ends_with` | |
| N8 | namespace `trim()` | |
| N8b | namespace `trim_end()` | |
| N8c | namespace `trim_start()` | |
| N8d | namespace `trim_end_matches('\0')` | |
| N9 | aggregate type `trim()` | |
| N9b | aggregate type `trim_end()` | |
| N10 | owner `trim()` | |
| N10b | owner `trim_end()` | |
| N10c | owner `trim_start()` | |
| N10d | owner by `starts_with(OWNER)` | |
| N10e | owner by `contains(OWNER)` | |
| N10f | owner by `to_lowercase()` | `a_gap_marker_is_internal_only_under_owner_system` |
| N10g | owner `trim_end_matches('\0')` | |

## Further wrong implementations refused

All refused by `every_golden_row_is_internal_exactly_when_go_says_so`, and
where named, by another test too.

| Id | Edit | Also refused by |
|---|---|---|
| X1 | checkpoint schema type `trim()` | |
| X2 | gap marker schema type `trim()` | |
| X3 | gap marker schema type by `starts_with("gap_marker")` | |
| X4 | checkpoint schema type by `contains` | |
| X5 | gap marker schema type with trailing digits removed, compared to `gap_marker_v` | |
| X6 | namespace trimmed of white space and control characters | |
| X7 | owner trimmed of white space and control characters | |
| X9 | namespace by Unicode `to_lowercase()` | |
| X10 | namespace by `to_uppercase()` on both sides | |
| X11 | aggregate type by Unicode `to_lowercase()` | |
| X12 | owner checked only for the gap marker | `a_checkpoint_is_internal_only_under_the_stores_key` |
| X13 | owner or namespace `system` accepted | `a_checkpoint_is_internal_only_under_the_stores_key`, `a_gap_marker_is_internal_only_under_owner_system` |
| X15 | namespace cut at the first `-` | |
| X17 | aggregate type with trailing `s` removed | |
| X18 | namespace or aggregate type, not both | `a_checkpoint_is_internal_only_under_the_stores_key` |
| X19 | aggregate type by `eq_ignore_ascii_case` | |
| Y1 | any `gap_marker_v<n>` accepted | |
| Y2 | any `gap_filled_checkpoint_v<n>` accepted | |
| Y11 | gap marker version digits ignored | |

X8 (`metadata.namespace == metadata.owner` in place of
`metadata.namespace == NAMESPACE`) passes, but it is not a wrong
implementation: the owner has already been checked equal to `OWNER`, and
`OWNER` and `NAMESPACE` are both `"system"` (`system.rs:18,20`), so it gives
Go's result on every input.

## Survivors that fail the slice

### L1 (b): trailing line breaks stripped before comparing

```diff
-    if metadata.owner != OWNER {
+    if metadata.owner.trim_end_matches(['\r', '\n']) != OWNER {
         return false;
     }
     metadata.schema_type == GapMarker::SCHEMA_TYPE
         || metadata.schema_type == GapFilledCheckpoint::SCHEMA_TYPE
-            && metadata.namespace == NAMESPACE
-            && metadata.aggregate_type == checkpoint::AGGREGATE_TYPE
+            && metadata.namespace.trim_end_matches(['\r', '\n']) == NAMESPACE
+            && metadata.aggregate_type.trim_end_matches(['\r', '\n']) == checkpoint::AGGREGATE_TYPE
```

Each of the three edits passes alone (Y5 namespace, Y6 owner, Y7 aggregate
type), and all three together pass over the workspace (658 of 658). The same
edit with `trim_end_matches('\n')` passes on the namespace (Y14), the gap
marker schema type (Y12) and the checkpoint schema type (Y13).

Go compares exactly (`postgresstore/query_match.go:94-100`), so under these
edits a row with owner `"system\n"` and schema type `gap_marker_v1`, or a
checkpoint-typed row under namespace `"system\n"`, is internal and a read
hides an application's row. Those values are outside realistic use. Stripping
the line break that `read_line` leaves is a common Rust habit, and an author
can add it as a harmless-looking normalisation without meaning to. Class (b).

Test needed: add `v + "\n"` and `v + "\r\n"` (and for symmetry `"\n" + v`) to
`near` in `zzNearMisses` (`golden/gen/postgres_records_gen_test.go.txt`) and
regenerate `golden/postgres_records.json`. `trim()` is already refused by the
space cases, so this closes only the line-break-specific trims.

## Class (c) survivors (do not fail the slice)

These pass, but writing them needs a normalisation that nothing in the store
calls for, chosen for a character the near-miss list does not hold, or an
edit that compares part of the value. Listed for the founder.

| Id | Edit | Test that would refuse it |
|---|---|---|
| Y3 | namespace `trim_matches('"')` | `"\"" + v + "\""` in `near` |
| Y4 | owner `trim_matches('"')` | same |
| Y8 | namespace `trim_end_matches('/')` | `v + "/"` in `near` |
| Y9 | aggregate type `trim_end_matches('/')` | same |
| Y10 / X14 | namespace compared by length and first character only (`len() == 6 && starts_with('s')`) | a six-letter namespace that starts with `s` and is not `system`, for example `"sydney"`, in `near` or the product |
| X16 | namespace `trim_end_matches('/')` (same as Y8) | `v + "/"` in `near` |

The metadata fields reach `is_internal_row` as separate columns, not as JSON
text (there is no caller in the crate yet, and no `->` extraction of these
fields), so stripping quotes has nothing to compensate for. That is why Y3 and
Y4 are put in (c) and not (b). The near-miss family cannot hold every
character an edit might strip; the cheap additions above close the ones found.
