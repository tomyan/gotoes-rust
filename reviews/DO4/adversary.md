Commit: f904079151afc5dab4cf62d24fd4abf77af89bd5
Verdict: capped

# Slice DO4, test adversary: merge check at f9040791

f9040791 merges main into slice-DO4 after slice T27. This is not a new
round: the cap of two rounds is spent. I checked only that the merge keeps
round 2's findings.

In DO4's crates, `git diff d0337a0c f9040791 -- crates/gotoes-durableobject
crates/gotoes-sqlite` changes only `gotoes-sqlite/src/health/tests.rs`: the
`nothing_due_and_locked` helper now sets T27's `busy_timeout(Duration::ZERO)`.
I checked it in a scratch worktree with its own target directory
(`CARGO_BUILD_JOBS=4`, every run under `timeout 600`):

- At f9040791, `cargo nextest run -p gotoes-durableobject -p gotoes-sqlite`
  runs 421 tests and all pass.
- A5 is still refused, by
  `alarm::calls_tests::given_the_alarm_at_the_latest_time_then_an_earlier_ask_still_after_it_makes_no_call`
  and
  `store::run_tests::limit_tests::given_the_alarm_at_the_latest_time_and_an_earlier_own_alarm_when_a_quote_past_it_asks_then_the_own_is_kept`.
- SQ3's survivor (S1) is still refused, by
  `health::tests::given_erasure_overdue_for_over_an_hour_when_a_failed_run_finds_nothing_due_then_it_clears`
  and
  `health::tests::given_a_problem_over_an_hour_old_when_a_failed_run_finds_nothing_due_then_erasure_overdue_is_not_set`.
  With the busy timeout at zero, the failing run now takes about 30 ms, not
  1 s, and it still goes through the failed-run path.
- A14 still passes all 112 tests, and the round 2 probe still refuses it. It
  is still the one survivor, class (b), recorded as entry 6 of `TIDY.md`,
  "2027-01-01, slice DO4". The test that would refuse it is unchanged: in
  `alarm/calls_tests.rs`, after an ask before the earliest time has set the
  alarm at `EARLIEST`, a later ask (`ask(5_000)`) makes no call.

No library code in DO4's crates changed, so the other variants of rounds 1
and 2 are as recorded below.

# Round 2 (at d0337a0c32676c6ffe6a698dbdce3a682dc23553, verdict capped)


Reviewed at d0337a0c in a scratch worktree with its own target directories
(`CARGO_BUILD_JOBS=4`). Nothing in the library changed after round 1 (the
diff `5aa48e06..d0337a0c` adds two tests, moves the tests at the latest
time to `store/run_tests/limit_tests.rs`, and changes docs). Every round 1
variant was run again against `timeout 600 cargo nextest run -p
gotoes-durableobject` (112 tests, all pass at the commit).

## Round 2 results

| # | Wrong implementation | Refused by | Class if passed |
|---|---|---|---|
| A1 to A4, A6, A6b, A7, A8, A10 to A13 | as in round 1 | the same tests as in round 1, now also the new ones where they apply | |
| A5 | the clamp at the storage call only (round 1's survivor) | `alarm::calls_tests::given_the_alarm_at_the_latest_time_then_an_earlier_ask_still_after_it_makes_no_call`, `store::run_tests::limit_tests::given_the_alarm_at_the_latest_time_and_an_earlier_own_alarm_when_a_quote_past_it_asks_then_the_own_is_kept` | |
| A14 | the clamp at the storage call, with the state recording the clamped time that was set (A5 fixed at the set only) | **none** (native and workers) | **(b)** |

### A14 (b): the clamp at the storage call, recording the clamped set

```diff
--- a/crates/gotoes-durableobject/src/alarm.rs
+++ b/crates/gotoes-durableobject/src/alarm.rs
     pub(crate) async fn ask(&self, at: i64) -> Result<(), Error> {
-        let at = settable(at);
         let call = self.state().ask(at);
     pub(crate) async fn rearm(&self, next: Option<i64>) -> Result<(), Error> {
-        let next = next.map(settable);
         let call = self.state().rearm(next);
         if let Call::Set { at, reads } = call {
-            self.storage.set(at).await?;
-            self.state().set(at, reads);
+            self.storage.set(settable(at)).await?;
+            self.state().set(settable(at), reads);
```

This is the obvious way to fix A5 without moving the clamp, and every native
test and workers check passes with it. At the upper end it behaves like the
commit. At the lower end the state keeps the unclamped time asked for (for
example -300 000 ms) while the alarm it knows to be set is 1 ms. So every
later append, whatever its expiry, finds the known alarm later than the time
asked for and calls `setAlarm(1)` again, until a `run_alarm` resets the
times asked for. This breaks the rule in `calls_tests` that a set is made
only when the alarm known to be set is later. If the alarm has fired and the
handler has not yet run, the extra set also starts a further `alarm()`
invocation. The alarm only ever moves earlier, so no application alarm is
overwritten with a later time. I confirmed it with a probe written only in
the scratch worktree. It passes at d0337a0c and fails under A14:

```rust
let (alarm, fake) = alarm();
let mut first = pin!(alarm.ask(-300_000));
assert!(poll(first.as_mut()).is_pending());
fake.answer(0, Ok(None));
assert!(poll(first.as_mut()).is_pending());
fake.answer(1, Ok(None));
assert_eq!(poll(first.as_mut()), Poll::Ready(Ok(())));
let mut later = pin!(alarm.ask(5_000));
assert_eq!(poll(later.as_mut()), Poll::Ready(Ok(())));
assert_eq!(fake.made(), [Called::Get, Called::Set(EARLIEST)]);
```

Class (b): an author could write it without meaning to, but it shows only
after an append whose alarm time is before 1970 (an expiry before
1969-12-31 plus the margin), which no realistic application sends, and then
only as extra `setAlarm(1)` calls. The existing
`given_an_ask_before_the_earliest_time_…` makes one ask only.

Test that would refuse it: in `alarm/calls_tests.rs`, after an ask before
the earliest time has set the alarm at `EARLIEST`, a later ask (for example
`ask(5_000)`) makes no call.

## Class (c) variants that passed (both rounds)

None.

## Variants whose only fault is a bound beyond the sizes tested

None.

# Round 1 (at 5aa48e06b358cabff2151fe0c645ab4a8d71bedc, verdict fail)

Reviewed in a scratch worktree at 5aa48e06 with its own target directories
(`CARGO_BUILD_JOBS=4`). Each variant was run against
`timeout 600 cargo nextest run -p gotoes-durableobject` (110 tests, all pass
at the commit). Variants that passed natively, and the DO3 variants that the
changed `alarm-refused` check exists to refuse, were also run against
`timeout 900 node scripts/workers-check.mjs` (every check passes at the
commit). The SQ3 survivor was run against `cargo nextest run -p gotoes-sqlite`.

One variant of class (b) survives: A5, the clamp made at the storage call
only, so that what the store knows of the alarm keeps the unclamped time.

### Variants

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

### The survivor (refused in round 2)

#### A5 (b): the clamp at the storage call only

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

# Entries for TIDY.md

- **A14, class (b)** (`reviews/DO4/adversary.md`, round 2): the clamp can
  be made at the storage call, with the state recording the clamped time
  that was set (`self.storage.set(settable(at))`,
  `self.state().set(settable(at), reads)`, no clamp in `ask` or `rearm`).
  Every test still passes. After an append whose alarm time is before 1970,
  each later append calls `setAlarm(1)` again until the next `run_alarm`.
  Test that would refuse it: in `alarm/calls_tests.rs`, after an ask before
  the earliest time has set the alarm at `EARLIEST`, a later ask (for example
  `ask(5_000)`) makes no call.
