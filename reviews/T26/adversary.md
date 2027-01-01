Commit: 67764248c5d6522a2ffdac0705d717294dc38614
Verdict: capped

# Adversary review, slice T26, round 2

Base `0de3613e`, reviewed commit `67764248`. Round 1 was at `07bcfe8e`
(verdict fail); the fixes since are `0306b4f` (native tests in
`store/tests.rs` and `store/run_tests.rs`), `cb8e580` (the workers runner
needs every stage listed and reads whole output) and `6776424` (TIDY.md).

I worked in a scratch worktree at `67764248` with its own
`CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`, and removed both afterwards.
Each attempt was run with
`timeout 1200 cargo nextest run --workspace --all-targets --no-fail-fast`
(3559 tests, all passing on the unchanged commit; the PostgreSQL setup
script ran). The attempts that survived nextest, and those on the runner
and the Worker, were also run with `timeout 1500 node
scripts/workers-check.mjs` (node modules linked from the main tree; every
check passes on the unchanged commit, in about 30 s). "Passed" below means
both exited 0.

## Summary

| # | Wrong implementation | Result | Class |
|---|---|---|---|
| V1 | `earliest_expiry`: nanoseconds added to the seconds | caught: `store::tests::given_nanoseconds_outside_a_second_then_it_is_a_storage_error_naming_the_time` | |
| V3 | `run`: a refused alarm after a successful run ignored | caught: `store::run_tests::given_a_refused_alarm_when_run_then_the_refusal_is_returned_and_the_due_quote_is_erased` | |
| V4 | `run`: the retry's refusal returned in place of the run's error | caught: `store::run_tests::given_a_failed_run_and_a_refused_retry_then_the_runs_error_is_returned` | |
| V5 | `run`: next alarm by `ask` in place of `rearm` | caught: `store::run_tests::given_the_fired_alarm_gone_when_run_then_the_next_alarm_is_set_after_reading_it_again` | |
| W1 | Worker `list()`: only the `check` stage of `Calls::Runs` listed | caught by the runner: "the Worker listed no calls at the stage arm" | |
| R3 | `run`: `rearm` skipped when no event is left with an expiry | **passed** (nextest and workers) | (a) |
| R6 | `run`: returns the earliest expiry, not the alarm time | caught: 2 `store::run_tests` | |
| R10 | `run`: the retry by `ask` in place of `rearm` | caught: `store::run_tests::given_the_fired_alarm_gone_and_a_refused_read_when_run_then_the_alarm_is_retried` | |
| S2 | `run`: the next expiry read before the erasure | caught: 4 `store::run_tests` | |
| S3 | `run`: the retry as `rearm(None)` | caught: 2 `store::run_tests` | |
| S4 | `earliest_expiry`: the "the earliest expiry is not a time" prefix dropped | caught: 2 `store::tests` | |
| A1 | `sql::accepted`: the system clock's time in place of `now` | caught: 6 `gotoes-sqlite` tests on a store's own clock | |
| W3 | runner: the `record` stage not run | **passed** (workers) | outside the classes, see below |

An attempt to make the shared `sql::storage` use `{error:?}` does not
compile (`impl Display` has no `Debug`), so it is not listed.

## Round-1 survivors, confirmed refused

Each diff as in the round-1 report, applied alone to `67764248`:

- V1 fails `store::tests::given_nanoseconds_outside_a_second_then_it_is_a_storage_error_naming_the_time`.
- V3 fails `store::run_tests::given_a_refused_alarm_when_run_then_the_refusal_is_returned_and_the_due_quote_is_erased`.
- V4 fails `store::run_tests::given_a_failed_run_and_a_refused_retry_then_the_runs_error_is_returned`.
- V5 fails `store::run_tests::given_the_fired_alarm_gone_when_run_then_the_next_alarm_is_set_after_reading_it_again` (natively now, not only in the workers stage).
- W1 fails the workers stage: `FAILED: the Worker listed no calls at the stage arm`, exit 1.

## Variant of class (a) that passed

### R3 (a): the alarm not rearmed when no event is left with an expiry

```diff
         Ok(next) => {
             let next = next.and_then(alarm::alarm_at);
-            alarm.rearm(next).await?;
+            if next.is_some() {
+                alarm.rearm(next).await?;
+            }
             Ok(next.and_then(alarm::time_of))
         }
```

Neither nextest nor the workers stage caught it. It looks like a harmless
saving ("nothing to arm, so skip it"), but `rearm` is also where the alarm
state forgets the times asked for before the run (`State::rearm` sets
`asked = next` and issues a fresh read). Skipped, the state still holds the
fired alarm's time as asked for and as the last set. A later append that
asks for a later alarm then computes `earliest(asked, read)` as the old,
fired time, finds `last_set` at or before it, and makes no call: no alarm
is set, and the new quote is not erased when it expires (until the object
is evicted or something else sets the alarm). The sequence is ordinary: an
object's quotes all expire and are erased, then new quotes with an expiry
are appended to the same live object. Class (a).

No test covers a run that leaves nothing followed by an append:
`given_only_a_due_quote_when_run_then_no_next_alarm_is_returned_or_set`
checks only that no alarm is set, and the workers `alarm-fire` object is
not appended to after its record.

**Test that would refuse it** (I ran it in the scratch worktree: it fails
with R3 applied, `left: None, right: Some(1804079100001)`, and passes on
`67764248`), in `crates/gotoes-durableobject/src/store/run_tests.rs`:

```rust
#[test]
fn given_a_run_that_leaves_no_expiry_when_a_later_quote_asks_then_its_alarm_is_set() {
    let (due, later) = due_and_later();
    let (store, alarm, set) = store(Quotes::new(vec![due], Refuse::Nothing));
    let fired = alarm::alarm_at(due.expires).expect("an alarm");
    ready_now(alarm.ask(fired)).expect("the alarm set");
    set.delete();

    assert_eq!(ready_now(run(&store, &alarm)), Ok(None));

    let at = alarm::alarm_at(later.expires).expect("an alarm");
    ready_now(alarm.ask(at)).expect("the alarm set");
    assert_eq!(set.at(), Some(at));
}
```

## Class (c) variants that passed

None.

## Outside the classes: the runner skipping a stage

### W3: the runner does not run the `record` stage (still passes)

```diff
-      await each(server.base, listed.get("record"), record);
```

The workers stage passed: the alarm handlers' records were not read.
`cb8e580` makes the runner fail hard when the Worker lists no calls for a
stage, which refuses W1, but nothing checks that each listed stage is then
run. This changes no result of the crates, so it does not count toward
the verdict. It is a careless edit of the runner that would lose checks
without notice. A guard that would refuse it: `each` marks each stage it
runs, and `main` fails hard at the end when a stage of `STAGES` was listed
and not run.

## Other caught diffs

- R6: `Ok(expiry) => { let next = expiry.and_then(alarm::alarm_at); alarm.rearm(next).await?; Ok(expiry) }`.
- R10: `alarm.rearm(alarm::retry_at(now))` to `if let Some(at) = alarm::retry_at(now) { alarm.ask(at).await }`.
- S2: `erase_expired_at(..).and_then(|_| earliest_expiry(..))` to `earliest_expiry(..).and_then(|next| erase_expired_at(..).map(|_| next))`.
- S3: `alarm.rearm(alarm::retry_at(now))` to `alarm.rearm(None)`.
- S4: `format!("the earliest expiry is not a time: {detail}")` to `detail`.
- A1: `selection.accepts(&event.metadata, now)` to `selection.accepts(&event.metadata, OffsetDateTime::now_utc())` in `sql/read.rs`.

## Verdict

Capped (round 2): one class (a) variant, R3, passed. The test it needs is
given above.

## Entries for TIDY.md

- `reviews/T26/adversary.md`, R3, class (a): `run` in
  `crates/gotoes-durableobject/src/store.rs` may skip `alarm.rearm(next)`
  when `next` is `None`, and every test passes, though a later append's
  alarm is then not set. Test that would refuse it: in
  `crates/gotoes-durableobject/src/store/run_tests.rs`, a run on a store
  holding only a due quote (whose alarm was asked for and has fired),
  then an `ask` for a later quote's alarm, which must set it
  (`given_a_run_that_leaves_no_expiry_when_a_later_quote_asks_then_its_alarm_is_set`
  in this report).
- `reviews/T26/adversary.md`, W3, outside the classes (the runner, not
  the crates): `scripts/workers-check.mjs` passes with the `record` stage's
  `each` call removed. Guard that would refuse it: the runner fails hard
  when a stage of `STAGES` was listed and not run.
