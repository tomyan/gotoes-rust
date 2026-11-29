Commit: 2751c7c14b384f010fd549a2f1a27640a3f9ff8d
Verdict: pass

# Fidelity review of slice A7 (store health types, reserved-key rule)

Base 026bc3dc8288f02ad45aa77e5716a7cda66da42c (slice A6's reviewed head). Go reference: gotoes `main` at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (`golden/SOURCE`).

Nothing is missing or weakened. The golden files regenerate from Go.

This report replaces the one for 016e6c247a23e16ac122ed843daabd23e8c51548, which passed.

## Changes since 016e6c2

- 2751c7c changes `crates/gotoes/src/generated_tests.rs` only. `git diff 016e6c2 2751c7c` touches nothing else outside `reviews/`. Library code, `golden/`, `golden/gen/main.go` and `scripts/` are unchanged. 99336b4 (HEAD of the work tree) adds review reports only.
- The change adds one test and one helper, plus an import and one sentence in the module comment. No existing assertion is changed or removed.
- The new test is `given_any_character_in_an_unknown_name_then_the_refusal_quotes_it_as_debug_does`.
  - It takes every Unicode scalar value (1,112,064), both alone and after the letter `a`.
  - For each string it checks that `UnknownHealthState` displays as `unknown health state {name:?}` and `UnknownHealthCondition` as `unknown health condition {name:?}`.
  - It also checks how many strings it tried.
  - The text it checks is the one the `MAPPING.md` row "converting a string to `HealthState` or `HealthCondition`" (proposed) states. Go has no such refusal, so no Go test is involved.
- At 2751c7c, `timeout 300 cargo test -p gotoes` passes: 178 unit tests, plus 9, 5 and 6 integration tests. The unit tests take 2.56 s in total, within the 30-second limit.
- Because the generator and the golden files are unchanged since 5e0a367, the regeneration result below still holds.

## Changes from 5e0a367 to 016e6c2

- 016e6c2 changes `crates/gotoes/src/generated_tests.rs` only. `git diff 5e0a367 016e6c2` touches nothing else outside `reviews/`. Library code, `golden/`, `golden/gen/main.go` and `scripts/` are unchanged. dd09226 (HEAD of the work tree) adds review reports only.
- The generator's alphabet gains seven characters outside ASCII that do not print: U+FEFF, U+00A0, U+00AD, U+200B, U+2028, U+0085 and U+0301. Every refused generated string is then checked by `assert_refused` (the name, and the text with `Debug` quoting), so each of these is now checked too. This adds cases and takes none away.
- The sample checks in `given_the_generator_then_it_makes_many_distinct_strings_and_the_same_ones_each_run` become one list, and none is lost.
  - The eight earlier samples are all still in the list: `ok`, `closed`, `failed\r`, `\tok`, `hole.open`, `"ok`, `o\u{1b}k`, `closed\u{7f}`.
  - Two new samples are added: `\u{feff}ok` and `ok\u{a0}`.
  - The earlier check that the empty string is generated is now the sample `""` in `distinct`. `distinct` is built from `first`, so this check is equivalent.
  - The run-to-run equality check and the `> 20_000` distinct-strings bound are unchanged.
- At 016e6c2, `timeout 300 cargo test -p gotoes` passed: 177 unit tests, plus 9, 5 and 6 integration tests.

## Earlier history

The 5e0a367 report replaced the one for 7a98ba20890e7d6431a915b61a7e5f11a955841c. That review failed because `golden/gen/main.go` held two unresolved merge conflicts from the rebase onto A6, so it did not compile.

### Changes from 7a98ba2 to 5e0a367

- 9ace86c changes `golden/gen/main.go` only. It removes the conflict markers, keeps both sides (A6's `seq_ref.json` cases and A7's `health.json` and `reserved_keys.json` cases), and puts back the closing brace of `seqRefPatchCases` that the conflict had split. This is the same resolution the previous review made in a scratch clone.
- 5e0a367 changes tests only (`src/generated_tests.rs`, `src/health/tests.rs`) and adds no assertion without support.
  - The generated-string alphabet gains NUL-adjacent control characters (ESC and DEL).
  - A refused generated string is now also checked for the full error text, `unknown health <state|condition> {text:?}`. Before, only `error.name` was checked.
  - `assert_same_formatting` gains a width with no alignment and a width with a precision.
  - There is a new test, `given_a_width_alone_or_with_a_precision_then_a_name_is_written_as_a_string_is`.
- Library code is unchanged between 7a98ba2 and 5e0a367. The diff touches only the two test files and the generator. c792b21 (HEAD of the work tree) adds review reports only.

## What was checked

- **Generator.** No conflict markers are left anywhere in the work tree (outside `target/` and `.git/`).
- **Golden files.** I ran `scripts/gen-golden`, with a timeout, from a copy of the tree at 5e0a367 against a clean clone of gotoes at 9bdd029 (origin `https://github.com/gotoesdev/gotoes`; 9bdd029 is an ancestor of `origin/main`).
  - It builds, runs and exits 0.
  - Afterwards `git status` in the copy is clean. All seven golden files are unchanged: `events.json`, `filter_contract.json`, `health.json`, `query_options.json`, `reserved_keys.json`, `seq_ref.json`, `times.json`. So is `golden/SOURCE`.
  - The Go clone was clean afterwards, and both scratch copies were then deleted.
- **Tests.** At 5e0a367 and again at 016e6c2, `timeout 300 cargo test -p gotoes` passes: 177 unit tests, plus 9, 5 and 6 integration tests in `public_api`, `public_api_health` and `public_api_seq_ref`.
- **Earlier changes.** 7a98ba2 (the split of `tests/public_api.rs` into three files) moves tests unchanged. This was checked in the previous review and has not been touched since.
- **Go side.** There is no test file for `internal/health`, for the root `health.go` or for `internal/store/reserved_key.go`. `RunReservedKeyContract` is used only by the two stores' `stream_ordering_test.go`. The only Go tests that assert a health string by its literal are `postgresstore/replica_job_test.go:225` (`"writes_refused"`) and `postgresstore/start_server_check_test.go:120` (`"state=degraded"`).

## Go assertions about the values or the rule itself

| Go test / assertion | Status | Rust test |
|---|---|---|
| `internal/testutil/reserved_key_contract.go` `RunReservedKeyContract`, case aggregate type `watermark`: `ErrorContains(err, "reserved")` | ported | `reserved_key::tests::given_namespace_system_and_a_reserved_aggregate_type_then_it_is_refused_naming_the_key` (same substring); the whole text in `given_each_reserved_key_then_the_error_text_is_gos_word_for_word` |
| same, case `watermark`: `ErrorContains(err, 'namespace "system", aggregate type "watermark"')` | ported | the same two tests; also `public_api_health::given_a_reserved_key_then_it_is_refused_with_a_standard_error_naming_the_key` (whole text) |
| same, case aggregate type `system`: both `ErrorContains` | ported | the same tests (the public API test also checks the `system` text word for word) |
| same: the key is refused for namespace `system` with `watermark` and with `system`, whatever the owner | ported | `reserved_key::tests::given_every_pair_of_gos_values_when_checked_then_the_result_is_gos` (Go's result for 32 x 32 pairs, `golden/reserved_keys.json`, regenerated from Go), `given_gos_table_then_it_holds_the_values_the_tests_rely_on` |
| same, run 3 times, once for each append path (`AddEvent`, `AddEventBatch`, `AppendEventFromSnapshot`), and `require.Empty(queryContractEventIDs(...))` (nothing written) | not applicable | how a store applies the rule on append belongs to the store slices; `MAPPING.md` row `store.RefuseReservedKey` (internal in Go; the signature takes the two values until `EventParams` exists) |
| `memorystore/stream_ordering_test.go` `TestReservedKeyContract`, `postgresstore/stream_ordering_test.go` `TestReservedKeyContract` | not applicable | they run the contract above against a store; the store slices |
| `postgresstore/replica_job_test.go:225` `require.Contains(changesLogged()[0], "writes_refused")` | value ported; the log assertion is not applicable | the string: `health::tests::given_the_strings_as_go_writes_them_then_each_variant_has_that_string`, `given_each_condition_then_its_string_is_gos_and_parses_back_to_it`, `public_api_health::given_each_health_condition_then_its_string_is_gos_and_parses_back`. The log line: postgres store slice |
| `postgresstore/start_server_check_test.go:120` `require.Contains(logged, "state=degraded")` | value ported; the log assertion is not applicable | the string: `health::tests::given_the_strings_as_go_writes_them_then_each_variant_has_that_string`, `given_each_state_then_its_string_is_gos_and_parses_back_to_it`, `public_api_health::given_each_health_state_then_its_string_is_gos_and_parses_back`. The log line: postgres store slice |
| `postgresstore/start_server_check_test.go:121` `require.Contains(logged, string(tc.wantCondition))` | not applicable | it uses the constant, not a literal; the log line belongs to the store |
| the 3 state strings and 14 condition strings, in declaration order (Go source `internal/health/health.go`, no test) | ported | the `health::tests` golden tests against `golden/health.json` (regenerated from Go) |

## Not applicable: later slices (how a store computes its health or applies the rule)

- `memorystore/health_test.go` and its `var _ gotoes.HealthReporter` assertion. `health.OK` is "not yet mapped" in `MAPPING.md`.
- `postgresstore/`: `health_callback_test.go`, `health_checkpoint_lag_internal_test.go`, `health_erasure_test.go`, `health_hole_internal_test.go`, `health_lifecycle_test.go`, `health_log_agreement_internal_test.go`, `health_missed_read_internal_test.go`, `health_not_streaming_internal_test.go`, `health_reader_conditions_test.go`, `health_reader_test.go`, `health_test_helpers_test.go`, `health_tracker_internal_test.go`, `at_least_sequence_internal_test.go`, `checkpoint_refusal_test.go`, `replica_job_at_least_test.go`, `replica_job_health_conditions_test.go`, `replica_job_test.go`, `start_endpoints_test.go`, `start_server_check_test.go`, `unreachable_recovery_test.go`, `unreachable_start_test.go`, `unreachable_starting_test.go`.
- `postgresstore/reserved_key_test.go` (three `TestWatermark_...` tests): they cover rows written by direct SQL under the reserved key; none of them calls the append rule.
- The order of `Health.Reasons` by the condition's string (`postgresstore/health_evaluate.go`): this belongs to the store. `MAPPING.md` records why `HealthCondition` has no `Ord`.

## Rust tests with no Go test behind them

Each one is supported by Go source or by a `MAPPING.md` row, and none contradicts Go.

- **Parsing.** Parsing to `HealthState` / `HealthCondition` and the refusal of unknown and near-miss strings. The texts `unknown health state "..."` / `unknown health condition "..."` quote the string as Rust's `Debug` does, including the control characters added in 5e0a367 and the characters outside ASCII that do not print added in 016e6c2. Since 2751c7c, both refusal texts are also compared with `Debug` for every Unicode scalar value, alone and after a letter.
  - Tests: `health::tests::given_a_string_near_*`, `given_a_name_that_is_not_*`, `given_an_unknown_*`, `public_api_health::given_an_unknown_health_name_*`, and the parsing tests in `generated_tests`.
  - Support: the `MAPPING.md` row "converting a string to `HealthState` or `HealthCondition`" (proposed), which states the error text and its `Debug` quoting.
- **Formatting.** Width, fill, alignment and precision applied to a displayed state or condition, including the width alone and the width with a precision added in 5e0a367. Go's types are strings, which `fmt` pads and truncates (`%12s`, `%10.3s`), with padding on the left by default for a string. Recorded in the `HealthState` and `HealthCondition` rows.
- **Clone and equality.** Clone independence and equality by value of `Health` / `HealthReason`: Go's `Health.Clone` and the derive rows.
- **Error accessors.** `ReservedKeyError::namespace` / `aggregate_type`, equality, and `source()` returning none: the row for the error `RefuseReservedKey` returns.
- **Exact match.** Acceptance of near misses, of the reserved values swapped, of empty values, and of generated single-character edits (`reserved_key::tests`, `generated_tests`): Go's exact comparison in `internal/store/reserved_key.go`.
