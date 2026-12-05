Commit: 4b5bb082d1c740fcd052d37cedac252567aadafc
Verdict: capped

# Test adversary, slice E2c, re-stamp after a merge (no new round)

4b5bb08 merges origin/main (ad52644: M2, tidy-T7, K1 and the seventh
factoring report) into slice-E2c after round 2 on 9beae30. This is not a
third round; the cap of two rounds holds.

- **No change in the crate.** `git diff 9beae30 4b5bb08 -- crates/gotoes-postgres`
  is empty. The merge does change `crates/gotoes`, which this crate
  depends on, so the tests were run again.
- **The tests pass.** In a scratch worktree on 4b5bb08 (since removed),
  `cargo nextest run -p gotoes-postgres` passed 550 of 550.
- **The round-2 refusals still hold.** Each round-2 attempt was applied
  again, alone, to 4b5bb08 and run against the whole suite. Each is
  refused by the same test as on 9beae30: A1, A2, A3, A4, A6, A7, N1, N3,
  no cancel request, and `disarm` removed.
- **A5 still passes.** `CANCEL_DEADLINE` = `from_millis(10)` passed all
  550 tests. It remains the one survivor, class (a), so the verdict stays
  `capped`.
- **TIDY.md still holds A5's entry.** On 4b5bb08, `TIDY.md`
  "2026-12-05, slice E2c" item 13 records it: it names this report, the
  survivor A5, class (a) and verdict `capped`, and describes the test
  that would refuse it (the relay with a full listen backlog).

## Entries for TIDY.md

- `reviews/E2c/adversary.md`, A5, class (a): `CANCEL_DEADLINE` written as
  `Duration::from_millis(10)` passes every test. The test that would
  refuse it is a cancel test in `store_append_tests/cancel_tests.rs`
  whose relay stops accepting and fills its listen backlog after the
  store's first connection, then resumes accepting after about 300 ms.
  It then checks that the statement stops while the lock is held.
  `TIDY.md` already records this as item 13 of "2026-12-05, slice E2c".

---

# Round 2 (9beae30caeaa1e15afc8c08086b90e3e1bd3f35d, verdict capped)

Reviewed 9beae30 in a fresh detached worktree, which has since been
removed. Each attempt was applied alone and run with
`cargo nextest run -p gotoes-postgres --no-fail-fast` (550 tests,
PostgreSQL through the setup script). The unchanged commit passes.

Six of the seven round-1 survivors are now refused. One class (a)
survivor remains, A5, the cancel deadline in milliseconds. This is round
two, so the verdict is `capped`. A5 is already recorded in `TIDY.md`
("2026-12-05, slice E2c", item 13); its entry is below.

## Round-1 survivors

| Survivor | Class | Now |
|---|---|---|
| A1, clock read once (`&\|\| at`) | (a) | refused by `owner_and_clock_tests::given_a_sequence_taken_by_a_gap_marker_when_appended_then_the_retry_stores_the_clock_s_reading_for_it` |
| A2, `Error::Prepare` kind `Other` | (a) | refused by `store::tests::given_an_event_under_a_reserved_key_when_appended_then_the_error_keeps_the_refusal_s_kind_and_cause` |
| A3, `Error::Prepare` source `Some(error)` | (a) | refused by the same test |
| A4, `Error::Prepare` source `None` | (a) | refused by the same test |
| A5, `CANCEL_DEADLINE` = `from_millis(10)` | (a) | **passes**: 1 full-suite run and 10 runs of `cancel_tests`, all green |
| A6, `drop` in place of `discard` outside a runtime | (b) | refused by `cancel_tests::given_a_call_dropped_on_a_lock_outside_a_runtime_then_its_connection_is_discarded_at_once` |
| A7, `FromStr` trims | (b) | refused by `default_owner::tests::given_an_owner_or_none_when_made_then_any_text_but_the_empty_string_is_accepted` |

## New attempts

### N1. The task discards only when it ends (refused)

`Discarding::drop` does nothing, and the task takes the connection out of
`held` and calls `discard` after the request, as the round-1 code did.

```diff
-            drop(held);
+            let mut held = held;
+            if let Some(connection) = held.connection.take() {
+                discard(connection);
+            }
@@ impl<C> Drop for Discarding<C>
-        if let Some(connection) = self.connection.take() {
-            (self.discard)(connection);
-        }
+        let _ = self.discard;
```

Refused by
`cancel_tests::given_a_call_dropped_on_a_lock_when_the_runtime_stops_before_the_cancel_task_runs_then_the_connection_is_discarded`.

### N2. `held` is not moved into the task (passes; changes nothing observable)

```diff
-        let held = Discarding {
+        let _held = Discarding {
@@
-            drop(held);
+            let _ = &discard;
```

Every test passed. The connection is now discarded when the task is
spawned, before the cancel request is sent. This is round 1's "discard,
then cancel". The request travels on a connection of its own, and the
backend does not notice the closed socket while it waits on the lock, so
the caller sees the same result. It is not counted.

### N3. The first attempt reuses the preparation's time (refused)

```diff
+        let at = parts.clock.now();
+        let first = std::sync::atomic::AtomicBool::new(true);
         let mut context = BatchContext::new(
             parts.default_owner.as_str(),
-            parts.clock.now(),
+            at,
@@
-            .append_batch(&prepared, &|| parts.clock.now())
+            .append_batch(&prepared, &|| if first.swap(false, SeqCst) { at } else { parts.clock.now() })
```

Refused by the A1 test above: the stored time is the clock's reading 1,
and the test expects reading 2.

### Round-1 refusals, rechecked

- No cancel request: refused by all three lock tests (the dropped-future
  test, the deadline test and the TCP-relay test). Each now fails within
  `WAIT`, because the statement never stops while the lock is held.
- `guard.disarm()` removed: refused by
  `given_appends_that_return_when_the_pool_is_used_again_then_their_connection_is_reused`
  and two `statement_cache_tests`.

## The cancel flake, re-measured

On 9beae30, `cargo nextest run -p gotoes-postgres cancel_tests` failed
0 of 40 runs, and the full suite failed 0 of 10. In round 1 the cancel
tests failed 3 of 30 runs. `after_the_lock` now waits, with the lock
held, until the statement has stopped.

## Class (c) variants that passed

None.

## Entries for TIDY.md

- `reviews/E2c/adversary.md`, round 2, A5, class (a): `CANCEL_DEADLINE`
  written as `Duration::from_millis(10)` passes every test. `TIDY.md`
  ("2026-12-05, slice E2c", item 13) already records it as not refusable
  in-process. I have not tried the following, so it is only a suggestion.
  The test that would refuse it sends the store's connections through a
  local TCP relay that, after the store's first append, stops calling
  `accept` and fills its listen backlog. While the backlog is full, Linux
  drops new SYNs, so the cancel request's TCP connection cannot open for
  about a second (the SYN is retried). The relay resumes accepting after
  about 300 ms. The test then checks, as
  `given_connections_through_a_slow_tcp_relay_when_a_call_is_dropped_on_a_lock_then_the_cancel_reaches_the_server`
  does, that the statement stops while the lock is held. With a 10 s
  deadline the request reaches the server after the retried SYN; with
  10 ms it is never sent. If this works, item 13's claim that no
  in-process test can refuse A5 is wrong.

---

# Round 1 (06860f6f57abd1a043e6ba994baaa234aa9c8eef, verdict fail)

Reviewed 06860f6 against base e162f16, in a detached worktree. Each
attempt was applied alone and run with
`cargo nextest run -p gotoes-postgres --no-fail-fast` (492 tests,
PostgreSQL through the setup script). The unchanged commit passes.

Seven wrong implementations passed: five of class (a) and two of class (b).
The slice also has a flaky test (see "The cancel tests are flaky" below):
across 40 runs of the unchanged commit it failed 3.

## Wrong implementations that passed

### A1. The creation time is read once, not on each attempt (class a)

```diff
--- a/crates/gotoes-postgres/src/store/append.rs
+++ b/crates/gotoes-postgres/src/store/append.rs
@@ add_event_batch
+        let at = parts.clock.now();
         let mut context = BatchContext::new(
             parts.default_owner.as_str(),
-            parts.clock.now(),
+            at,
             random_seq_ref_marker,
         );
@@
-            .append_batch(&prepared, &|| parts.clock.now())
+            .append_batch(&prepared, &|| at)
```

No test caught it. In Go, `runAppendStatement` calls `time.Now()` on
each attempt, and the doc comment on `add_event_batch` says the same. With
this variant, an append retried after a gap marker took its sequence
stores the time of the first attempt. Retries happen when concurrent
writers race the gap filler, so applications reach this. Every store test
uses `FixedClock`, and the E2b retry tests use `fixed_now()`, so no test
reads the clock more than once.

Needed: a store test whose clock gives a later time on each read (for
example, one second more each time) and whose next sequence is already
held by a gap marker, as in `retry_tests.rs`. The test checks that the
stored `created` is the clock's second reading for the event's data, not
its first.

### A2. `Error::Prepare` reports kind `Other` (class a)

```diff
--- a/crates/gotoes-postgres/src/error.rs
+++ b/crates/gotoes-postgres/src/error.rs
@@ impl StoreError for Error
-            Self::Prepare(error) => error.kind(),
+            Self::Prepare(_) => StoreErrorKind::Other,
```

No test caught it. A `PrepareError` can have kind `InvalidSeqRef` (a
reference to a later event, or a marker problem) or a reserved-key kind.
Applications sort errors by these kinds through the `StoreError` helpers.
I checked that a batch whose first event refers to event 1 returns
`Error::Prepare` with kind `InvalidSeqRef` from the store. No test asserts
the kind of an `Error::Prepare`.

Needed: a test, through the store or as an `error::tests` unit test with
a refused reference, that asserts
`error.kind() == StoreErrorKind::InvalidSeqRef` for an `Error::Prepare`.
Add a reserved-key case for its kind as well.

### A3. `Error::Prepare` returns itself as its source (class a)

```diff
--- a/crates/gotoes-postgres/src/error.rs
+++ b/crates/gotoes-postgres/src/error.rs
@@ impl std::error::Error for Error
-            Self::Prepare(error) => error.source(),
+            Self::Prepare(error) => Some(error),
```

No test caught it. The type's doc comment says `source` is the source of
the error held, because `Display` already writes the held error. With this
variant, a caller that walks the chain, for example with anyhow's `{:#}`,
prints the refusal twice. Wrapping an inner error as `Some(inner)` is the
usual Rust pattern, so an author could easily write this by habit.

### A4. `Error::Prepare` has no source (class a)

```diff
-            Self::Prepare(error) => error.source(),
+            Self::Prepare(_) => None,
```

No test caught it. This variant drops the wrapped cause of a refusal: the
payload's encode error (`failed to marshal payload: ...`) or the
`SeqRefError` of a marker refusal.

Needed for A3 and A4: one test that takes an `Error::Prepare` whose cause
wraps an error. Either append, through the store, a payload whose
`Serialize` fails, or make a marker refusal. The test asserts that
`error.source()` is the wrapped error (by its text), so it is neither the
`PrepareError` nor `None`. `error/tests.rs` tests `source` this way for
`Error::Append`; `Error::Prepare` needs the same test.

### A5. The cancel request's deadline is 10 ms, not 10 s (class a)

```diff
--- a/crates/gotoes-postgres/src/store/cancel.rs
+++ b/crates/gotoes-postgres/src/store/cancel.rs
-const CANCEL_DEADLINE: Duration = Duration::from_secs(10);
+const CANCEL_DEADLINE: Duration = Duration::from_millis(10);
```

No test caught it. It failed 2 of 15 runs of `cancel_tests`, which is the
flake rate of the unchanged commit (below). Writing the wrong unit is a
careless typo. With this variant, against any server whose cancel round
trip takes more than 10 ms, a remote server for example, the request is
dropped before it is sent. A dropped append's statement then runs once
its lock is released and stores the event, which the documentation says
normally does not happen. The test cluster is on a local socket, where
the request takes far less than 10 ms.

Needed: a cancel test whose connections reach the server through a local
TCP relay that delays each new connection by, say, 200 ms. The test
drops the append and checks that nothing is stored, as
`given_a_call_blocked_on_a_lock_when_its_future_is_dropped_then_the_statement_is_cancelled`
does. That relay delay is the only way a test can tell a deadline in
milliseconds from one in seconds.

### A6. Outside a runtime, the connection goes back to the pool (class b)

```diff
--- a/crates/gotoes-postgres/src/store/cancel.rs
+++ b/crates/gotoes-postgres/src/store/cancel.rs
         let Ok(runtime) = tokio::runtime::Handle::try_current() else {
-            discard(connection);
+            drop(connection);
             return;
         };
```

The full suite failed with this variant in 3 of 12 runs, each time with
the cancel-test assertion of the flake below. That assertion runs inside a
runtime and does not touch this branch, so no test refused the variant.
With this variant, a connection that may still be running the dropped
append's statement goes back to the pool, and its next user queues behind
that statement. The branch is reached only when a future that has been
polled is armed and then dropped on a thread with no Tokio runtime, which
is unusual. That makes it class (b).

Needed: a test that polls an append until its statement waits on the
lock, moves the boxed future to a `std::thread` and drops it there, and
then checks that the pool has discarded its connection
(`pool.status().size == 0`).

### A7. `DefaultOwner::from_str` trims (class b)

```diff
--- a/crates/gotoes-postgres/src/default_owner.rs
+++ b/crates/gotoes-postgres/src/default_owner.rs
     fn from_str(owner: &str) -> Result<Self, EmptyOwner> {
-        Self::try_from(owner)
+        Self::try_from(owner.trim())
```

No test caught it. `TryFrom` is tested with `" "`, but `FromStr` is
tested only with `"tenant-1"` and `""`. With this variant, `" ".parse()`
is refused and `" tenant-1 ".parse()` loses its spaces. Go does not trim
`Config.Owner`. Owners with surrounding whitespace are rare, so this is
class (b).

Needed: in
`given_an_owner_or_none_when_made_then_any_text_but_the_empty_string_is_accepted`,
parse the same three accepted texts through `FromStr` (`" "` included)
and assert that the text is kept exactly.

## Attempts that the tests refused

| Attempt | Refused by |
|---|---|
| `Error::Append` source is `Some(error)` | `error::tests::given_an_append_failure_then_the_public_error_keeps_its_text_source_and_kind` |
| No cancel request, connection still discarded | both `cancel_tests` lock tests (statement not cancelled) |
| The rebinding `let connection = connection;` after the guard removed, so the guard's `Arc` is not the last | both `cancel_tests` lock tests (connection never discarded) |
| `Pool::discard` drops the `Object` without `Object::take` | both `cancel_tests` lock tests |
| `guard.disarm()` removed | `given_appends_that_return_when_the_pool_is_used_again_then_their_connection_is_reused`, two `statement_cache_tests` |
| Disarmed only on success (`append_batch(..).await?` before `disarm`) | `given_appends_that_return_..._reused` and both lock tests |
| `duplicate_seq` maps every `sequence <= 0` to `None` | `given_an_identity_that_gives_a_sequence_below_one_when_appended_then_it_is_refused` |
| Warning's sequence is the batch's first, not its highest | `given_pg_notify_fails_when_ten_events_are_appended_then_one_warning_names_the_highest_sequence_and_the_batch_size` |

## Attempts that change nothing observable (not counted)

- `refusal`: `Err(PrepareRefusal::Error(_)) => Error::Prepare(refusal)`.
  Every test passed. The arm cannot be reached through the public API.
  `gotoes` prepare already locates each marker (`PrepareCause::Markers`)
  and refuses a reference to the event's own position or a later one
  (`BatchIndexOutOfBounds`), and those are the only ways
  `seq_refs_as_written` can fail. I checked this with a batch whose first
  event refers to event 1, followed by a refused event: the store returns
  `Error::Prepare` at position 0 both with and without the variant.
- `AppendError::kind`: `Failure::Prepare { .. } => InvalidSeqRef`. Every
  test passed. The source of `Failure::Prepare` is a `SeqRefError`, whose
  kind is always `InvalidSeqRef`.
- `CancelOnDrop`'s task discards the connection before it sends the cancel
  request, not after. Every test passed. The request travels on a
  connection of its own and reaches the backend either way, and the
  backend does not notice the closed socket while it waits on the lock.
  The caller sees the same result.

## Class (c) variants that passed

None.

## The cancel tests are flaky

On the unchanged commit,
`cargo nextest run -p gotoes-postgres cancel_tests` failed 3 of 30 runs,
each time with
`AddEvent|AddEventBatch: the cancelled statement stored nothing`
(`left: ["before", "dropped"]` or `["before", "late"]`). The full suite
failed in none of 10 further runs. When I added a 300 ms pause at the
start of `after_the_lock`, before the `ROLLBACK`, it failed 0 of 30 runs.
So the cancel request is sent, but the test releases the lock before the
backend has acted on the request. The backend then takes the lock, the
`INSERT` completes, and the pending cancel is cleared before the next
command. `await_connection_discarded` waits only until the request has
been sent.

Before the `ROLLBACK`, `after_the_lock` should wait (with `WAIT` as its
deadline) until no client backend is waiting on a lock for the table, or
run `await_no_statement_on` there. A variant that sends no cancel would
still fail that wait at `WAIT`. As it stands, the gate fails about one run
in ten of the two cancel tests for no fault in the code. A variant that
fails at the same rate, such as A5, cannot be told apart from correct
code.
