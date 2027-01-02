Commit: 8474765eb9096f8918586d8fac8427702b09bc78
Verdict: pass

# Fidelity review, slice SQ4

Base c466c387 (origin/main). Go reference `/home/user/gotoes` at 8fb72a140c0208210129ad3ceffb2b3e501fd09d. Reviewed in a scratch worktree with its own target directory. Run at the reviewed commit, with timeouts:

- `gotoes-sqlite --test served`: 13 passed.
- `gotoes-sqlite --lib` health and erasure_overdue tests: 17 passed, including `served_tests`.
- `gotoes-protocol` start tests: all passed.
- `gotoes-postgres --lib erasure_overdue`: the 6 unit tests passed. The 2 database tests in the same filter fail here because `GOTOES_TEST_PGPORT` is unset (no PostgreSQL in the session). The slice does not touch them.

I ran Go's RFC 3339 cases with go1.27.5 (`time.Date(...).Format(time.RFC3339)`). All eleven new cases and the existing `-00:30` case give exactly the text the Rust test expects.

## Go tests and their status

| Go test (file:line) | Status | Rust test |
|---|---|---|
| `TestAddEvent` (internal/testutil/eventstore_test.go:22), under `RunWithAllStores` client-server | ported | `gotoes-sqlite` tests/served/suites.rs `given_the_tests_of_every_store_then_the_served_store_keeps_them` (`assert_all_stores`) |
| `TestIdempotency` (eventstore_test.go:59) | ported | same |
| `TestQueryEvents` (eventstore_test.go:94) | ported | same |
| `TestQueryWithFilters` (eventstore_test.go:141) | ported | same |
| `TestWaitForSequence` (eventstore_test.go:201) | ported | same |
| `TestStreaming` (eventstore_test.go:232) | ported | same |
| `TestExample_NewStyle` (internal/testutil/example_migration_test.go:47) | ported | same |
| `TestExample_OldStyle`, `TestExample_Specific` (example_migration_test.go:22, :73) | not applicable to this slice | Go runs them on named memory factories only, not on every store. Their port predates this slice. |
| `MemoryClientServerFactory` / `PostgresClientServerFactory` (internal/testutil/harness.go:38, :79) | ported | tests/served/factory.rs `Served`: a client of a server on loopback over a new SQLite file per case, started as Go's factories start their stores |
| `RunStartPositionContract` (start_position_contract.go:38) | ported | suites.rs `given_the_start_position_contract_then_the_served_store_keeps_it`. `NOW_START = AfterNewest`, as in the direct SQLite factory (tests/contracts.rs) and memorystore/start_position_test.go:11 |
| `RunTimeErasureContract` (time_erasure_contract.go:14) | ported | `given_the_time_erasure_contract_then_the_served_store_keeps_it` |
| `RunFromLatestSchemaTypeContract` (from_latest_schema_type_contract.go:41) | ported | `given_the_latest_schema_type_contract_then_the_served_store_keeps_it` |
| `RunReservedKeyContract` (reserved_key_contract.go:35) | ported | `given_the_reserved_key_contract_then_the_served_store_keeps_it` |
| `RunSeqRefEncodingContract` (seq_ref_encoding_contract.go:160) | ported | `given_the_seq_ref_encoding_contract_then_the_served_store_keeps_it` |
| `RunSnapshotAppendContract` (snapshot_append_contract.go:22) | ported | `given_the_snapshot_append_contract_then_the_served_store_keeps_it` |
| `RunStoreLifecycleContract` (store_lifecycle_contract.go:35) | ported, same shortfall as on memory and PostgreSQL | `given_the_store_lifecycle_contract_then_the_served_store_fails_only_where_the_wire_has_no_stream_closed`. Its `#[should_panic(expected = ...)]` text is word for word the same as in gotoes-client tests/contracts/lifecycle.rs and gotoes-postgres served_kit_tests.rs (TIDY.md "2026-12-07, slice B5" item 1). The direct SQLite run (tests/contracts.rs) passes the whole suite. |
| `RunBehindConsumerContract` (behind_consumer_contract.go:47) | ported | `given_the_behind_consumer_contract_then_the_served_store_keeps_it`. `buffer` is left at its default (`Unbuffered`), as in the direct SQLite factory. |
| `RunStreamOrderingContract` (stream_ordering_contract.go:48) | ported (the cases that need no append held in flight, as on every other factory) | `given_the_stream_ordering_contract_then_the_served_store_keeps_it` |
| `RunStreamLifecycleContract`, `RunPayloadDecodeContract`, `RunPayloadIsolationContract`, `RunExternalRegistryContract`, filter contract (memorystore/*_test.go) | not applicable to the served run | Go runs these on its stores only, never through a server. The PostgreSQL and memory served runs leave them out too. |
| `TestHealth_GivenErasureRefusedForWantOfDelete_ThenWritesRefusedAtTheFirstRunAndErasureOverdueAtTheSecond_UntilARunSucceeds` (postgresstore/health_erasure_test.go:55), through the server | ported; the route is new and the test says so | gotoes-sqlite src/health/tests/served_tests.rs `given_erasure_overdue_on_a_file_then_the_health_route_serves_it_until_a_run_succeeds`. The served body equals `HealthResponse::from(&store.health())` in full, including the detail. The state is `degraded` with condition `erasure_overdue`, and `ok` with no reasons once a run succeeds. Go has no health route; the module comment says so. The direct store tests of this Go test and of :71 (`given_erasure_overdue_when_a_failed_run_finds_nothing_due_then_it_clears_at_that_run`) predate this slice and are unchanged. |
| `TestDefaultOnReaderError_GivenAFailedErasureRun_...` (postgresstore/reader_error_test.go:140 table) and `erasureOverdue` (erase_expired.go:80) on SQLite | unchanged by this slice, still ported | gotoes-sqlite src/health/tests.rs (e.g. `given_events_due_and_not_when_the_age_is_measured_then_it_is_the_oldest_s_or_zero`), gotoes-postgres src/erasure_overdue/tests.rs |
| `time.Format(time.RFC3339)` as used by `describeErasureOverdue` (postgresstore/health_details.go:39) and endpoint.go:83 | ported; Go's behaviour checked | src/erasure_overdue/tests.rs `given_times_then_they_are_written_in_go_s_rfc3339_layout` (unchanged) and the new `given_a_year_below_zero_or_an_offset_of_seconds_then_they_are_written_as_go_writes_them`. All 11 cases match go1.27.5 output: -0001, -0999, -9999, 0000, offsets -30/-59/+30 s as `+00:00`, -90 s as `-00:01`, -3629 s as `-01:00`, +3690 s as `+01:01`, and year -1 with -30 s. Go has no test of this text; the Rust test names Go's `appendFormat` as its source. The test runs in both crates, because gotoes-sqlite compiles the file by `#[path]`. |
| Start line and start frame data (decision 110) | no Go test (GO-FINDINGS.md 31) | Nothing to port. Each new module comment says "No Go test". The client and server integration tests under `tests/` are byte-for-byte unchanged (`git diff --stat` is empty). |

No Go test is missing or weakened.

## Findings

None of the following is a missing or weakened port of a Go test, so none of them changes the verdict. I report them so that the lead and the other reviewers can act on them.

1. **Provenance comments that are not true.** gotoes-protocol src/start/read/tests.rs marks five tests "Moved from the client's `stream/window/tests.rs` (slices Q2 and R1)". At c466c387 that file held only `given_json_numbers_then_only_section_2_integers_are_read` and `given_a_limit_and_latest_n_then_the_count_is_checked_against_the_smaller`. None of the window-problem texts these tests assert appears in any test at the base: `git grep` at c466c387 finds them only in `src/stream/window.rs`, plus some fragments in `tests/client/query_start_line.rs`, which still exists. So these tests are new, not moved. The module comment rightly says "No Go test", so no Go provenance is claimed falsely. The comment on the client's `stream/window/tests.rs` says "the window's own checks moved" and overstates in the same way. The "Moved from the server's `window_json` tests" comments in src/start/tests.rs are accurate: same inputs, same expected text, now wrapped in `{"window":...}`.

2. **A Rust-only case lost in the move (no Go test).** The old client test `given_json_numbers_then_only_section_2_integers_are_read` refused `"-0"` and `null` and read `"7"`/`"0"`. The protocol tests refuse `null` only for `seq`, and refuse `"-0"` nowhere. TIDY.md "2027-01-02, slice SQ4" item 6 says the read tests refuse a fraction, an exponent, a sign and a string for each of `after`, `count` and `seq`. In fact `count` has no exponent or string case, and `seq` has no fraction or exponent case. All three go through the one `integer` function, so this behaviour is still covered through `after`. The `-0` input is the only one now untested.

3. **The SQLite served shutdown test checks less than the PostgreSQL test it mirrors (no Go test).** gotoes-postgres `served_shutdown_tests.rs` also checks that an append held in progress completes before the serve future returns ("waits"). gotoes-sqlite tests/served/shutdown.rs has no append in flight at the shutdown. MAPPING.md Area S's test row says these tests cover "the shutdown's end of streams and waits". TIDY.md item 3 explains only the restart on one file, not the missing held append. On SQLite, an append can be held by another connection holding the write lock, as `health/tests.rs`'s `nothing_due_and_locked` does. Go has no shutdown (TIDY.md "2026-12-14, slice H4"), so this is for the adversary and cold reviews, not a fidelity failure.

4. **New behaviour is labelled as new.** served/start.rs, served/shutdown.rs, served_tests.rs, gotoes-dev-server tests/sqlite_file.rs and src/store/tests.rs, and the protocol start tests each say "No Go test" or "New". The new server test `given_an_end_created_before_year_0_then_it_is_written_from_year_0` (gotoes-server src/routes/window/tests.rs) has no comment of its own. It relies on the module comment, "New in slice Q2: Go has no window", which is enough.

No Rust test asserts behaviour that no Go test or Go source supports. The RFC 3339 edge cases were checked against Go. The served health route, the dev-server variable and the start types are founder decisions 105, 110 and 115, and their tests say so.
