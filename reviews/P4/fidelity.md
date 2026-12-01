Commit: 32c2352385c724277497e2bb2a0afc077f6aec30
Verdict: pass

# Fidelity review, slice P4: gap marker rows and watermark checkpoint rows

Go reference: gotoesdev/gotoes at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (clean worktree).
Rust: branch slice-P4, commit 32c2352 (the whole slice).

## How it was checked

- Searched every Go test file for the slice's functions and values (`newGapMarkerRow`, `noWaitFillMessage`, `checkpointID`, `malformedCheckpoint`, `mismatchedCheckpoint`, `isInternalRow`, `GapMarker`, `GapFilledCheckpoint`, `contiguous-`, `gap_marker_v1`, `SET LOCAL lock_timeout`, `does not decode`, `claims sequence`). The list below covers every match.
- Golden table: copied the Go worktree, placed `golden/gen/postgres_records_gen_test.go.txt` in `postgresstore/` and ran it as its header says (go1.24.7, DATABASE_URL unset, timeout set). I compared the output with `golden/postgres_records.json`. `constants`, `checkpoint_insert`, `quote_literal`, `go_quote`, `json_string`, `checkpoints`, `checkpoint_loads` and `internal_rows` are identical. All 72 "composed" marker cases are identical. The 38 "direct" cases match in kind, table, sequence and processor; their times and ULIDs differ on every run, as the header says. The generator's copies `zzComposeRow`, `zzComposeMessage` and `zzLoad` match `newGapMarkerRow`, `noWaitFillMessage` and the end of `loadPersistedWatermark` in Go's source, and the generator stops with an error if the copies do not reproduce Go's direct output.
- Ran a throwaway Go program (now deleted) on every hand-written input in the Rust tests that is not in the golden table. Covered: the decoder cases in `checkpoint_decode/tests.rs`, the `unquote`, `json_string` and `%q` cases in `go_text/tests.rs`, the literal JSON in `system/tests.rs`, `%020d` of negative watermarks, and the year -1 encode error. Go gives the result the Rust test expects for each one.
- `cargo test -p gotoes-postgres` run with a timeout: 226 + 2 + 32 + 42 + 5 passed, 0 failed.

## Go tests and their status

| Go test (file) | Status | Rust test / reason |
|---|---|---|
| `TestGapFilledCheckpoint` / "creates checkpoint event" (`internal/system/checkpoint_test.go`) | ported | `system::tests::a_checkpoint_holds_its_sequence_time_and_node`. It compares the time with a fixed value; Go only checks that the time is not zero. |
| `TestGapFilledCheckpoint` / "registers with type registry": schema type `gap_filled_checkpoint_v1` | ported | `system::tests::each_payload_type_names_its_schema_type`, also checked against Go's constants in the golden table |
| `TestGapFilledCheckpoint` / "registers with type registry": nil registry refused, lookup through a registry | not applicable | MAPPING row `system.RegisterSystemTypes`: "none yet": no type registry in Rust; the nil refusal has no Rust form |
| `TestWatermark_GivenAnUndecodableCheckpointUnderTheReservedKey_WhenRead_ThenTheReadFailsNamingTheRow` (`reserved_key_test.go`): the error names `"contiguous-bad"` | ported | `checkpoint::tests::a_payload_that_does_not_decode_fails_the_read_naming_the_row`, plus golden load case "sequence as a string, from reserved_key_test". Rust asserts the full text up to the cause, which is more than Go's `ErrorContains`. |
| same test, reached through `QueryEvents` on a database | not applicable | MAPPING rows for `loadPersistedWatermark` ("the query, the cache and the reload are slice E4") and `persistedWatermark ... the rest of persisted_watermark.go` (E4) |
| `TestWatermark_GivenACheckpointWhoseIdAndPayloadDisagree_WhenRead_ThenTheReadFailsNamingTheRow`: names the id and "claims sequence 99999" | ported | `checkpoint::tests::an_id_and_a_payload_that_disagree_fail_the_read_naming_the_row` (exact text), golden case "id from reserved_key_test"; the database half is E4 as above |
| `TestWatermark_GivenARowOfAnotherSchemaTypeUnderTheReservedKey_WhenRead_ThenItIsNotTakenForACheckpoint` | not applicable | The `schema_type = $1` condition is in the load query: E4 rows as above |
| `TestStart_GivenAMalformedCheckpoint_ThenStartFailsNamingIt` (`shared_reader_start_test.go`): payload `"not a checkpoint"` "does not decode" | ported (decode part) | golden load case "a string, from shared_reader_failure_test" via `checkpoint::tests::every_golden_stored_checkpoint_is_read_as_go_reads_it`; `checkpoint_decode::tests::only_an_object_or_null_is_a_checkpoint`. Start itself: E4 rows / store start |
| `TestSharedReader_GivenACheckpointRowThatDoesNotDecode_...` (`shared_reader_failure_test.go`): text holds `watermark checkpoint %q` and "does not decode" | ported (text part) | same golden case; the text before the cause is compared exactly. "stopped at sequence" and the stream behaviour come with the reader: E4/E6 rows |
| `TestClassifyReaderError_...` cases "a checkpoint row that does not decode", "... whose id and payload disagree" (`reader_error_class_test.go`) | ported (earlier slice) | `error_class::tests` (case at line 343, `given_a_malformed_checkpoint_with_other_kinds_then_it_is_unrecoverable`); MAPPING row `malformedCheckpointError ...`: `ErrorKind::MalformedCheckpoint` for the class |
| `TestGapFill_GivenANoWaitFill_ThenItIsOneMessageHoldingSetLocalAndTheInsertWithNoBindParameters` (`gap_fill_hold_test.go`): one message holding `SET LOCAL lock_timeout`, `OVERRIDING SYSTEM VALUE`, `VALUES (<seq>,`, no bind parameters | ported (message part) | `gap_marker::tests::the_message_is_set_local_then_the_insert_with_every_value_a_literal` (exact text, no `$`), `every_golden_message_is_the_text_go_builds` (68 messages Go built). Sending it and the stored `gap_marker_v1` row: MAPPING row `Store.fillGapWithoutWaiting ...` (E3) |
| `TestGapFill_GivenAReaderFrozenAfterItsNoWaitFillReachedTheServer_...` | not applicable | MAPPING row `Store.fillMissing, Store.fillGap ..., fillGapWithoutWaiting` (E3) |
| `TestQueryMatch_GivenTheFixture_ThenItHoldsEveryShapeThePredicateDistinguishes` (`query_match_test.go`), internal-row shapes | ported | `internal_row::tests::the_rows_of_gos_fixture_are_sorted_as_its_comment_says` |
| same test, expiry shapes; `TestQueryMatch_GivenEveryKindOfRow_...`; `TestQueryMatch_GivenAFromTimeWithASubMicrosecondPart_...` | not applicable | MAPPING row 208 `matchesQuery and the rest of query_match.go` (E5). The `isInternalRow` half of the agreement test is covered by 1,260 golden rows (`every_golden_row_is_internal_exactly_when_go_says_so`); the SQL half is the row `excludeInternalRows` (E3) |
| `TestInternalRows_GivenALiveStreamAcrossAFilledGapAndAThousandAppends_...` | not applicable | needs a database; rows `excludeInternalRows` (E3) and `matchesQuery` (E5) |
| `TestWatermark_GivenCheckpointsWithDifferentDigitCounts_WhenANewStoreReads_ThenItStartsFromTheHighest` (`watermark_guard_test.go`) | ported (id ordering) | `checkpoint::tests::ids_order_as_their_watermarks_do`; the read from a database is E4 |
| `TestWatermark_GivenPersistedCheckpoints_WhenReadHistoricallyOrBySequence_ThenNoCheckpointIsReturned` | not applicable | `excludeInternalRows` (E3) |
| `TestWatermark_GivenAReaderStartingAboveAnUnprovenSequence_...`, all of `watermark_persistence_test.go`, `watermark_robustness_test.go`, `checkpoint_due_test.go`, `checkpoint_refusal_test.go`, `shared_reader_checkpoint_test.go` | not applicable | cadence, insert, retry and cache: MAPPING row `persistedWatermark, checkpointInterval, ... recordWatermark, the rest of persisted_watermark.go` (E4) |
| checkpoint rows written by hand in `replica_job_topology_test.go` (`insertCheckpointOnPrimary`: no `node_id`) | ported (decode part) | golden load cases without `node_id` (for example "time with an offset", "sequence only"); the replica jobs are phase G (row `fillRecord ...`) |
| `counting_driver_test.go`, `routing_replica_advance_test.go`: no-wait fill picked out by `SET LOCAL lock_timeout` | ported (text part) | the message begins `SET LOCAL lock_timeout = '1ms';`, from the exact-text test above |

Nothing is missing or weakened.

## Rust assertions with no Go test behind them

None of these goes against Go. Each was checked against Go's source or a Go run, or is allowed by a MAPPING row:

- `checkpoint_decode::tests::a_field_may_nest_one_level_less_than_gos_ten_thousand` asserts serde_json's text `exceeded max depth at line 1 column 20028`. `a_value_of_another_type_is_refused_saying_what_a_checkpoint_is` asserts `a checkpoint object or null`. The `contains("checkpoint_seq" / "checkpoint_time" / "node_id")` checks assert this decoder's own wording. Go's texts differ (`invalid character '[' exceeded max depth`, `cannot unmarshal string into Go value of type system.GapFilledCheckpoint`, `parsing time ...`). The MAPPING row for `json.Unmarshal into system.GapFilledCheckpoint` records this: "the error's text is this decoder's". Whether each input is accepted or refused matches Go.
- `golden_tests::REFUSED_THOUGH_GO_ACCEPTS`: Rust refuses four golden load cases that Go reads as watermark 5. They are a comma before the fraction, a one-digit hour, an offset of 60 minutes and an offset of 24 hours. `checkpoint::tests::the_four_times_go_accepts_outside_rfc_3339_are_refused_as_not_decoding` asserts the refusal. This is a recorded difference, not a weakening: MAPPING area A "times in JSON: decoding" and the `json.Unmarshal` row both state it, status proposed and reported as a Go finding. With this difference, a stored checkpoint Go would read fails the Rust read, so the founder should keep it in view when the rows are approved.
- `checkpoint::tests::a_negative_watermark_has_its_sign_inside_the_twenty_characters`: matches Go's `%020d` (`-0000000000000000005`); no Go code produces a negative watermark, as the MAPPING row says.

## Notes

- Go's `gap_fill.go` comment refers to a `gap_fill_test.go`. That file does not exist at 9bdd029. The assertion it describes is in `gap_fill_hold_test.go` (mapped above). This is a Go documentation slip, not a gap in the port.
- The untracked directory `adv-P4/` in the worktree is not part of the commit and was not reviewed.
