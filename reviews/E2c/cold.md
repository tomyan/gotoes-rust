Commit: 4b5bb082d1c740fcd052d37cedac252567aadafc
Verdict: pass

# Round 3 (re-confirm after a merge) on 4b5bb08

4b5bb08 merges origin/main (ad52644: slice M2, tidy-T7, K1's
`gotoes-client` and the seventh factoring review) into slice-E2c. The
branch's own parent is 5cd9a6f. Since 9beae30 that parent adds only review
documents and a one-line TIDY.md change.

`scripts/check full` (CARGO_BUILD_JOBS=4), run on this commit: exit 0
("full gate passed"; 1553 tests run, 1553 passed, 0 skipped; the
PostgreSQL setup passed).

## E2c's own files are unchanged by the merge

- **`crates/gotoes-postgres`.** `git diff 9beae30 4b5bb08 -- crates/gotoes-postgres`
  is empty: no change to E2c's code, tests, `Cargo.toml`,
  `public-items.txt` or `public-surface.txt`.
- **`MAPPING.md`.** Every hunk of `git diff 9beae30 4b5bb08 -- MAPPING.md`
  is in Area M, lines 173-230: M1's rows reshaped by M2, and M2's new
  section "The live half and the store traits". Area E, including "The
  store's append (slice E2c)", is unchanged.
- **`TIDY.md`.** This was the only conflict. The section "2026-12-05,
  slice E2c" in 4b5bb08 is identical to the one in 5cd9a6f, items 1 to
  13. M2's section follows it.

## Nothing merged conflicts with E2c's code or rows

The merge changes these library files in `gotoes`:
- `non_empty.rs` is new. The `given` helper moved there from
  `prepare.rs` unchanged, and `Origin::with_agent`,
  `Filter::with_namespace` and the agent decoder now call `non_empty`,
  which does the same as before.
- `seq_ref/markers.rs`: `draw_marker` and `marker_from_random_bits` become
  private, and their tests moved under the module. `random_seq_ref_marker`,
  which E2c's store passes to `BatchContext`, is unchanged.
- `health.rs` and `health/go_name.rs`: a private `GoName` trait.
- Doc comments only in `store_error.rs` and `markers.rs`.

The store traits, `EventBatch`, `PreparedEvent`, `BatchContext`, `Clock`,
`Seq`, `PrepareError` and `IdempotencyConflictReason` are not in the diff.
The only change to `gotoes`'s `public-surface.txt` is the two `GoName`
impl lines. M2 implements `EventStore` for `MemoryStore`, with
`add_event_batch(&self, batch: EventBatch)`. That is the shape E2c's
inherent methods copy, so the trait E2c's rows refer to still has that
shape.

## Findings

None.


# Round 2 (confirm pass) on 9beae30

What I reviewed: `git diff 06860f6 9beae30`, the merge a5bb169 (origin/main
3718020, slice E4) by its combined diff (`git show --cc`), 11228d2 (the
fixes) and 9beae30 (the adversary's tests).

`scripts/check full` (CARGO_BUILD_JOBS=4), run on this commit: exit 0
("full gate passed"; 1406 tests run, 1406 passed, 0 skipped; the
PostgreSQL setup passed).

## The earlier findings

1. **Fixed.** `crates/gotoes-postgres/src/store/cancel.rs:85-115`. The
   spawned task now owns the connection through `Discarding`, whose `Drop`
   calls the source's `discard`. The async block captures `held`, and the
   task ends with `drop(held)`. So the connection is discarded:
   - when the task ends;
   - when it panics, because unwinding drops the future's state;
   - when it is dropped before it is polled, as tokio does with a task
     spawned onto a runtime that is shutting down.

   A new test,
   `given_a_call_dropped_on_a_lock_when_the_runtime_stops_before_the_cancel_task_runs_then_the_connection_is_discarded`
   (`cancel_tests.rs`), tells the two versions apart. It drops a
   current-thread runtime before the task is polled and then checks that
   the pool's size is 0. Under round 1's code the dropped `Object` went
   back into the pool, so the size would be 1. The guard's documentation
   (`cancel.rs:21-26`) now says what the code does.
2. **Fixed.** `cancel.rs:12-17` now says that lib/pq's 10 s bounds only
   the dial (`conn_go18.go:123,152`), that the TLS step, send and read have
   no deadline (`:162-181`), and that bounding the rest is this port's
   choice. This matches lib/pq v1.10.9 and the `MAPPING.md` row.
3. **Addressed.** `TIDY.md`, "2026-12-05, slice E2c", item 10, gives the
   whole-request deadline to the founder. Item 13 records that no
   in-process test can tell a 10 ms deadline from a 10 s one.

## The merge (a5bb169)

Each conflict was resolved so that both slices keep their parts:
- **Store fields.** `StoreParts` keeps E2c's `clock`, `default_owner` and
  `warnings` beside E4's `watermark`, and `with_clock` moves the
  watermark with the rest.
- **Watermark methods.** They are now on
  `impl<S: ConnectionSource, C> PostgresStore<S, C>`, and stay
  crate-private.
- **Dead-code expectation.** E4's `dead_code` expectation moved from the
  field to `mod watermark`. Its reason still holds: only tests call those
  methods.
- **`tokio` features.** The crate now asks for `rt`, `sync` and `time`,
  with a comment naming both slices.
- **Public surface.** The re-exports in `public-items.txt` and
  `public-surface.txt` match E2c's rows. E4 adds no public item.
- **`MAPPING.md`.** The diff since round 1 leaves every row of "The
  store's append (slice E2c)" unchanged. It adds E4's section and E4's
  changes to other rows, which come from main.
- **E4's clock.** E4's watermark methods still take a `now` function
  rather than the store's new clock. That is crate-private, and `TIDY.md`
  item 11 records it for slice E3 or E5.

## The adversary's tests (9beae30)

- **Clock on a retry.** The `SteppingClock` retry test fits Go's
  `appendBatch`, which reads `time.Now()` on each attempt. The reads are:
  read 0 prepares the batch, read 1 is the attempt that lost its
  sequence, and read 2 is stored, giving `10:00:02`.
- **Reserved key.** The test's expected text, `event 0: ...`, is Go's
  wrapping in `internal/store/prepare_batch_event.go:23`. The `prepare
  event %d` texts (`:39`, `:43`) apply to the other refusals, as round 1's
  aggregate-ID test shows.
- **Cancel tests.** `after_the_lock` now waits for the dropped statement
  to stop while the lock is still held. Only a cancel stops it, so the
  cancel tests are stricter than before.
- **Remaining tests.** The no-runtime drop test, the slow TCP relay test
  and the `FromStr` cases test what their comments say. Each wait is
  bounded by `WAIT`.
- **Dev-dependency.** Adding `io-util` to the dev-dependencies affects
  tests only.

## Findings

None.

# Round 1 on 06860f6 (verdict then: fail)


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
