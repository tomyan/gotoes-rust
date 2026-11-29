Commit: 7a98ba20890e7d6431a915b61a7e5f11a955841c
Verdict: fail

# Fidelity review of slice A7 (store health types, reserved-key rule)

Base 026bc3dc8288f02ad45aa77e5716a7cda66da42c (slice A6's reviewed head). Go reference: gotoes `main` at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (`golden/SOURCE`).

This report replaces the one written for 2bd4d1b37ddb1683859c3f8fa4a41595240c47a4. Since then the slice was rebased onto A6 (2108052, 003f249, 2463077, 6e8b07f) and 7a98ba2 split `tests/public_api.rs` into three files.

## Why it fails

The golden files A7 owns do not regenerate from Go with the generator in this commit. `golden/gen/main.go` holds two unresolved merge conflicts left by the rebase onto A6 (the A6 side is `HEAD`, the A7 side is `0d8f26d`):

- lines 38-43, in `main`: `writeLines(... "seq_ref.json" ...)` on one side, the `health.json` and `reserved_keys.json` writes on the other;
- lines 338-893: the whole of A6's `seqRef...` generator code on one side, the whole of A7's `healthName` / `healthNames` / `reservedKeyCases` code on the other.

The markers have been in the file since 2108052, so in every A7 commit at or after the rebase. Copied into a clean clone of Go at 9bdd029 under `internal/zz_goldengen/`, as `scripts/gen-golden` does, the file does not compile:

    internal/zz_goldengen/main.go:38:1: syntax error: unexpected <<, expected }
    internal/zz_goldengen/main.go:338:1: syntax error: non-declaration statement outside function body
    internal/zz_goldengen/main.go:753:1: syntax error: unexpected ==, expected }
    internal/zz_goldengen/main.go:893:1: syntax error: unexpected >>, expected }

So `scripts/gen-golden` cannot regenerate `golden/health.json` or `golden/reserved_keys.json`, and it can no longer regenerate A6's `golden/seq_ref.json` or any other golden file either. The `golden/*.json` tests in `health::tests`, `reserved_key::tests` and `seq_ref::*` stand on files the committed generator cannot produce. `scripts/check` passed anyway, so the gate does not build the generator.

What the right result would be: with both sides kept (the marker lines removed, and a `}` put back at line 753, where the conflict split the closing brace shared by A6's last function), the generator builds and writes all seven files. Each one is byte for byte the work tree's: `events.json`, `filter_contract.json`, `health.json`, `query_options.json`, `reserved_keys.json`, `seq_ref.json`, `times.json`. The contents are correct; the source that produces them is broken. This was done in a scratch clone, which was then deleted. Neither the Go checkout nor the work tree was changed.

Fix: resolve the two conflicts in `golden/gen/main.go` by keeping both sides, then run `scripts/gen-golden` and confirm that `golden/` does not change. You could also have `scripts/check` build `golden/gen` (for example with `go vet` against a Go checkout, or at least by searching for conflict markers) so that this cannot pass the gate again.

Nothing in the test mapping below is missing or weakened. The fail is for the golden files only.

## What was checked

- 7a98ba2 moves tests and changes nothing in them. The A7 part of `public_api.rs` at 2bd4d1b (from `state_name` to the end) is the same text as `tests/public_api_health.rs` after its imports. The A6 part of `public_api.rs` at 7a98ba2^ is the same text as `tests/public_api_seq_ref.rs` after its imports, apart from one trailing blank line. The rest of `public_api.rs` changes only in its imports. `given_each_public_type_then_it_has_the_traits_an_application_relies_on` still checks all seven A7 types and the two `Copy` checks, as it did at 2bd4d1b. There were 20 integration tests before the split and there are 20 after it (9 + 5 + 6).
- `src/health.rs`, `src/health/tests.rs`, `src/reserved_key.rs`, `src/reserved_key/tests.rs`, `src/generated_tests.rs`, `golden/health.json` and `golden/reserved_keys.json` are the same at 2bd4d1b and at 7a98ba2. The rebase changed none of them.
- Go side checked again at 9bdd029. There is no test file for `internal/health`, for the root `health.go` or for `internal/store/reserved_key.go`. `RefuseReservedKey` is called only from `internal/store/prepare_batch_event.go`. `RunReservedKeyContract` is used only by the two stores' `stream_ordering_test.go`. The only Go tests that assert a health string by its literal are `replica_job_test.go:225` (`"writes_refused"`) and `start_server_check_test.go:120` (`"state=degraded"`).
- `timeout 300 cargo test -p gotoes`: 176 unit tests, `public_api` 9, `public_api_health` 5 and `public_api_seq_ref` 6. All pass.

## Go assertions about the values or the rule itself

| Go test / assertion | Status | Rust test |
|---|---|---|
| `internal/testutil/reserved_key_contract.go` `RunReservedKeyContract`, case aggregate type `watermark`: `ErrorContains(err, "reserved")` | ported | `reserved_key::tests::given_namespace_system_and_a_reserved_aggregate_type_then_it_is_refused_naming_the_key` (same substring); the whole text in `given_each_reserved_key_then_the_error_text_is_gos_word_for_word` |
| same, case `watermark`: `ErrorContains(err, 'namespace "system", aggregate type "watermark"')` | ported | the same two tests; also `public_api_health::given_a_reserved_key_then_it_is_refused_with_a_standard_error_naming_the_key` (whole text) |
| same, case aggregate type `system`: both `ErrorContains` | ported | the same tests (the public API test also checks the `system` text word for word) |
| same: the key is refused for namespace `system` with `watermark` and with `system`, whatever the owner | ported | `given_every_pair_of_gos_values_when_checked_then_the_result_is_gos` (Go's result for 32 x 32 pairs from `golden/reserved_keys.json`), `given_gos_table_then_it_holds_the_values_the_tests_rely_on`. The golden file's contents match Go, but the committed generator does not build (see above) |
| same, run 3 times, once for each append path (`AddEvent`, `AddEventBatch`, `AppendEventFromSnapshot`), and `require.Empty(queryContractEventIDs(...))` (nothing written) | not applicable | how a store applies the rule on append belongs to the store slices; `MAPPING.md` row `store.RefuseReservedKey` (internal; the signature takes the two values until `EventParams` exists) |
| `memorystore/stream_ordering_test.go` `TestReservedKeyContract`, `postgresstore/stream_ordering_test.go` `TestReservedKeyContract` | not applicable | they run the contract above against a store; the store slices |
| `postgresstore/replica_job_test.go:225` `require.Contains(changesLogged()[0], "writes_refused")` | value ported; the log assertion is not applicable | the string: `health::tests::given_the_strings_as_go_writes_them_then_each_variant_has_that_string`, `given_each_condition_then_its_string_is_gos_and_parses_back_to_it`, `public_api_health::given_each_health_condition_then_its_string_is_gos_and_parses_back`. The log line: postgres store slice |
| `postgresstore/start_server_check_test.go:120` `require.Contains(logged, "state=degraded")` | value ported; the log assertion is not applicable | the string: `health::tests::given_the_strings_as_go_writes_them_then_each_variant_has_that_string`, `given_each_state_then_its_string_is_gos_and_parses_back_to_it`, `public_api_health::given_each_health_state_then_its_string_is_gos_and_parses_back`. The log line: postgres store slice |
| `postgresstore/start_server_check_test.go:121` `require.Contains(logged, string(tc.wantCondition))` | not applicable | it uses the constant, not a literal; the log line belongs to the store |
| the 3 state strings and 14 condition strings, in declaration order (Go source `internal/health/health.go`, no test) | ported | `health::tests` golden tests against `golden/health.json` (contents match Go; the generator does not build, see above) |

## Not applicable: later slices (how a store computes its health or applies the rule)

- `memorystore/health_test.go` and its `var _ gotoes.HealthReporter` assertion. `health.OK` is "not yet mapped" in `MAPPING.md`.
- `postgresstore/`: `health_callback_test.go`, `health_checkpoint_lag_internal_test.go`, `health_erasure_test.go`, `health_hole_internal_test.go`, `health_lifecycle_test.go`, `health_log_agreement_internal_test.go`, `health_missed_read_internal_test.go`, `health_not_streaming_internal_test.go`, `health_reader_conditions_test.go`, `health_reader_test.go`, `health_test_helpers_test.go`, `health_tracker_internal_test.go`, `at_least_sequence_internal_test.go`, `checkpoint_refusal_test.go`, `replica_job_at_least_test.go`, `replica_job_health_conditions_test.go`, `replica_job_test.go`, `start_endpoints_test.go`, `start_server_check_test.go`, `unreachable_recovery_test.go`, `unreachable_start_test.go`, `unreachable_starting_test.go`.
- `postgresstore/reserved_key_test.go` (three `TestWatermark_...` tests): they cover rows written by direct SQL under the reserved key; none of them calls the append rule.
- The order of `Health.Reasons` by the condition's string (`postgresstore/health_evaluate.go`): this belongs to the store. `MAPPING.md` records why `HealthCondition` has no `Ord`.

## Rust tests with no Go test behind them

These are unchanged since 2bd4d1b. Each one is supported by Go source or by a `MAPPING.md` row, and none contradicts Go.

- Parsing to `HealthState` / `HealthCondition`, the refusal of unknown and near-miss strings, and the `unknown health state "..."` / `unknown health condition "..."` texts (`health::tests::given_a_string_near_*`, `given_a_name_that_is_not_*`, `given_an_unknown_*`, `public_api_health::given_an_unknown_health_name_*`, and the parsing half of `generated_tests`). Covered by the `MAPPING.md` row "converting a string to `HealthState` or `HealthCondition`" (proposed).
- Width, fill, alignment and precision applied to a displayed state or condition. Go's types are strings, which `fmt` pads and truncates. Recorded in the `HealthState` and `HealthCondition` rows.
- Clone independence and equality by value of `Health` / `HealthReason`: Go's `Health.Clone` and the derive rows.
- `ReservedKeyError::namespace` / `aggregate_type`, equality, and `source()` returning none: the row for the error `RefuseReservedKey` returns.
- Exact-match acceptance of near misses, of the reserved values swapped, of empty values, and of generated single-character edits (`reserved_key::tests`, `generated_tests`): Go's exact comparison in `internal/store/reserved_key.go`.
