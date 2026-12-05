Commit: 0ad8a5e7aa057c5bfce748553806ed701d25e9f8
Verdict: pass

# Fidelity review, slice D1

Reviewed: 0ad8a5e7aa057c5bfce748553806ed701d25e9f8, a merge of origin/main (760c806) into the slice branch. The slice's code is 979754f. `git diff 979754f 0ad8a5e -- crates/gotoes-projection` is empty, and the merge's changes to MAPPING.md do not touch "Area D: projection". The Go reference is /home/user/gotoes at d9c89c7: `projection/fold_test.go`, `projection/reducer_test.go` and `projection/rollup_test.go`, read against `fold.go`, `loader.go`, `writer.go` and `rollup.go`.

I ran `cargo test -p gotoes-projection` at 0ad8a5e with `CARGO_BUILD_JOBS=4` and a 600 s timeout. Every result was ok: 16 unit tests, 37 integration tests, 8 doc tests and 1 compile_fail doc test.

## Go tests and their status

Rust paths are relative to `crates/gotoes-projection/tests/projection/`.

| Go test (case) | Status | Rust test | Notes |
|---|---|---|---|
| `TestFold_GivenKnownEventSequences_..._ThenReturnsGoldenStateAndPosition`, case "empty stream" | ported | `fold.rs::known_sequences_fold_to_the_golden_state_and_position` | The zero state, and position `None` for Go's 0 (decision 25). |
| same test, case "increments and decrements" | ported | same | The events are (2,4), (7,-1) and (9,3). The test asserts the full state {6, 3, [2,7,9]} and the position 9. |
| `TestFold_GivenHistoricalLiveAndDuplicatedReplay_...`, case "historical QueryEvents pull" | ported | `fold.rs::a_historical_query_folds_as_every_replay_does` | Three appends to the memory store (2, -1, 5), then a historical query with no filter. The test asserts {6, 3, [1,2,3]} at position 3. |
| same test, case "live delivery" | ported | `fold.rs::a_live_stream_folds_as_every_replay_does` | A channel fed by a task, standing in for Go's goroutine (MAPPING row for the tests). It has a 1 s deadline. |
| same test, case "at-least-once replay" | ported | `fold.rs::an_at_least_once_replay_folds_as_every_replay_does` | Each event is delivered twice. The expected state and position are the same as in the two cases above. |
| `TestFold_GivenRepeatedSequences_WhenFolded_ThenDoesNotApplyAnEventTwice` | ported | `fold.rs::a_repeated_sequence_is_not_applied_twice` | The sequences are 1,1,2,2,1. Go checks only Total and Applied. Rust compares the full state {2, 2, [1,2]} and the position 2, which is stronger. |
| `TestFold_GivenStaleAndRepeatedSequences_..._StrictlyAscendingOrder` | ported | `fold.rs::stale_and_repeated_sequences_are_applied_in_ascending_order` | The sequences are 2,4,3,4,8. The test asserts the applied list [2,4,8] and the position 8. |
| `TestFold_GivenReducerFailure_..._LastCompletedStateAndPosition` | ported | `fold.rs::a_reducer_failure_keeps_the_last_state_and_position` | Go uses `errors.Is(err, reduceErr)`. Rust matches `FoldError::Reduce` and checks `seq` 2, the reducer's error itself, and Go's full text `reduce event at sequence 2: event cannot be interpreted`. The state {2,1,[1]} and position 1 are the same as Go's. Go's `failingReducer` also returns a state with +100 beside its error, to show that `Fold` discards it. A Rust reducer returns `Result`, so it cannot return a state with an error. That part has no Rust form (MAPPING, `Reducer` row: "a failed reduction leaves the state it was given"). |
| `TestReducerVersion_GivenChangedEventInterpretation_...`, case "version one adds the change" | ported | `fold.rs::a_changed_interpretation_uses_a_new_version` | The state is 2 and the version `counter/v1`. The test trait `VersionedReducer` follows the MAPPING row for the tests. |
| same test, case "version two doubles the change" | ported | same | The state is 4 and the version `counter/v2`. |
| `TestRollupWriter_GivenSourceEventsAndATail_..._MatchesAFullReplay` | ported | `writer.rs::a_fast_load_from_a_rollup_and_a_tail_matches_a_full_replay` | Checked, as in Go: the rollup event's owner, namespace, aggregate type and aggregate ID; the origin `server:projection-runner`; the ID `rollup_id("counter_projection", 1, "scope-a", 2)`; that 3 loader steps give the same state and position as a full fold; 2 tail reductions; through 2. Rust also checks the schema type and the stored JSON, which `rollup.go`'s JSON tags support. |
| `TestRollupWriter_GivenTheSameCoveredSequence_..._KeepsOneRollupAtTheOriginalSequence` | ported | `writer.rs::a_second_write_of_the_same_sequence_keeps_one_rollup` | Checked: the second write's sequence equals the first's, and one rollup event is in the scope. Rust also checks that the two results hold equal rollups, which `writer.go`'s `IsEventAlreadyExists` branch supports, since it returns the rollup just built. |
| `TestRollupWriter_GivenAScopeAppendBetweenTheSnapshotAndTheRollup_..._MatchesAFullReplay` | ported | `writer.rs::an_append_between_snapshot_and_rollup_still_matches_a_full_replay` | `blockingCounterReducer` is mapped to `BlockingReducer`, which uses `recv_timeout` of 2 s on a multi-thread runtime. The append has a 2 s deadline, as `appendWithin` does. Checked: the append did not wait; through 2; the append's sequence is below the rollup's (Go checks `between <= rollup`, and the two cannot be equal); 2 loader steps match the full fold. |
| `TestFastLoad_GivenNoRollup_..._MatchesAFullFoldFromTheBeginning` | ported | `loader.rs::with_no_rollup_a_fast_load_matches_a_full_fold` | Appends of 4 and -1, then 2 steps. The state and position must equal the full fold's. |
| `TestFastLoad_GivenOlderAndNewerRollups_..._StartsAtTheNewerRollupAndRetainsBoth` | ported | `loader.rs::a_fast_load_starts_at_the_newer_rollup_and_both_are_kept` | Checked: total 7 at position 5; 1 tail reduction; the newer rollup's through-sequence is above the older's; 2 rollup events are kept. |
| `TestFastLoad_GivenRollupsInMultipleScopes_...`, case "scope with rollup" | ported | `loader.rs::each_scope_loads_from_its_own_boundary` | Owner scope-a, aggregate counter-a, 2 steps, total 5, applied 2. |
| same test, case "scope without rollup" | ported | same | Owner scope-b, aggregate counter-b, 2 steps, total 6, applied 2. |
| `TestFastLoad_GivenAnAppendBetweenTheSnapshotAndTheRollup_..._PositionsNeverGoBackwards` | ported | `loader.rs::positions_never_go_backwards_after_an_append_between_snapshot_and_rollup` | Go asserts that the second position is above the first. Rust asserts that too, and also the exact values: 2, the boundary, then 3. `loader.go` supports both: the boundary's `StreamState` carries `ThroughSequence`, and the live query starts after it. |

Go helpers (`counterReducer`, `failingReducer`, `countingCounterReducer`, `blockingCounterReducer`, `newRollupStore`, `newCounterWriter`, `counterParams`, `scopeFilter`, `counterFilter`, `fullCounterFold`, `newCounterLoader`, `loadCounterUpdates`, `collectProjectionEvents`, `appendWithin`, `liveStream`) each have a Rust counterpart in `counter.rs`, `support.rs` or `fold.rs` that does the same thing. `newRollupStore`'s registry registration maps to `RollupState::ROLLUP_SCHEMA_TYPE` and `Payload` (MAPPING, `RollupState` row). Go's 2 s waits are kept, and the waits Go leaves unbounded have a 2 s deadline (MAPPING row for the tests).

Missing: none. Weakened: none.

## Rust tests beyond Go's tests

All of the following are supported by Go source or by an approved MAPPING row:

- `fold.rs::a_stream_error_stops_the_fold_with_gos_text`: `fold.go` prefixes a stream error with `read event stream: ` and keeps the last state.
- `errors.rs::the_loader_returns_none_after_its_stream_ends_without_polling_it`, `a_loader_error_leaves_the_state_and_reading_goes_on`, `a_failed_read_of_the_latest_rollup_is_refused_with_gos_text`, `a_rollup_through_its_own_sequence_or_below_zero_is_refused`, `a_duplicate_with_its_sequence_is_a_write_at_that_sequence`, `another_refusal_and_a_fold_error_are_write_errors` and `an_empty_scope_writes_a_rollup_through_no_sequence`: Go source in `loader.go` and `writer.go`, with Go's texts, and the `Loader.Next` and `WriteError` rows.
- `errors.rs::a_rollup_is_loaded_with_any_version_and_through_zero_or_below_its_sequence`: Go's loader does not check the version. A `through_sequence` of 0 starts from the beginning.
- `rollup_id/tests.rs::ids_are_gos` and `ids_of_strings_go_escapes_are_gos`: I recomputed the expected IDs independently, the first four with Python's SHA-256 over Go's JSON bytes and the escaped one with a Go 1.x program that holds a copy of `RollupID`. All five match.
- `scope/tests.rs`: `validateExactScope`'s rules, order and texts.
- `sha256/tests.rs`: FIPS 180-4 vectors. These test a private implementation detail (MAPPING, `rollup_id` row).
- `traits.rs` and `public_api.rs`: Rust trait and shape checks (Debug, `source()`, `StoreError` pass-through), as the error rows describe.

The following assert behaviour that differs from Go's. Each difference is recorded in an approved MAPPING row and in `TIDY.md` ("2026-12-05, slice D1"), so none is unsupported:

1. `errors.rs::a_duplicate_without_its_sequence_is_the_stores_error`: an `EventAlreadyExists` with no `existing_seq` is returned as `WriteError::Store`. Go returns success with sequence 0. This is in the `Writer.write` row and is put to the founder.
2. `errors.rs::a_rollup_of_another_state_type_is_refused`, for the payloads `{"wrong":1}`, the one with `state` absent, and the one with `version: null`: Go's JSON reading would take zero values and load. Rust refuses with `DecodeRollup`. This is in the `Loader` row, under the workspace rule for absent and `null` fields (TIDY item 6). A payload whose JSON does not decode gets `assertRollup`'s text `rollup event payload has the wrong projection state type`, as the `FastLoadError` row says.
3. `src/rollup/tests.rs::absent_and_null_fields_and_bad_values_are_refused`: `Rollup`'s own `Deserialize` refuses absent or `null` fields, a version of 0 or below or above `u32::MAX`, and a negative `through_sequence`. This is in the `Rollup<S>` row. `Loader::fast_load` does not use this decoder.

## Observation (not a fidelity finding)

`WriterConfig::new`'s refusal of an empty origin actor is checked only by the doc test on `WriterConfig` (`src/writer/config.rs`, the `EmptyOriginActor` example). Go's tests do not cover `NewWriter`'s refusals at all, so this is not a gap against Go.
