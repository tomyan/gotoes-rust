Commit: d6a64479ac1f834736e671af6927b6d86438f469
Verdict: pass

## Confirm pass at the merge (d6a6447)

d6a6447 merges origin/main (cac7642) into slice-E7 at 5cb6e52.

- `git diff d3441d7 d6a6447 -- crates scripts Cargo.toml Cargo.lock clippy.toml` is empty: the code, tests and gate scripts are those of d3441d7, which the confirm pass below passed.
- `git diff 5cb6e52 d6a6447` touches only `PLAN.md` and `TIDY.md`. `PLAN.md` gains founder decision 73 (store-generic tests and `next_within` in `gotoes-testkit`). `TIDY.md`'s "factoring review 043d866" entry 6 is marked decided. Neither touches slice E7's rows or code.
- Between d3441d7 and 5cb6e52 there are only review records (`reviews/E7/*`) and a new `TIDY.md` "2026-12-08, slice E7" item 10, which lists the adversary's survivors (tests not yet written). It changes no row, no code and nothing this review passed. `MAPPING.md` is unchanged since d3441d7.

Gate: not run at the merge, as instructed. There is no code change from d3441d7, where `scripts/check full` passed (below) and the deep gate passed.


## Confirm pass (d3441d7)

Commit: d3441d70a874b1c3d15fdb5fbadd979f1fb7c419
Verdict: pass

Each round-1 finding checked against `git diff e7ae6a7 d3441d7` (commits 1d8f970, 8f64dc9, d3441d7).

1. **Order of the reader failure handler's calls.** Resolved. `crates/gotoes-postgres/src/handler.rs` now holds a fair `tokio::sync::Mutex` (`turn`) from before the call is handed to `spawn_blocking` until the call returns. Two callers are therefore served in the order they asked. A caller dropped while it waits, as `close` drops the store's tasks, hands nothing to the blocking pool, so at most the call in progress outlives `close`, as Go's `config.go:34-40` says. When a caller is dropped during its own call, the lock is released while that call still runs. The next caller then hands its call over, and the callback's own `std` mutex makes it wait, so no two calls overlap and the order holds. `handler/tests.rs`, `given_a_call_running_when_a_second_caller_is_dropped_while_it_waits_then_it_makes_no_call`, checks that the second caller waits and, once dropped, makes no call. Its wait for the first call has a 1 s deadline (d3441d7). `TIDY.md` "2026-12-08, slice E7" item 9 records the change.
2. **The test that depended on timing.** Resolved. The fixed 300 ms sleep in `lift` is gone. `runs_until_ok` (`erasure_tests/health_tests.rs:146-162`) makes runs until the store holds no condition, within `REPORTED`. The new `read_after` likewise repeats a read within `REPORTED`. Under load the four tests of the group, with the handler tests, passed 8 of 8 runs; before the fix they had failed 1 run in 6.
3. **The method documentation and Go's limit.** Resolved. `postgres_store.rs:253-255` now says that a stream that had already read them (a page from the table, or the event it is delivering) still delivers them, as `erase_aggregate.go:21-23` does.
4. **The expired erasure's sequence text.** Resolved. The `EraseError` row (`MAPPING.md:1000`) now says "Four texts have no Go form" and lists `failed to erase expired events: the server returned sequence <n>`. It states that the statement runs in autocommit, so the rows are already deleted and none is removed from the buffer, where Go removes them all.
5. **A refused `BEGIN`.** Resolved. `store/erase.rs` disarms the guard before it returns the `BEGIN` error, so no cancel request is sent and the connection goes back to the pool, as Go's `erase_aggregate.go:48-51` does nothing more than return. The row says so.

No new finding in the answers. 1d8f970 also adds tests asked for by the other reviews (`failure_tests.rs`, `error/erase/tests.rs`, and additions to the buffer, expired, loop, overdue and health tests). It changes no other library code beyond the three items above. No `#[expect]` or `#[allow]` was added.

Gate: `scripts/check full` at d3441d7, three runs on a loaded machine (load average 7 to 11):
- **Run 1:** exit 1. One test in the `gotoes` crate, which the slice does not touch, hit nextest's 10 s limit (`idempotency::table_tests::..._share_4_of_6`).
- **Runs 2 and 3:** exit 0, "full gate passed". The test stage took 24.5 s and 26.5 s.

The mutation gate was not run, as instructed.

## Round 1 (e7ae6a7)

Commit: e7ae6a75b8afd721e3a12ca43028c1b5a0536810
Verdict: fail

Cold review of slice E7 (`gotoes-postgres`: automatic erasure, `EraseAggregateEvents` and removal from the buffer), `git diff ee37aa2 e7ae6a7`, against Go `gotoesdev/gotoes` at `d9c89c7` (`/home/user/gotoes`), `MAPPING.md` section "Erasure: the erasure loop, `EraseAggregateEvents` and removal from the buffer (slice E7)" and the rows it changed elsewhere, `TIDY.md` "2026-12-08, slice E7", `CLAUDE.md` and `FACTORY.md`.

## Gate

`scripts/check full`, run three times at e7ae6a7 with `CARGO_BUILD_JOBS=4`:

- run 1: exit 1. The test stage hit its 30 s limit (1,512 of 2,547 tests run) while another session's build and test run loaded the 4-core machine (load average about 10). Not counted against the slice.
- run 2: exit 1. One test failed: `database_tests::live_tests::erasure_tests::health_tests::given_a_store_read_only_at_start_when_an_erasure_run_succeeds_later_then_writes_refused_clears` (finding 2).
- run 3: exit 0, "full gate passed"; the test stage took 26.1 s of its 30 s.

The mutation gate was not run, as instructed.

## Findings

1. **A second sender to the reader failure handler breaks Go's "one call at a time and in order" and "one call may still start".** `crates/gotoes-postgres/src/store/erasure_loop.rs:112` calls `self.report(report)` from the erasure task. The reader's task calls the same thing (`store/failure.rs:115,165,190`). Both reach `Handler::call` (`crates/gotoes-postgres/src/handler.rs:47-62`), which hands each value to `spawn_blocking`, and the blocking closure then takes a `std::sync::Mutex`. Before this slice there was one sender, so this was enough. Now there are two tasks. A failure the reader hands over first can be called second, because which blocking thread takes the `std` mutex first is not specified and the lock is not FIFO. Each closure already handed to the pool also runs after `close` aborts the tasks, so two calls can start once `close` returns. Go sends every report, the reader's and the erasure loop's, on one channel `r.reports` (`postgresstore/shared_reader_failure.go:129-140`), and one goroutine reads it in order (`:147-152`). Go's contract (`postgresstore/config.go:34-40`) is "one call at a time and in order ... one call may still start, for a failure handed over as Close began". Slice E6's row of `with_reader_failure_handler` (`MAPPING.md:971`) restates that contract and names "from slice E7, every failed erasure run", so with this slice the row is no longer true. Fix: make the hand-over FIFO and cancellable before the call starts. For example, `call` could take a fair `tokio::sync::Mutex` before `spawn_blocking` and hold it until the call returns; a waiter that `close` drops then never starts its call. Or send to one delivering task over a channel, as Go does. Add a test in which a reader failure and an erasure failure are handed over together.

2. **A test that depends on timing fails under load.** `crates/gotoes-postgres/src/database_tests/live_tests/erasure_tests/health_tests.rs:137-146` (`lift`) ends the role's sessions and then sleeps a fixed `WINDOW` (300 ms), assuming the pool has seen them end by then. When it has not, the second `erase_expired_and_report` (`:205`) takes a dead pooled connection. That run fails with a connection error, which is not a refusal, so the erase source of `writes_refused` stays, and `await_conditions(&reporting.store, &[])` at `:207` panics after `REPORTED`. Observed: it failed in my second `scripts/check full` run ("got ... erase (SQLSTATE 25006)"), and in 1 of 6 runs of the four `erasure_tests::health_tests` together. It passed 12 of 12 times alone. CLAUDE.md: the gate decides, and a test must not pass or fail on chance. Fix: wait for the outcome rather than a fixed time. For example, repeat the run until the erase source clears, within a deadline, as `ok_after_back_offs` (`:151-172`) does for the checkpoint case. Or poll `pg_stat_activity` and the pool until no session of the role is left.

3. **The method's documentation says more than the code does: Go's limit is missing.** `crates/gotoes-postgres/src/postgres_store.rs:251-254` says "the deleted events are removed from this store's buffer, so a live stream of this store that has not reached them does not receive them". The rows review's finding 3 corrected exactly this wording in the row. The row now carries Go's limit (`MAPPING.md:997`; Go `postgresstore/erase_aggregate.go:21-23`): "a stream that had already read them (a page from the table, or the entry it is delivering) still delivers them". The method documentation does not carry it. A stream that is reading historically, or that holds the entry it is delivering, still delivers erased events, which the documentation denies. Fix: add Go's sentence to the documentation of `erase_aggregate_events`.

4. **An `EraseError` text and its outcome that the row does not list.** `crates/gotoes-postgres/src/store/erase.rs:182` passes `EXPIRED` to `delete_returning`, so a deleted sequence below 1 in an expired erasure gives `failed to erase expired events: the server returned sequence <n>`. That statement runs in autocommit, so the rows are already deleted when the error is returned. `drop_erased` is never reached (`:184-185`), so none of that batch's sequences, the valid ones included, is removed from the buffer. The row of `EraseError` (`MAPPING.md:1000`) says "Three texts have no Go form" and lists only the aggregate form, "after which the transaction is rolled back and nothing is deleted". A server cannot return such a sequence from an identity column, but the row's statement about the public type's texts is not true. Fix: either list the fourth text in the row and say that the rows are deleted and stay in the buffer, or remove the valid sequences from the buffer before returning the error and say so in the row.

5. **A failed `BEGIN` sends a cancel request and discards the connection.** In `crates/gotoes-postgres/src/store/erase.rs:100-104`, the `?` on `batch_execute("BEGIN")` returns while `guard` is still armed. `CancelOnDrop`'s drop (`store/cancel.rs:75-104`) then sends the server a cancel request for a backend with no statement of this call running, and discards the connection. Go's `BeginTx` failure (`erase_aggregate.go:48-51`) only returns the wrapped error. The append disarms its guard on every outcome (`store/append.rs:213`), and the ROLLBACK path of this same function disarms it when the rollback succeeds (`erase.rs:111-113`). Neither the row nor the method documentation (which describes the guard only for a dropped future, `erase.rs:78-84`) says that a returned error cancels. Fix: disarm the guard before returning the `BEGIN` error. If a broken connection should still be discarded, discard it without a cancel request, and record that.

## Checked and found correct

- `impl<C: Clock + Clone + 'static> EraserStore for PostgresStore<C>`, `EraseError` (opaque, private `Arc` field, `Debug`, `Clone`, `Display`, `Error::source`, `StoreError` kind `Other`) and `Error::Erase` with `From`: they match the approved rows, and `public-items.txt` and `public-surface.txt` list them. The reasons for not using `#[non_exhaustive]` and for `Clone` are in the row. No other new public item.
- Go's texts: `start erase transaction`, `erase aggregate events`, `commit erase transaction` (`erase_aggregate.go:50,62,65`); `failed to erase expired events`, `erase expired events`, `read the oldest expiry due for erasure`, the watermark error unwrapped in `erasureOverdue` (`erase_expired.go:42,54,81-83,93`); and `measure the oldest row due for erasure` joined with `\n` (`shared_reader_erasure.go:78`).
- The commit task: no await point between the `DELETE`'s return and `spawn`, so a dropped future cannot leave a committed erasure in the buffer. The deadline is `COMMIT_DEADLINE` with its source named, and the connection is discarded and nothing is removed when the deadline passes. `discard` is tested on the cluster.
- The loop: the first run one interval after `start`, Go's ticker dropping missed ticks (`ticker::next_tick`, shared with `wait_for_sequence`), and the waits on the store's clock. `close` aborts the task, and a dropped run reports nothing.
- `erase_expired_and_report` against `eraseExpiredAndReport`: the success path ends the problem and calls `problem_ended(Erasure)`; the failure path measures, joins and records. It uses `RetryIn` of the interval, `previous` from the last failed run, the health before the handler, and the reader's watermark through `buffer_stats` (Go `r.current()`).
- `record_erasure_run`, `end_problem(Erasure)` clearing the erase and start sources, `details::erasure_overdue`, `go_seconds` (Go's `Round(time.Second).String()`) and the RFC 3339 `since` against `health_inputs.go:104-163` and `health_details.go:37-45`.
- Tracking and untracking of the reader (`Tracking` guard, dropped on a failed or dropped `start`), and `drop_erased` holding the reader's lock only to change memory and keeping the sequences while a read is in progress (`buffer_erase.go`).
- The removal of `#[expect(dead_code)]` from `ReaderFailureCause::joined`. No new `#[expect]` or `#[allow]`, and no behaviour that exists only for tests.
- The Go tests the tests row names, each named in a comment beside its port. The two existing tests that changed (`back_offs`, and the checkpoint-refusal health test granted DELETE) are recorded in `TIDY.md` item 3, and their assertions are unchanged.
