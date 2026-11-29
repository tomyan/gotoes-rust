Commit: e96afa7e37d114544b00186e2a001fa040526e94
Verdict: pass

# Fidelity review of slice P3: the append statement's text and parameter order

Base `70acd17f9dfe228262cb94f9247f354d32679c90`. Go reference `gotoesdev/gotoes` at
`9bdd029850e897c1fc5c037eb7c7e7a2a98d2514` (the commit in `golden/SOURCE`).
Rust tests: `crates/gotoes-postgres/src/append_statement_sql/tests.rs` (16 tests).

This replaces the review of `e1ee89e342cd5f37364247098921372e3cf1f245` (verdict
pass). Every check of that review was run again at this commit; none of its
results is carried over unchecked.

## What changed in the slice's files since `e1ee89e`

- `append_statement_sql.rs`, `golden/postgres_append.json`,
  `golden/gen/postgres_append_gen_test.go.txt` and the P3 section of
  `MAPPING.md`: no change.
- `append_statement_sql/tests.rs`: three tests added (empty names, positions
  past its own in a later event, two tables with one sequence name), and
  `given_names_that_are_not_plain_identifiers_...` rewritten to run over three
  pairs of names (was one), among them every character from U+0000 to U+007F,
  eight characters outside ASCII, and the tokens `{}`, `{0}`, `%s`, `%d`, `$1`
  and `{{values}}`. Its two count assertions on the given names (the table
  twice, the sequence once) were replaced by the same counts on the plain
  names inside the helper `text_with_names_substituted`; the whole-text
  equality is kept and decides the same thing. No other test changed. No test
  was removed.

## What was run

- `cargo test -p gotoes-postgres append_statement_sql`: 16 passed, 0 failed,
  0 ignored.
- The golden table was regenerated from Go. The Go checkout was exported with
  `git archive` into a scratch directory (the checkout itself was not touched
  and is clean), the generator at this commit was copied in as
  `postgresstore/zz_gen_test.go` and run without `DATABASE_URL`. The file it
  wrote in this run is byte-identical (`cmp`) to `golden/postgres_append.json`
  at this commit, and holds 58 cases, 4 of them without an erasure expiry.
  (A first attempt did not compile and a file of the same name left in the
  scratch directory by an earlier run compared equal; that result was
  discarded and the run repeated to a new file name.)
- In the same scratch copy, every hand-written expectation of the thirteen
  Rust tests that do not read the golden table (substrings, parameter numbers,
  labels, counts, and the whole-text comparisons for the three pairs of
  unusual names and the three pairs with an empty name) was written as a Go
  test against `buildAppendStatement` with the same inputs. All thirteen hold
  in Go.
- In the same scratch copy, the Go tests that need no database
  (`TestBuildAppendStatement_*`, `TestPrepareBatchEvent_*`,
  `TestAppendStatementCache_*`) pass at the Go commit.

## Go tests that assert the statement's text without a database

| Go test (file) | Assertion | Status | Rust test or reason |
|---|---|---|---|
| `TestBuildAppendStatement_GivenOneShapeWithDifferentMarkers_WhenBuilt_ThenTheTextIsTheSameAndTheMarkersAreArguments` (`append_statement_sql_test.go`) | `first.sql == second.sql` for two marker values | ported | Holds by construction: `append_statement_text` is not given marker values. `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte` compares the text for this shape ("2 events, the second references the first") with Go's, and the generator fails if Go's text changes with the markers (it uses the Go test's two marker values). |
| same | the text does not contain the marker's digits | ported | Holds by construction, as above; the byte-for-byte comparison would also fail on any digits Go does not write. |
| same | `first.args` / `second.args` contain the marker's decimal digits as a string | ported for the position; the value is not applicable in this slice | `given_a_reference_when_built_then_the_marker_is_a_parameter_of_replace` asserts that parameter 22 is `Marker { event: 1, marker: 0 }` and that there are 22 parameters, which is stricter than Go's "contains" about where the marker is. The value bound is not produced by this slice: `MAPPING.md`, Area E, rows `buildAppendStatement` ("binding the values belongs to the slice that runs the statement"), "the order of `args`", and the row `appendBatchStatement, runAppendStatement, ...`, which records that slice E2 owes "that a marker is bound as its decimal digits as text, and the data as text". |
| same | the text contains `replace(i.data, $` | ported | Same Rust test asserts `replace(i.data, $22::text, `, which is stricter. The test names the Go test in its comment. |

The Go test's inputs (table `events`, sequence `events_seq_seq`, two events,
the second with one marker naming position 0) differ from the Rust test's only
in the sequence name (`public.events_seq_seq`), which affects none of the
assertions.

## Go tests in the named files that do not assert the text

| Go test (file) | Status | Reason |
|---|---|---|
| `TestPrepareBatchEvent_GivenReferencesToTwoPositions_WhenPrepared_ThenAsWrittenIsThePayloadAsTheCallerEncodedIt` (`append_statement_as_written_test.go`) | not applicable | `MAPPING.md`, Area E, row "`preparedBatchEvent`, `prepareBatch`, `prepareBatchEvent` and `TestPrepareBatchEvent_...`": deferred to slice E2. Confirmed: it asserts the prepared data and the number of markers, not the text. |
| `TestAppendStatementCache_GivenAShapeSeenBefore_...`, `..._GivenMaxShapesCached_...`, `..._GivenPreparingFails_...`, `..._GivenTheCacheFillsWhileAShapeIsBeingPrepared_...` (`append_statement_cache_test.go`) | not applicable | `MAPPING.md`, Area E, row "`appendStatementCache`, `maxPreparedAppendShapes`": deferred to slice E2. Confirmed: the texts are placeholders; the one `ErrorContains` is on the preparing error, not on the statement's text. |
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
| `given_a_golden_shape_without_erasure_expiry_when_built_then_gos_null_arguments_are_the_erasure_parameters` | Go passes `event.ErasureExpiresAt` (nil when absent) at those positions. The count of 4 matches the generator. |
| `given_batches_of_1_to_100_events_when_built_then_each_row_takes_the_next_ten_parameters` | `inputRow`. |
| `given_references_in_an_earlier_event_when_built_then_later_rows_are_numbered_after_its_markers` | `buildAppendStatement` calls `patchExpression` for an event before the next event's `inputRow`. |
| `given_several_references_in_one_event_when_built_then_each_is_patched_with_its_own_positions_sequence` | `patchExpression`. |
| `given_references_in_several_events_when_built_then_each_event_has_its_own_when_branch` | the `CASE i.idx ... END` expression. |
| `given_a_table_and_sequence_name_when_built_then_each_is_written_where_go_writes_it` | the `Sprintf` arguments `table, sequenceName, table`. |
| `given_any_shape_when_built_then_every_parameter_number_is_in_the_text_and_none_above_them` | `appendStatement.arg`. |
| `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given` | `patchExpression` writes `marker.BatchIndex` with `%d` and checks nothing. The comment's claim holds: `internal/store/prepare_batch_event.go` refuses such a position ("batch index %d out of bounds") before the statement is built. |
| `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given` (new) | As above, for the second of three events with positions 2, 3, 9 and 1; parameters 22 to 25 and a count of 35 hold in Go. |
| `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given` (changed) | `fmt.Sprintf` writes `table` and `sequenceName` as arguments of `%s`: unquoted, unescaped, and not read again as a format, so `%s`, `%d`, `{}` and `$1` inside a name are written as they are. The same whole-text equality holds in Go for all three pairs, including the name holding every ASCII character (NUL included). The comment's claim holds: `validateTableName` checks the name when the store is built, not the builder. |
| `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place` (new) | `%s` of an empty string writes nothing. The three substrings (`JOIN  e ON`, `INSERT INTO  (seq, id,`, `nextval('')`) are in Go's text for the same inputs. |
| `given_one_sequence_name_and_shape_with_two_tables_when_built_then_each_text_has_its_own` (new) | `table` is written twice and nowhere else. |
| `given_one_table_and_shape_with_two_sequence_names_when_built_then_each_text_has_its_own` | `sequenceName` is the only argument written in `nextval('%s')`. |

No Rust test asserts behaviour that Go's tests or source do not support.

Observations, none a defect of fidelity:

- Several inputs are ones Go's builder accepts but Go never builds: the empty
  batch (`runAppendStatement` returns first), positions at or past the event's
  own (batch preparation refuses them), and names that are empty or not plain
  identifiers (`validateTableName` refuses the table name, with "table name is
  empty" for the empty one). The tests assert only what the builder writes for
  them, which Go's builder does write. They do not show that Rust should
  accept such input at the store's boundary; that check belongs to the slices
  that port batch preparation and the store's construction.
- `given_an_empty_table_or_sequence_name_...` has no comment saying that Go
  refuses an empty table name before the builder is reached; the comment on
  the test above it covers names in general. A sentence there would save the
  next reader the search.
- `text_with_names_substituted` works out the expected text from the function
  under test with plain names. It is anchored to Go by the golden test (the
  plain text is Go's) and by the same comparison run in Go; on its own it
  could not detect a text that is wrong for every name. It replaces
  `SEQUENCE` before `TABLE`, so it would give a wrong expectation for a
  sequence name that contains `TABLE`; no pair in the tests does.
- The golden field `origin_agent` is not read by the Rust tests. In Go an
  absent agent is the empty string, not nil, so there is nothing about it that
  the text or the parameter order could show; the generator itself fails if an
  empty argument is anything but an origin agent.
- The tests with no Go test behind them carry no "ported from" comment. The
  rule in `CLAUDE.md` is about ported tests, so this is not a breach.

## Carry-forward for the slice that runs the statement (E2)

Recorded in `MAPPING.md`, Area E, row "`appendBatchStatement`,
`runAppendStatement`, ..." and still owed by E2:

1. The value half of `TestBuildAppendStatement_...`: a marker is bound as its
   decimal digits as text (Go: `strconv.FormatInt(marker, 10)`), and the data
   as the encoded data as text.
2. Rust forms of the seven database tests: `append_statement_order_test.go`
   (2), `append_statement_duplicate_test.go` (3), `append_statement_race_test.go`
   (1), `append_statement_shapes_test.go` (1); and, by their own rows, the
   `TestPrepareBatchEvent_...` test and the four `TestAppendStatementCache_...`
   tests.
