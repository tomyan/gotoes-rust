Commit: 61aabeae4a02198a6af5a7191ea389be0c77939a
Verdict: pass

# Fidelity review, slice P4: gap marker rows and watermark checkpoint rows (confirming review)

Go reference: gotoesdev/gotoes at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (clean worktree, copied before use).
Rust: branch slice-P4, commit 61aabea. The earlier review (pass) was of 32c2352. This review covers the whole slice again, with a focus on `git diff 2ceec5e 61aabea`.

## What 61aabea changes

- Generator `golden/gen/postgres_records_gen_test.go.txt`: nine new checkpoint load inputs (dotless i and capital I with a dot in field names; three ids Go quotes against payloads that do not decode; offsets -00:30, +00:30, -00:00), and namespace `System` and aggregate types `Watermark`, `SYSTEM` added to the internal-row axes.
- `golden/postgres_records.json` regenerated.
- Count assertions raised to match the larger table: loads 133 to 142 (read 46 to 52, undecodable 62 to 65, mismatched 21 unchanged); internal rows 1260 to 2520 (internal 39 to 75). No count was lowered.
- Two new direct tests: `checkpoint_decode::tests::a_dotless_i_or_a_capital_i_with_a_dot_does_not_match_an_i` and `go_time::tests::a_negative_offset_under_an_hour_keeps_its_sign`.
- MAPPING: the rows for `malformedCheckpointError ...` and for `createTableSQL`/`columnDDL` now state that the id in the two checkpoint error texts is quoted by P1's `go_quote::quote`, which differs from Go's `%q` for characters assigned after Unicode 15. No test was removed, skipped or loosened. The diff deletes no test lines.

## How it was checked

- Regenerated the table. I copied the Go worktree to a scratch directory, placed the generator in `postgresstore/zz_gen_test.go` and ran it as its header says (DATABASE_URL unset, timeout set). The run passed, so the generator's copies reproduced every direct case. Compared with the committed `golden/postgres_records.json`: `go_version`, `constants`, `checkpoint_insert`, `quote_literal`, `go_quote`, `json_string`, `checkpoints`, `checkpoint_loads` (142) and `internal_rows` (2520) are identical. All 72 composed gap-marker cases are identical. The 38 direct cases differ only in `now`, `ulid`, `created`, `id`, `data` and `message`. After the ULID and the RFC 3339 time are replaced with placeholders, every string is identical, as the header says it must be.
- The old table against the new one: every one of the old 133 load cases and 1260 internal-row cases is still present unchanged. The gap-marker composed cases are unchanged. 2520 = 5 owners x 4 namespaces x 6 aggregate types x 3 ids x 7 schema types.
- New direct tests against Go. I ran a throwaway Go program (in scratch, outside the Go tree) with the same struct tags as `system.GapFilledCheckpoint`. `json.Unmarshal` of `{"checkpo\u0131nt_seq":5}` and of `{"checkpo\u0130nt_seq":5}` each gives `CheckpointSeq` 0 with no error, as the Rust test expects. `time.Parse(time.RFC3339, "2026-11-29T10:15:30-00:30")` gives an offset of -1800 seconds, as the Rust test expects. The golden cases from Go agree: "sequence under a dotless i" gives watermark 0, and "time with offset -00:30" has `offset_seconds` -1800.
- The new quoted-id load cases are checked through `check_load`. It compares the whole error text before the cause with Go's, so the Rust `%q` of `contiguous-"5"\`, `contiguous-\x00\x7f\u00a0` and `contiguous-\t5\n` matches Go's.
- `cargo test -p gotoes-postgres` run with a timeout: 228 + 2 + 32 + 42 + 5 passed, 0 failed. That is 226 + 2 at 32c2352, plus the two new tests.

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

## Observations on 61aabea (not failures)

- `every_golden_payload_go_decodes_gives_the_same_three_values` compares `checkpoint_time` with `==` on `time::OffsetDateTime`, which compares the instant, not the offset. For the new offset cases, the golden comparison alone would not catch a wrong sign on an offset under an hour. For -00:30 the new direct test closes that gap. For +00:30 and -00:00 only the instant is compared against Go. No Go test asserts a decoded checkpoint's offset, and the watermark does not depend on it, so this is not a weakening. A test that compares the offset with `offset_seconds` from the table would hold all three.
- The MAPPING change records a difference. It does not change a test: for an id holding a character assigned after Unicode 15, the Rust error text differs from Go 1.24's. No golden case holds such an id. The row is `proposed`, so the founder decides it together with the P1/P5 `%q` question in the same row.
