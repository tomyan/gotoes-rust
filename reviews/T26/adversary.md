Commit: 07bcfe8e6cf9d67910566778fbd4ea8028e0a24c
Verdict: fail

# Adversary review, slice T26, round 1

Base `0de3613e`, reviewed commit `07bcfe8e`. Go reference `8fb72a1` (Go has
no Durable Object store; the listener and kit items are Rust-only tests).

I worked in a scratch worktree with its own `CARGO_TARGET_DIR` and
`CARGO_BUILD_JOBS=4`. Each attempt was run with
`timeout 900 cargo nextest run --workspace --all-targets` (3555 tests, all
passing on the unchanged commit; the PostgreSQL setup script ran), and the
attempts on `run`, `earliest_expiry` and the Worker-only code also with
`timeout 900 node scripts/workers-check.mjs` (worker-build 0.10.0, node
modules linked from the main tree; every check passed on the unchanged
commit). "Passed" below means both exited 0.

## Summary

| # | Wrong implementation | Result | Class |
|---|---|---|---|
| V1 | `earliest_expiry`: nanoseconds added to the seconds, not decoded by `row::at` | **passed** (nextest and workers) | (b) |
| V3 | `run`: a refused alarm after a successful run ignored | **passed** (nextest and workers) | (b) |
| V4 | `run`: on a failed run, the retry's refusal returned in place of the run's error | **passed** (nextest and workers) | (b) |
| V5 | `run`: next alarm by `ask` in place of `rearm` | nextest passed; caught by workers `alarm-own` and `alarm-record` of `alarm-fire-keep` | |
| V6 | `sql::accepted`: a row that failed is dropped (`map_or(false, ..)`) | caught: 6 `gotoes-sqlite` `storage_tests` | |
| V7 | `event_columns!`: `actor` and `agent` swapped | caught: `gotoes-sqlite` `append::tests` and others | |
| V8 | `sql::storage`: detail prefixed | caught: 29 test runs | |
| T1-T22 | each `table!(x)` in `common/` and `store.rs`, one at a time, as the bare `"x"` | each caught: `table_names_tests::given_every_statement_then_each_names_tables_only_with_the_gotoes_prefix` | |
| L6 | listener: connect time read before `reconnect` | caught: both `..._lost_4_s_later_then_the_next_reconnect_comes_6_s_later` tests | |
| L6n | listener: connect time read at the start of the attempt that connects | caught: `given_a_reconnect_whose_handshake_took_5_s_...` only | |
| K1 | `ready_now`: a waker that panics when woken | caught: `given_a_future_that_wakes_itself_and_is_ready_then_its_output_is_returned` (and the pending one) | |
| W1 | Worker `list()`: only the `check` stage of `Calls::Runs` listed | **passed** (workers) | (c) |
| W3 | runner: the `record` stage not run | **passed** (workers) | outside the classes, see below |

## Variants of class (a) or (b) that passed

### V1 (b): the earliest expiry's nanoseconds added to its seconds

The decoding before the slice, put back:

```diff
-    let expires = (columns.integer()?, columns.integer()?, 0);
-    row::at(expires).map(Some).map_err(|error| match error {
-        Error::Storage { detail } => Error::Storage {
-            detail: format!("the earliest expiry is not a time: {detail}"),
-        },
-        other => other,
-    })
+    let seconds = i128::from(columns.integer()?);
+    let nanos = i128::from(columns.integer()?);
+    OffsetDateTime::from_unix_timestamp_nanos(seconds * 1_000_000_000 + nanos)
+        .map(Some)
+        .map_err(|error| Error::Storage {
+            detail: format!("the earliest expiry is not a time: {error}"),
+        })
```

Neither nextest nor the workers stage caught it. It differs only for a row
whose `expires_nanos` is outside 0 to 999,999,999, which the store never
writes: it sets an alarm at the carried time where the slice's code refuses
the row, as every other read of a stored time does (TIDY.md "2027-01-01,
slice T26", new entry 2). Class (b): an easy way to write the function (it
was the code until this slice), visible only on a database the store did
not write.

**Test needed:** in `gotoes-durableobject/src/store/tests.rs`, an
`Answering` row of `(seconds, 1_000_000_000)` and one of `(seconds, -1)`,
each giving `Err(Error::Storage { detail })` with `detail` starting "the
earliest expiry is not a time".

### V3 (b): a refused alarm after a successful run ignored

```diff
         Ok(next) => {
             let next = next.and_then(alarm::alarm_at);
-            alarm.rearm(next).await?;
+            let _ = alarm.rearm(next).await;
             Ok(next.and_then(alarm::time_of))
         }
```

Not caught. `run_alarm` documents "Also `Error::Storage` when the storage
refuses the alarm"; this variant returns `Ok(Some(..))` with no alarm set,
so the application is told the next alarm is set when it is not. The
fake `AlarmSet` in `store/run_tests.rs` never refuses, and no workers check
makes `run_alarm`'s `getAlarm` or `setAlarm` fail (`alarm-refused` makes an
append's `setAlarm` fail). Class (b), as DO3 classed its analogues V25 and
N11: it differs only when the object's storage refuses the alarm call. Now
that `run` is generic over `AlarmStorage`, the test is native and cheap.

**Test needed:** in `store/run_tests.rs`, an alarm storage whose `set`
fails with `Error::Storage { detail: "alarm refused" }`; `run` on a due
quote and a later one returns that error, and the due quote is erased.

### V4 (b): the retry's refusal returned in place of the run's error

```diff
         Err(error) => {
-            let _retry_reported_as_the_run = alarm.rearm(alarm::retry_at(now)).await;
+            alarm.rearm(alarm::retry_at(now)).await?;
             Err(error)
         }
```

Not caught. When the erasure or the read fails and the retry's alarm is
refused too, the variant reports the alarm's refusal and loses the run's
own error, which the code's binding name (`_retry_reported_as_the_run`)
and the doc ("either way the alarm is set ...") say is what is reported.
Class (b): only when two storage calls fail in one run; an easy way to
write it with `?`.

**Test needed:** in `store/run_tests.rs`, `Refuse::EarliestExpiry` (or
`Refuse::Delete`) with the refusing alarm storage of V3: `run` returns
`Err(Error::Storage { detail: "read refused" })` (or "delete refused").

## Caught, with a remark

V5 (the next alarm asked for with `ask`, skipping the read afresh that
`rearm` does) passed nextest and was caught only by the workers stage
(`alarm-own`: the later alarm set behind the store's back was left;
`alarm-record` of `alarm-fire-keep`: no alarm after the fired one). The
gate runs that stage, so it is caught; `store/run_tests.rs` could refuse it
natively with the test it already has for N2, on the success path: the
fired alarm deleted, then `run` on a due quote and a later one sets the
later one's alarm.

```diff
-            alarm.rearm(next).await?;
+            if let Some(at) = next {
+                alarm.ask(at).await?;
+            }
```

L6n, the narrower form of T25's L6, refused by the new listener test only:

```diff
-        (client, messages) = reconnect(&target).await;
-        connected_at = target.clock.instant();
+        (client, messages, connected_at) = reconnect(&target).await;
 ...
-async fn reconnect<C: Clock>(target: &Target<C>) -> (Client, Messages) {
+async fn reconnect<C: Clock>(target: &Target<C>) -> (Client, Messages, Instant) {
     let mut wait = MIN_RECONNECT;
     loop {
+        let started = target.clock.instant();
         match attempt(target).await {
-            Ok(connected) => return connected,
+            Ok((c, m)) => return (c, m, started),
```

The other caught diffs: V6 `.map_or(true, |event|` to `.map_or(false,
|event|` in `sql/read.rs`; V7 `expires_offset, actor, agent, data` to
`expires_offset, agent, actor, data` in `common/mod.rs`; V8 `detail:
error.to_string()` to `detail: format!("storage: {error}")` in `sql.rs`;
T1 to T22 `table!(x)` to `"x"` on each line of `sql.rs`, `sql/schema.rs`
and `store.rs` in turn; K1 `Waker::noop()` in `ready_now` replaced with an
`Arc<impl Wake>` whose `wake` panics.

## Class (c) variants that passed

### W1 (c): the Worker's list drops the staged calls

```diff
-            Calls::Runs(runs) => runs.to_vec(),
+            Calls::Runs(runs) => runs.iter().filter(|run| matches!(run.stage, Stage::Check)).copied().collect(),
```

The workers stage passed with `alarm-arm` (twice), `alarm-record` (twice),
`reopen-write` and `reopen-read` not run at all. It needs a deliberate
filter, so (c). **Test that would refuse it:** the runner failing hard
when any stage of `STAGES` has no call (today every stage has at least
one), or a native test of `list()` in the Worker crate comparing its lines.

## Outside the classes: the runner skipping a stage

### W3: the runner does not run the `record` stage

```diff
-      await each(server.base, listed.get("record"), record);
```

The workers stage passed: the alarm handlers' records were never read.
This is not a wrong implementation of the crates (no application result
changes), so it does not count toward the verdict; it is a way the gate
can lose checks silently that a careless edit of the runner could make.
The same guard as W1 (every stage in `STAGES` must have been listed and
run; `calls` already fails hard on a missing `check` stage) refuses it.

## Verdict

Fail: three class (b) variants passed (V1, V3, V4). Tests needed:

- V1: `store/tests.rs`, `earliest_expiry` on nanoseconds 1,000,000,000
  and -1 gives `Error::Storage` with the "the earliest expiry is not a
  time" prefix.
- V3: `store/run_tests.rs`, a refused `set` after a successful erasure is
  `run`'s error.
- V4: `store/run_tests.rs`, a refused `set` of the retry after a refused
  read (or delete) leaves the read's (or delete's) error as `run`'s.
