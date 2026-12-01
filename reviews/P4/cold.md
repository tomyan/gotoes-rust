Commit: 74f03c8abf9a9be2d7263dbc3d51d7e97b7d57a3
Verdict: pass

# Cold review of slice P4, second confirm pass

Reviewed: `git diff 1dfd2fd 74f03c8`, read against Go `gotoesdev/gotoes` at
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (`golden/SOURCE` names the same
commit). The commit touches four files: the generator
`golden/gen/postgres_records_gen_test.go.txt` (new `zzNearMisses`), the
regenerated `golden/postgres_records.json`, and two counts in
`crates/gotoes-postgres/src/golden_tests.rs:142` (2520 to 2624) and
`crates/gotoes-postgres/src/internal_row/tests.rs:40` (75 to 101). No
library code changes.

## What I ran

- `scripts/check full` at 74f03c8, clean working tree, under `timeout 590`:
  exit 0 ("full gate passed").
- The generator at 74f03c8, by the commands in its header, in a fresh copy
  of the Go worktree at 9bdd029 (the worktree itself not edited),
  `DATABASE_URL` unset: `go test` ok. Its output equals the committed
  `golden/postgres_records.json` in every section, and line for line in the
  text, except the 38 gap marker cases of kind "direct row" and "direct
  message", where only the clock fields differ (`now`, `ulid`, `created`, and
  the times and ULIDs inside `id`, `data` and `message`), as the generator
  header says. With ULIDs and times masked, the 38 cases are equal.
- Against 1dfd2fd: the first 2,520 `internal_rows` cases are unchanged; the
  only other changed section is `gap_markers`, and only in the same clock
  fields (a regeneration side effect, not a content change).

## The new cases against Go

`zzNearMisses` builds two bases (checkpoint row: owner `system`, namespace
`system`, aggregate type `watermark`, schema type `checkpointSchemaType`;
gap marker row: owner `system`, namespace `delivery`, aggregate type
`quote`, schema type `gapMarkerSchemaType`), varies each of the four
fields in turn over 13 values, and restores the field after each one:
2 x 4 x 13 = 104 cases. `Internal` is set by calling Go's own
`isInternalRow`, not written by hand. Go `postgresstore/query_match.go:94-100`
returns true for owner `system` with schema type `gap_marker_v1`
regardless of namespace and aggregate type, and for the checkpoint only on
an exact match of all four. So the 26 internal cases are exactly the gap
marker's 13 namespace and 13 aggregate type variants; I counted 26 of 104
in the committed file, and 101 of 2,624 in all (75 + 26), matching the
Rust assertions. Rust's `every_golden_row_is_internal_exactly_when_go_says_so`
checks every case, including the new ones, and passes in the gate.

## The commit message

Each statement holds: 104 cases; the four fields varied are the ones Go
compares; the 13 values are a trailing and leading space, a leading tab, a
trailing NUL (the message says "a space, tab or NUL around it", which is
true taken together), suffixes `s` and `-eu`, prefixes `x` and `eu-`, cut
short at either end, upper case, capitalised, and empty; Go marks 26
internal because a gap marker's namespace and aggregate type are not
compared. The Go commit is recorded.

## Earlier findings

None open. My report on 61aabea was a pass with no open findings, and
74f03c8 changes no code those findings concerned.

## Findings

None.
