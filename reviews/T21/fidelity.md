Commit: d9f47b2f43440ae5064ec497c5948af757acf1fb
Verdict: pass

# Fidelity review, slice T21 (second round)

Base 7311281 (origin/main), commit 46d11b6 (HEAD of slice-T21), Go
checkout `/home/user/gotoes` at d9c89c7. Diff reviewed:
`git diff 7311281 46d11b6 -- crates`. The first round reviewed 7f03090
and failed on one weakened test. That test is now restored to full
strength (below).

Merge note: d9f47b2 merges origin/main (8d709ed and 31feff5, two docs
commits for PLAN.md decision 87) into slice-T21 on top of c6d7a96, which
added the confirm-round reviews. Outside `reviews/`,
`git diff 46d11b6 d9f47b2 -- . ':!reviews'` changes only `PLAN.md`
(+1 line) and `TIDY.md` (+5 lines). Nothing under `crates/` changed, so
the tests and the variant runs at 46d11b6, recorded below, hold at
d9f47b2 unchanged. I did not rebuild.

The slice ports no Go behaviour. The kit's `assert_live_start` and
`ForwardingStore` have no Go form (founder decisions 77 and 85;
`MAPPING.md`, "The forwarding test store and the live start suite (slice
T21)"). This review checks that no ported or existing test was lost or
weakened when tests moved, were merged or were deleted.

## How it was checked

- I listed every `#[test]`/`#[tokio::test]` function name at 7311281 and
  7f03090 and compared them. The only names removed are the seven deleted
  reported-start tests and the two merged deadline tests. Every other
  name removed in the diff was renamed, re-pointed or only had its
  imports changed.
- 7f03090..46d11b6 renames one forwarding-store test of the kit's own
  (`given_a_call_not_polled_then_it_is_recorded` became
  `given_calls_not_polled_then_each_is_recorded`, which now covers every
  method) and adds kit tests. It removes nothing.
- I read every changed test and support file in both diffs.
- I built 46d11b6 in a scratch worktree with its own target directory and
  2 build jobs. I ran `gotoes-testkit`, `gotoes-memorystore`,
  `gotoes-server`, `gotoes-dev-server`, `gotoes-postgres` (with the
  throwaway cluster) and `gotoes-client`: 1980 passed, 0 failed.
- I reran my first-round variant on 46d11b6 (below), then removed the
  worktree and its target directory.

## (1) Deleted and merged tests

| Removed test (base) | Now checked by | Status |
|---|---|---|
| memorystore `live/reported_start_tests.rs` `given_an_empty_store_then_a_stream_from_now_reports_no_start` (`Now`, empty store, `Ok(None)`) | kit `live_start::from_now_on_an_empty_store`, run through `assert_all_stores` in `gotoes-memorystore/tests/contracts.rs` | ported (asserts more: also checks that an event appended later is delivered) |
| memorystore `given_a_stream_after_a_sequence_then_it_reports_that_sequence` (two events, `AfterSeq` 1, 2, 5, `Ok(Some(after))`) | kit `live_start::after_a_sequence`: same two events, same 1, 2, 5, same result | ported |
| memorystore `given_a_start_by_time_by_schema_type_or_from_the_first_event_then_it_reports_no_start` (two events; `Beginning`, `Time(2000-01-01)`, `Interval(1 min)`, `LatestOfSchemaType(<the stored events' type>)`, `Ok(None)`) | kit `live_start::starts_with_no_sequence`: same four starts, with the schema type of the events the kit stores (`Tail`) | ported |
| memorystore `given_a_store_not_started_then_the_stream_gives_its_refusal` (`Err(Error::StoreNotStarted)`) | kit `live_start::not_started`: kind `StoreNotStarted`, and the text equals the refused stream's first poll | ported. Kind replaces variant equality. This is equivalent for the memory store: only `Error::StoreNotStarted` maps to that kind (`gotoes-memorystore/src/error.rs`, `impl StoreError for Error`; `Prepare` holds a `PrepareError`, which never has that kind) |
| postgres `live_tests/reported_start_tests.rs` `given_an_empty_table_then_a_stream_from_now_reports_no_start` | kit `from_now_on_an_empty_store`, run through `assert_all_stores` in `gotoes-postgres/src/database_tests/kit_tests.rs` | ported (asserts more) |
| postgres `given_a_stream_after_a_sequence_then_it_reports_that_sequence` (one row, `AfterSeq` 1, 5) | kit `after_a_sequence` (two rows, reader caught up, 1, 2, 5) | ported (a superset) |
| postgres `given_a_start_by_time_by_schema_type_or_from_the_first_event_then_it_reports_no_start` (two rows, `table.reader_at(2)`, then the four starts, `None`) | kit `starts_with_no_sequence`: two rows, then `caught_up(factory, &store)` in `with_two` (46d11b6), then the four starts, `None` | ported. Weakened at 7f03090, fixed at 46d11b6 (see below) |
| postgres `given_a_historical_read_then_it_gives_not_supported` (kind `NotSupported`, exact text, then the next item is event "first") | kit `live_start::historical`: kind, exact text (`NOT_LIVE`, same string), then the next event's seq equals the appended seq | ported |
| dev-server `src/tests.rs` `given_the_binary_then_its_deadlines_are_15_s_and_5_s` and `given_the_binary_then_requests_get_15_s_and_the_runtime_5_s` | merged into `given_the_binary_then_requests_get_the_default_write_timeout_of_15_s_and_the_runtime_5_s`: `DEADLINES == (REQUESTS_DEADLINE, RUNTIME_DEADLINE)`, `REQUESTS_DEADLINE == DEFAULT_WRITE_TIMEOUT`, `== 15 s`, `RUNTIME_DEADLINE == 5 s` | ported. Every assertion of both tests still holds, directly or by transitivity |

### The first-round finding and its fix

At 7f03090, the kit's `starts_with_no_sequence` opened its streams
without waiting for the reader. The deleted PostgreSQL test had waited
until the reader reached 2 (`reader_at(2)`).

- `open_bound` (`store/endpoint.rs`) fixes a bound only for `Now`,
  `LatestN` and `LatestOfSchemaType`.
- So for `LatestOfSchemaType`, the deleted test always ran with the bound
  `Some(2)`, which is the `start_below(bound)` path in
  `ordered_reader/live.rs`. The kit reached that path only when the
  reader happened to have advanced.
- A correction to the first round: I wrote there that `Beginning`, `Time`
  and `Interval` passed because the reader had not advanced. In fact their
  bound is always `None` (`open_bound` above), so the variant does not
  change them, and the deleted test could not have caught it on them
  either. The finding itself stands, for `LatestOfSchemaType`.

At 46d11b6, `with_two` calls `caught_up(factory, &store)` after its two
appends. The PostgreSQL factory's `caught_up` waits until the reader's
watermark reaches the newest event. So `starts_with_no_sequence` and
`after_a_sequence` now always run with the reader at 2, as the deleted
test did.

Evidence: I applied the same variant as in the first round to 46d11b6.
`LiveStream::start` reports the open bound for `Beginning | Time |
Interval | LatestOfSchemaType`, after resolving. I then ran
`database_tests::kit_tests::given_the_tests_of_every_store_then_the_store_keeps_them`
10 times. It failed all 10 times, every time in "a start by time, by
schema type or from the first event reports no start" on
`LatestOfSchemaType("contract_tail_v1")`. At 7f03090 the variant
survived 1 of 7 runs.

## (2) Go test names cited in changed tests

No line containing `Go:` or a `Test…` name was added or removed anywhere
in `git diff 7311281 46d11b6 -- crates`. The ported tests whose files
changed are `tests/reads/read.rs` (the `TestServer_WaitForSequence_*`
comments) and the stream and shutdown suites. Their comments are
unchanged and still sit on the tests they named, with the same inputs
and assertions. Only the store constructor (`Wrapped::default()` /
`with_hold` / `with_health`) and `.store` → `.store()` changed.

## (3) The Go-derived suites that `assert_all_stores` runs

`all_stores.rs` changed only to rename the old body to `go_tests` and to
call `assert_live_start` after it. The bound tightened from
`StoreFactory` to `LifecycleFactory`. `go_tests` runs the same seven Go
cases in the same order. Nothing under `contract/all_stores/` or
`contract/support.rs` changed.

Changes to the kit's fault harness (`faulty_tests.rs`,
`faulty_stream_tests.rs`, `faulty_store_tests.rs`) are limited to the new
faults:
- In `start_after`, only the `Start*`/`*Retold` faults change behaviour.
- In `poll_next`, only the new `RefusalEndsStream` arm is added.
- `starting_at` records the query's start; only `StartByTimeAtOne` reads
  it.

The Go rows of `all_stores_runs_each_case` (`TestWaitForSequence`,
`TestStreaming`, `TestExample_NewStyle`, …) are kept. All callers pass.
Status: no change in what the Go tests assert.

## Tests rewritten onto the kit's ForwardingStore

| Old test store | Replacement | Status |
|---|---|---|
| gotoes-server `routes/stream/support_tests.rs` `Spy` (records filters and options of each query, counts dropped streams, forwards `start_after`) | `ForwardingStore<MemoryStore>` plus the `Spying` trait: `queries`/`filters` read from `Call::QueryEvents`, `dropped` reads from `streams_dropped`, `quote` appends through `store()` (not recorded, as before) | ported. Every test that uses it is unchanged apart from `spy.store` → `spy.store()` |
| gotoes-server `routes/shutdown_tests.rs` `Unopened` (query never opens) | `with_hold(QueryEvents, pending)` on an unstarted memory store | ported |
| gotoes-server `tests/reads/support.rs` `Wrapped` (`waits_forever`, `health`) | `with_hold(WaitForSequence, pending)`, `with_health` | ported |
| gotoes-server `tests/stream/support.rs` `Recorder` (live queries' options) | `Recorded::live_queries` filters `Call::QueryEvents` with `Delivery::Live` | ported |
| gotoes-server `tests/shutdown/cases.rs` `Gated` (gated append that signals on arrival, wait that never ends and signals) | `with_hold(AddEventBatch, semaphore acquire)`, `with_hold(WaitForSequence, pending)`, `called_within(…, 1, DEADLINE)` in place of `Notify` | ported. The call is now recorded when the method is called rather than when it is polled. The route awaits at once, so this asserts the same thing. The permit is forgotten rather than returned, which does not matter because there is only one append |
| gotoes-dev-server `src/shutdown/tests.rs` `Stuck` | `with_hold(AddEventBatch, pending)` plus `called_within(AddEventBatch, 1, STEP)` | ported |
| Helpers moved to shared files (`graceful.rs`, `next_seq.rs`, `serve.rs`/`loopback.rs`, dev-server `support/binary.rs`, `support/signal.rs`) | same code; the same deadline is passed at each call site (`DEADLINE`, `ITEM_DEADLINE`, `STEP`, `READ_DEADLINE`) | ported. In `serving.rs`, the old `line.trim()` is gone, but `BufRead::lines` already strips the line ending |

The remaining PostgreSQL changes (`reader_error_log` renamed to
`reader_failure_log`, `rfc3339` moved to `go_time::format_rfc3339`) and
the renames in `gotoes-client` and `gotoes-server` change imports and
names only. No test body changed. In 46d11b6, the only change to
`gotoes-server/tests/support/serve.rs` is to its module comment.

## Rust tests without Go support

The new tests are the kit's `ForwardingStore` tests and the live start
suite's fault tests, including those added in 46d11b6. They test the
port's own test kit, approved as decision 85, and are marked "New" or
"Not in Go". The live start cases add two assertions beyond the deleted
tests: a from-now stream delivers a later append, and a refused stream's
first poll has the same kind and text as its reported refusal. Both are
the port's own `LiveStart` contract (decision 77), and every store
passes them. None of these claims a Go behaviour.

## Summary

- Missing: none.
- Weakened: none. The first round's weakened PostgreSQL case is restored
  by `caught_up` in `with_two`, and the kit refused the variant in 10 of
  10 runs.
- Everything else: ported, and in places it asserts more than before.
