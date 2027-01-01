Commit: deb4d57c17ff6f72f3a3185d7351bd1d1eae5e96
Verdict: capped

# Adversary review, slice DO3, round 2

Base `3563ea94`, reviewed commit `deb4d57c`. Round 1 (at `bd425306`) had
verdict fail, with survivors V12, V19b, V18, V24 (class a) and V16, V26,
V11, V25, V20 (class b). This is round two, the last (rounds are capped at
two), so a class (a) or (b) survivor gives `capped`.

I worked in a scratch worktree with its own `CARGO_TARGET_DIR` and
`CARGO_BUILD_JOBS=4`. For each attempt I ran
`cargo nextest run -p gotoes-durableobject --all-targets` (85 tests) and
`node scripts/workers-check.mjs` (worker-build 0.10.0, `wrangler dev
--local`), each under `timeout`. Both passed on the unchanged commit.
"Caught" names the check that failed; "passed" means nextest and the
workers stage both exited 0.

## Summary

| # | Wrong implementation | Result | Class |
|---|---|---|---|
| V12 | `Sql::transaction`: `body(self)`, no transaction | caught: `rollback` (events stored `[1]`) | |
| V19b | `WorkersSleep::poll`: steps rounded up to whole seconds | caught: `clock` (waited 1.002 s) | |
| V18 | store `Debug`: `.finish()` | caught: `append` | |
| V24 | `health().since` 1970-01-01 | caught: `append` | |
| V16 | `run_alarm`: no retry alarm after a failed run | caught: `retry` | |
| V26 | `add_event_batch`: alarm asked after the append | caught: `rollback` (alarm `None`) | |
| V11 | `get`: refused `getAlarm` read as no alarm | **passed** | (b) |
| V25 | `set`: refused `setAlarm` ignored | **passed** | (b) |
| V20 | `WorkersSleep::poll`: ready after the first step | **passed** | (b) |
| N1 | `Sql::transaction`: commits when the body fails, returns the body's error | caught: `rollback` | |
| N2 | `run_alarm`: retry with `ask` in place of `rearm` | **passed** | (b) |
| N3a | `run_alarm`: retry two `INTERVAL`s on | caught: `retry` | |
| N3b | `run_alarm`: retry at now (one `INTERVAL` early) | caught: `retry` | |
| N4 | `run_alarm`: erasure's error ignored | **passed** | (b) |
| N8 | `WorkersSleep::poll`: one `Delay` of everything left, no `i32::MAX` step | **passed** | (b) |
| N9 | `WorkersSleep::poll`: a `Delay` made for a sleep of zero | caught: `clock`, and nextest | |
| N11 | `add_event_batch`: a refused alarm ignored | **passed** | (b) |
| N12 | `OpenOptions::open`: `check_seed` after `prepare` | caught: `seed` | |
| N13 | `OpenOptions::open`: `last_seq: SEQ_LIMIT - 1` | caught: `cap`, `integers` | |
| N16 | `run_alarm`: next expiry read before the erasure | **passed** | **(a)** |
| N17 | `run_alarm`: erasure's error returned by `?`, no retry | **passed** | (b) |

Every round-1 survivor the new checks were written for is now caught (V12,
V16, V18, V19b, V24, V26). V11, V25 and V20 still pass, as TIDY.md
"2027-01-01, slice DO3" item 13 says. Of the new attempts, one class (a)
variant (N16) and five class (b) variants (N2, N4, N8, N11, N17) pass.

## Variants of class (a) or (b) that passed

### N16 (a): the next expiry read before the erasure

```diff
--- a/crates/gotoes-durableobject/src/store.rs
+++ b/crates/gotoes-durableobject/src/store.rs
-                erase_expired_at(&mut *database, now).and_then(|_| earliest_expiry(&*database))
+                earliest_expiry(&*database).and_then(|next| erase_expired_at(&mut *database, now).map(|_| next))
```

No check caught it. On every run that erases something, `run_alarm`
returns the alarm time of an event it has just erased (a past time), not
the next one, and sets the alarm at that past time. The alarm then fires
again at once; the second run finds nothing due and returns the right
time. `alarm-record` passes because the handler's second run overwrites
the record of the first. An application that reads `run_alarm`'s answer
(its documentation tells one that uses the alarm to keep the earlier of
the two) gets a wrong time on every alarm that erases events, and each
such alarm runs twice. Reading the next expiry first is an easy ordering
mistake.

A probe check in the scratch Worker showed it. It stored an event due
10 s ago (past the margin) and one expiring in an hour, then called
`run_alarm`:

- Unchanged commit: `Ok(Some(alarm_for(hour)))`.
- N16: `Ok(Some(<the due event's alarm, about now>))`.

**Test needed:** a workers check that stores a due event and one
expiring in an hour, calls `run_alarm` directly and compares its answer
with `alarm_for(hour)` (or `alarm-record` keeping every run of the
handler and requiring exactly one).

### N2 (b): the retry asked for, not rearmed

```diff
-                    let _retry_reported_as_the_run = self.alarm.rearm(alarm::retry_at(now)).await;
+                    if let Some(retry) = alarm::retry_at(now) { let _retry_reported_as_the_run = self.alarm.ask(retry).await; }
```

The `retry` check did not catch it. In `retry` the store's alarm is still
set an hour on, so `ask` moves it earlier, as `rearm` would. In the real
`alarm()` handler the alarm that fired was set by this store and is gone:
`ask` still takes the store's record of that past alarm as set and makes
no call, so no retry alarm is set. The result is V16's, but only when the
erasure or the read of the next expiry fails.

Probe: the store set an alarm 10 s on; `deleteAlarm` removed it (as the
platform does after it fires); `expires_nanos` was set to `1.5`; then
`run_alarm`. Unchanged commit: `Err`, alarm one `INTERVAL` on. N2: `Err`,
alarm `None`.

**Test needed:** that check: `retry` with the alarm the store set deleted
before `run_alarm`, requiring the alarm one `INTERVAL` on.

### N4 (b): the erasure's error ignored

```diff
-                erase_expired_at(&mut *database, now).and_then(|_| earliest_expiry(&*database))
+                let _ = erase_expired_at(&mut *database, now);
+                earliest_expiry(&*database)
```

### N17 (b): the erasure's error returned with no retry

```diff
             let next = {
                 let mut database = self.inner.database();
-                erase_expired_at(&mut *database, now).and_then(|_| earliest_expiry(&*database))
+                erase_expired_at(&mut *database, now)?;
+                earliest_expiry(&*database)
             };
```

Neither was caught. `retry` makes only the read of the next expiry fail:
its damaged row expires in an hour, so the erasure does not read it. No
check makes the erasure itself fail. N4 reports a failed erasure as `Ok`.
N17 is an easy way to write the function: the erasure's failure returns
before the retry is set, so when the alarm that fired is gone, erasure
stops until an append asks for an alarm again. Both happen only when the
storage refuses the erasure.

Probe: a due event and one expiring in an hour, the alarm deleted, a
trigger `BEFORE DELETE ON gotoes_events ... RAISE(ABORT, 'delete
refused')`, then `run_alarm`. Unchanged commit: `Err(Storage ... delete
refused ...)`, and the alarm one `INTERVAL` on. N4: `Ok(Some(..))`. N17:
`Err`, alarm `None`.

**Test needed:** that check: a refused delete makes `run_alarm`
`Error::Storage`, and the alarm is then one `INTERVAL` on, with the alarm
deleted beforehand. This is also the one check that would show the
erasure's rollback in workerd.

### V11, V25 and N11 (b): refused alarm calls swallowed

V11 and V25 are round 1's diffs on `alarm/storage.rs` (`get` reads a
refused `getAlarm` as `Ok(None)`; `set` ignores a refused `setAlarm`).
N11 ignores a refused alarm in the append:

```diff
-            self.alarm.ask(at).await?;
+            let _ = self.alarm.ask(at).await;
```

None was caught. Each differs only when workerd refuses `getAlarm` or
`setAlarm`, and no check can make it do so (TIDY.md "2027-01-01, slice
DO3" item 13).

**Test needed:** a check in which `getAlarm` and `setAlarm` throw. No way
to make workerd do that for an SQLite-backed object was found, so this
stays with the founder.

### V20 and N8 (b): sleeps over `i32::MAX` milliseconds

V20 is round 1's diff (the sleep ends after its first step). N8 ignores
the step and waits everything left in one `Delay`:

```diff
-            let delay = Delay::from(Duration::from_millis(step));
+            let _ = step; let delay = Delay::from(Duration::from_millis(self.remaining + step));
```

Neither was caught. Both differ only for sleeps over about 24.8 days:
V20 stops after the first step; N8 hands `setTimeout` a delay above its
32-bit limit, which JavaScript runs at once. `clock` tests one size
(50 ms), not a range, so the size exemption does not apply.

**Test needed:** a native test of the step loop over a delay source the
test supplies. That needs the loop written over such a source in library
code, which touches the rule against test-only behaviour (TIDY.md item
13): a founder decision.

## Class (c) variants that passed

None. I did not try rounding each step up to a multiple of 10 or 100 ms.
That would pass `clock`, whose bound is 450 ms, but nothing leads an author
to it, so it would be a contrived edit. A test that also sleeps a time just
over a whole second (for example 1,050 ms) and bounds it below 1,500 ms
would refuse it.

## Other notes

- **The erasure's and open's transactions.** Both go through
  `Sql::transaction`, which is shared code. Dropping the transaction there
  (V12) or committing on failure (N1) is now caught by `rollback`. In the
  Workers-only code, the only way to lose the transaction for the erasure
  or `open` alone is to stop calling the shared functions, which takes a
  deliberate rewrite.
- **The retry time** is bounded exactly by `retry`: one `INTERVAL` early
  (N3b) or late (N3a) is caught.
- **Runner flake.** One run failed with `Address already in use` from
  wrangler. Run again, the same variant passed every original check. The
  runner chooses a port that may still be held by the previous run's
  workerd.
- The probe checks were written only in the scratch worktree, which is
  removed, together with its target directory.

## Entries for TIDY.md

1. **N16, class (a)** (`reviews/DO3/adversary.md`, round 2): `run_alarm`
   reading the next expiry before the erasure returns a past time and fires
   the alarm twice on every run that erases something. Test that would
   refuse it: a workers check that stores a due event and one expiring in an
   hour, calls `run_alarm`, and requires `Ok(Some(alarm_for(hour)))`.
2. **N2, class (b)** (`reviews/DO3/adversary.md`, round 2): the retry after
   a failed run asked for with `ask` in place of `rearm`, so no retry is set
   once the fired alarm is gone. Test that would refuse it: `retry` with the
   store's alarm deleted (`deleteAlarm`) before `run_alarm`, requiring the
   alarm one `INTERVAL` on.
3. **N4, class (b)** (`reviews/DO3/adversary.md`, round 2): the erasure's
   error ignored, so a failed erasure is `Ok`. Test that would refuse it: a
   workers check in which a `BEFORE DELETE` trigger refuses the erasure,
   requiring `Error::Storage`.
4. **N17, class (b)** (`reviews/DO3/adversary.md`, round 2): the erasure's
   error returned with `?` before the retry is set. Test that would refuse
   it: the check of entry 3, with the alarm deleted beforehand, also
   requiring the alarm one `INTERVAL` on.
5. **V11, class (b)** (`reviews/DO3/adversary.md`, rounds 1 and 2): a
   refused `getAlarm` read as no alarm. Test that would refuse it: a check
   in which `getAlarm` throws. None can be written in workerd today
   (TIDY.md "2027-01-01, slice DO3" item 13).
6. **V25, class (b)** (`reviews/DO3/adversary.md`, rounds 1 and 2): a
   refused `setAlarm` ignored. Test that would refuse it: a check in which
   `setAlarm` throws (as for entry 5).
7. **N11, class (b)** (`reviews/DO3/adversary.md`, round 2): an append
   ignoring a refused alarm. Test that would refuse it: the check of entry 6
   run on an append with an erasure time, requiring `Error::Storage` and
   nothing stored.
8. **V20, class (b)** (`reviews/DO3/adversary.md`, rounds 1 and 2): a sleep
   that ends after its first step. Test that would refuse it: a native test
   of the step loop over a delay source a test supplies (a founder decision,
   item 13).
9. **N8, class (b)** (`reviews/DO3/adversary.md`, round 2): a sleep that
   hands `setTimeout` everything left in one step, above `i32::MAX` ms.
   Test that would refuse it: the native test of entry 8.
