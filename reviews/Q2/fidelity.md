Commit: 09f8049cea193b26ee1c5e96a693b2f72ea49291
Verdict: pass

Fidelity review of slice Q2, `git diff b68b223 09f8049`, against gotoesdev/gotoes at `d9c89c7`. Go has none of the slice's new behaviour (`GO-FINDINGS.md` 31). The review checks three things: that the Go tests for the behaviour the slice touches still have Rust equivalents that pass and name their Go test; that no ported test was loosened or removed; and that the new tests say they are new.

The whole suite was run in a scratch worktree at `09f8049`, with its own target directory and the PostgreSQL setup script: `cargo nextest run --workspace --all-targets`, 2999 tests run, 2999 passed. The worktree and its target directory were removed afterwards.

## Go tests for the behaviour the slice touches

Every `_test.go` file at `d9c89c7` was searched for `LatestN`, `latest_n`, `cursorBeforeLatestN`, `startBeforeLatestN` and `resolveStart`. Each Go test found is listed below, with its Rust test. None of these Rust test files is changed by the diff unless the table says so. Each still names its Go test, and each passes at `09f8049`.

| Go test | Status | Rust test |
|---|---|---|
| `postgresstore/store_extended_test.go` `TestStore_QueryEvents_Pagination` (historical `LatestN` 3 of 10 gives 3) | ported, unchanged | `gotoes-postgres` `database_tests/read_tests/extended_tests.rs:63` |
| `postgresstore/store_extended_test.go` `TestStore_ConcurrentOperations` (readers with `LatestN` 20 beside writers) | ported, unchanged | `extended_tests.rs:127` |
| `postgresstore/live_start_rule_test.go` `TestLiveStart_GivenAHeldSequenceBelowTheLatestRow_WhenALatestNStreamOpens_...` | ported, unchanged | `live_tests/start_rule_tests.rs:54` |
| `postgresstore/live_start_not_ready_test.go` (the `LatestN 1` cases) | ported, unchanged | `live_tests/not_ready_tests.rs:56`, `:93` |
| `postgresstore/from_now_reader_test.go` `TestLiveOpen_...` (the `LatestN 1` case) | ported, unchanged | `live_tests/not_ready_tests.rs:128` |
| `postgresstore/shared_reader_failure_test.go` `TestSharedReader_GivenALatestNStreamNotYetRead_...` | ported, unchanged | `live_tests/reports_tests.rs:201` |
| `memorystore/live_stream_test.go` `TestAppendsConcurrentWithLatestNStreamCreationDoNotDeadlock` | ported, unchanged | `gotoes-memorystore` `src/live/tests.rs:164` |
| `memorystore/live_stream_test.go` `TestFromLatestSchemaTypeLiveStreamRefusesOtherStartSelectorsAndDeliversTheTail` | ported, unchanged | `src/live/tests.rs:213` |
| `sse/handler_resume_test.go` `TestHandler_GivenAnyInitialStartSelector_...` (the `LatestN` case) | ported, unchanged | `gotoes-server` `routes/stream/request_tests.rs:31` |
| `sse/config_test.go` (the "FromNow and LatestN" case) | ported, unchanged | `gotoes-server` `src/table_tests.rs:437` |
| `internal/store/query_options_at_least_test.go` (the `LatestN` case) | ported, unchanged | `gotoes-protocol` `query/options_tests.rs`, `query/table_tests.rs`; `gotoes` `query_options/table_tests.rs:115` |
| `internal/eventclient/client_test.go` `TestClient_QueryEvents` | ported. Changed only so that the test server sends the start line first, which `PROTOCOL.md` section 6 (Q2) now requires. The assertions are unchanged. | `gotoes-client` `tests/client/query.rs:89` |
| `memorystore/store_test.go` `TestMemoryStore_BasicOperations`, `store_extended_test.go` `TestQueryEvents_MultipleFilters` (through the query route) | ported. `lines()` now also asserts that the start line comes first, then strips it; the line count goes from 3 to 4 for that line. No assertion is removed. | `gotoes-server` `routes/query_tests.rs` |
| the memory store's cursor (`cursorBeforeLatestN`) through the stream route | ported. The `id:` values are unchanged and the window assertions are added, so the test is stronger. | `routes/stream/start_tests.rs:136-165`, `routes/stream/authorised_tests.rs:221` |
| `postgresstore/routing_test.go` (the "historical, LatestN" case), `replica_job_at_least_test.go` `TestReplicaJob_..._ThenLatestNCountsBack...` | not applicable: replicas are phase G, `MAPPING.md:555` (`NewWithEndpoints`, "not yet mapped") and `MAPPING.md:753` | none; the slice does not touch them |
| `internal/eventserver/latest_sequence_error_test.go` | not applicable: Go's long-polling server, `GO-FINDINGS.md` 28 and `MAPPING.md:1192` | none; the slice does not touch it |

## Findings

1. **No ported Go test is missing or weakened.** Every changed test in the files the brief names (`resume.rs`, `query.rs`, `query_tests.rs`, `stream/start_tests.rs`) either still asserts what it asserted before or asserts more. The changes add the start line to scripted responses, or check the new window.

2. **Five `latest_n` resume tests were removed from `crates/gotoes-client/tests/client/resume.rs`.** They are `given_latest_n_when_cut_off_...`, `given_latest_n_and_a_smaller_limit_...`, `given_a_response_cut_off_before_any_event_...`, `given_latest_n_with_fewer_stored_...` and `given_latest_n_below_the_limit_...`. One more latest_n case was also removed from `given_a_cut_off_after_the_last_event_of_a_limit_...`. None of these was a Go port: the file says "no Go test is ported here". Each is now covered in `crates/gotoes-client/tests/client/resume_latest.rs`:
   - with `top_up_to_n`, the same inputs and the same expected requests (`:68`, `:216`, `:236`, `:168`);
   - by default, the fixed-end rule of the approved rows (`:50`, `:88`, `:145`, `:188`, `:198`).

   Nothing was lost.

3. **`given_a_limit_whose_response_ends_then_the_end_is_read_as_before` was renamed and now asserts the opposite of what it asserted before** (`crates/gotoes-client/tests/client/resume.rs:295-328`). It used to require that an error line after the limit's last event was yielded. It now requires that the stream ends without reading that line. This change has support: `PROTOCOL.md` section 6 (Q2) says "ends once it has received that many events, without reading further", `TIDY.md` "2026-12-18, slice Q2" item 6 records it, and the resume row in `MAPPING.md` approves it. It was not a Go port. Not a weakening.

4. **One parse case was removed from `crates/gotoes-client/src/stream/frame/tests.rs:68-79`.** The frame `id: 1\ndata: {}` used to be malformed and is now a start frame carrying data. Section 7 (Q2, `PROTOCOL.md:244`) allows a `data:` line on a start frame, and `given_a_start_frame_with_a_data_line_then_its_data_is_kept` (`:96`) covers it. The file ports no Go test.

5. **The old "historical stream is NotSupported" tests were replaced by tests of the new rule.** These are:
   - `crates/gotoes-client/tests/client/live_start.rs:210`;
   - `crates/gotoes-memorystore/src/live/reported_start_tests.rs:121`;
   - `crates/gotoes-testkit/src/contract/live_start.rs:154`;
   - the kit's fault cases in `fault_tests/live_start_tests.rs`;
   - `crates/gotoes-testkit/tests/forwarding_store.rs:27`.

   Each of these was marked "New" before the slice and is marked "New (slice Q2)" now. The snapshot's refusal is still tested (`reported_start_tests.rs:155`, `client/snapshot.rs:60`). This follows the approved `LiveStart` row.

6. **Rust tests that assert behaviour Go does not have.** Each has a source outside Go:
   - The PostgreSQL historical `LatestN` read ends at its window (`database_tests/read_tests/historical_start_tests.rs`). This departs from Go's `ordered_reader.go`. It is recorded in `TIDY.md` item 3 and approved in the PostgreSQL `LiveStart` row (rows review `reviews/Q2/rows.md`, finding 6). No Go test reads events appended above the latest n, so no ported test conflicts with it: `TestStore_ConcurrentOperations` asserts only that there is no error.
   - A historical `Now` read reports the highest sequence assigned: `TIDY.md` item 5 and the memory and PostgreSQL rows.
   - The client stops at the count: `TIDY.md` item 6 and `PROTOCOL.md:216`.

   Nothing found lacks a source.

7. **New tests say they are new, with three exceptions** (minor; not a fidelity failure). Each new test file and each changed test outside these three says "New" or "No Go test". The exceptions are unit-test files whose headers name neither a Go test nor that the tests are new:
   - `crates/gotoes-server/src/routes/window/tests.rs:1`
   - `crates/gotoes-client/src/stream/window/tests.rs:1`
   - `crates/gotoes-client/src/retry_strategy/tests.rs:1`

   Nobody can mistake them for ports, but they do not say they are new.

8. **A doc comment was split by an insertion** (minor; documentation only). In `crates/gotoes-server/src/routes/stream/start_tests.rs:26-29`, the new `id_and_window` doc comment was placed under `start_frame`'s doc comment. As a result `id_and_window` carries both comments, and `start_frame` (`:43`) carries none.
