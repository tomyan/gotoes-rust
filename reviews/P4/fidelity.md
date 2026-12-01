Commit: 74f03c8abf9a9be2d7263dbc3d51d7e97b7d57a3
Verdict: pass

# Fidelity review, slice P4: gap marker rows and watermark checkpoint rows (second confirming review)

Go reference: gotoesdev/gotoes at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (clean worktree, copied before use).
Rust: branch slice-P4, commit 74f03c8. The previous review (pass) was of 61aabea. This review covers `git diff 1dfd2fd 74f03c8` and confirms that the table of Go tests from that review still holds.

## What 74f03c8 changes

- Generator `golden/gen/postgres_records_gen_test.go.txt`: `zzInternalRows` now appends `zzNearMisses()`. It takes two internal base rows (a checkpoint `system/system/watermark/contiguous/gap_filled_checkpoint_v1` and a gap marker `system/delivery/quote/gap-7/gap_marker_v1`) and varies one of owner, namespace, aggregate type and schema type at a time over 13 near values (trailing or leading space, leading tab, trailing NUL, `s` suffix, `x` prefix, `eu-` prefix, `-eu` suffix, last character cut, first character cut, upper case, first letter upper case, empty). 2 x 4 x 13 = 104 cases. `internal` is the result of Go's own `isInternalRow`.
- `golden/postgres_records.json` regenerated: internal rows 2520 to 2624.
- Count assertions raised to match: `golden_tests::golden` internal-row count 2520 to 2624; `internal_row::tests::every_golden_row_is_internal_exactly_when_go_says_so` internal count 75 to 101. No count was lowered, no test line was removed, no library source changed.

## How it was checked

- Regenerated the table. I copied the Go worktree (HEAD 9bdd029, clean) to a scratch directory, placed the generator in `postgresstore/zz_gen_test.go` and ran it as its header says (DATABASE_URL unset, timeout set). The run passed, so the composed copies again reproduced every direct case.
- Generated against committed: `go_version`, `constants`, `checkpoint_insert`, `quote_literal`, `go_quote`, `json_string`, `checkpoints`, `checkpoint_loads` (142) and `internal_rows` (2624) are identical. All 72 composed gap-marker cases are identical. The 38 direct cases differ only in `now`, `ulid`, `id`, `created`, `data` and `message`; with the ULID, the RFC 3339 time and `now` replaced by placeholders they are identical, as the header says they must be.
- Old table (1dfd2fd) against new: the first 2520 internal-row cases of the new table equal the old 2520 in order; the 104 new cases are appended. Every other section is unchanged (gap-marker direct cases differ only in clock and ULID, as above). Nothing Go-generated was lost.
- The 26 new internal cases are the gap-marker base with namespace or aggregate type varied, which Go's `isInternalRow` does not look at for a gap marker; all 52 checkpoint near-miss cases and the owner and schema-type gap-marker variants are not internal. 75 + 26 = 101, matching the raised assertion.
- `every_golden_row_is_internal_exactly_when_go_says_so` asserts `is_internal_row(...) == case.internal` per case on every row of the table, so each new case is checked exactly, not only counted.
- `cargo test -p gotoes-postgres` at 74f03c8 (working tree clean), run with a timeout: 228 + 2 + 32 + 42 + 5 passed, 0 failed. Same totals as at 61aabea; the commit adds cases to a table-driven test, not new test functions.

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
| same test, expiry shapes; `TestQueryMatch_GivenEveryKindOfRow_...`; `TestQueryMatch_GivenAFromTimeWithASubMicrosecondPart_...` | not applicable | MAPPING row 208 `matchesQuery and the rest of query_match.go` (E5). The `isInternalRow` half of the agreement test is covered by 2,520 golden rows (`every_golden_row_is_internal_exactly_when_go_says_so`); the SQL half is the row `excludeInternalRows` (E3) |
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

## Notes carried from the previous review

- Go's `gap_fill.go` comment refers to a `gap_fill_test.go` that does not exist at 9bdd029; the assertion is in `gap_fill_hold_test.go` (mapped above).
- The observation on 61aabea still stands and is not a failure: `every_golden_payload_go_decodes_gives_the_same_three_values` compares `checkpoint_time` as an instant, so for the +00:30 and -00:00 golden cases the offset itself is not compared with Go's `offset_seconds`. No Go test asserts a decoded offset.
- The recorded differences (`REFUSED_THOUGH_GO_ACCEPTS`, the post-Unicode-15 `%q` difference) are unchanged by 74f03c8 and remain with the founder through their `proposed` MAPPING rows.
- Untracked directories in the worktree (for example `adv-P4/`) are not part of the commit and were not reviewed.
