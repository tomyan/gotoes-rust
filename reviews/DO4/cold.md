Commit: f904079151afc5dab4cf62d24fd4abf77af89bd5
Verdict: pass

Confirm pass of the cold review of slice DO4, first at d0337a0c32676c6ffe6a698dbdce3a682dc23553, then at f9040791, the merge of main after slice T27 (see "The merge" below). The first round failed at 5aa48e06b358cabff2151fe0c645ab4a8d71bedc with one finding. The fixes are `git diff 5aa48e06..d0337a0c`. They touch `MAPPING.md` (the `run_alarm` row), `TIDY.md` (DO4 entry 2 and new entry 5), `alarm/calls_tests.rs` (one test), and `store/run_tests.rs`, whose three tests at the latest time moved unchanged to the new `store/run_tests/limit_tests.rs`, with one new test added there. The records of the first-round reviews are also added under `reviews/DO4/`. No library code changed.

## Earlier finding

1. **Fixed.** This was the claim that workerd would fire an alarm at the latest time at once and loop once its clock passed that time. `MAPPING.md` line 436 (the `run_alarm` row) and `TIDY.md` DO4 entry 2 now say what the source supports:
   - workerd keeps its own time in the same signed 64-bit count of nanoseconds;
   - `setAlarm` multiplies `dateNow()` into it unchecked (`actor-state.c++` line 497);
   - so workerd's clock cannot pass the latest time either, and what it does at that point is not known and has not been measured;
   - the store keeps setting the latest time, and no later time can be set.

   The claim of a loop is gone from both texts. Entry 2 records the earlier wording, and entry 5 records the first round.

   TIDY entry 2 also adds: "An event whose expiry is after the limit ... is therefore never erased on Workers while workerd's time is so limited." That holds: such an event's erasable time is after the last time workerd can represent.

## The fixes for the adversary's A5

A5 (`reviews/DO4/adversary.md`) moves the clamp from `ask` and `rearm` to the storage call only. I applied it as written in a scratch worktree with its own target directory and ran `cargo test -p gotoes-durableobject --lib`. Exactly the two new tests fail, and the other 110 pass:
- `alarm::calls_tests::given_the_alarm_at_the_latest_time_then_an_earlier_ask_still_after_it_makes_no_call`;
- `store::run_tests::limit_tests::given_the_alarm_at_the_latest_time_and_an_earlier_own_alarm_when_a_quote_past_it_asks_then_the_own_is_kept`.

Without A5, all 112 pass. The second test follows the sequence A5 breaks:
1. a run leaves the alarm at `LATEST`;
2. the application sets an earlier alarm of its own;
3. a quote whose alarm is past `LATEST` asks for the alarm.

The application's alarm is kept. Each test's comment names A5 and says what it checks. The moved tests are byte for byte the ones I checked in the first round. `run_tests.rs` is now 425 lines.

## Still holds from the first round

- **Limits and clamp.** The limits (9 223 372 036 854 ms and 1 ms) and the sources named for them are correct. The clamp is in `ask` and `rearm` before the state decides. Every time set on storage is within the limits, so the `cast_precision_loss` expect has a true reason.
- **Alarm rules.** The store only moves the alarm earlier, and `run_alarm` returns the unclamped next erasable time.
- **Public API and lints.** No public item is added, and no `#[expect]` is added.
- **V25 and N11.** Both are still refused by `alarm-refused` on the `UNALARMED` class. I ran each variant in the workers stage in round 1. The test Worker has not changed since then.
- **SQ3 item 11.** The survivor is still refused by the two new health tests, which are unchanged.
- **The clamp at 1 ms.** It is the lead's decision under decision 112 and is recorded for the founder in TIDY DO4 entry 1. It is noted here, not raised as a finding.

## Gate

The deep gate passed at d0337a0c with exit 0 (`/tmp/claude-0/s/082182167494/scratchpad/deep2.log`: mutation gate 5 of 5 caught). I did not run it again.

## The merge (f9040791, main after slice T27)

- **DO4's own diff.** For every file DO4 changes, I compared its diff against main at each point: from the old merge base to d0337a0c, and from main after T27 (a50e6c56) to f9040791. The two are the same except for the following:
  - `crates/gotoes-sqlite/src/health/tests.rs`, the conflict;
  - `TIDY.md`: SQ3 item 11's line is reworded, and a new DO4 entry 6 records the second-round adversary's capped A14;
  - the review records under `reviews/DO4/`.

  No library code differs from d0337a0c.
- **The conflict.** T27 set the store's connection to `busy_timeout(Duration::ZERO)` in the one nothing-due health test. It now sits in DO4's `nothing_due_and_locked` helper, after the other connection takes the write lock, so all three tests that use the helper get it. Each test's comment and the helper's doc say so.
- **Checked.** In a scratch worktree at f9040791, with its own target directory, the 19 health tests pass in 0.01 s. With SQ3's survivor applied (`.ok().filter(|age| !age.is_zero())` in `lifecycle.rs`), exactly the two DO4 tests fail and the other 17 pass.
- **Gate.** The deep gate passed at f9040791 with exit 0 (`/tmp/claude-0/s/082182167494/scratchpad/deep3.log`, mutation gate 5 of 5 caught). I did not run it again.
- **Note.** SQ3 item 11's line in `TIDY.md` (line 2139) still describes the run as "failing on another connection's write lock past the 1 s busy timeout". That is not a finding: the same line's last sentence says that since the merge none of the three tests waits the busy timeout. It could be tidied.
