Commit: 307a5017620d25b2837925572431c80802778a0c
Verdict: pass

# Fidelity review of slice P3 on main: the append statement's text and parameter order

Base `f486e882afa6af859f9d3f24ff7f55457f18e5f5` (main). Go reference `gotoesdev/gotoes`
at `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514` (the commit in `golden/SOURCE`).
Rust tests: `crates/gotoes-postgres/src/append_statement_sql/tests.rs` (16 tests).

This review is of the copy of P3 on main. The previous fidelity pass was at
`e96afa7` on the shared branch; nothing from it was carried over unchecked.

## Same as the reviewed shared-branch commit

- `crates/gotoes-postgres/src/append_statement_sql.rs` and
  `crates/gotoes-postgres/src/append_statement_sql/tests.rs`: no difference
  between `e96afa7` and `307a501` (`git diff --stat` is empty).
- `golden/postgres_append.json`, `golden/gen/postgres_append_gen_test.go.txt`:
  no difference.
- The P3 section of `MAPPING.md` ("Append statement text (slice P3)"): the same
  text at both commits, apart from one trailing blank line.
- The other differences between the two commits are other slices' files on
  the shared branch (`error_class`, `filter_sql`, `schema`, `table_name`,
  `go_quote` and their tests), which are not on main and not part of P3.

## What was run

- `cargo test -p gotoes-postgres` (timeout 500 s, finished in 0.04 s of test
  time): 16 passed, 0 failed, 0 ignored.
- Golden table regenerated from Go: a detached scratch worktree of the Go
  repository at `9bdd029` (clean), the generator copied in as
  `postgresstore/zz_gen_test.go`, run with the header's command
  (`env -u DATABASE_URL POSTGRES_APPEND_GOLDEN=... go test ./postgresstore
  -run '^TestZZGenPostgresAppendGolden$' -count=1 -timeout 120s`), then the
  file removed. The output is byte-identical (`cmp`) to
  `golden/postgres_append.json` at this commit: sha256
  `77c7aa697c42b3c44bdb10c6981b148192d244fc0e457934f61611fc34b5d254`.
  58 cases (2 tables x (25 shapes + 3 optional-value variants) + 2 unchecked
  name pairs), 4 without an erasure expiry.
- The Go test `TestBuildAppendStatement_...` passes at `9bdd029`.
- Go `origin/main` (`d9c89c7`) is two commits past `9bdd029`; neither touches
  `postgresstore/append_statement_sql.go`, its test,
  `internal/store/prepare_batch_event.go` or any `append_statement*` file, so
  the reference is current for this slice.

## Go tests and their status

### `postgresstore/append_statement_sql_test.go` (the slice's own test file)

`TestBuildAppendStatement_GivenOneShapeWithDifferentMarkers_WhenBuilt_ThenTheTextIsTheSameAndTheMarkersAreArguments`
builds two batches of 2 events (event 1 references position 0) with markers
`1234567890123456` and `6543210987654321`, table `events`, sequence
`events_seq_seq`, and makes five assertions:

| Go assertion | Status | Rust |
|---|---|---|
| `require.Equal(first.sql, second.sql)` (text independent of the marker value) | not applicable | `append_statement_text` takes no marker values, so the text cannot depend on them; MAPPING row `buildAppendStatement` ("The text depends only on the two names, the number of events and, for each event, the batch positions its markers name"). The same property is checked in Go by the generator for all 58 golden cases (`zzCase` fails if the text changes with the markers), and Rust matches that text byte for byte in `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`. |
| `require.NotContains(first.sql, "1234567890123456")` | not applicable | Same reason and MAPPING row as above. |
| `require.Contains(first.args, "1234567890123456")` | not applicable (deferred) | MAPPING row `appendBatchStatement, runAppendStatement, ...` (slice E2): "Slice E2 also owes the half of `TestBuildAppendStatement_GivenOneShapeWithDifferentMarkers_...` that this slice cannot assert: that a marker is bound as its decimal digits as text". The position of the marker parameter is asserted here (`AppendParameter::Marker { event: 1, marker: 0 }` at `$22`). |
| `require.Contains(second.args, "6543210987654321")` | not applicable (deferred) | As above. |
| `require.True(strings.Contains(first.sql, "replace(i.data, $"))` | ported | `given_a_reference_when_built_then_the_marker_is_a_parameter_of_replace` (same shape: 2 events, event 1 references 0; asserts the stronger `replace(i.data, $22::text, `, 22 parameters and parameter 22 the marker). Comment names the Go test. |

### `golden/gen/postgres_append_gen_test.go.txt` (Go's builder itself, 58 cases)

| Go case | Status | Rust |
|---|---|---|
| SQL text, every case | ported | `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte` (whole-text equality, case count fixed at 58) |
| parameter order, every case | ported | `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order` (whole-list equality of labels) |
| nil arguments (absent erasure expiry), 4 cases | ported | `given_a_golden_shape_without_erasure_expiry_when_built_then_gos_null_arguments_are_the_erasure_parameters` (exact list, count of such cases fixed at 4) |
| absent origin agent is the empty string; data and markers bound as strings | not applicable (deferred) | Binding values: MAPPING rows `appendStatement { sql; args }`, the `args` order row ("none of these changes the text or the number of parameters") and the E2 row. The text for agent-absent cases is covered by the byte-for-byte test. |

### Go test files deferred to slice E2

| Go test | Status | MAPPING row |
|---|---|---|
| `append_statement_as_written_test.go`: `TestPrepareBatchEvent_GivenReferencesToTwoPositions_WhenPrepared_ThenAsWrittenIsThePayloadAsTheCallerEncodedIt` | not applicable (deferred) | `preparedBatchEvent, prepareBatch, prepareBatchEvent and TestPrepareBatchEvent_...` -> slice E2 |
| `append_statement_cache_test.go`: `TestAppendStatementCache_GivenAShapeSeenBefore_...`, `_GivenMaxShapesCached_...`, `_GivenPreparingFails_...`, `_GivenTheCacheFillsWhileAShapeIsBeingPrepared_...` (4) | not applicable (deferred) | `appendStatementCache, maxPreparedAppendShapes` -> slice E2 (see note 1) |
| `append_statement_order_test.go`: `TestAppendStatement_GivenALargeBatch_...`, `TestAppendStatement_GivenALargeBatchWhereEachEventReferencesThePrevious_...` (2, database) | not applicable (deferred) | `appendBatchStatement, runAppendStatement, ...` -> slice E2, names the file and count |
| `append_statement_duplicate_test.go`: 3 tests (database) | not applicable (deferred) | same row, names the file and count |
| `append_statement_race_test.go`: 1 test (database) | not applicable (deferred) | same row, names the file and count |
| `append_statement_shapes_test.go`: 1 test (database) | not applicable (deferred) | same row, names the file and count |
| `append_statement_bench_test.go`: `BenchmarkAppendPath` | not applicable | A benchmark of the running append against a database; it asserts no behaviour of the text. No MAPPING row (see note 2). |

No `buildAppendStatement`, `inputRow` or `patchExpression` call exists in any
other Go test file (searched the whole repository).

Missing: none. Weakened: none.

## Rust tests beyond the Go tests

Each of these asserts behaviour that follows directly from Go's source
(`fmt.Sprintf` with `%s`/`%d`, one `arg` per column, one `replace()` per
marker, `CASE i.idx` with one `WHEN` per event with markers); none asserts
behaviour Go does not have:

- `given_batches_of_1_to_100_events_when_built_then_each_row_takes_the_next_ten_parameters`
- `given_references_in_an_earlier_event_when_built_then_later_rows_are_numbered_after_its_markers`
- `given_several_references_in_one_event_..._own_positions_sequence`
- `given_references_in_several_events_when_built_then_each_event_has_its_own_when_branch`
- `given_a_table_and_sequence_name_when_built_then_each_is_written_where_go_writes_it`
- `given_any_shape_when_built_then_every_parameter_number_is_in_the_text_and_none_above_them`
- `given_positions_at_and_past_the_events_own_...` and
  `given_positions_past_its_own_in_a_later_event_...`: Go's builder writes the
  position with `%d` unchecked; Go refuses these earlier in
  `internal/store/prepare_batch_event.go`. The comments say so. Golden cases
  "the first references the second, itself and a position past the batch"
  and "the second references itself" record Go's text for two of them.
- `given_names_that_are_not_plain_identifiers_...` and
  `given_an_empty_table_or_sequence_name_...`: Go writes both names with `%s`
  and checks nothing in the builder; two golden name pairs record Go's text.
- `given_one_sequence_name_and_shape_with_two_tables_...`,
  `given_one_table_and_shape_with_two_sequence_names_...`.

## Notes (not failing)

1. The MAPPING row for `appendStatementCache` defers the item but does not
   name `append_statement_cache_test.go` or its 4 tests, as the E2 row does
   for the database test files. The handover note lists the file. Naming it
   in the row would make the debt as explicit as the others.
2. `BenchmarkAppendPath` has no MAPPING row; it is a benchmark, not a test of
   the text, so it is not counted.
3. Carried from the `e96afa7` review and still true: the empty-names test has
   no comment saying Go refuses an empty table name before the builder; the
   helper `text_with_names_substituted` would give a wrong expectation for a
   sequence name containing `TABLE`, which no test uses.
4. Rust positions are `usize`; Go's are `int`. A negative position cannot be
   expressed here; Go refuses one before the builder (handover finding 5).
