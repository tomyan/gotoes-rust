Commit: e6403dbee616aa48fe0b1fbbc690a9507550b0b7
Verdict: fail

This is the third confirm pass of the rows-first review of slice DO2 (founder
decision 24). It covers the rows of `MAPPING.md` at e6403db: the `run_alarm`
row is the only one that changed (`git diff a70fdc03 e6403dbe -- MAPPING.md`).
I checked it against finding C of the second confirm pass (at 25801fa), and
worked through the windows the coordinator asked about. No code exists yet, so
nothing was built or run. Findings 1 to 20, A and B were settled in earlier
passes, and the text that settled them has not changed.

## Finding C: the window while the read is in progress is covered

The store now decides against state it holds under its lock: the earliest time
asked for, the base read with `get_alarm`, and the time it last set. It makes
the one storage call it needs in the same step as the decision, with no
`await` between. This removes the stale-read race of C. I checked the windows
around a read in progress:

- **A call made during the read.**
  - Call X has asked for its time and issued `get_alarm`. Call Y then asks for
    T_Y.
  - Y decides as if the base were none, over a set of times that includes X's.
    If it sets, it sets t, the earliest of all times asked for, and that set
    is made after X's read.
  - X's read resolves with V, the alarm as it was before Y's set, because
    storage calls run in the order they are made.
  - X then decides with base V. If V is earlier than t, X sets V, which brings
    back an earlier alarm (for example the application's) that Y's set
    replaced. Otherwise it makes no call and the alarm stays at t.
  - Either way, the last set carried out is no later than any time asked for,
    nor later than V.
- **A call that fails, or is dropped while its read is in progress.** The base
  is marked not read, so the next call reads it again. That is safe.
- **An append's set made before `run_alarm`'s read.** `run_alarm`'s read sees
  it, so forgetting the times asked for loses nothing in this case. The case
  where the append made no set is D below.

## Findings at e6403db

D. **"The time last set" is never cleared. Once an alarm has fired, the store
   can decide that no set is needed when the object has no alarm.** (The
   `run_alarm` row.)
   - The rule sets t "when the earliest of the base and every time asked for
     is earlier than the time last set (or none was set)".
   - The row resets the base (at each `run_alarm`, and after a failure or a
     drop) and the times asked for (at each `run_alarm`). It does not reset
     the time last set.
   - When the store's alarm at L fires, the object has no alarm, but the store
     still holds L as the time last set. While the handler runs, `get_alarm`
     returns none, as the alarm has started.
   - The handler's `run_alarm` computes the next time N, which is after L
     because everything due by L has just been erased.
   - N is not earlier than L, so the rule makes no call. The object is left
     with no alarm while erasures are owed.
   - The same applies to an append that asks during or after `run_alarm`'s
     read. It too compares against the stale L, makes no set, commits, and its
     event has no alarm.
   - This also undoes the argument for forgetting the times asked for ("an
     append whose alarm was set ... has made its set already"). An append that
     decided against the stale L made no set.
   - The same gap applies to a failed `set_alarm`. The row does not say
     whether the failed time is kept as the time last set. If it is kept, later
     calls make no set either.
   - Fix:
     - When the store issues a read of the base (after `open`, at each
       `run_alarm`, and after a failure or a drop), clear the time last set
       too. Only sets made after the read was issued count, and the value read
       stands for everything before it.
     - Record the time last set only when `set_alarm` succeeds.
     - Say that `run_alarm` computes its next time and forgets the times asked
       for in one step, with no `await` between. Then no append can commit
       between the two without being counted in the next time, and none can ask
       for a time that is then forgotten.
     - With these, the row's closing claim, "the last set carried out is never
       later than any time asked for, nor than the alarm the store read",
       holds.

## Rest of the changed text

- The application's own alarm: it is seen at the store's next read, and until
  then the store may set a later time over it. This is stated, and its
  earlier time is put back at that read, as the window above shows.
- The failure and drop rules otherwise agree with the rest of the row.
