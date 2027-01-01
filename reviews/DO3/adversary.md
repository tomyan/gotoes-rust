Commit: bd425306fb8da62ba050881364a977de6a834f62
Verdict: fail

# Adversary review, slice DO3, round 1

Base `3563ea94`, reviewed commit `bd425306`. I worked in a scratch worktree
with its own `CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`. For each attempt
I ran `cargo nextest run -p gotoes-durableobject --all-targets` (85 tests)
and `node scripts/workers-check.mjs` (the workers stage: worker-build
0.10.0, `wrangler dev --local`). Both passed on the unchanged commit.

"Caught" names the check or test that failed. "Passed" means nextest and
the workers stage both exited 0.

## Summary

| # | Wrong implementation | Result | Class |
|---|---|---|---|
| V01 | `Sql::rows`: column names reversed | caught: `columns`, `rows` | |
| V02 | `Sql::rows`: column names shifted by one | caught: `columns`, `rows` | |
| V03 | `Sql::rows`: cells reversed | caught: almost every check | |
| V04 | `Sql::rows`: first row only | caught: `queries`, `filters`, `size`, `cap`, ... | |
| V05 | `bound`: numbers bound as decimal text | passed, same results | not counted |
| V06 | `bound`: NULL bound as `undefined` | passed, same results | not counted |
| V07 | `bound`: integer-looking text bound as a number (large sequences rounded) | caught: `integers` | |
| V08 | `get`: `getAlarm` result ignored (always `None`) | caught: `alarm-own` | |
| V09 | `set`: alarm rounded down to whole seconds | caught: `alarm-arm`, `alarm-set`, `alarm-own`, `alarm-record` | |
| V10 | `set`: `ScheduledTime::from(at)` (an offset, so later) | caught: alarm checks | |
| V11 | `get`: refused `getAlarm` read as no alarm | **passed** | (b) |
| V12 | `Sql::transaction`: `body(self)`, no `transaction_sync` | **passed** | **(a)** |
| V13 | `Sql::transaction`: returns the thrown error, not the body's | caught: `duplicates`, `size`, `cap` | |
| V14 | `run_alarm`: next alarm not set | caught: `alarm-own`, `alarm-record` (keep) | |
| V15 | `run_alarm`: `ask` in place of `rearm` | caught: `alarm-own`, `alarm-record` (keep) | |
| V16 | `run_alarm`: no retry alarm after a failed erasure | **passed** | (b) |
| V18 | store `Debug`: `.finish()` in place of `.finish_non_exhaustive()` | **passed** | **(a)** |
| V19a | `WorkersSleep::poll`: short sleeps ready at once | caught: `clock` | |
| V19b | `WorkersSleep::poll`: each step rounded up to whole seconds | **passed** | **(a)** |
| V20 | `WorkersSleep::poll`: ready after the first step, whatever remains | **passed** | (b) |
| V21 | `OpenOptions::open`: `check_seed` removed | caught: `seed` | |
| V23 | `wait_for_sequence`: always `Ok` | caught: `append`, `integers` | |
| V24 | `health`: `since` 1970-01-01 in place of 0001-01-01 | **passed** | **(a)** |
| V25 | `set`: refused `setAlarm` ignored | **passed** | (b) |
| V26 | `add_event_batch`: alarm asked after the append, not before | **passed** | (b) |
| V27 | `binding::read`: boolean read as an integer | caught (nextest): both `binding::tests` read tests | |
| V28 | `binding::read`: whole float within ±`SEQ_LIMIT` read as an integer | passed, cannot be reached | not counted |
| V29 | `run_alarm`: returns the expiry, not the alarm time | caught: `alarm-set`, `alarm-own`, `alarm-record` | |

Four class (a) variants and five class (b) variants passed, so the verdict
is fail.

## Variants of class (a) or (b) that passed

### V12 (a): no transaction

```diff
--- a/crates/gotoes-durableobject/src/binding.rs
+++ b/crates/gotoes-durableobject/src/binding.rs
     fn transaction<T>(&mut self, body: impl FnOnce(&Self) -> Result<T, Error>) -> Result<T, Error> {
-        let this: &Self = self;
-        let mut refusal = None;
-        let committed = this.storage.transaction_sync(|| match body(this) {
-            ...
-        });
-        match (refusal, committed) {
-            (Some(error), _) => Err(error),
-            (None, committed) => committed.map_err(storage),
-        }
+        body(self)
     }
```

No check caught it. Every refusal the checks cause (duplicate, conflict,
`EventTooLarge`, `SequencesExhausted`) is decided before the first write,
so there is nothing to roll back. An author who thinks a Durable Object's
writes are already atomic per request could easily write this.

It changes results whenever the storage refuses a statement part way
through a batch. I wrote a probe check in the scratch Worker that adds a
trigger, `BEFORE INSERT ON gotoes_events WHEN NEW.id = 'quote-2' ...
RAISE(ABORT, ...)`, then appends the batch `[quote-1, quote-2]`:

- Unchanged commit: refused, nothing stored, counter 0.
- V12: refused, but it **stored [1] with the counter still at 0**, so the
  next append is given sequence 1 again.

A realistic trigger is the production row limit, which TIDY.md
("2027-01-01, slice DO3", item 4) says the local runtime does not enforce.

**Test needed:** a workers check in which the storage refuses a batch's
second insert (a trigger like the probe's). It must confirm that the
append is `Error::Storage`, that no event is stored and that the counter
is unchanged. The same check on the erasure and on `open` would cover
their transactions too.

### V19b (a): sleep steps rounded up to whole seconds

```diff
--- a/crates/gotoes-durableobject/src/clock.rs
+++ b/crates/gotoes-durableobject/src/clock.rs
-            let delay = Delay::from(Duration::from_millis(step));
+            let delay = Delay::from(Duration::from_secs(step.div_ceil(1000)));
```

No check caught it. The `clock` check sleeps 50 ms and accepts any wait
shorter than `SLEEP + TOLERANCE` (1.05 s), so a 50 ms sleep that waits
1 s passes. Every sleep shorter than a second then waits a whole second.
That is a realistic input: backoff, or a deadline on a poll.

**Test needed:** `clock` should bound the 50 ms sleep well below the next
whole second (for example under 500 ms), or also sleep a time just over a
whole second (for example 1,050 ms) and bound it below 2 s.

### V18 (a): the store's `Debug`

```diff
-            .finish_non_exhaustive()
+            .finish()
```

No check caught it. The documentation says the output is
`DurableObjectStore { .. }`. With this change every store prints
`DurableObjectStore`. The effect is only on what is printed, but the
behaviour is documented, it is excluded from the mutation gate because
the workers stage was to run it, and no check reads it.

**Test needed:** a workers check (for example in `append`) that compares
`format!("{store:?}")` with `"DurableObjectStore { .. }"`.

### V24 (a): `health().since`

```diff
-        Health::new(HealthState::Ok, Vec::new(), datetime!(0001-01-01 00:00 UTC))
+        Health::new(HealthState::Ok, Vec::new(), datetime!(1970-01-01 00:00 UTC))
```

No check caught it. `append` compares only `store.health().state`, so
reasons and `since` are not checked. Every call returns the wrong time.

**Test needed:** `append` should compare the whole `Health`: `Ok`, no
reasons, `since` 0001-01-01 00:00 UTC.

### V16 (b): no retry alarm after a failed run

```diff
                 Err(error) => {
-                    let _retry_reported_as_the_run = self.alarm.rearm(alarm::retry_at(now)).await;
+
                     Err(error)
                 }
```

No check caught it. `run_alarm`'s documentation promises a retry alarm
one `INTERVAL` from now when the erasure or the read of the next expiry
fails, and no check makes either fail. Without the retry, one failed run
inside `alarm()` stops erasure until the next append with an erasure time
arrives. It happens only when the storage fails or a row is damaged.

The probe check stored an event expiring in an hour, set its
`expires_nanos` to `1.5` with the object's own SQL, then called
`run_alarm`:

- Unchanged commit: `Err(Storage ...)`, and the alarm is about now + 60 s.
- V16: the alarm stays at the hour.

**Test needed:** that workers check: a failed `run_alarm` returns `Err`,
and the object's alarm is then within a short tolerance of
now + `INTERVAL`.

### V26 (b): alarm asked after the append

```diff
-        if let Some(at) = batch.earliest_expiry().and_then(alarm::alarm_at) {
-            self.alarm.ask(at).await?;
-        }
-        self.inner.append(batch, limits::refuse)
+        let at = batch.earliest_expiry().and_then(alarm::alarm_at);
+        let seqs = self.inner.append(batch, limits::refuse)?;
+        if let Some(at) = at {
+            self.alarm.ask(at).await?;
+        }
+        Ok(seqs)
```

No check caught it. The documented order ("before any of these, when the
storage refuses the alarm") is lost. When `setAlarm` is refused, or the
object is lost between the two steps, the events are stored with no
alarm, and the append reports an error for events it in fact stored. It
happens only under platform faults.

One difference can be seen without a fault: a refused batch that has an
erasure time no longer sets the alarm.

**Test needed:** a workers check in which a batch with an erasure time is
refused (`EventTooLarge`, or the trigger above), followed by a check that
the object's alarm is `alarm_for(expiry)`. That shows the alarm was asked
before the append ran.

### V11 and V25 (b): refused alarm calls swallowed

```diff
     async fn get(&self) -> Result<Option<i64>, Error> {
         SendFuture::new(self.get_alarm())
             .await
-            .map_err(|error| failed(&error))
+            .or(Ok(None))
     }
```

```diff
     async fn set(&self, at: i64) -> Result<(), Error> {
-        SendFuture::new(self.set_alarm(scheduled(at)))
-            .await
-            .map_err(|error| failed(&error))
+        let _ = SendFuture::new(self.set_alarm(scheduled(at))).await;
+        Ok(())
     }
```

No check caught either. When `getAlarm` is refused, V11 reads it as no
alarm and may set a later time over the application's alarm. When
`setAlarm` is refused, V25 records the alarm as set, so no alarm fires.
Both happen only when the platform refuses the call, and nothing in the
workers stage can make it refuse.

**Test needed:** a check in which `getAlarm` and `setAlarm` throw. I
found no way to make workerd do that for an SQLite-backed object. If
there is none, the founder decides whether these stay recorded as
untestable.

### V20 (b): the sleep's first step ends it

```diff
-            if waiting.is_some_and(|step| step.is_pending()) {
-                return Poll::Pending;
+            match waiting {
+                Some(Poll::Pending) => return Poll::Pending,
+                Some(Poll::Ready(())) => return Poll::Ready(()),
+                None => {}
             }
```

No check caught it. It differs only for sleeps longer than `i32::MAX` ms
(about 24.8 days), which stop after the first step. The size-range
exemption does not apply, because `clock` tests one example (50 ms), not
a range.

**Test needed:** none can run in real time in workerd, and natively
`poll` aborts on its first `Delay`. Refusing it would need the step loop
written over a source of delays that a native test can supply. That is a
founder decision, given the rule against test-only behaviour in library
code.

## Class (c) variants that passed

None. No attempt needed intent: none singles out an input, hides behind a
check no test can reach, or relies on knowing a test's values.

## Variants that passed but are not counted (same results)

- **V05, numbers bound as decimal text**
  (`Binding::Number(n) => JsValue::from_str(&n.to_string())`): every
  parameter the shared SQL binds is compared with, or stored into, a
  column with integer affinity, or is `LIMIT +?`. SQLite converts the
  text back to the integer, so results are the same.
- **V06, NULL bound as `JsValue::UNDEFINED`:** workerd binds `undefined`
  as NULL.
- **V28, a whole `Float` within ±`SEQ_LIMIT` read as `Integer`:** workers-rs
  0.10.0 (`src/sql.rs`, `From<JsValue>`) gives every safe-integer number
  as `Integer`, so such a `Float` never reaches `read`.

  A consequence for the record: a whole-number real written by
  application SQL (for example `SET erasure = 1.0`) reads as the integer
  1 on this store, where the SQLite store refuses it as `Real`. The doc
  of `read` says so, but TIDY.md "2027-01-01, slice DO3" item 2 lists
  only the other two platform differences.

## Could a check pass with the store broken in the way its name says it tests?

Yes, in these places:

- **`duplicates`** ("refused batches stored nothing") and **`size`**
  ("nothing of it is stored"): both pass with no transaction at all
  (V12), because every refusal they cause is decided before any write.
  Neither checks that a batch is stored whole or not at all.
- **`clock`** ("its sleep of 50 ms waits at least that long"): passes
  when every sleep is rounded up to a second (V19b), and when sleeps over
  24.8 days stop after one step (V20). Its upper bound allows a sleep
  twenty times too long.
- **`append`** (which reads health): passes with a wrong
  `health().since` (V24) and with a wrong `Debug` (V18).
- **`alarm-set` / `alarm-own`** ("the alarm set ... and moved only
  earlier"): they refuse later or missing alarms (V08 to V10, V14, V15,
  V29). They do not cover the ordering of the ask before the append
  (V26), the retry path (V16), or refused alarm calls (V11, V25).
- **`alarm-record`**, **`seed`**, **`reopen-read`**, **`integers`**,
  **`columns`**, **`rows`**: I found no way to break what their names say
  and still pass.
- The runner keeps its own list of checks, so a check added to the Worker
  and not to the runner never runs. This is already recorded in TIDY.md
  "2027-01-01, slice DO3", item 11.

The worktree and its target directory are removed.
