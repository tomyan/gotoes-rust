Commit: 045354160a28fb9a036879cc1347716382a6a31d
Verdict: pass

# Fidelity review of slice P3 on main: the append statement's text and parameter order

Base `f486e882afa6af859f9d3f24ff7f55457f18e5f5` (main). Go reference `gotoesdev/gotoes`
at `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514` (the commit in `golden/SOURCE`).
Rust tests: `crates/gotoes-postgres/src/append_statement_sql/tests.rs` (16 tests)
and `crates/gotoes-postgres/src/append_statement_sql/keyword_and_shape_tests.rs`
(2 tests).

This replaces the review of `307a5017620d25b2837925572431c80802778a0c` (verdict
pass). The checks below were run again at this commit.

## What changed since `307a501`

`git diff --stat 307a501 0453541`, outside `reviews/`:

- `crates/gotoes-postgres/src/append_statement_sql.rs`: two lines,
  `#[cfg(test)] mod keyword_and_shape_tests;`. No library code changed.
- `crates/gotoes-postgres/src/append_statement_sql/keyword_and_shape_tests.rs`:
  new, two tests.
- `tests.rs`, `golden/`, `MAPPING.md`, `Cargo.toml`: no change. No test was
  removed or altered, so nothing that `307a501` asserted is weakened.

## What was run

- `cargo test -p gotoes-postgres` (with a timeout): 18 passed, 0 failed,
  0 ignored.
- `golden/postgres_append.json` at this commit has sha256
  `77c7aa697c42b3c44bdb10c6981b148192d244fc0e457934f61611fc34b5d254`. That is
  the same hash as the file that `golden/gen/postgres_append_gen_test.go.txt`
  produced in this review's earlier run, from a clean scratch worktree of Go
  `9bdd029` with the header's command. That run gave a byte-identical file
  (`cmp`) with 58 cases, 4 of them without an erasure expiry. The scratch
  worktree has been removed.
- The Go test `TestBuildAppendStatement_...` passes at `9bdd029`.
- Go `origin/main` (`d9c89c7`) is two commits past `9bdd029`. Neither commit
  touches `postgresstore/append_statement*` or
  `internal/store/prepare_batch_event.go`.

## Go tests and their status

### `postgresstore/append_statement_sql_test.go` (the slice's own test file)

`TestBuildAppendStatement_GivenOneShapeWithDifferentMarkers_WhenBuilt_ThenTheTextIsTheSameAndTheMarkersAreArguments`
builds two batches of 2 events (event 1 references position 0) with markers
`1234567890123456` and `6543210987654321`, table `events`, sequence
`events_seq_seq`, and makes five assertions:

| Go assertion | Status | Rust |
|---|---|---|
| `require.Equal(first.sql, second.sql)` (the text does not depend on the marker value) | not applicable | `append_statement_text` takes no marker values, so the text cannot depend on them. MAPPING row `buildAppendStatement`: "The text depends only on the two names, the number of events and, for each event, the batch positions its markers name". Go's generator also checks this property for all 58 golden cases (`zzCase` fails if the text changes with the markers), and the Rust text matches that text byte for byte. |
| `require.NotContains(first.sql, "1234567890123456")` | not applicable | Same reason and MAPPING row as above. |
| `require.Contains(first.args, "1234567890123456")` | not applicable (deferred) | MAPPING row `appendBatchStatement, runAppendStatement, ...` (slice E2) names this half: "that a marker is bound as its decimal digits as text". This slice asserts where the marker parameter goes. |
| `require.Contains(second.args, "6543210987654321")` | not applicable (deferred) | As above. |
| `require.True(strings.Contains(first.sql, "replace(i.data, $"))` | ported | `given_a_reference_when_built_then_the_marker_is_a_parameter_of_replace`. Same shape. It asserts more than Go: `replace(i.data, $22::text, `, 22 parameters, and parameter 22 is the marker. A comment names the Go test. |

### `golden/gen/postgres_append_gen_test.go.txt` (Go's builder itself, 58 cases)

| Go case | Status | Rust |
|---|---|---|
| SQL text, every case | ported | `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte` (whole-text equality; case count fixed at 58) |
| parameter order, every case | ported | `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order` (equality of the whole label list) |
| nil arguments (absent erasure expiry), 4 cases | ported | `given_a_golden_shape_without_erasure_expiry_when_built_then_gos_null_arguments_are_the_erasure_parameters` (exact list; count fixed at 4) |
| an absent origin agent is the empty string; data and markers are bound as strings | not applicable (deferred) | Binding values is covered by MAPPING rows `appendStatement { sql; args }`, the `args` order row and the E2 row. The text for cases with no origin agent is covered by the byte-for-byte test. |

### Go test files deferred to slice E2

| Go test | Status | MAPPING row |
|---|---|---|
| `append_statement_as_written_test.go`: `TestPrepareBatchEvent_GivenReferencesToTwoPositions_WhenPrepared_ThenAsWrittenIsThePayloadAsTheCallerEncodedIt` | not applicable (deferred) | `preparedBatchEvent, prepareBatch, prepareBatchEvent and TestPrepareBatchEvent_...`, deferred to slice E2 |
| `append_statement_cache_test.go`: `TestAppendStatementCache_GivenAShapeSeenBefore_...`, `_GivenMaxShapesCached_...`, `_GivenPreparingFails_...`, `_GivenTheCacheFillsWhileAShapeIsBeingPrepared_...` (4) | not applicable (deferred) | `appendStatementCache, maxPreparedAppendShapes`, deferred to slice E2 (see note 1) |
| `append_statement_order_test.go`: 2 tests (need a database) | not applicable (deferred) | `appendBatchStatement, runAppendStatement, ...`, deferred to slice E2; the row names the file and the count |
| `append_statement_duplicate_test.go`: 3 tests (need a database) | not applicable (deferred) | same row, which names the file and the count |
| `append_statement_race_test.go`: 1 test (needs a database) | not applicable (deferred) | same row, which names the file and the count |
| `append_statement_shapes_test.go`: 1 test (needs a database) | not applicable (deferred) | same row, which names the file and the count |
| `append_statement_bench_test.go`: `BenchmarkAppendPath` | not applicable | A benchmark of the append against a database. It asserts nothing about the text. It has no MAPPING row (see note 2). |

No other Go test file calls `buildAppendStatement`, `inputRow` or
`patchExpression` (searched the whole repository).

Missing: none. Weakened: none.

## The new tests, checked against Go's `buildAppendStatement` at `9bdd029`

- `given_every_postgresql_key_word_as_a_name_when_built_then_it_is_written_as_given`.
  For about 110 words, in lower and upper case, used as both names and as the
  table name only: the full text equals the text built with two control
  character placeholders, with the given names put in their place. Go writes
  `table` (twice) and `sequenceName` (once) with `%s`. It does no quoting or
  checking in the builder, so the output is the same as substituting the name
  for the placeholder. The test asserts nothing that Go does not do.
- `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.
  This covers batches of 1 to 10 events. It tries 13 reference lists: each
  position 0 to 11 alone, and the list 0..=11. Each list is put in one event
  at a time, and also in every event. For each shape the test checks two
  things:
  - the data expression, which must be on its own line and equal the expected
    one;
  - the whole parameter list.

  The expectations follow Go's code step by step:
  - `$1` is `created`.
  - Each event takes ten arguments (`inputRow`), then one per marker
    (`patchExpression`), in the same loop iteration.
  - Each marker adds one `replace(..., $n::text, (SELECT seq FROM assigned
    WHERE idx = %d)::text)` around the previous expression, and the result
    ends in `::jsonb`.
  - Each event with markers gives `WHEN %d THEN ...`, and the branches are
    joined with a space inside `CASE i.idx ... ELSE i.data::jsonb END`.
  - With no markers the expression is `i.data::jsonb`.
  - Positions are written with `%d` and not checked.

  The count assertion `13 * (55 + 10)` is right: for each list, the sum of 1
  to 10 is 55 single-event shapes, plus 10 shapes with every event.

  The golden table checks the same rules byte for byte for shapes inside this
  range (chains, several markers, the second or later event referencing
  itself or a later position). I compared the new test's expectations with
  the Go source by reading it, not by running Go on these shapes.

## Other Rust tests with no Go test of their own

These are the tests in `tests.rs`. They are unchanged since `307a501`, and
each asserts what Go's builder does:
- rows of 1 to 100 events;
- numbering after markers;
- several markers, and several `WHEN` branches;
- where the names go;
- every parameter number appearing in the text;
- positions at and past the event's own;
- names that are not plain identifiers, and empty names;
- two tables or two sequence names.

## Notes (not failing)

1. The MAPPING row for `appendStatementCache` defers the item, but it does not
   name `append_statement_cache_test.go` or its 4 tests, as the E2 row does
   for the database test files. The handover note lists the file.
2. `BenchmarkAppendPath` has no MAPPING row. It is a benchmark, so it is not
   counted here.
3. The key word list has about 110 words: all 78 reserved words, the words
   reserved as function or type names, and some unreserved ones. It does not
   have the whole `pg_get_keywords()` list that the adversary report
   suggested (about 500). This is not a fidelity question: Go's behaviour is
   the same for every name. Whether the list is long enough is for the
   adversary review to decide.
4. Two notes from the `e96afa7` review still apply. The empty-names test has
   no comment saying that Go refuses an empty table name before the builder.
   The helper `text_with_names_substituted` would give a wrong expectation
   for a sequence name containing `TABLE`, but no test uses such a name.
   (The new file's helper `with_names` uses control-character placeholders,
   so it does not have this problem.)
5. Positions are `usize` in Rust, so a negative position cannot be written
   here. Go refuses a negative position before the builder.
