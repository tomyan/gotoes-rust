Commit: 6ea21ab63857c2ef634874ad084dfb39612ddb75
Verdict: fail

This is the fifth confirm pass of the rows-first review of slice DO2 (founder
decision 24). It covers the rows of `MAPPING.md` at 6ea21ab. Only the
`run_alarm` row changed (`git diff e34bae6a 6ea21ab6 -- MAPPING.md`). I checked
the row against finding E of the fourth confirm pass (at 42c96e8) and walked
through the decision rule again across interleaved calls. No code exists yet,
so nothing was built or run. Findings 1 to 20, A, B, C and D were settled in
earlier passes, and the text that settled them has not changed.

## Finding E: resolved

The time last set is now recorded only when a set succeeds, and only if the
store has issued no read of the base since that set. I checked the cases:

- **Sets with no read between them.** The sets issued are never later than the
  ones before. The times asked for only grow and the base stays fixed, so each
  set is the earliest of a growing collection. Successes arrive in the order the
  sets were made, so the time recorded is the alarm.
- **A set that fails while a later set is pending.**
  - The later set is no later than the failed one, and its success is recorded
    because no read was issued in between.
  - The alarm then is that later set's time.
  - The failed call returns `Err` and stores nothing.
- **A success that arrives after a read was issued.** It is not recorded. The
  read was made after the set, and calls run in order, so the value the read
  returns already includes that set.
- **A call that makes no storage call.** This happens only when a recorded
  success, with no read since, is no later than the time it needs. That alarm is
  real. If it has fired since, the handler's `run_alarm` counts the call's
  committed event in the next time it works out.

## Findings at 6ea21ab

F. **A call that is waiting for its read of the base can lose its own time to
   a `run_alarm` that forgets the times asked for.** (The `run_alarm` row.)

   **How it happens.**
   1. After `open`, append X asks for T_X. The base has not been read, so X
      issues `get_alarm` (read R1) and awaits it. Its transaction has not run.
   2. In the same event, `run_alarm` runs, which the row allows: "may call it
      at any other time", for example `join!`ed with the append. In one step it
      works out its next time N, forgets the times asked for (T_X among them),
      clears the time last set, and issues read R2.
   3. N does not include X's event, which is not committed yet.
   4. R1 resolves. The row says X then makes "the same decision again with the
      value read as the base". That decision is made against the store's state,
      where T_X has been forgotten. X may therefore make no set, run its
      transaction and return `Ok` with no alarm for its event.
   5. Separately, R1's value is older than R2's, which is still in progress.
      Taking R1's value as the base would replace R2's place in the state with
      a stale value.

   **Why the row's reason does not cover it.** The row's reason for forgetting
   the times asked for is that every pending append "has made its set already".
   That does not hold for an append still waiting for its read.

   **Fix.**
   - A call that resolves a read makes its decision with its own time included
     again.
   - A read's value is taken as the base only when it is the latest read issued,
     using the read counter the row already has. When it is not, the decision
     treats the base as still not read and uses only the times asked for and
     the call's own time.
   - Alternatively, `run_alarm` keeps the times of calls still in progress and
     forgets only the rest.
   - Then state in the row that a call waiting for its read is covered.
