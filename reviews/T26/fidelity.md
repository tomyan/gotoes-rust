Commit: 67764248c5d6522a2ffdac0705d717294dc38614
Verdict: pass

# Fidelity review, slice T26, round 2

Base 0de3613e (origin/main, merged into the slice). Go reference
gotoesdev/gotoes at 8fb72a1. Reviewed with `git diff 0de3613e 67764248`
for the whole slice and `git diff 07bcfe8e 67764248` for the changes since
round 1. I did not build or run tests in this round. The deep gate log at
67764248 (`/tmp/claude-0/s/998460182045/scratchpad/deep-67764248.log`)
shows 3559 tests run and 3559 passed, the workers stage with every check
passed, the mutation gate with 17 mutants (10 caught, 7 unviable), and
"deep gate passed".

## Changes since round 1 (07bcfe8e to 67764248)

| Commit | Change | Status |
|---|---|---|
| 0306b4f | `store/tests.rs`: adds `given_nanoseconds_outside_a_second_then_it_is_a_storage_error_naming_the_time`, which requires the exact error `the earliest expiry is not a time: the time 1800000000.{nanos} at 0 is out of range` for -1 and 1,000,000,000. | added; closes round 1's note 2 |
| 0306b4f | `store/run_tests.rs`: adds `given_the_fired_alarm_gone_when_run_then_the_next_alarm_is_set_after_reading_it_again`, `given_a_refused_alarm_when_run_then_the_refusal_is_returned_and_the_due_quote_is_erased` and `given_a_failed_run_and_a_refused_retry_then_the_runs_error_is_returned`. The fake `AlarmSet` gains a `refusing` flag, false by default, so the existing tests that use it behave as before. Each new test compares the exact `Result` and the alarm's state. The header now also names V3 to V5 of `reviews/T26/adversary.md`. | added; no existing line of assertion changed |
| cb8e580 | `scripts/workers-check.mjs`: the version check waits for `close` (the whole output read) in place of `exit`; `calls` now fails hard when any stage of `STAGES` has no calls listed, where before it failed only when `check` had none. `.cargo/mutants.toml` and `FACTORY.md`: comment and prose only. | runner strengthened; no call lost |
| 6776424 | `TIDY.md`: entry 2 names the new test; entry 4 records round 1's reviews and their fixes. | records only |

No test file lost a line of assertion between 07bcfe8e and 67764248: the
only removed lines in `crates/` are the old header line of
`run_tests.rs` and the old doc comment of `AlarmSet`.

## Test inventory, base against head

I compared the names of the `#[test]` and `#[tokio::test]` functions under
`crates/` and `tests/` at the base, at round 1 and at the head: 3153,
3161 and 3165. No test was removed or renamed. The 12 added tests are the 8
listed for round 1 below and the 4 from 0306b4f above.

## Round 1's findings, kept where they still hold

The rest of this report is round 1's, at 07bcfe8e. The files it covers did
not change after 07bcfe8e except `store/run_tests.rs`, `store/tests.rs` and
`scripts/workers-check.mjs`, described above, so its tables still hold at
67764248. Its note 2 is now closed (see "Rust tests and behaviour with no
Go support" at the end).


## Round 1 report (07bcfe8e)

Base 0de3613e (origin/main, merged into the slice). Go reference
gotoesdev/gotoes at 8fb72a1. Reviewed with `git diff 0de3613e 07bcfe8e`.
Tests were built and run in a scratch worktree at 07bcfe8e with its own
target directory (`CARGO_BUILD_JOBS=4`, every run under `timeout`). The
worktree and target directory were removed afterwards.

- `gotoes-sqlite`, `gotoes-durableobject` and `gotoes-testkit`, all targets: 708 run, 708 passed.
- `gotoes-postgres`, all targets, with the throwaway cluster from `scripts/test-postgres`: 992 run, 992 passed (this includes the new L6 listener test).
- The workers stage (wrangler and workerd) was not run in this review.

### Test inventory, base against head

I compared the names of the `#[test]` and `#[tokio::test]` functions under
`crates/` at the base and at the head: 3153 at the base, 3161 at the head.
No test was removed or renamed. The 8 added tests are:

- `given_a_due_quote_and_a_later_one_when_run_then_the_next_alarm_is_the_later_ones` (store/run_tests.rs)
- `given_only_a_due_quote_when_run_then_no_next_alarm_is_returned_or_set` (store/run_tests.rs)
- `given_a_refused_delete_when_run_then_it_fails_nothing_is_erased_and_the_alarm_is_retried` (store/run_tests.rs)
- `given_the_fired_alarm_gone_and_a_refused_read_when_run_then_the_alarm_is_retried` (store/run_tests.rs)
- `given_every_statement_then_each_names_tables_only_with_the_gotoes_prefix` (table_names_tests.rs)
- `given_a_table_without_the_prefix_then_it_is_found` (table_names_tests.rs)
- `given_a_future_that_wakes_itself_and_is_ready_then_its_output_is_returned` (gotoes-testkit helpers/tests.rs)
- `given_a_reconnect_whose_handshake_took_5_s_when_it_is_lost_4_s_later_then_the_next_reconnect_comes_6_s_later` (gotoes-postgres listener_reconnect_tests.rs)

### Moved and changed test files, checked line by line

| File | Change | Status |
|---|---|---|
| `gotoes-sqlite/src/common/sql/row_tests.rs` -> `src/row_tests.rs` | Only the `use` paths changed (`super::` became `crate::common::sql::`). 6 tests before and after. Compiled only in `gotoes-sqlite`, before (by `#[path]`) and after. | unchanged; no assertion lost |
| `gotoes-sqlite/src/common/sql/select_tests.rs` -> `src/select_tests.rs` | Only the `use` paths changed. 18 tests before and after. Compiled only in `gotoes-sqlite`, before and after. | unchanged; no assertion lost |
| `gotoes-sqlite/src/common/append/tests.rs` | The local `quote` became `common::fixture_tests::quote`. The only difference is the data: `{}` became `{"price":"12.50"}`. No test in the file reads the data. | unchanged assertions |
| `gotoes-durableobject/src/stream/tests.rs` | The local `quote` became the shared fixture, which is the same function with the same data. The local `now` became `gotoes_testkit::ready_now`, which also polls once with a no-op waker and panics when the future is pending. Every assertion is the same. | unchanged assertions |
| `gotoes-sqlite/src/common/fixture_tests.rs` | New file: the single `quote` fixture. | n/a (fixture) |
| `gotoes-testkit/src/helpers/tests.rs` | One test added (V11b). | added |
| `gotoes-postgres/src/database_tests/proxy_tests.rs` | Adds `hold_replies` and `release_replies`. When replies are not held, the relay's `wait_for` returns at once, so freeze, forward, drop and refuse work as before. The Go fixtures `freezingProxy` and `startingUpServer` are referenced as many times as at the base. | fixture extended; all 992 postgres tests pass |
| `gotoes-postgres/.../listener_reconnect_tests.rs` | One test added (L6). No Go test, as its comment says. | added |
| `tests/worker/src/checks.rs` and `scripts/workers-check.mjs` | The runner's two hard-coded lists are replaced by the Worker's `list`. I checked every call in the old lists against the new table: the 19 checks with the same bindings (seed on FORK; cap and integers on NEAR_CAP) in the same order; `alarm-arm` on `alarm-fire` and on `alarm-fire-keep` with the query `?keep`; `alarm-record` on both objects with no query; `reopen-write` on FORK/reopen; `reopen-read` with `?saved=122` after the restart. `alarm-refused` is added. If the list is missing or malformed, the runner fails hard. | no call lost |
| `tests/worker/src/checks/faults.rs` | `retry` used to check `Err(Error::Storage { .. })`. It now requires the exact detail `Invalid column type Real at index: 1, name: expires_nanos`. `alarm_refused` is added. | strengthened; added |
| `tests/worker/src/checks/columns.rs` | Only a comment path changed. | unchanged |

### Go tests named in the moved files' headers

`select_tests.rs` names `postgresstore/query_builder_test.go`,
`query_builder_latest_schema_test.go` and `query_builder_time_test.go`.
`row_tests.rs` has no Go source: it says "Not in Go". At 8fb72a1 these Go
files contain the functions below. Each one is referenced from the Rust
tests as many times at the head as at the base, and none of the files that
carry those references lost a test.

| Go test | Status |
|---|---|
| `TestQueryBuilder_SingleFilter` | ported: the statement cases in `gotoes-sqlite/src/select_tests.rs` and `gotoes-postgres` `filter_sql/tests.rs` (unchanged in T26; references 3 at base, 3 at head) |
| `TestQueryBuilder_MultipleAggregateIDs` | ported: a store read in `gotoes-sqlite/src/reads_tests.rs`, plus `filter_sql/tests.rs` (unchanged; 3 at base, 3 at head) |
| `TestBuildQuery_GivenOneBoundaryAndTwoFiltersWhenBuildingTheTailQueryThenTheBoundaryAppliesToTheOrOfTheFilters` | ported: `select_tests.rs` (at line 311) and `query_sql/tests.rs` (unchanged; 2 at base, 2 at head) |
| `TestBuildQuery_GivenOneBoundaryAndNoFiltersWhenBuildingTheTailQueryThenEveryRowFromTheBoundaryIsSelected` | ported: `select_tests.rs` (at line 338) and `query_sql/tests.rs` (unchanged; 2 at base, 2 at head) |
| `TestBuildQuery_GivenNoBoundaryWhenBuildingTheQueryThenOnlyTheFiltersSelect` | ported: `query_sql/tests.rs` (unchanged; 1 at base, 1 at head) |
| `TestBuildQuery_GivenFromTime_WhenBuilt_ThenItUsesAnInclusiveUTCParameter` | ported: `select_tests.rs` (at line 211) and `query_sql/tests.rs` (unchanged; 2 at base, 2 at head) |
| `freezingProxy` and `startingUpServer` fixtures (`freezing_proxy_test.go`, `unreachable_starting_test.go`; no test functions) | ported: `proxy_tests.rs`; the existing behaviour is kept and the extension is marked "Not in Go's proxy" |

Go has no Durable Object store, so the Durable Object tests added here have
no Go counterpart, and each header says so.

Missing: none. Weakened: none.

### Rust tests and behaviour with no Go support (for the record)

1. The workers check `alarm-refused` (`faults.rs`) requires that an append whose expiry is after 2189 is refused with `Error::Storage` and stores nothing. Neither a Go test nor Go source covers this: Go has no Durable Object store, and the memory, SQLite and PostgreSQL stores accept such an event. The check pins the current behaviour of an open founder question (TIDY.md, "2027-01-01, slice T26", new entry 1). Its doc comment says it does not settle that question. If the founder changes the behaviour, this check must change with it.
2. This commit also changes behaviour without a test. `earliest_expiry` now decodes through `row::at`, so a stored `expires_nanos` outside 0 to 999,999,999 is refused; before, it was added to the seconds (TIDY.md, same entry, new entry 2). Only the Durable Object store is affected, and Go has no counterpart. The existing test in `store/tests.rs` still checks the "the earliest expiry is not a time" prefix, but no test covers the new out-of-range refusal. This does not count as a fidelity failure. It is a gap for the adversary and mutation reviews.
3. The new tests in `store/run_tests.rs` and `table_names_tests.rs`, the kit test and the L6 listener test each say "Not in Go" or "No Go test". Each tests the Rust code's own mechanism (the alarm's re-arm, the table prefix, `ready_now`, when the connect time is read), as its TIDY entry records.

## Rust tests and behaviour with no Go support, at 67764248

1. Unchanged from round 1: the workers check `alarm-refused` requires that an append whose expiry is after 2189 is refused with `Error::Storage` and stores nothing. No Go test or Go source supports this (Go has no Durable Object store; its memory, SQLite and PostgreSQL stores accept such an event). It pins the current behaviour of an open founder question, `TIDY.md`, "2027-01-01, slice T26", new entry 1, and its doc comment says it does not settle it. If the founder changes the behaviour, the check must change with it.
2. Closed: the earliest expiry's refusal of nanoseconds outside 0 to 999,999,999 is now tested, with the exact error, by `given_nanoseconds_outside_a_second_then_it_is_a_storage_error_naming_the_time`. It is Rust's own decoding (the Durable Object store; no Go counterpart), recorded in `TIDY.md` new entry 2, and it matches every other read of a stored time through `row::at`.
3. The three new `run_tests.rs` tests fix Rust's own choices for the erasure run: when the fired alarm is gone the next alarm is still set; when only the alarm set is refused, the erasure stays committed and the refusal is returned; when the run fails and the retry's alarm is also refused, the run's error is returned, not the retry's. Go erases on a fixed interval and has none of this. The header says "Not in Go", and `TIDY.md` new entry 4 records them as the fixes for V3 to V5. None contradicts Go.

Missing: none. Weakened: none. Verdict: pass.
