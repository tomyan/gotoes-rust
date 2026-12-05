Commit: 4b5bb082d1c740fcd052d37cedac252567aadafc
Verdict: pass

# Slice E2c: test fidelity review, round 3 (confirm after merge)

`4b5bb08` merges origin/main `ad52644` into slice-E2c. That brings in M2, tidy-T6/T7, K1 and the seventh factoring report. Its first parent is `5cd9a6f`. Between `9beae30` and `5cd9a6f` there are only review documents (`2c647f9`, `5cd9a6f`).

- `git diff 9beae30 4b5bb08 -- crates/gotoes-postgres` is empty. No E2c test and no E2c source file was lost or changed by the merge.
- The MAPPING.md section "The store's append (slice E2c)", including its table of Go tests, is byte-identical at `9beae30` and `4b5bb08`.
- The merge changes the crates `gotoes`, `gotoes-memorystore` and `gotoes-client`. `gotoes-postgres` depends on `gotoes`, so I ran its tests against the merged tree. `cargo nextest run -p gotoes-postgres`, run under `timeout 580` at `4b5bb08` with a clean working tree: 550 tests run, 550 passed, 0 skipped (11.2 s), the same count as round 2.

The status of each Go test is unchanged from round 2 (below). Missing: none. Weakened: none.

---

# Round 2

Commit: 9beae30caeaa1e15afc8c08086b90e3e1bd3f35d
Verdict: pass

# Slice E2c: test fidelity review, round 2 (confirm)

This round reviews `9beae30`; round 1 reviewed `06860f6` and is kept below. Changes since round 1 (`git diff 06860f6 9beae30`):
- `a5bb169`, the merge of origin/main `3718020` (slice E4);
- `11228d2`, the cancel fix;
- `9beae30`, the tests the adversary asked for.

`cargo nextest run -p gotoes-postgres`, run under `timeout 580` at `9beae30` with a clean working tree: 550 tests run, 550 passed, 0 skipped (4.7 s).

## Merge `a5bb169`: no ported test lost

The merge base of `06860f6` and `3718020` is `e162f16`. I compared each side's test changes before and after the merge, over every path matching `*tests*` or `*/tests/*`:

- `git diff e162f16 3718020` (E4's test changes) is identical to `git diff 06860f6 a5bb169` (what the merge brought in for tests).
- `git diff e162f16 06860f6` (E2c's test changes) is identical to `git diff 3718020 a5bb169` (what the merge kept of E2c over main).

So the merge resolved its conflicts without losing or altering any test of either slice. The E2c test rows in MAPPING.md are unchanged by the merge. Its MAPPING changes are E4's section and E4's `i64` to `Seq` changes in other rows.

## Changes to E2c's tests since round 1

Every ported test from round 1 is still present and unchanged, except as listed here.

- `SAT/cancel_tests.rs::after_the_lock`, used by both ported `context_error_test.go` tests (cancel and deadline, `AddEvent` and `AddEventBatch`), is stronger. It now waits, while the lock is still held, until no statement on the table runs. Only a cancel can stop the statement then. Go's "canceling statement" check stands for the same thing.
- `locked_store` now delegates to `locked_store_through(prefix, cluster_config())`, which behaves the same.
- `src/default_owner/tests.rs::given_an_owner_or_none_when_made_...`: `FromStr` is now checked on `tenant-1`, `" "` and `" parcel co "`, with no trimming. This matches Go's `validateConfig`, which refuses only `owner == ""` (`validate.go:28`). The test is stronger than before.
- `SAT/owner_and_clock_tests.rs`: a leftover `let _ = seq(1);` was removed from the below-1 test, which asserts nothing less.

New tests:

| Rust test | Basis |
|---|---|
| `SAT/owner_and_clock_tests.rs::given_a_sequence_taken_by_a_gap_marker_when_appended_then_the_retry_stores_the_clock_s_reading_for_it` | Go source: `runAppendStatement` reads `time.Now()` for each attempt of `appendBatch`'s retry (`append_statement.go`). The batch is prepared once (MAPPING `add_event_batch` row), so the stored `created` is the third clock reading. |
| `src/store/tests.rs::given_an_event_under_a_reserved_key_when_appended_then_the_error_keeps_the_refusal_s_kind_and_cause` | Go source: `PrepareBatchEvent` refuses a reserved key as `event %d: %w` before anything is sent (`internal/store/prepare_batch_event.go:22-23`), and `errors.Is` finds `ErrReservedKey`. The MAPPING row for `Error::Prepare` covers kind and source. |
| `SAT/cancel_tests.rs::given_a_call_dropped_on_a_lock_when_the_runtime_stops_before_the_cancel_task_runs_then_the_connection_is_discarded` | No Go test (a goroutine cannot be dropped). It checks the MAPPING `withContextError` row: the connection is discarded "whether the request succeeded, failed or ran out of time". It is also the test of the cancel fix `11228d2`. |
| `SAT/cancel_tests.rs::given_connections_through_a_slow_tcp_relay_when_a_call_is_dropped_on_a_lock_then_the_cancel_reaches_the_server` | No Go test. It checks the cancel over TCP with a delayed connection. Its comment says it does not measure the 10 s deadline (`TIDY.md`, "2026-12-05, slice E2c"). |
| `SAT/cancel_tests.rs::given_a_call_dropped_on_a_lock_outside_a_runtime_then_its_connection_is_discarded_at_once` | No Go test. It checks the MAPPING `withContextError` row: "A future dropped outside a Tokio runtime ... the connection is discarded at once". |

None of the new tests asserts behaviour that contradicts Go source without a MAPPING row.

Missing: none. Weakened: none.

---

# Round 1

Commit: 06860f6f57abd1a043e6ba994baaa234aa9c8eef
Verdict: pass


Cold review of slice E2c (`gotoes-postgres`: the store's public append,
`DefaultOwner`/`EmptyOwner`, `with_clock`, `with_warning_handler` with
`Warning`/`NotifyFailure`, the new `Error` variants and `AppendError`,
`ConnectionSource::discard`, and the cancel on drop). Base `e162f16`; Go
reference `d9c89c7` (`postgresstore/append.go`, `append_statement.go`,
`store.go`, `config.go`, `validate.go`, `context_error.go`,
`notification_channel.go` and their tests); lib/pq v1.10.9.

`scripts/check full` (CARGO_BUILD_JOBS=4), run on this commit: exit 0
("full gate passed"; 1348 tests run, 1348 passed, 0 skipped, the
PostgreSQL setup script passed, so the database tests ran).

What I checked and found to hold: the public items in `public-items.txt`
and `public-surface.txt` match the approved rows of "The store's append
(slice E2c)" (`PostgresStore<S, C = SystemClock>`, `with_clock`,
`with_default_owner`, `with_warning_handler`, `DefaultOwner` and its
traits, `EmptyOwner` with `#[non_exhaustive]`, `Warning` and
`NotifyFailure` with `#[non_exhaustive]`, opaque `AppendError`, the five
new `Error` variants with `From`, `existing_seq`, kinds,
`ConnectionSource::Connection: 'static` and `discard`, the `tokio`
dependency with `rt` and `time`). `Error`'s texts for the duplicates are
Go's (`errors.go:77-79`, `:103-105`); `EmptyOwner`'s is Go's
(`validate.go:28-29`). The order of reports in `add_event_batch` follows
Go's `prepareBatch` (`append_statement.go:90-127`): a refusal by
`EventBatch::prepare` at position i is reported only after the earlier
events' as-written forms and keys are checked (`store/append.rs:95-107`
through `prepare_batch`, then `in_batch_duplicate_error` with the table
read for the earlier positions, as `inBatchDuplicateError` does). An empty
batch takes no connection. The guard is created with no await between
taking the connection and arming it, and is disarmed only after the
append (with its notification) returns; the rebinding of `connection`
after the guard makes the append's `Arc` drop first. The ported tests
name their Go tests and cover the rows' table of tests. No new
`#[expect]` or `#[allow]`; three `dead_code` expectations whose reason
no longer held were removed.

## Findings

1. **A cancel task that does not run to its end returns the connection to
   the pool, neither cancelled nor discarded.**
   `crates/gotoes-postgres/src/store/cancel.rs:82-87`. The spawned future
   owns `connection` and calls `discard(connection)` only as its last
   statement. If the future is dropped before that, the `S::Connection`
   is dropped normally, which for deadpool returns it to the pool
   (`deadpool` 0.13.1, `src/managed/object.rs:85-92`). Two ways this
   happens:
   - the runtime is shutting down: `Handle::try_current()` still
     succeeds, and `spawn` on a closed task list shuts the new task down
     at once, dropping its future (`tokio` 1.54.1,
     `src/runtime/task/list.rs:279-282`);
   - the task panics: `tokio::time::timeout` panics on a runtime built
     without the time driver ("A Tokio 1.x context was found, but timers
     are disabled", `src/runtime/driver.rs:124`), and the store's other
     code and `deadpool` (with no wait timeout set) need no time driver,
     so a runtime built with only `enable_io()` runs appends normally and
     fails only here. The panic is in a detached task, so nothing reports
     it, and unwinding drops the connection into the pool.
   `deadpool_postgres`'s default recycling (`RecyclingMethod::Fast`,
   `config.rs:314-315`; `lib.rs:156`) checks only `Client::is_closed()`.
   A connection whose backend still runs the dropped append's statement
   is therefore given out again. The next caller's statements queue
   behind that statement, and the dropped append commits when its lock
   goes. This contradicts the guard's documentation
   (`cancel.rs:19-23`: "and then discards the connection ... so that it
   is closed and never given out again, whether or not the request
   reached the server") and the `withContextError` row of `MAPPING.md`
   ("then it discards the connection through its source ... whether the
   request succeeded, failed or ran out of time"). Lib/pq marks the
   connection bad before it sends anything (`conn_go18.go:116-117`), so
   in Go it is never reused. How I know: the tokio and deadpool sources
   cited above, at the versions in `Cargo.lock`. No test covers a task
   that is dropped or panics. One fix: have the task own the connection
   through a value whose `Drop` calls `discard`, so that every exit from
   the task discards it.

2. **The constant's documentation says Go bounds more than it does.**
   `crates/gotoes-postgres/src/store/cancel.rs:12-14` says
   `watchCancelDialContextTimeout` is "the deadline Go gives the cancel
   request's dial and send". In lib/pq v1.10.9 the 10 s context goes only
   to `dial` (`conn_go18.go:123`, `:152`; `conn.go:400-433` uses it only
   for `DialContext`). The TLS step, the send and the read to EOF
   (`conn_go18.go:162-181`) have no deadline. `MAPPING.md` (the row of
   `withContextError`) says this correctly ("bounds only the dial of its
   request ... the bound on the rest is this port's"). The comment should
   say the same: the number is Go's, and bounding the whole request with
   it is this port's choice.

3. **(Does not block.) The port's own bound on the cancel request is
   not in the slice's list for the founder.** That one 10 s deadline
   covers the dial, TLS, send and read, where Go bounds only the dial.
   Go leaves the rest of the request unbounded, so the bound is a
   behaviour this port chose (CLAUDE.md: "Where Go leaves a behaviour
   open ... stop and report it"). The `MAPPING.md` row says so, but
   `TIDY.md`, "2026-12-05, slice E2c", lists only TLS (item 2), the
   discard (item 3) and the dropped warning (item 4) for decision 7. It
   should be listed there so the founder sees it with item 2.

## Notes (no finding)

- `ConnectionSource::discard` takes no `&self`, so a source that needs
  its own state to close a connection must reach that state through the
  connection. The row and the rows review accept this, because the
  cancel task cannot borrow the source. I note it because the trait is
  public.
- `store/append.rs:103-106`: the `Ok` branch of the second
  `append_batch(earlier)` call cannot be reached, because
  `prepare_batch` on the same events refuses the same repeat again. If
  it were reached, the events would be stored and the sequences dropped.
  It cannot happen as the code stands.
