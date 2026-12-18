Commit: 440909b35c1b6f64765cf9762d804c74091125b5
Verdict: pass

Second-round fidelity review of slice Q2, against gotoesdev/gotoes at `d9c89c7`. The first round, at `09f8049`, passed with two minor notes (findings 7 and 8). This round reads `git diff 09f8049 440909b`. The diff holds the fixes for the cold review, the fixes for notes 7 and 8, and tests for the adversary's survivors. The review checks three things: that no ported Go test was removed or weakened since round 1, that the new tests say they are new, and that the suite passes.

The whole suite was run in a scratch worktree at `440909b`, with its own target directory and the PostgreSQL setup script (`.config/nextest.toml`): `cargo nextest run --workspace --all-targets --no-tests=fail`, 3004 tests run, 3004 passed, exit 0. Round 1 ran 2999. The diff adds exactly five tests and removes none. The worktree and its target directory were removed afterwards.

## Go tests for the behaviour the slice touches

The table from round 1 still holds. None of the Rust files it lists as ports is changed by `git diff 09f8049 440909b`. Each still names its Go test, and each passes at `440909b`.

| Go test | Status | Rust test |
|---|---|---|
| `postgresstore/store_extended_test.go` `TestStore_QueryEvents_Pagination` (historical `LatestN` 3 of 10 gives 3) | ported, unchanged; passes with the new watermark-bounded `LatestN` start | `gotoes-postgres` `database_tests/read_tests/extended_tests.rs` |
| `postgresstore/store_extended_test.go` `TestStore_ConcurrentOperations` | ported, unchanged; passes | `extended_tests.rs` |
| `postgresstore/live_start_rule_test.go` `TestLiveStart_GivenAHeldSequenceBelowTheLatestRow_WhenALatestNStreamOpens_...` | ported, unchanged | `live_tests/start_rule_tests.rs` |
| `postgresstore/live_start_not_ready_test.go` (the `LatestN 1` cases) | ported, unchanged | `live_tests/not_ready_tests.rs` |
| `postgresstore/from_now_reader_test.go` `TestLiveOpen_...` (the `LatestN 1` case) | ported, unchanged | `live_tests/not_ready_tests.rs` |
| `postgresstore/shared_reader_failure_test.go` `TestSharedReader_GivenALatestNStreamNotYetRead_...` | ported, unchanged | `live_tests/reports_tests.rs` |
| `memorystore/live_stream_test.go` `TestAppendsConcurrentWithLatestNStreamCreationDoNotDeadlock`, `TestFromLatestSchemaTypeLiveStreamRefusesOtherStartSelectorsAndDeliversTheTail` | ported, unchanged | `gotoes-memorystore` `src/live/tests.rs` |
| `sse/handler_resume_test.go` (the `LatestN` case), `sse/config_test.go` (the "FromNow and LatestN" case) | ported, unchanged | `gotoes-server` `routes/stream/request_tests.rs`, `src/table_tests.rs` |
| `internal/store/query_options_at_least_test.go` (the `LatestN` case) | ported, unchanged | `gotoes-protocol` `query/options_tests.rs`, `query/table_tests.rs`; `gotoes` `query_options/table_tests.rs` |
| `internal/eventclient/client_test.go` `TestClient_QueryEvents` | ported, unchanged since round 1 | `gotoes-client` `tests/client/query.rs` |
| `memorystore/store_test.go` `TestMemoryStore_BasicOperations`, `store_extended_test.go` `TestQueryEvents_MultipleFilters` (through the query route) | ported, unchanged since round 1 | `gotoes-server` `routes/query_tests.rs` |
| the memory store's cursor (`cursorBeforeLatestN`) through the stream route | ported. In this round only two doc comments in the file moved (finding 3). | `routes/stream/start_tests.rs` |
| `postgresstore/routing_test.go` (the "historical, LatestN" case), `replica_job_at_least_test.go` | not applicable: replicas are phase G, `MAPPING.md` (`NewWithEndpoints`, "not yet mapped") | none |
| `internal/eventserver/latest_sequence_error_test.go` | not applicable: Go's long-polling server, `GO-FINDINGS.md` 28 and `MAPPING.md` | none |

## Findings

1. **No ported Go test is missing or weakened.** The diff changes these test files:
   - test-file headers only: `retry_strategy/tests.rs`, `stream/window/tests.rs`, `routes/window/tests.rs`;
   - doc comments moved: `stream/start_tests.rs`;
   - new tests added at the end of the file: `live_window.rs`, `resume_latest.rs`, `reported_start_tests.rs`, `historical_start_tests.rs`, `query_start_tests.rs`;
   - `fault_tests.rs` (finding 2) and the kit's `window.rs` (finding 4).

   No test is deleted, and no assertion is removed or loosened.

2. **`all_stores_runs_each_case` in `crates/gotoes-testkit/src/contract/fault_tests.rs:346-366` now names two window cases.** Under `Fault::StartAboveByOne` it names `Window/Historical/FewerThanN`, and under `Fault::StartAlwaysNone` it names `Window/Historical/MoreThanN`. These replace the live-start cases "from now on an empty store reports no start" and "after a sequence reports that sequence". This is not a weakening, for three reasons:
   - The test is the kit's own test, not a Go port. Its file header says "Not in Go: Go's suites have no tests of their own".
   - `assert_all_stores` (`all_stores.rs:51-56`) runs `window` before `assert_live_start`. The window cases now check `start_after` (finding 4), so each of these two faults is now caught first by a window case, and the test asserts the first failing case.
   - The two live-start cases still refuse the same faults directly, and those tests are unchanged: `fault_tests/live_start_tests.rs:10` (`from_now_on_an_empty_store_refuses_a_start_reported`), `:12`, `:13` (`after_a_sequence_refuses_no_start`), `:14` and `:17`. The `Fault::StartNeverRefused` row still names the live-start case "a store not started gives its refusal", so the test still shows that the suite reaches `assert_live_start`.

3. **Notes 7 and 8 from round 1 are fixed.**
   - Note 7: the three unit-test headers now say "New in slice Q2" and give the reason: `crates/gotoes-server/src/routes/window/tests.rs:1-2`, `crates/gotoes-client/src/stream/window/tests.rs:1-2` and `crates/gotoes-client/src/retry_strategy/tests.rs:1-2`.
   - Note 8: in `crates/gotoes-server/src/routes/stream/start_tests.rs:26-43`, each doc comment is now on its own function.

4. **The kit's window cases are stronger** (`crates/gotoes-testkit/src/contract/window.rs:96-116`, `reported_window`). Every window case now also requires two things: `start_after` is reported within `DEADLINE`, and it equals the sequence before the window's first event (none for an empty window). No earlier assertion is removed. Go has no window, and the file header says each case is new.

5. **The new tests say they are new.** Five tests were added:
   - `live_window.rs` `given_latest_n_and_a_limit_then_a_window_above_the_limit_is_a_malformed_response`
   - `resume_latest.rs` `given_filters_when_cut_off_then_the_default_resume_sends_them_again`
   - `reported_start_tests.rs` `given_a_stream_ended_at_its_limit_then_it_still_reports_its_start_and_window`
   - `historical_start_tests.rs` `given_an_append_held_below_the_newest_then_the_window_waits_for_it_and_holds_what_is_delivered`
   - `query_start_tests.rs` `given_a_start_with_no_sequence_then_the_start_line_has_no_after_whatever_the_store_reports`

   Each sits in a file whose header says that no Go test is ported and that each case is new. The `reported_start_tests.rs` test also carries its own "New (slice Q2)" comment, as that file's header asks.

6. **Rust behaviour Go does not have now has a recorded source.**
   - A historical PostgreSQL `LatestN` read now selects its latest N at or below its contiguous watermark, after it has advanced that watermark. This departs from Go further than round 1's finding 6. It is recorded in `TIDY.md` "2026-12-18, slice Q2" item 3, which was extended in this diff and cites `reviews/Q2/cold.md` finding 1. It is to go to `GO-FINDINGS.md` beside 31, and it sits under the approved PostgreSQL `LiveStart` row. No Go test conflicts with it: `TestStore_QueryEvents_Pagination` has no held append, and it still gets 3 of 10.
   - A live stream that ends at its limit keeps its start (`store_stream.rs:186-190`). This follows decision 77's `LiveStart` and matches the memory store.
   - A start by time, interval or schema type writes `after` null on the query route. This is the existing rule of `PROTOCOL.md` section 6, now tested.

   Nothing found lacks a source.
