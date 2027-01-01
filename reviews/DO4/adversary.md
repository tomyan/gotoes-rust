Commit: 5aa48e06b358cabff2151fe0c645ab4a8d71bedc
Verdict: fail

# Slice DO4, test adversary, round 1

Reviewed in a scratch worktree at 5aa48e06 with its own target directories
(`CARGO_BUILD_JOBS=4`). Each variant was run against
`timeout 600 cargo nextest run -p gotoes-durableobject` (110 tests, all pass
at the commit). Variants that passed natively, and the DO3 variants that the
changed `alarm-refused` check exists to refuse, were also run against
`timeout 900 node scripts/workers-check.mjs` (every check passes at the
commit). The SQ3 survivor was run against `cargo nextest run -p gotoes-sqlite`.

One variant of class (b) survives: A5, the clamp made at the storage call
only, so that what the store knows of the alarm keeps the unclamped time.

## Variants

| # | Wrong implementation | Refused by | Class if passed |
|---|---|---|---|
| A1 | `settable` clamps the upper end only (`at.min(LATEST)`) | `alarm::tests::given_a_time_before_the_earliest_…`, `…expiry_outside_the_limits…`, two `calls_tests` for the earliest | |
| A2 | `settable` clamps the lower end only (`at.max(EARLIEST)`) | `alarm::tests::given_a_time_after_the_latest_…`, `calls_tests` for the latest, all three new `run_tests` | |
| A3 | the clamp in `rearm` only (removed from `ask`) | `calls_tests::given_an_ask_after_the_latest_…`, `…before_the_earliest…`, `run_tests::given_the_alarm_at_the_latest_time_fired_…` | |
| A4 | the clamp in `ask` only (removed from `rearm`) | both `calls_tests::given_a_run_whose_next_time_…`, all three new `run_tests` | |
| A5 | the clamp at `self.storage.set(settable(at))` in `carry_out` only; the state is given and records unclamped times | **none** (native and workers) | **(b)** |
| A6 | `ask` gives the state the clamped time but `carry_out` the unclamped one as `own` | `calls_tests::given_an_ask_before_the_earliest_time_…` | |
| A6b | the same in `rearm` | `calls_tests::given_a_run_whose_next_time_is_before_the_earliest_…` | |
| A7 | `run` returns the clamped next time (`next.map(alarm::settable).and_then(time_of)`) | `run_tests::given_a_quote_erasable_after_the_latest_alarm_time_…` | |
| A8 | `run` gives `rearm` no time when it is past `LATEST` (`.filter(\|at\| *at <= alarm::LATEST)`) | the three new `run_tests` | |
| A9 | `add_event_batch` asks for no alarm when the time is past `LATEST` (`.filter(\|at\| *at <= alarm::LATEST)`) | native: none; workers: `alarm-late` ("the alarm after quote-1: got None, expected Some(9223372036854)") | |
| A10 | `at.clamp(EARLIEST, LATEST - 1)` | `alarm::tests::given_a_time_after_the_latest_…` and seven more | |
| A11 | `at.clamp(EARLIEST + 1, LATEST)` | `alarm::tests::given_a_time_before_the_earliest_…` and three more | |
| A12 | clamp moved from `rearm` to `run`'s success path only, so the retry time after a failed run is unclamped | both `calls_tests::given_a_run_whose_next_time_…` | |
| A13 | `run` computes `next` as the clamped alarm time, so returns `LATEST` | `run_tests::given_a_quote_erasable_after_the_latest_alarm_time_…` | |
| V25 | DO3's V25: `ObjectStorage::set` ignores a refused `setAlarm` | native: none; workers: `alarm-refused` on `UNALARMED` ("gave Ok(Seq(1))") | |
| N11 | DO3's N11: `add_event_batch` ignores a refused alarm (`let _ = self.alarm.ask(at).await;`) | native: none; workers: `alarm-refused` on `UNALARMED` ("gave Ok(Seq(1))") | |
| S1 | SQ3's survivor: `.ok().filter(\|age\| !age.is_zero())` on the measure in `gotoes-sqlite/src/lifecycle.rs` | `health::tests::given_erasure_overdue_for_over_an_hour_…_then_it_clears`, `health::tests::given_a_problem_over_an_hour_old_…_is_not_set` | |

The constants themselves (`LATEST` to ±1, `EARLIEST` to 0 or 2) are fixed by
`alarm::tests::given_the_latest_alarm_time_then_it_is_…`, and the fake
storage in `run_tests` refuses a set outside 1 to 9 223 372 036 854, as
workerd does (checked in workerd by `alarm-limits`).

The changed `alarm-refused` check still refuses DO3's V25 and N11 now that
it runs on the `UNALARMED` class, and `alarm-late` is the only test that
refuses A9 (no native test appends an event past 2262 and reads the alarm).

## The survivor

### A5 (b): the clamp at the storage call only

```diff
--- a/crates/gotoes-durableobject/src/alarm.rs
+++ b/crates/gotoes-durableobject/src/alarm.rs
@@ -128,7 +128,7 @@ impl<S: AlarmStorage> Alarm<S> {
     pub(crate) async fn ask(&self, at: i64) -> Result<(), Error> {
-        let at = settable(at);
         let call = self.state().ask(at);
@@ -137,7 +137,7 @@ impl<S: AlarmStorage> Alarm<S> {
     pub(crate) async fn rearm(&self, next: Option<i64>) -> Result<(), Error> {
-        let next = next.map(settable);
         let call = self.state().rearm(next);
@@ -154,7 +154,7 @@ impl<S: AlarmStorage> Alarm<S> {
         if let Call::Set { at, reads } = call {
-            self.storage.set(at).await?;
+            self.storage.set(settable(at)).await?;
             self.state().set(at, reads);
```

Every native test and every workers check passes. Putting the clamp at the
platform call is a natural place for it, so it is not a contrived edit. The
state then records the set as the unclamped time (for example the alarm time
of a 9999 expiry) while the alarm is in fact at `LATEST`. An ask for a later
time that is still past `LATEST` then finds the known alarm later than the
time asked for, and sets `LATEST` again. That set moves the alarm later when
the application has set an earlier alarm of its own since the last read,
which `run_alarm`'s doc allows ("sets its own time only after this returns,
keeping the earlier of the two") and which breaks the store's guarantee that
it "only ever moves the alarm earlier". Sequence: `run_alarm` leaves only a
quote expiring in 9999, so the alarm is set at `LATEST`. The application sets
its own alarm at `LATEST - 1000`. A quote expiring in 3000 is appended, and
the application's alarm is overwritten with `LATEST`. With no alarm of the
application's own, the set is redundant but the result is the same.

Both probes below were written in the scratch worktree only. Each passes at
5aa48e06 and fails under A5.

Class (b), not (a): the fault shows only with two different expiries, both
after 2262-04-11, the later-appended one earlier, and with an application
alarm set between them. Applications do send an expiry past 2262 (a 9999
sentinel, which is why the slice exists), but rarely two different ones in
that order.

Tests needed (either one refuses it):

1. `alarm/calls_tests.rs`: an ask after the latest time, then an earlier ask
   still after it, makes no second set:

   ```rust
   let (alarm, fake) = alarm();
   let mut first = pin!(alarm.ask(i64::MAX));
   assert!(poll(first.as_mut()).is_pending());
   fake.answer(0, Ok(None));
   assert!(poll(first.as_mut()).is_pending());
   fake.answer(1, Ok(None));
   assert_eq!(poll(first.as_mut()), Poll::Ready(Ok(())));
   let mut second = pin!(alarm.ask(LATEST + 1));
   assert_eq!(poll(second.as_mut()), Poll::Ready(Ok(())));
   assert_eq!(fake.made(), [Called::Get, Called::Set(LATEST)]);
   ```

   The existing `given_an_ask_after_the_latest_time_…` asks `LATEST + 1`
   and then `i64::MAX`, the order in which A5 sets nothing more.

2. `store/run_tests.rs`: after a run that leaves `FOREVER` with the alarm at
   `LATEST`, the application's earlier alarm (`LATEST - 1000`, written to
   the fake) is kept when an append of a quote expiring in 3000 asks:
   `set.at()` stays `Some(LATEST - 1000)`.

## Class (c) variants that passed

None.

## Variants whose only fault is a bound beyond the sizes tested

None.
