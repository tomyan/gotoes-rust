Commit: 307a5017620d25b2837925572431c80802778a0c
Verdict: pass

Cold review of slice P3 at 307a501, against base f486e88 (main) and Go
`gotoesdev/gotoes` at 9bdd029 (`golden/SOURCE`). Go's
`postgresstore/append_statement_sql.go` and `internal/store/` have not
changed between 9bdd029 and Go's current main (efa2219).

## What was checked

- Gate: `scripts/check full` with `CARGO_TARGET_DIR` unset, run in the
  checkout at 80c5fd9. That commit differs from 307a501 only under
  `reviews/` (`git diff --quiet 307a501 HEAD -- . ':!reviews'`). Exit
  code 0, "full gate passed".
- Golden table: I ran `golden/gen/postgres_append_gen_test.go.txt` by its
  header's commands in a scratch worktree of Go at 9bdd029. Its output is
  byte for byte the committed `golden/postgres_append.json` (`cmp`). The
  Rust test asserts all 58 cases for text and parameter order.
- Behaviour against Go, line by line:
  - `append_statement_text` (`crates/gotoes-postgres/src/append_statement_sql.rs`
    lines 96-116) against `buildAppendStatement` (Go lines 47-93): created
    is the first argument; each row is pushed, then that event's patch if
    it has markers; the rows are joined with ",\n"; the data expression is
    the same in both.
  - `input_row` (Rust 128-146) against `inputRow` (Go 95-102): the same
    format and the same order of arguments. `$1` comes from `createdArg`,
    which is always `$1`.
  - `patch_expression` (Rust 152-161) against `patchExpression` (Go
    106-113): the same nesting, the same order of arguments, and `%d` of
    BatchIndex.
  - `statement_sql` (Rust 175-209) against the Go raw string: the same
    text, tabs included (the golden test confirms it). The names go in as
    format arguments in both languages, so a name that holds `{`, `}` or
    `%` is not read as part of the template.
- Statements: `PrepareBatchEvent` refuses positions `< 0` or
  `>= position` (Go `internal/store/prepare_batch_event.go` lines 26-28).
  `validateTableName` is called at `postgresstore/validate.go:25` and
  `apply_schema.go:26`. `identitySequenceName` uses
  `pg_get_serial_sequence` (`sequence_taken.go:86-100`). The Go test files
  and their test counts named in the MAPPING.md E2 rows are right (order
  2, duplicate 3, race 1, shapes 1, as_written 1). The ported test's
  comment names
  `TestBuildAppendStatement_GivenOneShapeWithDifferentMarkers_...`, which
  exists at `postgresstore/append_statement_sql_test.go`.
- Public surface: every item is `pub(crate)`. `public-items.txt` is the
  one empty line `scripts/public-names` prints for a crate with no
  re-exports. `public-surface.txt` records the derives and the `impl` of
  the module, as `scripts/public-surface` at main does; the gate's
  structure stage accepts it. The signatures and shapes match the
  MAPPING.md rows of "Append statement text (slice P3)". The private
  `Parameters` type and the private `data_expression`, `statement_sql` and
  `ROW_COLUMNS` are what the row "private functions of the same module"
  covers.
- Lint expectation: `lib.rs`
  `cfg_attr(not(test), expect(dead_code, ...))`. The reason holds: nothing
  outside the module's tests uses it, and in the test build every item is
  used.
- Scope of the copy onto main: the diff from f486e88 touches only the
  crate, its Cargo.lock entry, the golden file and its generator, P3's
  own rows in LEDGER.md and MAPPING.md (Area E), P3's lines in PLAN.md,
  and `reviews/P3/`. Nothing from another slice came across. No
  conflict marker was added (grep of the added lines). FACTORY.md is
  unchanged. Its line 121 on hand-run generators covers this table, and
  the LEDGER.md row names 9bdd029 as that line requires.

## Findings

None that changes behaviour, the public API or whether a statement is true.

## Note (not a finding)

- MAPPING.md, Area E, the `appendStatementCache`, `maxPreparedAppendShapes`
  row ("not yet mapped"): Go's `postgresstore/append_statement_cache_test.go`
  holds four tests of the cache, and `append_statement_bench_test.go` is a
  benchmark. The row lists neither among the tests slice E2 owes, as the
  `appendBatchStatement` row does for its tests. The row puts the cache
  in E2, so its tests go with it, but saying so would keep the list of
  owed tests complete. This does not affect P3.
