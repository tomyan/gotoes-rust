Commit: dda636c5f0e4d5c3731b27b8bfefb2f3a44e5ed4
Verdict: pass

# Fidelity review of slice P3: the append statement's text and parameter order

Base `70acd17f9dfe228262cb94f9247f354d32679c90`. Go reference `gotoesdev/gotoes` at
`9bdd029850e897c1fc5c037eb7c7e7a2a98d2514` (the commit in `golden/SOURCE`).
Rust tests: `crates/gotoes-postgres/src/append_statement_sql/tests.rs` (10 tests).

## What was run

- `cargo test -p gotoes-postgres`: 10 passed, 0 failed, 0 ignored.
- The golden table was regenerated from Go. The Go checkout was exported with
  `git archive` into a scratch directory (the checkout itself was not touched),
  `golden/gen/postgres_append_gen_test.go.txt` was copied in as
  `postgresstore/zz_gen_test.go` and run without `DATABASE_URL`. The file it
  wrote is byte-identical (`cmp`) to `golden/postgres_append.json` at the
  commit. The table is therefore Go's output, not hand-written.
- In the same scratch copy, every hand-written expectation of the Rust tests
  that is not read from the golden table (the substrings, parameter numbers,
  labels and counts of the seven non-golden tests) was asserted against Go's
  `buildAppendStatement`. All hold in Go.
- In the same scratch copy, the Go tests that need no database
  (`TestBuildAppendStatement_*`, `TestPrepareBatchEvent_*`,
  `TestAppendStatementCache_*`) pass at the Go commit.

## Go tests that assert the statement's text without a database

| Go test (file) | Assertion | Status | Rust test or reason |
|---|---|---|---|
| `TestBuildAppendStatement_GivenOneShapeWithDifferentMarkers_WhenBuilt_ThenTheTextIsTheSameAndTheMarkersAreArguments` (`append_statement_sql_test.go`) | `first.sql == second.sql` for two marker values | ported | Holds by construction: `append_statement_text` is not given marker values. `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte` compares the text for this shape ("2 events, the second references the first", both tables) with Go's, and the generator fails if Go's text changes with the markers. |
| same | the text does not contain the marker's digits | ported | Holds by construction, as above; the byte-for-byte comparison would also fail on any digits Go does not write. |
| same | `first.args` / `second.args` contain the marker's decimal digits as a string | ported for the position; the value is not applicable in this slice | `given_a_reference_when_built_then_the_marker_is_a_parameter_of_replace` asserts that parameter 22 is `Marker { event: 1, marker: 0 }` and that there are 22 parameters, which is stricter than Go's "contains" about where the marker is. The value bound (decimal digits, as text) is not produced by this slice: `MAPPING.md`, Area E, rows `buildAppendStatement` ("binding the values belongs to the slice that runs the statement") and "the order of `args`" ("In Go the marker argument is the marker's decimal digits as a string"). See carry-forward 1. |
| same | the text contains `replace(i.data, $` | ported | Same Rust test asserts `replace(i.data, $22::text, `, which is stricter. The test names the Go test in its comment. |

The Go test's inputs (table `events`, sequence `events_seq_seq`, two events,
the second with one marker naming position 0) differ from the Rust test's only
in the sequence name (`public.events_seq_seq`), which does not affect any of
the assertions.

## Go tests in the named files that do not assert the text

| Go test (file) | Status | Reason |
|---|---|---|
| `TestPrepareBatchEvent_GivenReferencesToTwoPositions_WhenPrepared_ThenAsWrittenIsThePayloadAsTheCallerEncodedIt` (`append_statement_as_written_test.go`) | not applicable | `MAPPING.md`, Area E, row "`preparedBatchEvent`, `prepareBatch`, `prepareBatchEvent` and `TestPrepareBatchEvent_...`": deferred to slice E2. Confirmed: it asserts the prepared data and markers, not the text. |
| `TestAppendStatementCache_GivenAShapeSeenBefore_...`, `..._GivenMaxShapesCached_...`, `..._GivenPreparingFails_...`, `..._GivenTheCacheFillsWhileAShapeIsBeingPrepared_...` (`append_statement_cache_test.go`) | not applicable | `MAPPING.md`, Area E, row "`appendStatementCache`, `maxPreparedAppendShapes`": deferred to slice E2. Confirmed: the texts are placeholders such as `"shape-a"`; nothing about the statement's text is asserted. |
| `TestAppendStatement_GivenALargeBatch_...`, `..._GivenALargeBatchWhereEachEventReferencesThePrevious_...` (`append_statement_order_test.go`) | outside the slice | Run the statement against PostgreSQL. No assertion on the text without a database. See carry-forward 2. |
| `TestAppendStatement_GivenAKeyRepeatedInTheBatch...` (3 tests, `append_statement_duplicate_test.go`) | outside the slice | Need a database; duplicate classification. See carry-forward 2. |
| `TestAppendStatement_GivenGapFillersRacingForTheNextSequence_...` (`append_statement_race_test.go`) | outside the slice | Needs a database; the retry. See carry-forward 2. |
| `TestAppendStatement_GivenMoreBatchShapesThanTheCacheHolds_...` (`append_statement_shapes_test.go`) | outside the slice | Needs a database (skips without `DATABASE_URL`); the cache bound. See carry-forward 2. |
| `append_statement_bench_test.go` | outside the slice | Benchmarks; no assertions on the text. |

A search of the Go checkout's `_test.go` files found no other caller of
`buildAppendStatement` and no other assertion on `appendStatement.sql`.

## Missing or weakened

None.

## Rust tests with no Go test behind them

All are supported by Go source (`postgresstore/append_statement_sql.go`), and
each was confirmed against Go's builder as described under "What was run".

| Rust test | Support |
|---|---|
| `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte` | Go's output, regenerated and identical. 52 cases = 2 tables x (23 shapes + 3 optional-value cases); the count is asserted. |
| `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order` | Go's `args` order, labelled by the generator from distinct values. |
| `given_a_golden_shape_without_erasure_expiry_when_built_then_gos_null_arguments_are_the_erasure_parameters` | Go passes `event.ErasureExpiresAt` (nil when absent) at those positions. The count of 4 cases matches the generator (2 tables x 2 cases without an expiry). |
| `given_batches_of_1_to_100_events_when_built_then_each_row_takes_the_next_ten_parameters` | `inputRow`. |
| `given_references_in_an_earlier_event_when_built_then_later_rows_are_numbered_after_its_markers` | `buildAppendStatement` calls `patchExpression` for an event before the next event's `inputRow`. |
| `given_several_references_in_one_event_when_built_then_each_is_patched_with_its_own_positions_sequence` | `patchExpression`. |
| `given_references_in_several_events_when_built_then_each_event_has_its_own_when_branch` | the `CASE i.idx ... END` expression. |
| `given_a_table_and_sequence_name_when_built_then_each_is_written_where_go_writes_it` | the `Sprintf` arguments `table, sequenceName, table`. |
| `given_any_shape_when_built_then_every_parameter_number_is_in_the_text_and_none_above_them` | `appendStatement.arg`. |

No Rust test asserts behaviour that Go's tests or source do not support.

Two observations, neither a defect of fidelity:

- The golden case "0 events" and the shape `{0: [0, 0], 1: [0]}` in
  `given_references_in_an_earlier_event_...` (event 0 naming its own position)
  are inputs Go's builder accepts but Go never builds: `runAppendStatement`
  returns before building an empty batch, and batch preparation produces the
  markers. The tests assert only what the builder writes for them, which Go's
  builder does write. The generator's comment says so for the empty batch; the
  Rust doc comment says the positions are not checked.
- The golden field `origin_agent` is not read by the Rust tests. In Go an
  absent agent is the empty string, not nil, so there is nothing about it that
  the text or the parameter order could show; the generator itself fails if an
  empty argument is anything but an origin agent.

## Carry-forward for the slice that runs the statement (E2)

1. The value half of `TestBuildAppendStatement_...` is still owed: the marker
   is bound as its decimal digits as a string (Go: `strconv.FormatInt(marker, 10)`,
   placeholder cast `::text`), and the data as the encoded data as a string
   (`::text`). `MAPPING.md` records both in the notes of the "order of `args`"
   row; the slice that binds values needs a test that asserts them.
2. `MAPPING.md`, Area E, has rows deferring batch preparation and the cache,
   but no row for the functions that run the statement and read its result
   (`appendBatchStatement`, `runAppendStatement`, `queryAppendStatement`,
   `readAppendResult`, `statementFailure`, `inBatchDuplicateError`) or for
   their database tests (`append_statement_order_test.go`,
   `append_statement_duplicate_test.go`, `append_statement_race_test.go`,
   `append_statement_shapes_test.go`). They are outside this slice as the
   slice is defined, so this does not change the verdict, but nothing in
   `MAPPING.md` yet records that those seven tests are owed. `PLAN.md` also
   contains neither "P3" nor "E2".
