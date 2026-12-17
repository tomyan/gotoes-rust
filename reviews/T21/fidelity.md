Commit: 7f03090bb5c3148cfac26d8bc2d751b3459db263
Verdict: fail

# Fidelity review, slice T21

Base 7311281 (origin/main), commit 7f03090 (HEAD of slice-T21), Go
checkout `/home/user/gotoes` at d9c89c7. Diff reviewed:
`git diff 7311281 7f03090 -- crates`.

The slice ports no Go behaviour. The kit's `assert_live_start` and
`ForwardingStore` have no Go form (founder decisions 77 and 85;
`MAPPING.md`, "The forwarding test store and the live start suite (slice
T21)"). This review checks that no ported or existing test was lost or
weakened when tests moved, were merged or were deleted.

## How it was checked

- I listed every `#[test]`/`#[tokio::test]` function name at both commits
  and compared them. The only names removed are the seven deleted
  reported-start tests and the two merged deadline tests. Every other
  name removed in the diff was renamed, re-pointed or only had its
  imports changed.
- I read every changed test and support file in the diff.
- I built and ran the tests in a scratch worktree with its own target
  directory. `gotoes-testkit`, `gotoes-memorystore`, `gotoes-server` and
  `gotoes-dev-server`: 778 passed. `gotoes-postgres` (whole suite, with
  the throwaway cluster): 972 passed.
- I applied one variant to `gotoes-postgres` (below) to test a suspected
  weakening. The worktree and its target directory are removed.

## (1) Deleted and merged tests

| Removed test (base) | Now checked by | Status |
|---|---|---|
| memorystore `live/reported_start_tests.rs` `given_an_empty_store_then_a_stream_from_now_reports_no_start` (`Now`, empty store, `Ok(None)`) | kit `live_start::from_now_on_an_empty_store`, run through `assert_all_stores` in `gotoes-memorystore/tests/contracts.rs:106` | ported (asserts more: also checks that an event appended later is delivered) |
| memorystore `given_a_stream_after_a_sequence_then_it_reports_that_sequence` (two events, `AfterSeq` 1, 2, 5, `Ok(Some(after))`) | kit `live_start::after_a_sequence`: same two events, same 1, 2, 5, same result | ported |
| memorystore `given_a_start_by_time_by_schema_type_or_from_the_first_event_then_it_reports_no_start` (two events; `Beginning`, `Time(2000-01-01)`, `Interval(1 min)`, `LatestOfSchemaType(<the stored events' type>)`, `Ok(None)`) | kit `live_start::starts_with_no_sequence`: same four starts, with the schema type of the events the kit stores (`Tail`) | ported |
| memorystore `given_a_store_not_started_then_the_stream_gives_its_refusal` (`Err(Error::StoreNotStarted)`) | kit `live_start::not_started`: kind `StoreNotStarted`, and the text equals the refused stream's first poll | ported. Kind replaces variant equality. This is equivalent for the memory store: only `Error::StoreNotStarted` maps to that kind (`gotoes-memorystore/src/error.rs:169-176`; `Prepare` holds a `PrepareError`, which never has that kind) |
| postgres `live_tests/reported_start_tests.rs` `given_an_empty_table_then_a_stream_from_now_reports_no_start` | kit `from_now_on_an_empty_store`, run through `assert_all_stores` in `gotoes-postgres/src/database_tests/kit_tests.rs:188` | ported (asserts more) |
| postgres `given_a_stream_after_a_sequence_then_it_reports_that_sequence` (one row, `AfterSeq` 1, 5) | kit `after_a_sequence` (two rows, 1, 2, 5) | ported (a superset) |
| postgres `given_a_start_by_time_by_schema_type_or_from_the_first_event_then_it_reports_no_start` (two rows, **`table.reader_at(2)`**, then the four starts, `None`) | kit `starts_with_no_sequence` (two rows appended, **no wait for the reader**, then the four starts) | **weakened** (see below) |
| postgres `given_a_historical_read_then_it_gives_not_supported` (kind `NotSupported`, exact text, then the next item is event "first") | kit `live_start::historical`: kind, exact text (`NOT_LIVE`, same string), then the next event's seq equals the appended seq | ported |
| dev-server `src/tests.rs` `given_the_binary_then_its_deadlines_are_15_s_and_5_s` and `given_the_binary_then_requests_get_15_s_and_the_runtime_5_s` | merged into `given_the_binary_then_requests_get_the_default_write_timeout_of_15_s_and_the_runtime_5_s`: `DEADLINES == (REQUESTS_DEADLINE, RUNTIME_DEADLINE)`, `REQUESTS_DEADLINE == DEFAULT_WRITE_TIMEOUT`, `== 15 s`, `RUNTIME_DEADLINE == 5 s` | ported. Every assertion of both tests still holds, directly or by transitivity |

### The weakening: the PostgreSQL case of starts with no sequence

The deleted PostgreSQL test waited until the reader's watermark reached
2 (`table.reader_at(2)`) before it opened the four streams. That forced
the stream's open bound to `Some(2)`. With that bound,
`OrderedReader::start_live` (`ordered_reader/live.rs:56-62`) sends
`LatestOfSchemaType` through `start_below(bound)`, and `LiveStream::start`
(`live_stream.rs:173-181`) resolves after the reader is ready. The kit
case appends two rows and opens the streams at once, with no
`caught_up` wait. The bound each stream gets therefore depends on how far
the reader has got: it is often `None` for the first streams. So the kit
does not reliably check the "reader has passed the rows, the start is
still none" condition that the deleted test checked every time. No other
remaining PostgreSQL test asserts `start_after() == None` for these
starts with the reader caught up. `start_rule_tests` and `stream_tests`
check only what is delivered, not the reported start.

Evidence: I applied a variant in which `LiveStream::start` reports the
open bound for `Beginning | Time | Interval | LatestOfSchemaType`
(`self.resolve().await?; Ok(self.bound)`). The deleted test would always
fail on it, because the bound is `Some(2)`. I ran the whole
`gotoes-postgres` suite once on the variant, and then
`kit_tests::given_the_tests_of_every_store_then_the_store_keeps_them`
alone six times:
- The kit caught the variant in 6 of the 7 runs. It never failed on
  `Beginning`, `Time` or `Interval`: those streams opened before the
  reader advanced, so their bound was `None`. It failed only on
  `LatestOfSchemaType`, the last start, by which time the reader had
  advanced.
- In one of the six single runs it passed, so the variant survived.
- No other PostgreSQL test failed on the variant.

Fix: in the kit's `starts_with_no_sequence`, call the existing
`support::caught_up(factory, &store)` after `with_two` and before opening
the streams. `caught_up` is on `StoreFactory`, which `LifecycleFactory`
extends. For the memory store it returns at once. Or restore the
PostgreSQL test with its `reader_at(2)`.

The memory store's version of the same case had no reader wait to lose.
Its port is complete.

## (2) Go test names cited in changed tests

No line containing `Go:` or a `Test…` name was added or removed anywhere
in the diff (`git diff … | grep -E '^[-+].*(Go:|Test[A-Z])'` is empty).
The ported tests whose files changed are `tests/reads/read.rs` (the
`TestServer_WaitForSequence_*` comments) and the stream and shutdown
suites. Their comments are unchanged and still sit on the tests they
named, with the same inputs and assertions. Only the store constructor
(`Wrapped::default()` / `with_hold` / `with_health`) and `.store` →
`.store()` changed.

## (3) The Go-derived suites that `assert_all_stores` runs

`all_stores.rs` changed only to rename the old body to `go_tests` and to
call `assert_live_start` after it. The bound tightened from
`StoreFactory` to `LifecycleFactory`. `go_tests` runs the same seven Go
cases in the same order. Nothing under `contract/all_stores/` or
`contract/support.rs` changed. In `faulty_stream_tests.rs`, `start_after`
changes behaviour only under the three new `Start*` faults. The table in
`all_stores_runs_each_case` keeps its Go rows (`TestWaitForSequence`,
`TestStreaming`, `TestExample_NewStyle`, …) and only adds three rows. All
callers (`gotoes-memorystore`, `gotoes-postgres` `kit_tests` and
`served_kit_tests`, `gotoes-client` contracts, `gotoes-testkit`
`memory_store.rs`) compile and pass. Status: no change in what the Go
tests assert.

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
names only. No test body changed.

## Rust tests without Go support

The new tests are the kit's `ForwardingStore` tests and the live start
suite's fault tests. They test the port's own test kit, approved as
decision 85, and are marked "New" or "Not in Go". The live start cases
add two assertions beyond the deleted tests: a from-now stream delivers a
later append, and a refused stream's first poll has the same kind and
text as its reported refusal. Both are the port's own `LiveStart`
contract (decision 77), and every store passes them. None of these
claims a Go behaviour.

## Summary

- Missing: none.
- Weakened: 1. For PostgreSQL, the deleted
  `given_a_start_by_time_by_schema_type_or_from_the_first_event_then_it_reports_no_start`
  checked the reported start with the reader at 2. The kit's
  `starts_with_no_sequence` does not wait for the reader, so it catches a
  bad start on that path only when the reader happens to have advanced.
  A variant on that path survived 1 of 7 runs.
- Everything else: ported, and in places it asserts more than before.
