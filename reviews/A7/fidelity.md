Commit: 2bd4d1b37ddb1683859c3f8fa4a41595240c47a4
Verdict: pass

# Fidelity review of slice A7 (store health types, reserved-key rule)

Base f599af3dae74907e4470c46695df016bf6da28a6. Go reference: gotoes `main` at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514.

Nothing is missing or weakened.

This report replaces the one written for 61a8b96411b375075abcf85fadd036f170052cb2. Since then: f7eb791 added review reports only; 2bd4d1b changed the two `Display` impls to apply width, fill, alignment and precision as for a string, reworded the module comment of `reserved_key.rs`, added tests (including `crates/gotoes/src/generated_tests.rs`) and added six values to the reserved-key table. See "Changes since 61a8b96" below.

## What was checked

- Go has no test file for `internal/health`, for the root `health.go`, or for `internal/store/reserved_key.go`. The whole Go repository was searched (every `*.go` file) for the 3 state strings and the 14 condition strings as literals, for `string(...)` conversions of a state or condition, for `RefuseReservedKey`, and for "reserved".
- Golden files regenerated from the Go clone with the work tree's `golden/gen/main.go` (copied to `internal/zz_goldengen/`, run, removed; the clone is clean afterwards). All six files are byte for byte the work tree's: `events.json`, `filter_contract.json`, `health.json`, `query_options.json`, `reserved_keys.json`, `times.json`.
- `golden/health.json` is read from the source of `internal/health/health.go` and holds all 3 states and all 14 conditions in declaration order; the generator stops if the root `health.go` aliases a different set of names. `golden/reserved_keys.json` is the result of Go's `store.RefuseReservedKey` for all 32 x 32 pairs.
- `cargo test -p gotoes`: 123 unit tests and 14 `public_api` tests pass (16 in `health::tests`, 8 in `reserved_key::tests`, 4 in `generated_tests`, 6 added to `public_api.rs` by the slice).

## Go assertions about the values or the rule itself

| Go test / assertion | Status | Rust test |
|---|---|---|
| `internal/testutil/reserved_key_contract.go` `RunReservedKeyContract`, case aggregate type `watermark`: `ErrorContains(err, "reserved")` | ported | `reserved_key::tests::given_namespace_system_and_a_reserved_aggregate_type_then_it_is_refused_naming_the_key` (same substring), and the whole text in `given_each_reserved_key_then_the_error_text_is_gos_word_for_word` |
| same, case `watermark`: `ErrorContains(err, 'namespace "system", aggregate type "watermark"')` | ported | same two tests; also `public_api::given_a_reserved_key_then_it_is_refused_with_a_standard_error_naming_the_key` |
| same, case aggregate type `system`: both `ErrorContains` | ported | same tests |
| same: the key is refused for namespace `system` with `watermark` and with `system` (the rule, whatever the owner) | ported | `given_every_pair_of_gos_values_when_checked_then_the_result_is_gos` (Go's result for 1024 pairs, generated with owner `system`), `given_gos_table_then_it_holds_the_values_the_tests_rely_on` |
| same: x 3 append paths (`AddEvent`, `AddEventBatch`, `AppendEventFromSnapshot`), and `require.Empty(queryContractEventIDs(...))` (nothing written) | out of scope | how a store applies the rule on append: store slices |
| `memorystore/stream_ordering_test.go` `TestReservedKeyContract`, `postgresstore/stream_ordering_test.go` `TestReservedKeyContract` | out of scope | they run the contract above against a store; the rule's own assertions are ported as listed |
| `postgresstore/replica_job_test.go:225` `require.Contains(changesLogged()[0], "writes_refused")` (the literal string of `ConditionWritesRefused`) | value ported; test out of scope | the string: `health::tests::given_the_strings_as_go_writes_them_then_each_variant_has_that_string`, `given_each_condition_then_its_string_is_gos_and_parses_back_to_it`, `public_api::given_each_health_condition_then_its_string_is_gos_and_parses_back`. That the store logs it: postgres store slice |
| `postgresstore/start_server_check_test.go:120` `require.Contains(logged, "state=degraded")` (the literal string of `HealthDegraded`) | value ported; test out of scope | the string: `health::tests::given_the_strings_as_go_writes_them_then_each_variant_has_that_string`, `given_each_state_then_its_string_is_gos_and_parses_back_to_it`, `public_api::given_each_health_state_then_its_string_is_gos_and_parses_back`. The log line: postgres store slice |
| `postgresstore/start_server_check_test.go:121` `require.Contains(logged, string(tc.wantCondition))` | out of scope | uses the constant, not a literal; the log line is the store's |

No other Go test asserts a state or condition by its string: every other use compares against the constants. `"failed"` and `"closed"` literals elsewhere in Go tests (`workflows/outcome_test.go`, `workflows/sim_store_test.go`, `workflows/instance_settle_test.go`, `errors_test.go`, `internal/testutil/store_lifecycle_cases.go`, `postgresstore/health_log_agreement_internal_test.go`) are about workflow outcomes and error texts, not health.

## Out of scope (how a store computes its health or applies the rule): later slices

- `memorystore/health_test.go` (`TestHealth_ThenItIsOKWithNoReasonsBeforeStartWhileStartedAndAfterClose`, and the `var _ gotoes.HealthReporter` assertion). `health.OK` is "not yet mapped" in `MAPPING.md`, to be settled with the first store.
- `postgresstore/`: `health_callback_test.go`, `health_checkpoint_lag_internal_test.go`, `health_erasure_test.go`, `health_hole_internal_test.go`, `health_lifecycle_test.go`, `health_log_agreement_internal_test.go`, `health_missed_read_internal_test.go`, `health_not_streaming_internal_test.go`, `health_reader_conditions_test.go`, `health_reader_test.go`, `health_test_helpers_test.go`, `health_tracker_internal_test.go`, `at_least_sequence_internal_test.go`, `checkpoint_refusal_test.go`, `replica_job_at_least_test.go`, `replica_job_health_conditions_test.go`, `replica_job_test.go`, `start_endpoints_test.go`, `start_server_check_test.go`, `unreachable_recovery_test.go`, `unreachable_start_test.go`, `unreachable_starting_test.go`.
- `postgresstore/reserved_key_test.go` (three `TestWatermark_...` tests): rows written by direct SQL under the reserved key and how reads treat them; none calls or asserts the append rule.
- The ordering of `Health.Reasons` by the condition's string (`postgresstore/health_evaluate.go`, asserted in `health_tracker_internal_test.go`): the store's.

## Rust tests with no Go test behind them

Each is supported by Go source or by a `MAPPING.md` row; none asserts behaviour Go contradicts.

- Parsing a string to `HealthState` / `HealthCondition`, refusal of unknown and near-miss strings, and the texts `unknown health state "..."` / `unknown health condition "..."` (`health::tests::given_a_string_near_*`, `given_a_name_that_is_not_*`, `given_an_unknown_*`, `public_api::given_an_unknown_health_name_*`): not in Go, where a conversion accepts any string. Covered by the `MAPPING.md` row "converting a string to `HealthState` or `HealthCondition`", status proposed.
- Variant count and declaration order (`given_gos_states_...`, `given_gos_conditions_...`): supported by `internal/health/health.go` through `golden/health.json`.
- Clone independence and equality by value of `Health` / `HealthReason` (`given_a_reporter_...`, `given_two_healths_...`): `Health.Clone` in Go source (no Go test); equality is the `MAPPING.md` derive rows.
- `ReservedKeyError::namespace` / `aggregate_type`, equality, `source()` none: `MAPPING.md` row "the error `RefuseReservedKey` returns".
- Exact-match acceptance of near misses and of the reserved values swapped or empty (`reserved_key::tests::given_a_value_near_*`, `given_the_reserved_values_the_other_way_round_*`, `given_an_empty_value_*`): supported by Go source (`params.Namespace == reservedNamespace && reservedAggregateTypes[params.AggregateType]`) and, for the 32 golden values, by Go's own output.
- Generated strings (`generated_tests`, 4 tests): every single-character edit of each real name and reserved value, and strings from a fixed sequence. Parsing accepts exactly the 3 state and 14 condition strings; the reserved-key rule refuses exactly namespace `system` with `system` or `watermark`. The first is the "converting a string" row of `MAPPING.md` (proposed); the second is Go's exact comparison in `internal/store/reserved_key.go`.
- Width, fill, alignment and precision applied to a displayed state or condition (`health::tests::given_a_width_fill_alignment_or_precision_then_a_name_is_written_as_a_string_is`, and `assert_same_formatting` in the two golden string tests): Go's types are strings, to which `fmt` applies a width and precision (`%12s`, `%.3s`); recorded in the `HealthState` and `HealthCondition` rows of `MAPPING.md` (proposed). No Go test asserts either way.

## Changes since 61a8b96

- No ported Go assertion was removed or weakened. The four ported contract assertions (`reserved`, `namespace "system", aggregate type "<watermark|system>"`) and the word-for-word error text tests are unchanged; `public_api.rs` is unchanged; the literal state and condition strings in `health::tests` are unchanged.
- The only assertion removed is `format!("{state:>12}") == value` and its condition twin ("width is not applied"), which had no Go test or source behind it and which Go's formatting of a string type contradicts. It is replaced by the opposite assertion, held against the formatting of the plain string.
- `golden/reserved_keys.json`: six values added (`\tsystem`, `system\t`, `system\r`, `\twatermark`, `watermark\t`, `watermark\r`); the two errors and the two refused pairs are unchanged, so Go accepts every pair with a new value. Regenerated from Go and identical byte for byte.
- Added near misses with carriage returns, tabs and leading newlines, and the `d'été` error text cases: refusals under the proposed `FromStr` row, and exact-match acceptance under Go's source.
