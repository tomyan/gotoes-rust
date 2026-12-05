Commit: ed1c94ca7edd80886b69f3631f9c1c6620a21626
Verdict: pass

# Slice D1b: fidelity review

Base `758acdb6b28731cfc53da7a6bab90396564cab49`. Go reference `/home/user/gotoes` at `d9c89c7`.
The slice changes how `rollup_id` (Go: `projection.RollupID`, `projection/writer.go`) computes
SHA-256: the `sha2` crate replaces the private `sha256` module (founder decision 51). The
identity JSON (`go_escaped` of the `serde_json` text) is unchanged. It is split out as the
private `identity` function so that the tests can assert its length.

## Go tests that cover the behaviour

The only Go test that calls `RollupID` is in `projection/rollup_test.go`. No other Go test
file references it (`grep -rn RollupID`). The other tests in `rollup_test.go` cover the writer
and the loader. This slice does not change them, and they are listed for completeness.

| Go test / case | Status | Rust test |
|---|---|---|
| `TestRollupWriter_GivenSourceEventsAndATail_WhenFastLoaded_ThenMatchesAFullReplay`: stored ID `== RollupID("counter_projection", 1, "scope-a", 2)` | ported | `tests/projection/writer.rs::a_fast_load_from_a_rollup_and_a_tail_matches_a_full_replay` (via `assert_rollup_identity`). The literal Go value is also pinned in `rollup_id::tests::ids_are_gos`, case 1 |
| same test, the identity, origin, through-sequence, state and tail-count assertions | ported | same Rust test (unchanged by this slice) |
| `TestRollupWriter_GivenTheSameCoveredSequence_WhenRunAgain_ThenKeepsOneRollupAtTheOriginalSequence` (the deterministic ID makes the retry a duplicate) | ported | `tests/projection/writer.rs::a_second_write_of_the_same_sequence_keeps_one_rollup` (unchanged) |
| `TestRollupWriter_GivenAScopeAppendBetweenTheSnapshotAndTheRollup_WhenFastLoaded_ThenMatchesAFullReplay` | ported | `tests/projection/writer.rs::an_append_between_snapshot_and_rollup_still_matches_a_full_replay` (unchanged) |
| `TestFastLoad_GivenNoRollup_WhenLoaded_ThenMatchesAFullFoldFromTheBeginning` | ported | `tests/projection/loader.rs` line 17 (unchanged) |
| `TestFastLoad_GivenOlderAndNewerRollups_WhenLoaded_ThenStartsAtTheNewerRollupAndRetainsBoth` | ported | `tests/projection/loader.rs` line 32 (unchanged) |
| `TestFastLoad_GivenRollupsInMultipleScopes_...`, case "scope with rollup" | ported | `tests/projection/loader.rs` line 60, table row line 72 (unchanged) |
| same test, case "scope without rollup" | ported | `tests/projection/loader.rs` line 60, table row line 73 (unchanged) |
| `TestFastLoad_GivenAnAppendBetweenTheSnapshotAndTheRollup_WhenLoaded_ThenPositionsNeverGoBackwards` | ported | `tests/projection/loader.rs` line 83 (unchanged) |

Nothing is missing or weakened. The `rollup_id` tests are stronger than before. `ids_are_gos` and
`ids_of_strings_go_escapes_are_gos` keep their cases and expected values; only the way they
are written changed (the `i64` is passed through `Seq::try_from(..).ok()`, so 0 is `None` as before).
Two tests are new. `ids_at_the_padding_boundaries_are_gos` has 13 cases.
`ids_at_the_padding_boundaries_with_escapes_are_gos` has 3 cases.

## Expected IDs checked against Go

I recomputed all 21 expected IDs in `crates/gotoes-projection/src/rollup_id/tests.rs` with
`projection.RollupID`. The program was a scratch Go module outside the repository, with a
`replace` pointing to `/home/user/gotoes` at `d9c89c7`. Every ID matches Go byte for byte:

- `ids_are_gos`: 4 of 4.
- `ids_of_strings_go_escapes_are_gos`: 1 of 1 (version `math.MaxUint32`, the same owner string).
- `ids_at_the_padding_boundaries_are_gos`: 13 of 13. Go's `json.Marshal` identity lengths are
  also 62, 63, 64, 65, 119, 120, 127, 128, 129, 183, 184, 191 and 192, as the Rust length
  assertions state.
- `ids_at_the_padding_boundaries_with_escapes_are_gos`: 3 of 3, with Go identity lengths 64,
  120 and 128.

The comments say the shortest identity is 61 bytes and that 55 and 56 cannot be reached. Go
agrees: `RollupID("", 1, "", 0)`'s identity is 61 bytes.

## Removed tests

`src/sha256/tests.rs` is deleted along with `src/sha256.rs`. It tested the private, hand-written
SHA-256 against FIPS 180-4 examples and `sha256sum`. That was a Rust implementation detail with
no Go counterpart, so no Go behaviour lost its check. The padding-boundary cases now run end to
end through `rollup_id` against Go's own IDs.

## Rust assertions without Go support

None. `writer.rs::a_write_carries_the_configured_version` predates this slice. It asserts that
the ID uses the configured version, which Go's `Writer.Write` calling
`RollupID(w.projection, w.version, ...)` supports.

## Run

`cargo test -p gotoes-projection` at `ed1c94c`: all pass. This includes the 4 `rollup_id::tests`
and the `rollup_id` doctest.
