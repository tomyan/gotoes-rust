Commit: e1ee89e342cd5f37364247098921372e3cf1f245
Verdict: pass

# Fidelity review of slice P3: the append statement's text and parameter order

Base `70acd17f9dfe228262cb94f9247f354d32679c90`. Go reference `gotoesdev/gotoes` at
`9bdd029850e897c1fc5c037eb7c7e7a2a98d2514` (the commit in `golden/SOURCE`).
Rust tests: `crates/gotoes-postgres/src/append_statement_sql/tests.rs` (13 tests).

This replaces the review of `dda636c5f0e4d5c3731b27b8bfefb2f3a44e5ed4` (verdict
pass). Every check of that review was run again at this commit; none of its
results is carried over unchecked.

## What changed in the slice's files since `dda636c`

- `append_statement_sql.rs`: no change.
- `append_statement_sql/tests.rs`: the asserted number of golden cases is 58
  (was 52), and three tests were added. No test was removed, and no assertion
  of an existing test was removed or loosened.
- `golden/gen/postgres_append_gen_test.go.txt`: two shapes added (a reference
  to the event's own position, to a later one and to one past the batch) and
  two pairs of names that are not plain identifiers. `golden/postgres_append.json`
  gains the six cases (290 lines added, none changed).
- `MAPPING.md`, Area E: a row was added deferring the functions that run the
  statement, their seven database tests and the value half of
  `TestBuildAppendStatement_...` to slice E2. `PLAN.md` now names P3 and E2.
  These close both carry-forward items of the earlier review.

## What was run

- `cargo test -p gotoes-postgres append_statement_sql`: 13 passed, 0 failed,
  0 ignored.
- The golden table was regenerated from Go. The Go checkout was exported with
  `git archive` into a scratch directory (the checkout itself was not touched
  and is clean), the generator at this commit was copied in as
  `postgresstore/zz_gen_test.go` and run without `DATABASE_URL`. The file it
  wrote is byte-identical (`cmp`) to `golden/postgres_append.json` at this
  commit, and holds 58 cases: 2 tables x (25 shapes + 3 optional-value cases)
  + 2 pairs of unchecked names.
- In the same scratch copy, every hand-written expectation of the eleven Rust
  tests that do not read the golden table (substrings, parameter numbers,
  labels, counts, and the whole-text comparison of the unusual-names test) was
  written as a Go test against `buildAppendStatement` with the same inputs.
  All hold in Go. This includes the three new tests.
- In the same scratch copy, the Go tests that need no database
  (`TestBuildAppendStatement_*`, `TestPrepareBatchEvent_*`,
  `TestAppendStatementCache_*`) pass at the Go commit.

## Go tests that assert the statement's text without a database

| Go test (file) | Assertion | Status | Rust test or reason |
|---|---|---|---|
| `TestBuildAppendStatement_GivenOneShapeWithDifferentMarkers_WhenBuilt_ThenTheTextIsTheSameAndTheMarkersAreArguments` (`append_statement_sql_test.go`) | `first.sql == second.sql` for two marker values | ported | Holds by construction: `append_statement_text` is not given marker values. `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte` compares the text for this shape ("2 events, the second references the first") with Go's, and the generator fails if Go's text changes with the markers (it uses the Go test's two marker values). |
| same | the text does not contain the marker's digits | ported | Holds by construction, as above; the byte-for-byte comparison would also fail on any digits Go does not write. |
| same | `first.args` / `second.args` contain the marker's decimal digits as a string | ported for the position; the value is not applicable in this slice | `given_a_reference_when_built_then_the_marker_is_a_parameter_of_replace` asserts that parameter 22 is `Marker { event: 1, marker: 0 }` and that there are 22 parameters, which is stricter than Go's "contains" about where the marker is. The value bound is not produced by this slice: `MAPPING.md`, Area E, rows `buildAppendStatement` ("binding the values belongs to the slice that runs the statement"), "the order of `args`", and the row `appendBatchStatement, runAppendStatement, ...`, which now records that slice E2 owes "that a marker is bound as its decimal digits as text, and the data as text". |
| same | the text contains `replace(i.data, $` | ported | Same Rust test asserts `replace(i.data, $22::text, `, which is stricter. The test names the Go test in its comment. |

The Go test's inputs (table `events`, sequence `events_seq_seq`, two events,
the second with one marker naming position 0) differ from the Rust test's only
in the sequence name (`public.events_seq_seq`), which affects none of the
assertions.

## Go tests in the named files that do not assert the text

| Go test (file) | Status | Reason |
|---|---|---|
| `TestPrepareBatchEvent_GivenReferencesToTwoPositions_WhenPrepared_ThenAsWrittenIsThePayloadAsTheCallerEncodedIt` (`append_statement_as_written_test.go`) | not applicable | `MAPPING.md`, Area E, row "`preparedBatchEvent`, `prepareBatch`, `prepareBatchEvent` and `TestPrepareBatchEvent_...`": deferred to slice E2. Confirmed: it asserts the prepared data and the number of markers, not the text. |
| `TestAppendStatementCache_GivenAShapeSeenBefore_...`, `..._GivenMaxShapesCached_...`, `..._GivenPreparingFails_...`, `..._GivenTheCacheFillsWhileAShapeIsBeingPrepared_...` (`append_statement_cache_test.go`) | not applicable | `MAPPING.md`, Area E, row "`appendStatementCache`, `maxPreparedAppendShapes`": deferred to slice E2. Confirmed: the texts are placeholders such as `"shape-a"`; nothing about the statement's text is asserted. |
| `TestAppendStatement_GivenALargeBatch_...`, `..._GivenALargeBatchWhereEachEventReferencesThePrevious_...` (`append_statement_order_test.go`) | not applicable | `MAPPING.md`, Area E, row "`appendBatchStatement`, `runAppendStatement`, ...": deferred to slice E2, which the row says owes them. They run the statement against PostgreSQL; no assertion on the text. |
| `TestAppendStatement_GivenAKeyRepeatedInTheBatch...` (3 tests, `append_statement_duplicate_test.go`) | not applicable | Same row. Need a database; duplicate classification. |
| `TestAppendStatement_GivenGapFillersRacingForTheNextSequence_...` (`append_statement_race_test.go`) | not applicable | Same row. Needs a database; the retry. |
| `TestAppendStatement_GivenMoreBatchShapesThanTheCacheHolds_...` (`append_statement_shapes_test.go`) | not applicable | Same row. Skips without `DATABASE_URL`; the cache bound. |
| `BenchmarkAppendPath` (`append_statement_bench_test.go`) | outside the slice | A benchmark that needs a database; no assertions on the text. |

A search of the Go checkout's `_test.go` files found no other caller of
`buildAppendStatement` and no other assertion on `appendStatement.sql`.

## Missing or weakened

None.

## Rust tests with no Go test behind them

All are supported by Go source (`postgresstore/append_statement_sql.go`), and
each was confirmed against Go's builder as described under "What was run".

| Rust test | Support |
|---|---|
| `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte` | Go's output, regenerated and identical. The asserted count of 58 matches the generator. |
| `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order` | Go's `args` order, labelled by the generator from distinct values. |
| `given_a_golden_shape_without_erasure_expiry_when_built_then_gos_null_arguments_are_the_erasure_parameters` | Go passes `event.ErasureExpiresAt` (nil when absent) at those positions. The count of 4 matches the generator (2 tables x 2 cases without an expiry; the new cases all have one). |
| `given_batches_of_1_to_100_events_when_built_then_each_row_takes_the_next_ten_parameters` | `inputRow`. |
| `given_references_in_an_earlier_event_when_built_then_later_rows_are_numbered_after_its_markers` | `buildAppendStatement` calls `patchExpression` for an event before the next event's `inputRow`. |
| `given_several_references_in_one_event_when_built_then_each_is_patched_with_its_own_positions_sequence` | `patchExpression`. |
| `given_references_in_several_events_when_built_then_each_event_has_its_own_when_branch` | the `CASE i.idx ... END` expression. |
| `given_a_table_and_sequence_name_when_built_then_each_is_written_where_go_writes_it` | the `Sprintf` arguments `table, sequenceName, table`. |
| `given_any_shape_when_built_then_every_parameter_number_is_in_the_text_and_none_above_them` | `appendStatement.arg`. |
| `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given` (new) | `patchExpression` writes `marker.BatchIndex` with `%d` and checks nothing. Also a golden case ("2 events, the first references the second, itself and a position past the batch"). The comment's claim holds: `internal/store/prepare_batch_event.go` refuses a position at or past the event's own ("batch index %d out of bounds") before the statement is built. |
| `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given` (new) | `fmt.Sprintf` writes `table` and `sequenceName` with `%s`, unquoted and unescaped, and does not expand braces. The same whole-text equality holds in Go for the same two names. The comment's claim holds: `validateTableName` (`postgresstore/table_name.go`) checks the name when the store is built, not the builder. |
| `given_one_table_and_shape_with_two_sequence_names_when_built_then_each_text_has_its_own` (new) | `sequenceName` is the only argument written in `nextval('%s')`. |

No Rust test asserts behaviour that Go's tests or source do not support.

Observations, none a defect of fidelity:

- The golden cases "0 events", the two shapes with a reference to the event's
  own or a later position, the two pairs of unchecked names, and the shape
  `{0: [0, 0], 1: [0]}` in `given_references_in_an_earlier_event_...` are
  inputs Go's builder accepts but Go never builds: `runAppendStatement`
  returns before building an empty batch, batch preparation refuses the
  positions, and `validateTableName` refuses the names. The tests assert only
  what the builder writes for them, which Go's builder does write. The
  generator's comments and the Rust tests' comments say so. They do not show
  that Rust should accept such input at the store's boundary; that check
  belongs to the slices that port batch preparation and `validateTableName`.
- The golden field `origin_agent` is not read by the Rust tests. In Go an
  absent agent is the empty string, not nil, so there is nothing about it that
  the text or the parameter order could show; the generator itself fails if an
  empty argument is anything but an origin agent.
- The three new tests have no Go test to name, so they carry no "ported from"
  comment; two of them cite the Go source that supports them and the third
  (`given_one_table_and_shape_with_two_sequence_names_...`) has no comment.
  The rule in `CLAUDE.md` is about ported tests, so this is not a breach.

## Carry-forward for the slice that runs the statement (E2)

Both items of the earlier review are now recorded in `MAPPING.md`, Area E, row
"`appendBatchStatement`, `runAppendStatement`, ..." and remain owed by E2:

1. The value half of `TestBuildAppendStatement_...`: a marker is bound as its
   decimal digits as text (Go: `strconv.FormatInt(marker, 10)`), and the data
   as the encoded data as text.
2. Rust forms of the seven database tests: `append_statement_order_test.go`
   (2), `append_statement_duplicate_test.go` (3), `append_statement_race_test.go`
   (1), `append_statement_shapes_test.go` (1); and, by their own rows, the
   `TestPrepareBatchEvent_...` test and the four `TestAppendStatementCache_...`
   tests.
