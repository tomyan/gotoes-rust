Commit: deb4d57c17ff6f72f3a3185d7351bd1d1eae5e96
Verdict: pass

# Fidelity review, slice DO3 (round 2)

Base `3563ea94` (origin/main, merged in). Round 1 passed at `bd425306`. This
round reviews `git diff bd425306 deb4d57c`, with `reviews/` left out, and
re-reads the whole coverage table against `deb4d57c`. Go reference
`gotoesdev/gotoes` at `8fb72a1`. Go has no Durable Object store, so there
is no Go test table. In its place, the checks in workerd were compared
against MAPPING Area O's rows and founder decisions 97, 99 and 100
(PLAN.md section 13), plus the sequence cap at 2^53 − 1.

How it was checked: each changed check
(`crates/gotoes-durableobject/tests/worker/src/checks/{append,clock,limits,alarm,reopen}.rs`,
`checks.rs`) was read against its `bd425306` version. The new
`checks/faults.rs`, the runner's diff (`scripts/workers-check.mjs`) and
the MAPPING, TIDY, FACTORY, SKILL and `scripts/check` diffs were read too.
In a scratch worktree at `deb4d57c` with its own `CARGO_TARGET_DIR`,
`node scripts/workers-check.mjs` was run three times:

- unchanged: exit 0. All 24 checks, both alarm records and
  reopen-write/read passed.
- variant 1: `run_alarm`'s failure arm with no retry `rearm`. Exit 1:
  `retry` failed with `the alarm after the failed run: Some(1798775694963),
  not 60000 ms after 1798771794962`. `rollback` passed.
- variant 2: `add_event_batch` asks for the alarm after the transaction
  commits, not before it. Exit 1: `rollback` failed with `the alarm: got
  None, expected Some(...)`. `retry` passed.

The worktree and its target directory were then removed. Round 1's run
(`scripts/check full` at `bd425306`, and W1 of `reviews/DO2/adversary.md`
refused by `columns`) still stands for the checks that are unchanged.

## 1. Changed checks against their bd425306 versions

| Check | bd425306 | deb4d57c | Status |
|---|---|---|---|
| `append` | `same(store.health().state, HealthState::Ok)` | `same(store.health(), Health::new(HealthState::Ok, vec![], 0001-01-01 00:00 UTC))`, and `format!("{store:?}") == "DurableObjectStore { .. }"` | stronger. It compares the whole `Health` (state, no reasons, Go's zero time) where round 1 compared only the state. `Debug` is newly checked. Every other assertion is unchanged |
| `clock` | 50 ms sleep: `>= 50 ms` by instant and by `Date`, `< SLEEP + TOLERANCE` (1.05 s). A zero sleep awaited | the same lower bounds; upper bound `< SLEEP + SLEEP_SLACK` (450 ms). `sleep(ZERO).now_or_never().is_some()` | stronger. The upper bound is tighter, below a whole second, so a sleep rounded up to seconds fails. A zero sleep must now be ready at its first poll, where round 1 only awaited it. Both `near_date` checks and the monotonic check are unchanged |
| `integers` | `AfterSeq(2^53)`: `reached.is_err()` | `reached.err() == Some("a historical read failed: Storage { detail: \"Invalid column type Real at index: 0, name: seq\" }")` | stronger. This settles round 1's finding 1. The run printed that exact text |
| `alarm.rs` | private `alarm_for`, `millis` | `pub(crate)`, for `faults.rs` | visibility only, no assertion changed |
| `reopen.rs` | private `counter` | `pub(crate)`, for `faults.rs` | visibility only, no assertion changed |
| `checks.rs` | 22 checks | 24: `rollback`, `retry` added, none removed or renamed | no check lost |
| runner `CHECKS` | 20 Worker checks plus alarm records and reopen | the same entries, plus `rollback` and `retry` | no check lost. The runner still fails on any non-200. Its other changes are a signal handler, process-group tracking, a wrangler version check and a `--version` deadline. None of them changes how a check's result is judged |

No assertion was removed or loosened.

## 2. MAPPING Area O and the decisions, against the checks

"workerd" means the Worker's check passed under the workers stage.
"native" means a `#[test]` in `crates/gotoes-durableobject/src`. Rows that
changed since round 1 are marked (changed).

| Row or rule | Status | Where |
|---|---|---|
| Crate `gotoes-durableobject`, built for wasm32 | covered in workerd | every check; the Worker builds it with worker-build |
| `DurableObjectStore::open(storage)`: creates tables, serves live queries from `open` | covered in workerd | `append`, `live` |
| Second `open` on the same storage makes a second store | covered in workerd | `reopen-read` |
| `Debug` writes `DurableObjectStore { .. }` (changed) | covered in workerd | `append` (`reported`), exact text |
| `Clone` shares the store | not covered | no check and no native test. Not on the brief's list (finding 2) |
| `OpenOptions::new/default/clock/seeded_after` | covered natively | `open::tests::*` (2); `seeded_after` also in workerd (`seed`) |
| Decision 97: first event is S + 1 | covered in workerd | `seed`, `reopen-write` |
| Decision 97: 1 to S read as erased | covered in workerd | `seed` (`before_the_seed`) |
| Seed checked, not applied, on an existing database; `SeedMismatch`, nothing changed | covered in workerd | `seed`, `reopen-read` |
| Seed above `SEQ_LIMIT` refused as `SeedOutOfRange` | covered in workerd and natively | `seed`; `limits::tests::given_seeds_then_those_above_the_sequence_limit_are_refused` |
| Seed of `SEQ_LIMIT` taken; exhaustion at `SEQ_LIMIT` | taken natively; exhaustion in workerd (`cap`) |
| Schema version 1 written and read back on reopen | covered in workerd | `reopen-read` |
| Schema version above, below 1, not an integer refused | not covered for this store | covered through the shared code's tests in `gotoes-sqlite`. Not on the brief's list |
| Counter and seed persisted across a new object instance | covered in workerd | `reopen-write`, `reopen-read` |
| Resume from `AfterSeq(saved)` after reopen | covered in workerd | `reopen-read` |
| `OpenError` texts | covered natively | `open_error_tests::*` |
| `Error` variants, texts, kinds, `batch_position` | covered natively | `error::tests::*` (9) |
| Append and batch: next sequences in order, read back | covered in workerd | `append` |
| Identical retry / conflict | covered in workerd | `duplicates` |
| Batch repeating a key; batch holding a stored event refused whole | covered in workerd | `duplicates` |
| `event_by_seq` unassigned; `wait_for_sequence` | covered in workerd | `append`, `integers` |
| Historical queries, each `Start` | covered in workerd | `queries` |
| Filters | covered in workerd | `filters` (8 cases) |
| `to_seq`, `limit`, `at_least` | covered in workerd | `queries` (6 cases) |
| `at_least` ahead is `SequenceNotCommitted` on every poll | covered in workerd | `queries` |
| Live stream | covered in workerd | `live` |
| `QueryStart::start_after` of this store's streams | not covered for this store | shared code's tests in `gotoes-sqlite` and the kit; natively the snapshot stream's `NotSupported`. Not on the brief's list |
| `append_event_from_snapshot` | covered in workerd | `snapshot` |
| `erase_aggregate_events` | covered in workerd | `erase` |
| `health`: `Ok` with no reasons and Go's zero time (changed) | covered in workerd | `append` (`reported`), whole `Health` compared |
| Decision 100: event of exactly `EVENT_SIZE_LIMIT` stored and read back | covered in workerd | `size` |
| Decision 100: oversized event refused with position, size, limit; nothing stored | covered in workerd and natively | `size`; `limits::tests::*`, `error::tests::given_an_event_too_large_then_its_position_is_the_batch_position` |
| Decision 100: production limit enforced by the storage | not coverable locally | TIDY DO3 item 4; decision 114 |
| Sequence cap at 2^53 − 1 | covered in workerd | `cap` |
| Integers above `SEQ_LIMIT` bound as text and compared exactly | covered in workerd and natively | `integers`; `binding::tests::given_integers_beyond_the_limit_then_they_are_bound_as_their_decimal_text` |
| An integer read back beyond ±`SEQ_LIMIT` refused as `Real`, naming the column (changed) | covered in workerd | `rows` (`created_seconds`), and now `integers` (`seq`), both exact texts |
| Decision 99 / `run_alarm`: an append with an erasure time sets the alarm | covered in workerd | `alarm-set`, `alarm-arm`; rounding natively |
| Alarm moves only earlier; an append with no erasure time sets none | covered in workerd | `alarm-set` |
| Application's own alarm | covered in workerd | `alarm-own` |
| `run_alarm` with nothing due | covered in workerd | `alarm-set` |
| `run_alarm` in `alarm()` | covered in workerd | `alarm-arm` + `alarm-record` |
| Alarm decisions under interleaving, refused calls, dropped calls, stale reads | covered natively | `alarm::state_tests::*` (17), `alarm::calls_tests::*` (12) |
| Refused alarm call is `Error::Storage` with the exception's text | covered natively | `alarm::storage_tests::*` |
| Append: alarm set before the transaction; an append whose transaction then fails leaves the alarm earlier and stores nothing, counter unchanged (new) | covered in workerd | `rollback`: a trigger refuses the batch's second insert. The check asserts `Error::Storage` whose detail contains `quote-2 refused`, no events stored, counter `(0, None)`, alarm `Some(alarm_for(expires))`, and that the next append is given 1. Variant 2 above is refused |
| Failed erasure or failed next-expiry read: alarm one `INTERVAL` on, moved only earlier, `Error::Storage` (new; round 1 listed the failure path as not covered) | covered in workerd and natively | `retry`: `expires_nanos` set to a real. It asserts `run_alarm` is `Err(Error::Storage { .. })` and that the alarm is within `[before + INTERVAL, after + INTERVAL + 1 ms]`, which replaces the event's alarm an hour on. Natively: `alarm::tests::given_a_failed_run_*`, `given_a_retry_past_the_latest_time_then_there_is_none`. Variant 1 above is refused. The `Storage` detail is not compared (finding 1) |
| Next expiry query and its conversion | covered natively | `store::tests::*` (4) |
| Binding: storage exceptions caught as `Error::Storage` (changed) | covered in workerd | `rollback` (the trigger's `RAISE` reaches Rust as `Error::Storage` with the exception's text) |
| Binding: storage exceptions caught as `OpenError::Storage` | not covered | no check makes `open` throw. Not on the brief's list |
| Binding: real, blob, boolean refused when the column is read, naming it | covered in workerd and natively | `columns`; `binding::tests::*` (round 1's W1 run) |
| Binding: text that is not UTF-8 read as U+FFFD with no refusal (changed) | covered in workerd, now supported by MAPPING | `columns`, last case. MAPPING Area O's binding note now records it. This settles round 1's finding 2 |
| Rows the store did not write (14) | covered in workerd | `rows` |
| Column names from the cursor | covered in workerd | `columns`, `rows`, `integers` |
| `WorkersClock` `now`, `instant`, `sleep` on Workers (changed) | covered in workerd | `clock`: 50 ms sleep at least 50 ms by instant and by `Date`, under 450 ms |
| `WorkersSleep`: zero ready when first polled (changed) | covered in workerd and natively | `clock` (`now_or_never`); `clock::tests::given_a_sleep_of_zero_then_it_is_ready_when_first_polled` |
| `WorkersSleep`: rounding up; steps of at most `i32::MAX` ms | covered natively | `clock::tests::*` (TIDY DO3 item 13 records that the step loop itself, V20, is not reached) |
| `SystemClock::now` and `instant` on wasm32 | covered in workerd | `system-clock` |
| `Lifecycle::live_only` | covered in workerd | `live`; its own tests in `gotoes-localstore` |

Every item on the brief's list is covered in workerd. Each one has an exact
assertion, in the check named above or in another check.

## 3. Existing native tests

No native test file changed since `bd425306`
(`git diff --stat bd425306 deb4d57c` lists only the Worker's checks under
`crates/`). Round 1's table for `binding/tests.rs` against the base stands:
one test was replaced by a stricter one, and no assertion was lost.

## 4. Checks that assert behaviour without support

- `columns`, the U+FFFD case: now supported by MAPPING Area O's binding
  note. Round 1's finding 2 is settled. TIDY DO3 item 2 now agrees with
  MAPPING.
- `alarm-record`, `getAlarm` none inside `alarm()`: workerd's behaviour,
  as in round 1. It is acceptable as a platform check.
- `rollback` and `retry` assert what the `run_alarm` row states. An append
  whose alarm was set and whose transaction then fails "leaves the alarm
  earlier than needed". A failed erasure or next-expiry read "sets the
  alarm to one `expired_erasure::INTERVAL` from now, moving it only
  earlier ... and returns `Error::Storage`". The row marks both failure
  rules as the lead's proposal, for the founder. The checks assert the
  proposal as written, and nothing beyond it.
- `append`'s whole `Health` is the traits row's "`Ok` with no reasons and
  Go's zero time". Its `Debug` text is the struct row's.
- Nothing else asserted lacks support.

## Findings

None of these is missing or weakened, so the verdict is pass.

1. **The `Storage` detail is not compared in the two new checks.** `retry`
   matches `Err(Error::Storage { .. })`. The run gave an exact, stable
   detail: `Invalid column type Real at index: 1, name: expires_nanos`.
   `rollback` checks `detail.contains("quote-2 refused")`, not the whole
   text. The behaviour both checks exist for is asserted exactly, and each
   check refuses its variant. Recommend comparing the exact `retry` detail,
   as `integers` now does.
2. **Still outside the brief's list, not covered:** the store's `Clone`;
   the schema version's refusals; `QueryStart::start_after` on this store's
   streams; an exception caught as `OpenError::Storage`. All but `Clone`
   are covered through the shared code's tests in `gotoes-sqlite` or in
   part natively. Round 1's finding 3 is otherwise settled: `Debug`, the
   failure path of `run_alarm`, and `Error::Storage` from an exception are
   now checked in workerd.
3. Round 1's notes 1 (`integers`' loose assertion) and 2 (TIDY contradicting
   MAPPING) are settled. See sections 1 and 4.
