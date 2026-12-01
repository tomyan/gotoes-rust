Commit: e56029d2518dec4c8ad0366b91436310dfc605fa
Verdict: pass

# Slice P4: test adversary (fourth review, on e56029d)

The wrong implementations were tried in a separate scratch worktree, detached
at e56029d. For each one the body of `is_internal_row`
(`crates/gotoes-postgres/src/internal_row.rs`) was replaced, the suite was run
with `timeout 200 cargo nextest run -p gotoes-postgres --no-fail-fast`, and
the file was restored. Baseline: 309 tests, all pass.

The library code of the slice is unchanged since 61aabea. Commit e56029d adds
eleven values to `near` in `zzNearMisses`
(`golden/gen/postgres_records_gen_test.go.txt`): `v+"\n"`, `v+"\r"`,
`v+"\r\n"`, `"\n"+v`, `"\r\n"+v`, `v+"/"`, `"/"+v`, `"\""+v+"\""`,
`"'"+v+"'"`, `v[:len-1]+"x"` and `"x"+v[1:]`. The golden file grows from
2624 to 2712 internal-row cases (11 values x 4 fields x 2 base rows = 88), of
which 123 are internal, up from 101 (the 22 new gap-marker rows with the
namespace or aggregate type varied, which Go does not compare for a gap
marker).

In the tables, "golden" means
`internal_row::tests::every_golden_row_is_internal_exactly_when_go_says_so`.

## The survivors of 74f03c8, now refused

Each edit was applied to each of the five comparisons in turn: owner (o),
namespace (n), aggregate type (a), gap marker schema type (s1) and checkpoint
schema type (s2). The diff shown is for the owner; the others are the same
edit on the other field.

```diff
-    if metadata.owner != OWNER {
+    if metadata.owner.trim_end_matches(['\r', '\n']) != OWNER {
```

| Id | Edit | o | n | a | s1 | s2 |
|---|---|---|---|---|---|---|
| L1 (Y5, Y6, Y7) | `trim_end_matches(['\r', '\n'])` | golden | golden | golden | golden | golden |
| Y12-Y14 | `trim_end_matches('\n')` | golden | golden | golden | golden | golden |
| new | `trim_end_matches('\r')` | golden | golden | golden | golden | golden |
| new | `trim_start_matches(['\r', '\n'])` | golden | golden | golden | golden | golden |
| Y3, Y4 | `trim_matches('"')` | golden | golden | golden | golden | golden |
| new | `trim_matches('\'')` | golden | golden | golden | golden | golden |
| Y8, Y9, X16 | `trim_end_matches('/')` | golden | golden | golden | golden | golden |
| new | `trim_start_matches('/')` | golden | golden | golden | golden | golden |
| new | `trim_matches(char::is_control)` | golden | golden | golden | golden | golden |
| new | `trim_ascii()` | golden | golden | golden | golden | golden |
| new | `trim_matches(\|c\| c.is_ascii_punctuation())` | golden | golden | golden | golden | golden |

Y10 / X14, the namespace compared by length and first letter
(`metadata.namespace.len() == 6 && metadata.namespace.starts_with('s')`), is
refused by golden (the new `v[:len-1]+"x"`, `"systex"`).

L1, the class (b) survivor that failed 74f03c8, is closed. Every class (c)
item listed then is closed as well.

## Further wrong implementations refused

| Id | Edit | Refused by |
|---|---|---|
| Z1 | `(gap marker \|\| checkpoint) && namespace && aggregate type` (precedence) | golden, `a_gap_marker_is_internal_only_under_owner_system`, `the_rows_of_gos_fixture_are_sorted_as_its_comment_says` |
| Z2 | gap marker also requires namespace `system` | the same three |
| Z3 | owner checked only for the gap marker | golden, `a_checkpoint_is_internal_only_under_the_stores_key` |
| Z4 | namespace: first 5 characters and length compared | golden |
| Z5 | namespace or owner: only alphanumeric characters kept before comparing | golden |
| Z6 | namespace: all white space removed (including inside) | golden |
| Z7 | gap marker schema type: trailing digits removed, compared to `gap_marker_v` | golden |
| Z8 | checkpoint schema type by `starts_with("gap_filled")` | golden |
| Z9 | gap marker schema type by `ends_with` | golden |
| Z10 | aggregate type replaced by `aggregate_id == "contiguous"` | golden and three others |
| Z11 | each `==` / `!=` replaced by `<`, `>`, `<=` or `>=` (8 edits, one at a time) | golden (and, for some, the two `a_..._only_...` tests) |

Two edits pass but give Go's result on every input, so they are not wrong
implementations: `namespace == NAMESPACE || namespace == owner` (the owner is
already `"system"`, the same as `NAMESPACE`), and
`namespace == NAMESPACE || aggregate_type == NAMESPACE` (the same conjunction
also requires the aggregate type to be `"watermark"`).

## Class (a) and (b) survivors

None.

## Class (c) survivors (do not fail the slice)

Each passes. Writing any of them takes a normalisation that nothing in the
store calls for, for a character the near-miss list does not hold, or a
comparison of only part of the value. The metadata fields reach
`is_internal_row` as separate columns, so no stripping has anything to
compensate for. None of them is a common Rust habit in the way that stripping
the line break left by `read_line` is (L1). Listed for the founder.

| Id | Edit | Fields where it passes | Test that would refuse it |
|---|---|---|---|
| C1 | `trim_end_matches('.')` | o, n, a, s1, s2 | `v + "."` in `near` |
| C2 | `trim_end_matches('\t')` (tab only; `trim_end()` is refused) | o, n, a, s1, s2 | `v + "\t"` in `near` |
| C3 | `trim_start_matches('\0')` (NUL only, at the start; the end is refused) | o, n, a, s1, s2 | `"\x00" + v` in `near` |
| C4 | compared by length, first and last character only | o, n, a, s1, s2 | a middle letter changed, for example `v[:2] + "x" + v[3:]`, in `near` |
| C5 | compared as a sorted multiset of characters | n (tried there only) | a permutation, for example `"systme"`, in `near` |
| C6 | non-ASCII characters removed before comparing (`filter(char::is_ascii)`) | o, n | `v + " "` or `v + "​"` in `near` (U+00A0 is also refused by `trim()`, so U+200B is the one that refuses only this edit) |
| C7 | full-width forms mapped to ASCII before comparing (a hand-written NFKC) | n (tried there only) | `"ｓｙｓｔｅｍ"` in `near` |
| C8 | gap marker schema type with `-` replaced by `_` before comparing | s1 | `"gap-marker-v1"` in `near` or in `zzInternalRows` |

C8 is the nearest to (b): a schema-name normaliser that treats `-` and `_` as
the same is a thing an author might add on purpose. It still has to be added
on purpose, Go compares exactly (`postgresstore/query_match.go:94-100`), and
the only rows it changes carry owner `system` and a schema type the store
never writes, so it is put in (c).

As in the earlier reviews, the near-miss family cannot hold every character
or rearrangement an edit might strip or accept; the additions in the last
column are cheap if the founder wants them.
