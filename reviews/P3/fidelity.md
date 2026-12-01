Commit: a544b75e8b71e1ac5f1a1a0800f856a6198ddd5c
Verdict: pass

# Fidelity review of slice P3 on main: the append statement's text and parameter order

Base: `f486e882afa6af859f9d3f24ff7f55457f18e5f5` (main).

Go reference: `gotoesdev/gotoes` at `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514`, the commit in `golden/SOURCE`.

Rust tests:

- `crates/gotoes-postgres/src/append_statement_sql/tests.rs` (16 tests)
- `crates/gotoes-postgres/src/append_statement_sql/keyword_and_shape_tests.rs` (2 tests)

This review replaces the review of `045354160a28fb9a036879cc1347716382a6a31d`, which also passed. Every check below was run again at this commit.

## What changed since `0453541`

`git diff --stat 0453541 a544b75`, outside `reviews/`, changes one file: `keyword_and_shape_tests.rs`. Its changes are as follows.

- **Old list replaced.** The list of 110 key words is replaced by a string of 471 words.
- **More names per word.** Each word is now tried in three spellings: lower case, upper case and title case. Each spelling is used in five name forms:
  - the word alone;
  - `word.events_seq_id_seq`;
  - `public.word`;
  - `word.word`;
  - `word.word.word`.
- **More positions per name.** Each name is checked in three positions: as both names, as the table name only, and as the sequence name only. The old test used two: both names, and the table name only.
- **Same comparison.** Each check compares the whole text with the text built from control-character placeholders, with the names put in their place. The helper `with_names` is unchanged.
- **Shape test unchanged.** `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos` is outside both diff hunks.

The library code, `tests.rs`, `golden/` and `MAPPING.md` are unchanged.

### Is anything weakened?

No.

- **Old checks are still run.** Each pair the old test checked is still checked with the same full-text equality: both names, and the table name with `events_seq_id_seq` as the sequence.
- **Words dropped.** Compared with the old list, one word is gone: `quotes`. It became a key word in PostgreSQL 17 and is not one in PostgreSQL 16. It is still used as a table name in `tests.rs` (`given_one_sequence_name_and_shape_with_two_tables_...`).
- **Not a Go case.** No Go test or golden case uses the old list, so dropping a word from it does not affect any Go test. See note 3.

### The list was checked against PostgreSQL

The local PostgreSQL 16.15 client binaries `/usr/lib/postgresql/16/bin/psql` and `pg_dump` contain the key-word table. I extracted it from them: it runs from `abort` to `zone`. Sorted, it is identical to the test's 471 words.

## What was run

- **Rust tests.** `cargo test -p gotoes-postgres`, run with a timeout: 18 passed, 0 failed, 0 ignored.
- **Golden table hash.** `golden/postgres_append.json` at this commit has sha256 `77c7aa697c42b3c44bdb10c6981b148192d244fc0e457934f61611fc34b5d254`.
- **Golden table regeneration.** In this review's first run, the Go generator ran from a clean scratch worktree of Go at `9bdd029`, using the command in the generator's header. It produced a byte-identical file (checked with `cmp`):
  - 58 cases;
  - 4 of them without an erasure expiry.

  The scratch worktree has been removed.
- **The Go test.** `TestBuildAppendStatement_...` passes at `9bdd029`.
- **Go `main` since `9bdd029`.** Go `origin/main` (`d9c89c7`) is two commits past `9bdd029`. Neither commit touches `postgresstore/append_statement*` or `internal/store/prepare_batch_event.go`.

## Go tests and their status

### `postgresstore/append_statement_sql_test.go` (the slice's own test file)

`TestBuildAppendStatement_GivenOneShapeWithDifferentMarkers_WhenBuilt_ThenTheTextIsTheSameAndTheMarkersAreArguments` builds two batches. Both have:

- 2 events, with event 1 referencing position 0;
- table `events`;
- sequence `events_seq_seq`.

The first batch uses the marker `1234567890123456` and the second uses `6543210987654321`. The test makes five assertions.

| Go assertion | Status | Rust |
|---|---|---|
| `require.Equal(first.sql, second.sql)`: the text does not depend on the marker value | not applicable | `append_statement_text` is not given marker values, so its text cannot depend on them. The `MAPPING.md` row for `buildAppendStatement` records this. Go's generator checks the same property for all 58 golden cases, and the Rust text matches Go's byte for byte. |
| `require.NotContains(first.sql, "1234567890123456")` | not applicable | Same reason and `MAPPING.md` row as above. |
| `require.Contains(first.args, "1234567890123456")` | not applicable (deferred) | Deferred to slice E2 by the `MAPPING.md` row `appendBatchStatement, runAppendStatement, ...`. That row says E2 owes the check that a marker is bound as its decimal digits, as text. |
| `require.Contains(second.args, "6543210987654321")` | not applicable (deferred) | Same as above. |
| `require.True(strings.Contains(first.sql, "replace(i.data, $"))` | ported | `given_a_reference_when_built_then_the_marker_is_a_parameter_of_replace`, with the same shape. It checks for `$22` exactly, that there are 22 parameters, and that parameter 22 is the marker. A comment names the Go test. |

### `golden/gen/postgres_append_gen_test.go.txt` (Go's builder itself, 58 cases)

| Go case | Status | Rust |
|---|---|---|
| SQL text, every case | ported | `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`: the whole text must be equal, and the number of cases is fixed at 58. |
| Parameter order, every case | ported | `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`: the whole list of labels must be equal. |
| Null arguments for an absent erasure expiry, 4 cases | ported | `given_a_golden_shape_without_erasure_expiry_when_built_then_gos_null_arguments_are_the_erasure_parameters`: the exact list, with the number of cases fixed at 4. |
| An absent origin agent is bound as the empty string; data and markers are bound as strings | not applicable (deferred) | Binding values is covered by `MAPPING.md` rows: the `args` order row and the E2 row. The byte-for-byte test covers the text for cases with no origin agent. |

### Go test files deferred to slice E2

| Go test | Status | `MAPPING.md` row |
|---|---|---|
| `append_statement_as_written_test.go`: `TestPrepareBatchEvent_GivenReferencesToTwoPositions_...` | not applicable (deferred) | `preparedBatchEvent, prepareBatch, prepareBatchEvent and TestPrepareBatchEvent_...`, deferred to E2 |
| `append_statement_cache_test.go`: 4 tests | not applicable (deferred) | `appendStatementCache, maxPreparedAppendShapes`, deferred to E2 (see note 1) |
| `append_statement_order_test.go`: 2 tests, need a database | not applicable (deferred) | `appendBatchStatement, runAppendStatement, ...`, deferred to E2; names the file and the count |
| `append_statement_duplicate_test.go`: 3 tests, need a database | not applicable (deferred) | Same row; names the file and the count |
| `append_statement_race_test.go`: 1 test, needs a database | not applicable (deferred) | Same row; names the file and the count |
| `append_statement_shapes_test.go`: 1 test, needs a database | not applicable (deferred) | Same row; names the file and the count |
| `append_statement_bench_test.go`: `BenchmarkAppendPath` | not applicable | A benchmark of the append against a database. It asserts nothing about the text and has no `MAPPING.md` row (see note 2). |

No other Go test file calls `buildAppendStatement`, `inputRow` or `patchExpression`.

**Missing: none. Weakened: none.**

## The tests in `keyword_and_shape_tests.rs`, checked against Go's `buildAppendStatement` at `9bdd029`

### Key-word names

Go writes `table` twice and `sequenceName` once, each with `%s`. The builder does no quoting, case folding or splitting on `.`. Every name, in every case and qualified form, is therefore written exactly as given. That is the same text the test builds by putting the names in place of the placeholders. The test asserts nothing that Go does not do.

### Reference shapes

The expected values follow Go's builder:

- `$1` is the creation time.
- Each event adds ten parameters, then one parameter per marker.
- Each marker wraps the expression in one more `replace()`, and the result is cast to `::jsonb`.
- Each event that has markers gets its own `WHEN %d THEN` branch inside `CASE i.idx ... ELSE i.data::jsonb END`.
- Positions are written with `%d` and are not checked.

The test covers 845 shapes. I checked these expected values by reading the Go source; I did not run Go on these shapes.

## Other Rust tests with no Go test of their own

The tests in `tests.rs` are unchanged since `307a501`, and each asserts what Go's builder does.

## Notes (not failing)

1. **Cache tests not named in `MAPPING.md`.** The `appendStatementCache` row does not name `append_statement_cache_test.go` or its 4 tests, as the E2 row does for the database test files. The handover note does list the file.
2. **Benchmark has no row.** `BenchmarkAppendPath` has no `MAPPING.md` row. It is a benchmark, not a test, so it is not counted here.
3. **`quotes` is no longer in the key-word list.** It is not a PostgreSQL 16 key word, but it is one in PostgreSQL 17. The only test that still uses it as a table name counts occurrences, so it would not notice a quoted name. Go writes every name the same way, so for fidelity this does not matter. Whether the coverage is enough is a question for the adversary review.
4. **Notes carried over from earlier reviews.**
   - The empty-names test has no comment saying that Go refuses an empty table name before the builder runs.
   - The helper `text_with_names_substituted` in `tests.rs` would give a wrong expectation for a sequence name that contains `TABLE`. No test uses such a name.
5. **Negative positions.** Positions are `usize` in Rust, so a negative position cannot be passed. Go refuses a negative position before the builder.
